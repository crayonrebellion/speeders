//! The original songs of the game. The game composes them from the note tables in this file.

use crate::synth::{RATE, frequency, knock, mix, noise, pluck, sweep};
use speeders_rules::Biome;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    /// The song of the menus.
    PitLane,
    OpenRoad,
    ColdFront,
    RedLine,
}

impl Track {
    pub const ALL: [Track; 4] = [Track::PitLane, Track::OpenRoad, Track::ColdFront, Track::RedLine];

    /// The song of a biome.
    pub fn of(biome: Biome) -> Self {
        match biome {
            Biome::Meadow | Biome::Beach | Biome::Autumn | Biome::Candy => Track::OpenRoad,
            Biome::Snow | Biome::City | Biome::Moon => Track::ColdFront,
            Biome::Desert | Biome::Jungle | Biome::Volcano => Track::RedLine,
        }
    }

    /// Makes the complete song. The end continues at the start without a click.
    pub fn render(self) -> Vec<f32> {
        let song = match self {
            Track::PitLane => &PIT_LANE,
            Track::OpenRoad => &OPEN_ROAD,
            Track::ColdFront => &COLD_FRONT,
            Track::RedLine => &RED_LINE,
        };
        song.render(&Drums::new())
    }
}

/// The notes and the instruments of a song. Each part has eight bars.
struct Song {
    bpm: f64,
    swing: f64,
    first: ([Chord; 8], [Line; 8]),
    second: ([Chord; 8], [Line; 8]),
    lead: Voice,
    /// The second voice of the melody.
    shine: Voice,
    arpeggio: Voice,
    bass: Voice,
    /// The steps of the drums and of the bass in one bar.
    kick: &'static [usize],
    snare: &'static [usize],
    bass_steps: &'static [usize],
    is_soft: bool,
}

const PIT_LANE: Song = Song {
    bpm: 104.0,
    swing: 0.22,
    first: (
        [(36, &[60, 64, 67, 71]), (45, &[57, 60, 64, 67]), (41, &[57, 60, 65, 69]), (43, &[59, 62, 65, 67]), (36, &[60, 64, 67, 71]), (45, &[57, 60, 64, 67]), (38, &[57, 60, 62, 65]), (43, &[59, 62, 65, 67])],
        [
            &[(0, 76, 3), (3, 79, 3), (6, 76, 2), (10, 74, 2), (12, 72, 4)],
            &[(0, 69, 3), (3, 72, 3), (6, 76, 6)],
            &[(0, 77, 3), (3, 76, 3), (6, 72, 2), (10, 69, 2), (12, 72, 4)],
            &[(0, 74, 6), (8, 71, 3), (12, 67, 4)],
            &[(0, 76, 3), (3, 79, 3), (6, 84, 4), (12, 83, 2), (14, 79, 2)],
            &[(0, 81, 6), (8, 76, 4), (12, 72, 4)],
            &[(0, 74, 3), (3, 77, 3), (6, 81, 4), (12, 79, 2), (14, 77, 2)],
            &[(0, 79, 6), (10, 74, 2), (12, 71, 4)],
        ],
    ),
    second: (
        [(41, &[57, 60, 64, 65]), (43, &[59, 62, 65, 67]), (40, &[59, 62, 64, 67]), (45, &[57, 60, 64, 67]), (41, &[57, 60, 64, 65]), (43, &[59, 62, 65, 67]), (36, &[60, 64, 67, 71]), (43, &[59, 62, 65, 67])],
        [
            &[(0, 81, 4), (4, 79, 2), (6, 77, 4), (12, 76, 4)],
            &[(0, 74, 4), (6, 79, 6)],
            &[(0, 79, 4), (4, 76, 2), (6, 74, 4), (12, 71, 4)],
            &[(0, 72, 4), (6, 76, 6)],
            &[(0, 77, 4), (4, 81, 2), (6, 84, 4), (12, 81, 4)],
            &[(0, 83, 4), (6, 79, 4), (12, 74, 4)],
            &[(0, 76, 4), (6, 72, 4), (12, 67, 4)],
            &[(0, 71, 4), (4, 74, 4), (8, 77, 4), (12, 79, 4)],
        ],
    ),
    lead: Voice::Pluck,
    shine: Voice::Box,
    arpeggio: Voice::SoftPluck,
    bass: Voice::Sub,
    kick: &[0, 7, 8],
    snare: &[4, 12],
    bass_steps: &[0, 6, 10],
    is_soft: true,
};

