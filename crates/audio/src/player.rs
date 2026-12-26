use crate::Track;
use crate::synth::{Effect, RATE, engine};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::f32::consts::{FRAC_PI_4, SQRT_2};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

type Samples = Arc<Vec<f32>>;

/// The largest number of short sounds at one time.
const VOICE_COUNT: usize = 16;
/// The volume of the music when its intensity is 1.
const MUSIC_VOLUME: f32 = 0.4;
/// The volume of all sounds together. It keeps space for loud moments.
const TOTAL_VOLUME: f32 = 0.75;

/// The sound of one car. The game changes it for each picture.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Engine {
    /// 1 is the normal pitch of the engine sound.
    pub pitch: f32,
    pub volume: f32,
    pub pan: f32,
}

/// The orders from the game to the thread that makes the sound.
enum Order {
    Play { samples: Samples, left: f32, right: f32 },
    Music(Option<Samples>),
    MusicVolume(f32),
    /// The sound of an engine that repeats.
    EngineSound(Samples),
    Engines([Engine; ENGINES]),
}

const ENGINES: usize = 6;

struct Voice {
    samples: Samples,
    place: f64,
    left: f32,
    right: f32,
}

impl Voice {
    /// The next sample. The step is the number of samples to go forward.
    fn next(&mut self, step: f64, repeats: bool) -> Option<f32> {
        let count = self.samples.len();
        if self.place >= count as f64 {
            if !repeats || count == 0 {
                return None;
            }
            self.place -= count as f64;
        }
        let (i, part) = (self.place as usize, self.place.fract() as f32);
        let following = if repeats { self.samples[(i + 1) % count] } else { self.samples.get(i + 1).copied().unwrap_or(0.0) };
        self.place += step;
        Some(self.samples[i] + (following - self.samples[i]) * part)
    }
}

/// Adds all the voices. The sound system calls it from its own thread.
struct Mixer {
    orders: Receiver<Order>,
    voices: Vec<Voice>,
    music: Option<Voice>,
    /// The present volume and the wanted volume. The change is slow, so it does not make a click.
    music_volume: (f32, f32),
    engine_sound: Option<Samples>,
    /// The place in the sound, the present state, and the wanted state of each engine.
    engines: [(f64, Engine, Engine); ENGINES],
    step: f64,
    /// The part of the remaining volume change in one output sample.
    change: f32,
}

impl Mixer {
    fn new(orders: Receiver<Order>, output_rate: u32) -> Self {
        let rate = output_rate as f64;
        Self { orders, voices: Vec::with_capacity(VOICE_COUNT + 1), music: None, music_volume: (0.0, 0.0), engine_sound: None, engines: Default::default(), step: RATE / rate, change: (12.0 / rate) as f32 }
    }

    fn read_orders(&mut self) {
        while let Ok(order) = self.orders.try_recv() {
            match order {
                Order::Play { samples, left, right } => {
                    if self.voices.len() >= VOICE_COUNT {
                        self.voices.remove(0);
                    }
                    self.voices.push(Voice { samples, place: 0.0, left, right });
                }
                Order::Music(samples) => self.music = samples.map(|samples| Voice { samples, place: 0.0, left: 1.0, right: 1.0 }),
                Order::MusicVolume(volume) => self.music_volume.1 = volume,
                Order::EngineSound(samples) => self.engine_sound = Some(samples),
                Order::Engines(engines) => self.engines.iter_mut().zip(engines).for_each(|(old, new)| old.2 = new),
            }
        }
    }

    /// The next sample for the left and the right side.
    fn next(&mut self) -> (f32, f32) {
        let (mut left, mut right) = (0.0, 0.0);
        self.voices.retain_mut(|voice| {
            let Some(value) = voice.next(self.step, false) else { return false };
            left += value * voice.left;
            right += value * voice.right;
            true
        });
        if let Some(sound) = &self.engine_sound {
            for (place, now, wanted) in &mut self.engines {
                let ease = |now: f32, wanted: f32| now + (wanted - now) * self.change;
                *now = Engine { pitch: ease(now.pitch, wanted.pitch), volume: ease(now.volume, wanted.volume), pan: wanted.pan };
                if now.volume < 0.001 {
                    continue;
                }
                *place = (*place + self.step * now.pitch as f64) % sound.len() as f64;
                let i = *place as usize;
                let value = sound[i] + (sound[(i + 1) % sound.len()] - sound[i]) * place.fract() as f32;
                let (l, r) = (1.0 - now.pan.max(0.0) * 0.7, 1.0 + now.pan.min(0.0) * 0.7);
                left += value * now.volume * l;
                right += value * now.volume * r;
            }
        }
        self.music_volume.0 += (self.music_volume.1 - self.music_volume.0) * self.change;
        let music = self.music.as_mut().and_then(|m| m.next(self.step, true)).unwrap_or(0.0) * self.music_volume.0;
        (soften((left + music) * TOTAL_VOLUME), soften((right + music) * TOTAL_VOLUME))
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, output: &mut [T], channels: usize) {
        self.read_orders();
        for frame in output.chunks_mut(channels) {
            let (left, right) = self.next();
            if let [only] = frame {
                *only = T::from_sample((left + right) * 0.5);
                continue;
            }
            for (i, place) in frame.iter_mut().enumerate() {
                *place = T::from_sample([left, right].get(i).copied().unwrap_or(0.0));
            }
        }
    }
}

