//! The small moving things: dust, smoke, sparks, confetti, and the weather.

use crate::palette::palette;
use crate::shapes::{Rgb, hex};
use glam::{Vec3, vec3};
use speeders_rules::{Biome, Car, ItemKind, Power, Race, Random, heading};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    /// The change of the size in one second.
    pub grow: f32,
    pub color: Rgb,
    pub opacity: f32,
    pub gravity: f32,
    pub turn: f32,
    /// A small square with a clear color. The other particles are soft and round.
    pub is_spark: bool,
}

/// The largest number of particles. More would make the picture slow and full.
const LIMIT: usize = 2600;

pub struct Effects {
    pub list: Vec<Particle>,
    random: Random,
    /// The parts of particles that are not complete yet.
    rest: f32,
    weather: f32,
}

pub const CONFETTI: [u32; 6] = [0xFFC83D, 0xE5484D, 0x3E8BFF, 0x36B37E, 0xB26BFF, 0xFFFFFF];

impl Default for Effects {
    fn default() -> Self {
        Self { list: vec![], random: Random::new(5), rest: 0.0, weather: 0.0 }
    }
}

/// The place of a car in the space of the graphics.
pub fn place(car: &Car) -> Vec3 {
    vec3(car.position.x, car.height, car.position.y)
}

impl Effects {
    fn spread(&mut self, amount: f32) -> Vec3 {
        Vec3::from_array(std::array::from_fn(|_| self.random.between(-1.0..=1.0))) * amount
    }

    fn add(&mut self, particle: Particle) {
        if self.list.len() < LIMIT {
            self.list.push(particle);
        }
    }

    fn puff(&mut self, position: Vec3, velocity: Vec3, color: Rgb, opacity: f32, size: f32, life: f32) {
        let turn = self.random.between(0.0..=TAU);
        self.add(Particle { position, velocity, age: 0.0, life, size, grow: size * 1.4, color, opacity, gravity: -0.6, turn, is_spark: false });
    }

    fn spark(&mut self, position: Vec3, velocity: Vec3, color: Rgb, size: f32, life: f32, gravity: f32) {
        let turn = self.random.between(0.0..=TAU);
        self.add(Particle { position, velocity, age: 0.0, life, size, grow: 0.0, color, opacity: 1.0, gravity, turn, is_spark: true });
    }

    pub fn burst(&mut self, at: Vec3, colors: &[Rgb], count: usize, speed: f32) {
        for i in 0..count {
            let velocity = self.spread(speed) + Vec3::Y * speed * 0.7;
            let life = self.random.between(0.4..=0.9);
            self.spark(at, velocity, colors[i % colors.len()], 0.09, life, 14.0);
        }
    }

    pub fn cloud(&mut self, at: Vec3, color: Rgb, count: usize, size: f32) {
        for _ in 0..count {
            let velocity = self.spread(3.0) + Vec3::Y * 1.5;
            self.puff(at, velocity, color, 0.7, size, 0.7);
        }
    }

    pub fn confetti(&mut self, at: Vec3) {
        for i in 0..70 {
            let (velocity, life) = (self.spread(6.0) + Vec3::Y * 8.0, self.random.between(1.2..=2.6));
            self.spark(at + Vec3::Y * 1.5, velocity, hex(CONFETTI[i % 6]), 0.12, life, 7.0);
        }
    }

    /// Moves all particles, and adds the new ones of the cars and of the weather.
    pub fn advance(&mut self, dt: f32, race: &Race, eyes: &[(Vec3, Vec3)]) {
        for p in &mut self.list {
            p.age += dt;
            p.velocity.y -= p.gravity * dt;
            p.velocity *= 1.0 - (1.3 * dt).min(0.5);
            p.position += p.velocity * dt;
            p.size += p.grow * dt;
            p.turn += dt * if p.is_spark { 7.0 } else { 0.6 };
        }
        self.list.retain(|p| p.age < p.life);
        self.rest += dt * 45.0;
        while self.rest >= 1.0 {
            self.rest -= 1.0;
            for car in &race.cars {
                self.trail(car, race);
            }
            self.powers(race);
        }
        self.weather += dt * 60.0;
        while self.weather >= 1.0 {
            self.weather -= 1.0;
            for (eye, forward) in eyes {
                self.fall(race.course.biome, *eye, *forward);
            }
        }
    }

