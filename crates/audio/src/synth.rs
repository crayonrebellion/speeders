//! The sound formulas: motors, plucked strings, filtered noise, and soft drums.

use speeders_rules::Random;
use std::f64::consts::TAU;

/// The number of samples in one second.
pub const RATE: f64 = 44100.0;

/// The short sounds of the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Light,
    Go,
    Lap,
    Finish,
    Victory,
    Opened,
    Lost,
    Boost,
    Turbo,
    Ice,
    Oil,
    Trap,
    Smoke,
    Throw,
    Splash,
    Zap,
    Shield,
    Block,
    Bump,
    Crash,
    Land,
    Rescue,
    Ready,
    Tap,
}

impl Effect {
    pub const ALL: [Effect; 24] = [
        Effect::Light,
        Effect::Go,
        Effect::Lap,
        Effect::Finish,
        Effect::Victory,
        Effect::Opened,
        Effect::Lost,
        Effect::Boost,
        Effect::Turbo,
        Effect::Ice,
        Effect::Oil,
        Effect::Trap,
        Effect::Smoke,
        Effect::Throw,
        Effect::Splash,
        Effect::Zap,
        Effect::Shield,
        Effect::Block,
        Effect::Bump,
        Effect::Crash,
        Effect::Land,
        Effect::Rescue,
        Effect::Ready,
        Effect::Tap,
    ];