const OPEN_ROAD: Song = Song {
    bpm: 140.0,
    swing: 0.0,
    first: (
        [(43, &[59, 62, 67, 71]), (38, &[57, 62, 66, 69]), (40, &[59, 64, 67, 71]), (36, &[60, 64, 67, 72]), (43, &[59, 62, 67, 71]), (38, &[57, 62, 66, 69]), (36, &[60, 64, 67, 72]), (38, &[57, 62, 66, 69])],
        [
            &[(0, 74, 2), (2, 79, 4), (6, 78, 2), (8, 79, 2), (10, 83, 4)],
            &[(0, 81, 6), (6, 78, 2), (8, 74, 6)],
            &[(0, 76, 2), (2, 79, 4), (6, 78, 2), (8, 76, 2), (10, 71, 4)],
            &[(0, 72, 4), (4, 76, 4), (8, 79, 6)],
            &[(0, 74, 2), (2, 79, 4), (6, 78, 2), (8, 79, 2), (10, 86, 4)],
            &[(0, 83, 4), (4, 81, 4), (8, 78, 6)],
            &[(0, 79, 3), (3, 76, 3), (6, 72, 4), (12, 76, 4)],
            &[(0, 74, 4), (4, 78, 4), (8, 81, 6)],
        ],
    ),
    second: (
        [(40, &[59, 64, 67, 71]), (36, &[60, 64, 67, 72]), (43, &[59, 62, 67, 71]), (38, &[57, 62, 66, 69]), (40, &[59, 64, 67, 71]), (36, &[60, 64, 67, 72]), (45, &[57, 60, 64, 69]), (38, &[57, 62, 66, 69])],
        [
            &[(0, 83, 6), (6, 81, 2), (8, 79, 4), (12, 76, 4)],
            &[(0, 79, 6), (6, 76, 2), (8, 72, 6)],
            &[(0, 74, 6), (6, 79, 2), (8, 83, 6)],
            &[(0, 81, 8), (10, 78, 2), (12, 74, 4)],
            &[(0, 88, 6), (6, 86, 2), (8, 83, 4), (12, 79, 4)],
            &[(0, 84, 6), (6, 83, 2), (8, 79, 6)],
            &[(0, 81, 4), (4, 84, 4), (8, 88, 4), (12, 84, 4)],
            &[(0, 86, 8), (8, 81, 4), (12, 78, 4)],
        ],
    ),
    lead: Voice::Lead,
    shine: Voice::Bell,
    arpeggio: Voice::Pluck,
    bass: Voice::Pluck,
    kick: &[0, 6, 8, 14],
    snare: &[4, 12],
    bass_steps: &[0, 2, 4, 6, 8, 10, 12, 14],
    is_soft: false,
};