    fn trail(&mut self, car: &Car, race: &Race) {
        let (ahead, speed) = (heading(car.angle), car.speed());
        let (ahead, side) = (vec3(ahead.x, 0.0, ahead.y), vec3(-ahead.y, 0.0, ahead.x));
        let back = place(car) - ahead * 1.5;
        let wheel = back + side * if self.random.below(2) == 0 { 0.8 } else { -0.8 } + Vec3::Y * 0.2;
        let colors = palette(race.course.biome);
        if car.is_flying || speed < 4.0 {
            return;
        }
        let drift = self.spread(0.7) + Vec3::Y * 0.8;
        if car.is_off_road {
            self.puff(wheel, drift, colors.ground[1], 0.6, 0.42, 0.7);
        } else if car.drift().abs() > 7.5 && self.random.below(2) == 0 {
            let color = if race.course.biome == Biome::Snow { hex(0xFFFFFF) } else { hex(0xD8DADD) };
            self.puff(wheel, drift, color, 0.32, 0.36, 0.55);
        }
        if car.turbo > 0.0 || car.boost > 0.2 {
            let color = [hex(0xFFD23D), hex(0xFF7A1A), hex(0xFF4A1A)][self.random.below(3) as usize];
            let velocity = -ahead * 5.0 + self.spread(1.0);
            self.puff(back + Vec3::Y * 0.5, velocity, color, 0.95, 0.3, 0.28);
        }
        if car.shocked > 0.0 && self.random.below(2) == 0 {
            let (at, velocity) = (place(car) + Vec3::Y * 0.8 + self.spread(0.9), self.spread(4.0));
            self.spark(at, velocity, hex(0xFFF06A), 0.1, 0.25, 0.0);
        }
    }

    fn powers(&mut self, race: &Race) {
        for item in race.items.iter().filter(|i| i.kind == ItemKind::Smoke) {
            let (left, at) = (item.life - item.age, vec3(item.position.x, item.height + 1.2, item.position.y));
            if left > 0.8 && self.random.below(3) == 0 {
                let position = at + self.spread(1.0) * vec3(item.radius * 0.6, 0.9, item.radius * 0.6);
                self.puff(position, Vec3::Y * 0.4, hex(0x8C8F9A), 0.85, 1.5, 1.3);
            }
        }
        for balloon in &race.balloons {
            let (at, velocity) = (vec3(balloon.position.x, balloon.height, balloon.position.y), self.spread(1.0));
            self.spark(at, velocity, hex(0x8FD8FF), 0.07, 0.4, 9.0);
        }
    }

    /// Adds one flake, leaf, or spark near a camera.
    fn fall(&mut self, biome: Biome, eye: Vec3, forward: Vec3) {
        let forward = vec3(forward.x, 0.0, forward.z);
        let at = eye + forward * 16.0 + self.spread(1.0) * vec3(17.0, 5.0, 17.0) + Vec3::Y * 4.0;
        let wind = self.spread(1.0);
        match biome {
            Biome::Snow => {
                for i in 0..3 {
                    let at = at + self.spread(3.0) * i as f32;
                    self.add(Particle { position: at, velocity: wind + vec3(1.5, -2.6, 0.4), age: 0.0, life: 3.0, size: 0.07, grow: 0.0, color: hex(0xFFFFFF), opacity: 0.9, gravity: 1.6, turn: 0.0, is_spark: false });
                }
            }
            Biome::Autumn if self.random.below(5) == 0 => {
                let color = [hex(0xE8822B), hex(0xC4402E), hex(0xF2B33A)][self.random.below(3) as usize];
                self.spark(at, wind * 1.5 - Vec3::Y, color, 0.13, 3.5, 1.4);
            }
            Biome::Volcano if self.random.below(2) == 0 => self.spark(at - Vec3::Y * 4.0, wind + Vec3::Y * 2.5, hex(0xFF8A2A), 0.06, 2.4, -1.2),
            Biome::Meadow | Biome::Candy | Biome::Jungle if self.random.below(12) == 0 => {
                let color = if biome == Biome::Candy { hex(0xFF9CC8) } else { hex(0xFFF7C9) };
                self.puff(at - Vec3::Y * 3.0, wind * 0.6, color, 0.7, 0.09, 3.0);
            }
            _ => {}
        }
    }

    /// Shows that a power hit a car.
    pub fn hit(&mut self, at: Vec3, power: Power) {
        let up = at + Vec3::Y * 0.8;
        match power {
            Power::Oil => self.burst(up, &[hex(0x2B2B33), hex(0x5C4B8A), hex(0x2F6E6A)], 22, 5.0),
            Power::Ice => self.burst(up, &[hex(0xDDF5FF), hex(0x9FDCFF)], 16, 4.0),
            Power::Trap => self.burst(up, &[hex(0xE5484D), hex(0xD9DEE6)], 20, 5.0),
            Power::Lightning => {
                self.burst(up, &[hex(0xFFF06A), hex(0xFFFFFF)], 26, 6.0);
                for i in 0..14 {
                    let (shift, velocity) = (self.spread(0.35), self.spread(1.0));
                    self.spark(at + Vec3::Y * i as f32 * 0.8 + shift, velocity, hex(0xFFF8B0), 0.22, 0.3, 0.0);
                }
            }
            _ => self.burst(up, &[hex(0x8FD8FF), hex(0x3DB4F5), hex(0xFFFFFF)], 34, 6.0),
        }
    }
}