    pub fn render(self) -> Vec<f32> {
        match self {
            Effect::Light => beep(440.0, 0.32),
            Effect::Go => beep(880.0, 0.8),
            Effect::Lap => arpeggio(&[76, 83], 0.09, 0.996),
            Effect::Finish => arpeggio(&[67, 72, 76, 79, 84], 0.08, 0.997),
            Effect::Victory => fanfare(&[(0.0, 67), (0.14, 67), (0.28, 67), (0.42, 72), (0.42, 64), (0.8, 71), (1.0, 72), (1.2, 76), (1.2, 67), (1.2, 60), (1.2, 48)], 3.0),
            Effect::Opened => fanfare(
                &[(0.0, 60), (0.12, 64), (0.24, 67), (0.36, 72), (0.36, 48), (0.72, 65), (0.84, 69), (0.96, 72), (1.08, 77), (1.08, 53), (1.5, 79), (1.7, 79), (1.9, 84), (1.9, 76), (1.9, 72), (1.9, 60), (1.9, 48)],
                4.2,
            ),
            Effect::Lost => arpeggio(&[64, 60, 57], 0.16, 0.996),
            Effect::Boost => {
                let mut out = silence(0.7);
                mix(&mut out, &sweep(0.6, 240.0, 940.0, 7.0), 0.0, 0.4);
                mix(&mut out, &noise(0.6, 700.0, 5200.0, 5.0), 0.0, 0.5);
                limit(out)
            }
            Effect::Turbo => {
                let mut out = silence(1.5);
                mix(&mut out, &noise(1.4, 160.0, 2600.0, 2.0), 0.0, 1.0);
                mix(&mut out, &sweep(1.2, 90.0, 420.0, 3.0), 0.0, 0.5);
                limit(out)
            }
            Effect::Ice => {
                let mut out = silence(0.9);
                for (i, note) in [96, 91, 98, 88, 93].into_iter().enumerate() {
                    mix(&mut out, &knock(frequency(note), 11.0), 0.05 * i as f64, 0.3);
                }
                mix(&mut out, &noise(0.4, 4200.0, 12000.0, 12.0), 0.0, 0.35);
                limit(out)
            }
            Effect::Oil => {
                let mut out = silence(0.6);
                for (at, from) in [(0.0, 320.0), (0.09, 260.0), (0.2, 390.0)] {
                    mix(&mut out, &sweep(0.22, from, 90.0, 16.0), at, 0.55);
                }
                mix(&mut out, &noise(0.3, 200.0, 1400.0, 13.0), 0.0, 0.6);
                limit(out)
            }
            Effect::Trap => {
                let mut out = silence(0.7);
                mix(&mut out, &knock(1240.0, 12.0), 0.0, 0.5);
                mix(&mut out, &knock(1873.0, 16.0), 0.004, 0.35);
                mix(&mut out, &noise(0.08, 1500.0, 9000.0, 50.0), 0.0, 0.8);
                limit(out)
            }
            Effect::Smoke => noise(0.9, 900.0, 5200.0, 4.5),
            Effect::Throw => {
                let mut out = silence(0.4);
                mix(&mut out, &sweep(0.3, 760.0, 280.0, 9.0), 0.0, 0.4);
                mix(&mut out, &noise(0.3, 1200.0, 5000.0, 11.0), 0.0, 0.4);
                out
            }
            Effect::Splash => {
                let mut out = silence(0.8);
                mix(&mut out, &noise(0.7, 500.0, 6500.0, 8.0), 0.0, 1.0);
                mix(&mut out, &sweep(0.2, 500.0, 130.0, 22.0), 0.0, 0.6);
                limit(out)
            }
            Effect::Zap => {
                let mut out = silence(0.9);
                let mut random = Random::new(4);
                for i in 0..13 {
                    mix(&mut out, &noise(0.05, 1400.0, 11000.0, 60.0), 0.04 * i as f64, random.between(0.3..=1.0));
                }
                mix(&mut out, &sweep(0.8, 1900.0, 60.0, 9.0), 0.0, 0.5);
                limit(out)
            }
            Effect::Shield => {
                let mut out = silence(1.1);
                for (note, at) in [(72, 0.0), (79, 0.05), (84, 0.1)] {
                    mix(&mut out, &knock(frequency(note), 6.0), at, 0.3);
                }
                out
            }
            Effect::Block => {
                let mut out = silence(0.5);
                mix(&mut out, &knock(frequency(91), 12.0), 0.0, 0.45);
                mix(&mut out, &knock(frequency(86), 14.0), 0.03, 0.35);
                out
            }
            Effect::Bump => {
                let mut out = silence(0.25);
                mix(&mut out, &sweep(0.2, 190.0, 60.0, 24.0), 0.0, 0.9);
                mix(&mut out, &noise(0.08, 400.0, 3000.0, 45.0), 0.0, 0.5);
                limit(out)
            }
            Effect::Crash => {
                let mut out = silence(0.6);
                mix(&mut out, &sweep(0.3, 150.0, 40.0, 16.0), 0.0, 1.0);
                mix(&mut out, &noise(0.5, 300.0, 5000.0, 13.0), 0.0, 1.0);
                mix(&mut out, &knock(610.0, 28.0), 0.01, 0.35);
                limit(out)
            }
            Effect::Land => {
                let mut out = silence(0.35);
                mix(&mut out, &sweep(0.3, 120.0, 45.0, 18.0), 0.0, 0.9);
                mix(&mut out, &noise(0.15, 200.0, 1600.0, 26.0), 0.0, 0.5);
                limit(out)
            }
            Effect::Rescue => {
                let mut out = silence(0.6);
                mix(&mut out, &sweep(0.5, 900.0, 300.0, 5.0), 0.0, 0.35);
                out
            }
            Effect::Ready => knock(1320.0, 18.0).iter().map(|x| x * 0.3).collect(),
            Effect::Tap => knock(720.0, 80.0).iter().map(|x| x * 0.5).collect(),
        }
    }
}

/// The signal of the start lights.
fn beep(frequency: f64, seconds: f64) -> Vec<f32> {
    (0..count(seconds))
        .map(|n| {
            let t = n as f64 / RATE;
            let wave = (t * frequency * TAU).sin() + 0.3 * (t * frequency * 3.0 * TAU).sin();
            (wave * 0.5 * (t * 200.0).min(1.0) * ((seconds - t) * 12.0).clamp(0.0, 1.0)) as f32
        })
        .collect()
}

fn fanfare(tune: &[(f64, i32)], seconds: f64) -> Vec<f32> {
    let mut out = silence(seconds);
    for (t, note) in tune {
        mix(&mut out, &pluck(frequency(*note), 2.0, 0.998), *t, 0.5);
        mix(&mut out, &knock(frequency(*note + 12), 5.0), *t, 0.12);
    }
    limit(out)
}