const COLD_FRONT: Song = Song {
    bpm: 128.0,
    swing: 0.0,
    first: (
        [(33, &[57, 60, 64, 71]), (33, &[57, 60, 64, 71]), (41, &[57, 60, 65, 69]), (41, &[57, 60, 65, 69]), (36, &[55, 60, 64, 67]), (36, &[55, 60, 64, 67]), (43, &[55, 59, 62, 69]), (40, &[56, 59, 64, 68])],
        [
            &[(0, 76, 6), (6, 72, 2), (8, 71, 4), (12, 69, 4)],
            &[(0, 76, 3), (3, 77, 3), (6, 76, 8)],
            &[(0, 72, 6), (6, 69, 2), (8, 72, 4), (12, 77, 4)],
            &[(0, 76, 8), (10, 74, 2), (12, 72, 4)],
            &[(0, 79, 6), (6, 76, 2), (8, 72, 4), (12, 76, 4)],
            &[(0, 74, 3), (3, 76, 3), (6, 79, 8)],
            &[(0, 74, 6), (6, 71, 2), (8, 74, 4), (12, 79, 4)],
            &[(0, 76, 8), (8, 80, 4), (12, 83, 4)],
        ],
    ),
    second: (
        [(38, &[57, 62, 65, 69]), (38, &[57, 62, 65, 69]), (33, &[57, 60, 64, 71]), (33, &[57, 60, 64, 71]), (41, &[57, 60, 65, 69]), (43, &[55, 59, 62, 67]), (40, &[56, 59, 64, 68]), (40, &[56, 59, 62, 68])],
        [
            &[(0, 81, 4), (4, 77, 4), (8, 74, 4), (12, 77, 4)],
            &[(0, 81, 3), (3, 82, 3), (6, 81, 8)],
            &[(0, 84, 4), (4, 81, 4), (8, 76, 4), (12, 81, 4)],
            &[(0, 83, 3), (3, 84, 3), (6, 83, 8)],
            &[(0, 84, 4), (4, 81, 4), (8, 77, 4), (12, 81, 4)],
            &[(0, 86, 4), (4, 83, 4), (8, 79, 4), (12, 83, 4)],
            &[(0, 88, 6), (6, 86, 2), (8, 83, 4), (12, 80, 4)],
            &[(0, 76, 4), (4, 80, 4), (8, 83, 4), (12, 86, 4)],
        ],
    ),
    lead: Voice::Lead,
    shine: Voice::Bell,
    arpeggio: Voice::Pulse,
    bass: Voice::Sub,
    kick: &[0, 4, 8, 12],
    snare: &[4, 12],
    bass_steps: &[2, 6, 10, 14],
    is_soft: false,
};

const RED_LINE: Song = Song {
    bpm: 150.0,
    swing: 0.0,
    first: (
        [(40, &[59, 64, 67, 71]), (40, &[59, 64, 67, 71]), (43, &[59, 62, 67, 71]), (45, &[57, 61, 64, 69]), (40, &[59, 64, 67, 71]), (40, &[59, 64, 67, 71]), (36, &[60, 64, 67, 72]), (35, &[57, 59, 63, 66])],
        [
            &[(0, 76, 2), (3, 76, 2), (6, 79, 4), (10, 78, 2), (12, 76, 4)],
            &[(0, 74, 2), (3, 74, 2), (6, 76, 6)],
            &[(0, 79, 2), (3, 79, 2), (6, 83, 4), (10, 81, 2), (12, 79, 4)],
            &[(0, 81, 4), (4, 79, 2), (6, 76, 6)],
            &[(0, 76, 2), (3, 76, 2), (6, 79, 4), (10, 83, 2), (12, 88, 4)],
            &[(0, 86, 4), (4, 83, 2), (6, 79, 6)],
            &[(0, 84, 4), (4, 83, 2), (6, 79, 4), (10, 76, 2), (12, 79, 4)],
            &[(0, 78, 4), (4, 75, 4), (8, 78, 4), (12, 81, 4)],
        ],
    ),
    second: (
        [(45, &[57, 60, 64, 69]), (45, &[57, 60, 64, 69]), (40, &[59, 64, 67, 71]), (40, &[59, 64, 67, 71]), (36, &[60, 64, 67, 72]), (38, &[57, 62, 66, 69]), (35, &[57, 59, 63, 66]), (35, &[57, 59, 63, 66])],
        [
            &[(0, 81, 6), (6, 84, 2), (8, 88, 8)],
            &[(0, 86, 4), (4, 84, 4), (8, 81, 8)],
            &[(0, 79, 6), (6, 83, 2), (8, 88, 8)],
            &[(0, 86, 4), (4, 83, 4), (8, 79, 8)],
            &[(0, 79, 4), (4, 84, 4), (8, 88, 4), (12, 84, 4)],
            &[(0, 81, 4), (4, 86, 4), (8, 90, 4), (12, 86, 4)],
            &[(0, 87, 8), (8, 83, 4), (12, 78, 4)],
            &[(0, 75, 2), (2, 78, 2), (4, 81, 2), (6, 83, 2), (8, 87, 6)],
        ],
    ),
    lead: Voice::Lead,
    shine: Voice::Pluck,
    arpeggio: Voice::Pulse,
    bass: Voice::Pluck,
    kick: &[0, 3, 6, 8, 11, 14],
    snare: &[4, 12],
    bass_steps: &[0, 2, 3, 6, 8, 10, 11, 14],
    is_soft: false,
};