/// Makes very loud moments quieter, so they do not become distorted.
fn soften(x: f32) -> f32 {
    const LIMIT: f32 = 0.7;
    if x.abs() <= LIMIT { x } else { x.signum() * (LIMIT + (1.0 - LIMIT) * ((x.abs() - LIMIT) / (1.0 - LIMIT)).tanh()) }
}

/// The volume for the left and the right side. The pan goes from -1 to 1, and the loudness stays the same.
fn sides(volume: f32, pan: f32) -> (f32, f32) {
    let (right, left) = ((pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4).sin_cos();
    (volume * left * SQRT_2, volume * right * SQRT_2)
}

struct Output {
    /// The sound stops when the stream goes away.
    _stream: Stream,
    orders: Sender<Order>,
}

fn open<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mut mixer: Mixer, is_lost: Arc<AtomicBool>) -> Result<Stream, cpal::Error> {
    let channels = config.channels as usize;
    let fill = move |data: &mut [T], _: &cpal::OutputCallbackInfo| mixer.fill(data, channels);
    // A short delay in the output is not a problem. Each other error stops the stream.
    let fail = move |error: cpal::Error| is_lost.store(!matches!(error.kind(), ErrorKind::Xrun) || is_lost.load(Ordering::Acquire), Ordering::Release);
    device.build_output_stream(config, fill, fail, None)
}

impl Output {
    fn start(is_lost: &Arc<AtomicBool>) -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("The computer has no sound output.")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let (orders, receiver) = channel();
        let mixer = Mixer::new(receiver, config.sample_rate());
        is_lost.store(false, Ordering::Release);
        let (format, config, flag) = (config.sample_format(), config.config(), is_lost.clone());
        let stream = match format {
            SampleFormat::F32 => open::<f32>(&device, config, mixer, flag),
            SampleFormat::I16 => open::<i16>(&device, config, mixer, flag),
            SampleFormat::U16 => open::<u16>(&device, config, mixer, flag),
            SampleFormat::I32 => open::<i32>(&device, config, mixer, flag),
            other => return Err(format!("The game does not know the sound format {other}.")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { _stream: stream, orders })
    }
}

/// Plays the sounds and the music of the game. The game continues without sound when the computer has no output.
pub struct Audio {
    output: Option<Output>,
    /// The sound system sets this value when the output device disappears.
    is_lost: Arc<AtomicBool>,
    next_start: Instant,
    is_silent: bool,
    /// The sounds in the order of [`Effect::ALL`].
    bank: Vec<Samples>,
    made_bank: Option<Receiver<(Vec<Samples>, Samples)>>,
    engine_sound: Option<Samples>,
    song: Option<(Track, Samples)>,
    /// The song that a thread makes at this moment.
    made_song: Option<(Track, Receiver<Samples>)>,
    /// The song that the output plays.
    playing: Option<Track>,
    pub effects_on: bool,
    pub music_on: bool,
    pub track: Track,
    /// The music is quieter in the menu and between races.
    pub intensity: f32,
}

impl Audio {
    /// Makes the sounds on a different thread, so the game starts quickly.
    pub fn new() -> Self {
        let (sender, made) = channel();
        thread::spawn(move || sender.send((Effect::ALL.iter().map(|e| Arc::new(e.render())).collect(), Arc::new(engine()))));
        Self { made_bank: Some(made), is_silent: false, ..Self::silent() }
    }

    /// An object that never makes a sound. The tests use it.
    pub fn silent() -> Self {
        Self {
            output: None,
            is_lost: Arc::default(),
            next_start: Instant::now(),
            is_silent: true,
            bank: vec![],
            made_bank: None,
            engine_sound: None,
            song: None,
            made_song: None,
            playing: None,
            effects_on: true,
            music_on: true,
            track: Track::PitLane,
            intensity: 0.5,
        }
    }

    fn send(&self, order: Order) {
        if let Some(output) = &self.output {
            let _ = output.orders.send(order);
        }
    }

    /// Plays a short sound. The pan is -1 for the left side and 1 for the right side.
    pub fn play(&self, effect: Effect, volume: f32, pan: f32) {
        if let Some(samples) = self.bank.get(effect as usize).filter(|_| self.effects_on) {
            let (left, right) = sides(volume, pan);
            self.send(Order::Play { samples: samples.clone(), left, right });
        }
    }

