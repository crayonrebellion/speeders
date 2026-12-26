//! The rules of Speeders, without a user interface.

mod bot;
mod car;
mod course;
mod land;
mod power;
mod progress;
mod race;
mod random;
mod track;

pub use bot::Bot;
pub use car::{Car, CarKind, Input};
pub use course::{Biome, Course, PatchKind, RaceId, TARGETS};
pub use glam::Vec2;
pub use land::{Land, Prop, PropKind};
pub use power::Power;
pub use progress::{BiomeProgress, Pass, Progress, Record, Result};
pub use race::{Balloon, Entry, Event, Item, ItemKind, Phase, Race, TICK};
pub use random::Random;
pub use track::{Patch, Sample, Track};

/// The largest number of cars in one race.
pub const CARS: usize = 6;

/// The direction of an angle. On the map, `x` goes to the right and `y` goes down.
pub fn heading(angle: f32) -> Vec2 {
    Vec2::from_angle(angle)
}

/// Moves an angle into the range from -PI to PI.
pub fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// Goes smoothly from 0 at `from` to 1 at `to`.
pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