impl Song {
    /// The order of the parts: start, melody, answer, melody, a quiet part, and the end with all voices.
    fn render(&self, d: &Drums) -> Vec<f32> {
        const PARTS: usize = 7;
        let mut s = Score::new(self.bpm, PARTS * 8, 16, self.swing);
        for bar in 0..PARTS * 8 {
            let (part, i) = (bar / 8, bar % 8);
            let is_second = matches!(part, 2 | 5);
            let is_quiet = part == 4;
            let (chords, lines) = if is_second { &self.second } else { &self.first };
            let (bass, notes) = chords[i];

            if !is_quiet || i >= 6 {
                for step in self.kick {
                    s.hit(if self.is_soft { &d.soft_kick } else { &d.kick }, bar, *step, if step % 8 == 0 { 0.52 } else { 0.36 });
                }
                for step in self.snare {
                    s.hit(if self.is_soft { &d.rim } else { &d.snare }, bar, *step, 0.24);
                    if part >= 5 && !self.is_soft {
                        s.hit(&d.clap, bar, *step, 0.16);
                    }
                }
            }
            for step in (0..16).step_by(if self.is_soft { 2 } else { 1 }) {
                s.hit(&d.hat, bar, step, if step % 4 == 2 { 0.1 } else { 0.045 });
            }
            if !is_quiet && !self.is_soft {
                for step in [2, 6, 10, 14] {
                    s.hit(&d.open_hat, bar, step, 0.05);
                }
            }
            if i == 7 {
                for (step, gain) in [(10, 0.2), (12, 0.28), (13, 0.22), (14, 0.34)] {
                    s.hit(if step >= 13 { &d.tom_low } else { &d.tom_high }, bar, step, gain);
                }
            }

            for step in self.bass_steps {
                s.play(self.bass, bass + if step % 4 == 2 && !self.is_soft { 12 } else { 0 }, bar, *step, 2, if *step == 0 { 0.46 } else { 0.32 });
            }
            for k in 0..8 {
                let pick = [0, 2, 1, 3, 2, 3, 1, 2][k];
                s.play(self.arpeggio, notes[pick] + if part >= 5 && k % 2 == 1 { 12 } else { 0 }, bar, k * 2, 2, if k % 4 == 0 { 0.2 } else { 0.14 });
            }
            if is_quiet || is_second || self.is_soft {
                for note in &notes[..3] {
                    s.play(Voice::Pad, *note, bar, 0, 16, 0.09);
                }
            }
            match part {
                0 if i < 4 => {}
                4 => s.line_if(self.shine, lines[i], bar, 0.2, 0, |step| step % 4 == 0),
                0 => s.line_if(self.shine, lines[i], bar, 0.14, 0, |step| step % 4 == 0),
                1 => s.line(self.lead, lines[i], bar, 0.3, 0),
                _ => {
                    s.line(self.lead, lines[i], bar, 0.3, 0);
                    s.line(self.shine, lines[i], bar, 0.1, if part == 3 { 12 } else { 0 });
                }
            }
        }
        s.mastered()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Voice {
    Pluck,
    SoftPluck,
    Bell,
    Box,
    Pad,
    Sub,
    Pulse,
    Lead,
}

/// The notes of one melody phrase: the step in the phrase, the pitch, and the length in steps.
type Line = &'static [(usize, i32, usize)];
/// The bass note and the other notes.
type Chord = (i32, &'static [i32]);

/// Puts notes on a time grid and mixes them into one loop.
struct Score {
    steps_per_bar: usize,
    step: f64,
    swing: f64,
    out: Vec<f32>,
    cache: HashMap<(Voice, i32, usize), Rc<Vec<f32>>>,
}

impl Score {
    /// `swing` delays each second step. The value is a part of one step.
    fn new(bpm: f64, bars: usize, steps_per_bar: usize, swing: f64) -> Self {
        let step = 60.0 / bpm / 4.0;
        let count = ((bars * steps_per_bar) as f64 * step * RATE) as usize;
        Self { steps_per_bar, step, swing, out: vec![0.0; count], cache: HashMap::new() }
    }

    fn hit(&mut self, sound: &[f32], bar: usize, at: usize, gain: f32) {
        let index = bar * self.steps_per_bar + at;
        let time = (index as f64 + if index % 2 == 1 { self.swing } else { 0.0 }) * self.step;
        let (start, count) = ((time * RATE) as usize, self.out.len());
        // The end of each note continues at the start of the loop, so the loop has no click.
        for (i, x) in sound.iter().enumerate() {
            self.out[(start + i) % count] += x * gain;
        }
    }

    fn play(&mut self, voice: Voice, pitch: i32, bar: usize, at: usize, steps: usize, gain: f32) {
        let step = self.step;
        let sound = self.cache.entry((voice, pitch, steps)).or_insert_with(|| Rc::new(make(voice, pitch, steps as f64 * step))).clone();
        self.hit(&sound, bar, at, gain);
    }

    /// Plays the notes of a melody that the filter accepts.
    fn line_if(&mut self, voice: Voice, notes: Line, bar: usize, gain: f32, up: i32, accepts: impl Fn(usize) -> bool) {
        for (step, pitch, steps) in notes.iter().filter(|n| accepts(n.0)) {
            self.play(voice, pitch + up, bar, *step, *steps, gain);
        }
    }

    fn line(&mut self, voice: Voice, notes: Line, bar: usize, gain: f32, up: i32) {
        self.line_if(voice, notes, bar, gain, up, |_| true);
    }

    /// Gives all songs the same loudness.
    fn mastered(self) -> Vec<f32> {
        let level = (self.out.iter().fold(0.0, |sum, x| sum + x * x) / self.out.len() as f32).sqrt();
        let gain = 0.125 / level.max(0.0001);
        self.out.iter().map(|x| (x * gain).tanh() * 0.92).collect()
    }
}

fn tone(seconds: f64, mut wave: impl FnMut(f64) -> f64) -> Vec<f32> {
    let count = (seconds * RATE) as usize;
    // A short fade at the end prevents a click.
    (0..count).map(|n| wave(n as f64 / RATE) as f32 * ((count - n) as f32 / 400.0).min(1.0)).collect()
}

/// Makes one note. The length is in seconds.
fn make(voice: Voice, pitch: i32, length: f64) -> Vec<f32> {
    let f = frequency(pitch);
    let mut smooth = 0.0f64;
    // The volume falls to zero at the end of the note.
    let fade = |t: f64, end: f64| ((length + end - t).max(0.0) / end).min(1.0);
    match voice {
        Voice::Pluck => pluck(f, (length + 0.7).min(2.0), 0.996),
        Voice::SoftPluck => pluck(f, (length + 0.3).min(1.2), 0.990),
        Voice::Bell => tone(length + 1.6, |t| {
            let ring = (TAU * f * 3.51 * t).sin() * 1.7 * (-t * 4.0).exp();
            (TAU * f * t + ring).sin() * (-t * 2.3).exp() * 0.7
        }),
        Voice::Box => tone(1.5, |t| {
            let body = (TAU * f * t).sin() * (-t * 3.4).exp();
            let tine = (TAU * f * 4.02 * t).sin() * (-t * 13.0).exp() * 0.35;
            (body + tine) * 0.75
        }),
        Voice::Pad => tone(length + 0.7, |t| {
            let mut saw = 0.0;
            for detune in [0.996, 1.0, 1.0045] {
                let phase = t * f * detune;
                saw += 2.0 * (phase - (phase + 0.5).floor());
            }
            smooth += 0.055 * (saw / 3.0 - smooth);
            smooth * ((t / 0.35).min(1.0) * fade(t, 0.7)) * 1.5
        }),
        Voice::Sub => tone(length + 0.06, |t| {
            let wave = (TAU * f * t).sin() + 0.32 * (2.0 * TAU * f * t).sin() + 0.12 * (3.0 * TAU * f * t).sin();
            wave * (t / 0.006).min(1.0) * fade(t, 0.06) * (-t * 0.9).exp() * 0.62
        }),
        Voice::Pulse => tone((length + 0.12).min(0.6), |t| {
            let wave = if (t * f) % 1.0 < 0.27 { 1.0 } else { -0.37 };
            smooth += 0.34 * (-t * 5.0).exp() * (wave - smooth) + 0.03 * (0.0 - smooth);
            smooth * (-t * 9.0).exp() * 0.75
        }),
        Voice::Lead => tone(length + 0.16, |t| {
            let vibrato = 0.0035 * (TAU * 5.4 * t).sin() * (t / 0.3).min(1.0);
            let wave = if (t * f + vibrato * f / 5.4) % 1.0 < 0.5 { 1.0 } else { -1.0 };
            smooth += 0.22 * (wave - smooth);
            smooth * (t / 0.01).min(1.0) * fade(t, 0.16) * (0.45 + 0.55 * (-t * 3.0).exp()) * 0.42
        }),
    }
}

struct Drums {
    kick: Vec<f32>,
    soft_kick: Vec<f32>,
    clap: Vec<f32>,
    snare: Vec<f32>,
    hat: Vec<f32>,
    open_hat: Vec<f32>,
    rim: Vec<f32>,
    tom_high: Vec<f32>,
    tom_low: Vec<f32>,
}

impl Drums {
    fn new() -> Self {
        let mut snare = noise(0.2, 700.0, 6500.0, 24.0);
        mix(&mut snare, &sweep(0.12, 240.0, 160.0, 30.0), 0.0, 0.5);
        Self {
            kick: sweep(0.3, 130.0, 44.0, 16.0),
            soft_kick: sweep(0.34, 92.0, 40.0, 13.0),
            clap: noise(0.14, 900.0, 3600.0, 32.0),
            snare,
            hat: noise(0.05, 5200.0, 14000.0, 85.0),
            open_hat: noise(0.24, 4800.0, 13000.0, 17.0),
            rim: knock(1150.0, 95.0),
            tom_high: sweep(0.28, 210.0, 128.0, 14.0),
            tom_low: sweep(0.34, 150.0, 82.0, 12.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_have_a_good_length_and_loudness() {
        std::thread::scope(|scope| {
            for track in Track::ALL {
                scope.spawn(move || {
                    let song = track.render();
                    let seconds = song.len() as f64 / RATE;
                    assert!((80.0..180.0).contains(&seconds), "{track:?} has {seconds} seconds.");
                    let level = (song.iter().map(|x| x * x).sum::<f32>() / song.len() as f32).sqrt();
                    assert!((0.08..0.2).contains(&level) && song.iter().all(|x| x.abs() < 0.95), "{track:?} has the level {level}.");
                });
            }
        });
    }
}