    /// Changes the sound of the engines. An engine without a value is silent.
    pub fn set_engines(&self, engines: &[Engine]) {
        let mut all = [Engine::default(); ENGINES];
        if self.effects_on {
            all.iter_mut().zip(engines).for_each(|(place, engine)| *place = *engine);
        }
        self.send(Order::Engines(all));
    }

    /// Starts and changes the music. The game calls this function for each picture.
    pub fn update(&mut self) {
        if self.is_silent {
            return;
        }
        if let Some((bank, engine)) = self.made_bank.as_ref().and_then(|made| made.try_recv().ok()) {
            (self.bank, self.engine_sound, self.made_bank) = (bank, Some(engine), None);
        }
        self.check_output();
        self.check_song();
        self.send(Order::MusicVolume(MUSIC_VOLUME * self.intensity));
        let wanted = self.song.as_ref().filter(|(track, _)| self.music_on && *track == self.track);
        if self.output.is_some() && self.playing != wanted.map(|w| w.0) {
            self.send(Order::Music(wanted.map(|w| w.1.clone())));
            self.playing = wanted.map(|w| w.0);
        }
    }

    /// Opens the output again, for example after the player connects different headphones.
    fn check_output(&mut self) {
        if self.is_lost.load(Ordering::Acquire) {
            self.output = None;
        }
        if self.output.is_none() && !self.bank.is_empty() && Instant::now() >= self.next_start {
            self.next_start = Instant::now() + Duration::from_secs(3);
            self.output = Output::start(&self.is_lost).ok();
            if let Some(sound) = &self.engine_sound {
                self.send(Order::EngineSound(sound.clone()));
            }
            self.playing = None;
        }
    }

    /// Makes the selected song on a different thread. Only one song stays in memory.
    fn check_song(&mut self) {
        if let Some((track, samples)) = self.made_song.as_ref().and_then(|(track, made)| Some((*track, made.try_recv().ok()?))) {
            (self.song, self.made_song) = (Some((track, samples)), None);
        }
        let has = |track: Option<Track>| track == Some(self.track);
        if self.music_on && !has(self.song.as_ref().map(|s| s.0)) && !has(self.made_song.as_ref().map(|s| s.0)) {
            let (track, (sender, made)) = (self.track, channel());
            (self.song, self.made_song) = (None, Some((track, made)));
            thread::spawn(move || sender.send(Arc::new(track.render())));
        }
    }

    /// Stops the audio before the game quits.
    pub fn shut_down(&mut self) {
        self.is_silent = true;
        self.output = None;
    }
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_plays_on_the_correct_side_and_stops() {
        let (orders, receiver) = channel();
        let mut mixer = Mixer::new(receiver, 88_200);
        let (left, right) = sides(1.0, 0.5);
        orders.send(Order::Play { samples: Arc::new(vec![0.5; 100]), left, right }).unwrap();
        let mut output = [0f32; 500];
        mixer.fill(&mut output, 2);
        assert!(output[1] > output[0] && output[0] > 0.0);
        // The output has two samples for each sample of the sound, so the sound has 200 frames.
        assert!(output[390] > 0.0 && output[410] == 0.0 && mixer.voices.is_empty());
    }

    #[test]
    fn music_repeats_and_changes_its_volume_slowly() {
        let (orders, receiver) = channel();
        let mut mixer = Mixer::new(receiver, 44_100);
        orders.send(Order::Music(Some(Arc::new(vec![1.0; 50])))).unwrap();
        orders.send(Order::MusicVolume(0.5)).unwrap();
        let mut output = vec![0f32; 60_000];
        mixer.fill(&mut output, 2);
        assert!(output[100] < 0.05 && output[59_998] > 0.36);
        assert!(output.windows(3).all(|w| (w[2] - w[0]).abs() < 0.01), "There is no click.");
    }

    #[test]
    fn an_engine_follows_its_orders() {
        let (orders, receiver) = channel();
        let mut mixer = Mixer::new(receiver, 44_100);
        let loudness = |output: &[f32]| output.iter().map(|x| x.abs()).sum::<f32>() / output.len() as f32;
        orders.send(Order::EngineSound(Arc::new(engine()))).unwrap();
        orders.send(Order::Engines([Engine { pitch: 1.0, volume: 0.5, pan: 0.0 }; ENGINES])).unwrap();
        let mut output = vec![0f32; 80_000];
        mixer.fill(&mut output, 2);
        assert!(loudness(&output[60_000..]) > 0.02);
        orders.send(Order::Engines(Default::default())).unwrap();
        mixer.fill(&mut output, 2);
        assert!(loudness(&output[79_000..]) < 0.001);
    }

    #[test]
    fn loud_moments_stay_below_the_limit() {
        assert_eq!(soften(0.5), 0.5);
        assert!(soften(3.0) <= 1.0 && soften(-3.0) >= -1.0 && soften(0.9) > soften(0.8));
        let (left, right) = sides(1.0, 0.0);
        assert!((left - 1.0).abs() < 0.001 && (right - 1.0).abs() < 0.001);
    }
}