/// One second of a small motor. The end continues at the start without a click.
pub fn engine() -> Vec<f32> {
    const FIRES: f64 = 60.0;
    let mut smooth = 0.0;
    // The first pass only fills the filter, so the start and the end agree.
    let total = count(1.0);
    let wave: Vec<f32> = (0..total * 2)
        .map(|n| {
            let t = n as f64 / RATE;
            // Four cylinders have small differences, and this gives the motor its character.
            let fire = (t * FIRES) % 4.0;
            let strength = [1.0, 0.82, 0.94, 0.74][fire as usize];
            let part = fire.fract();
            let pulse = strength * (-part * 5.0).exp() * (part * TAU * 2.0).sin();
            let hum = 0.35 * (t * FIRES * 0.5 * TAU).sin() + 0.18 * (t * FIRES * TAU).sin();
            smooth += 0.16 * (pulse + hum - smooth);
            (smooth * 0.9) as f32
        })
        .collect();
    wave[total..].to_vec()
}

// The parts that all sounds and songs use

pub fn frequency(midi: i32) -> f64 {
    440.0 * 2f64.powf((midi - 69) as f64 / 12.0)
}

fn count(seconds: f64) -> usize {
    (seconds * RATE) as usize
}

pub fn silence(seconds: f64) -> Vec<f32> {
    vec![0.0; count(seconds)]
}

/// Adds a sound at a time. The end of the output removes the remaining part of the sound.
pub fn mix(out: &mut [f32], sound: &[f32], at: f64, gain: f32) {
    for (place, x) in out[count(at)..].iter_mut().zip(sound) {
        *place += x * gain;
    }
}

fn limit(x: Vec<f32>) -> Vec<f32> {
    x.iter().map(|x| (x * 1.1).tanh() * 0.9).collect()
}

/// A plucked string: a burst of noise repeats in a short delay line and loses its high tones.
pub fn pluck(frequency: f64, seconds: f64, damping: f32) -> Vec<f32> {
    let mut random = Random::new((frequency * 100.0) as u64);
    let period = RATE / frequency - 0.5;
    let size = period as usize;
    let fraction = (period - size as f64) as f32;
    let mut line: Vec<f32> = (0..size + 1).map(|_| random.between(-1.0..=1.0)).collect();
    for _ in 0..2 {
        for i in 1..line.len() {
            line[i] = (line[i] + line[i - 1]) / 2.0;
        }
    }
    let count = count(seconds);
    let (mut index, mut previous) = (0, 0.0);
    (0..count)
        .map(|n| {
            let following = (index + 1) % line.len();
            let value = line[index] * fraction + line[following] * (1.0 - fraction);
            line[index] = (value + previous) / 2.0 * damping;
            previous = value;
            index = following;
            value * ((count - n) as f32 / 1200.0).min(1.0)
        })
        .collect()
}

fn arpeggio(notes: &[i32], gap: f64, damping: f32) -> Vec<f32> {
    let mut out = silence(0.8 + gap * notes.len() as f64);
    for (i, note) in notes.iter().enumerate() {
        mix(&mut out, &pluck(frequency(*note), 0.8, damping), gap * i as f64, 0.62);
    }
    limit(out)
}

pub fn sweep(seconds: f64, from: f64, to: f64, decay: f64) -> Vec<f32> {
    let mut phase = 0.0f64;
    (0..count(seconds))
        .map(|n| {
            let t = n as f64 / RATE;
            phase += (to + (from - to) * (-t * decay).exp()) / RATE * TAU;
            (phase.sin() * (-t * decay * 0.7).exp() * ((seconds - t) * 80.0).min(1.0)) as f32
        })
        .collect()
}

pub fn knock(frequency: f64, decay: f64) -> Vec<f32> {
    (0..count(6.0 / decay))
        .map(|n| {
            let t = n as f64 / RATE;
            (((t * frequency * TAU).sin() + 0.4 * (t * frequency * 2.76 * TAU).sin()) * (-t * decay).exp()) as f32
        })
        .collect()
}

pub fn noise(seconds: f64, low: f64, high: f64, decay: f64) -> Vec<f32> {
    let mut random = Random::new((low + high) as u64);
    let part = |frequency: f64| (1.0 - (-TAU * frequency / RATE).exp()) as f32;
    let (a, b) = (part(high), part(low));
    let (mut top, mut bottom) = (0.0f32, 0.0f32);
    (0..count(seconds))
        .map(|n| {
            top += a * (random.between(-1.0..=1.0) - top);
            bottom += b * (top - bottom);
            (top - bottom) * (-(n as f64) / RATE * decay).exp() as f32 * 1.6
        })
        .collect()
}
