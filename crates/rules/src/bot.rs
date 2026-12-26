use crate::{Input, ItemKind, PatchKind, Power, Race, Random, TICK, heading, wrap_angle};

/// Drives a car. It uses the same keys as a person: left, right, and the power.
#[derive(Clone, Debug)]
pub struct Bot {
    /// 0 is a beginner and 1 is a very good driver.
    skill: f32,
    random: Random,
    /// The side of the road that this bot likes.
    lane: f32,
    until_look: f32,
    steer: f32,
    until_power: f32,
}

impl Bot {
    pub fn new(skill: f32, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let lane = random.between(-0.35..=0.35);
        let until_power = random.between(1.0..=5.0);
        Self { skill: skill.clamp(0.0, 1.0), random, lane, until_look: 0.0, steer: 0.0, until_power }
    }

    /// Multiplies the top speed. A beginner also drives a little slower.
    pub fn pace(&self) -> f32 {
        0.86 + 0.14 * self.skill
    }

    pub fn decide(&mut self, i: usize, race: &Race) -> Input {
        self.until_look -= TICK;
        self.until_power -= TICK;
        if self.until_look <= 0.0 {
            // A beginner looks at the road less often, and looks at a point that is not exact.
            self.until_look = 0.04 + 0.13 * (1.0 - self.skill);
            self.steer = self.look(i, race);
        }
        let uses_power = self.until_power <= 0.0 && race.cars[i].charge >= 1.0 && self.wants_power(i, race);
        if uses_power {
            self.until_power = self.random.between(0.5..=5.0 - 3.0 * self.skill);
        }
        Input { steer: self.steer, uses_power }
    }

    fn look(&mut self, i: usize, race: &Race) -> f32 {
        let (car, track) = (&race.cars[i], &race.track);
        let speed = car.speed();
        let ahead = 5.0 + speed * 0.42;
        // The inside of the next turn is the shortest way.
        let bend: f32 = (0..6).map(|n| track.sample(car.along + ahead + n as f32 * 5.0).curvature).sum::<f32>() / 6.0;
        let room = track.half_width - 1.8;
        let lane = if self.skill > 0.98 { 0.0 } else { self.lane };
        let mut side = (bend * 26.0 * (0.4 + 0.6 * self.skill) + lane).clamp(-0.85, 0.85) * room;
        side = self.avoid(i, race, side, room);
        let error = (1.0 - self.skill) * 1.6;
        let target = track.place(car.along + ahead, side + self.random.between(-error..=error));
        // The velocity shows where the car really goes. In a slide, it is different from the direction of the car.
        let way = if speed > 5.0 { heading(car.angle).lerp(car.velocity / speed, 0.45).to_angle() } else { car.angle };
        let angle = wrap_angle((target - car.position).to_angle() - way);
        let quiet = 0.035 + 0.05 * (1.0 - self.skill);
        if angle.abs() < quiet { 0.0 } else { angle.signum() }
    }

    /// Selects a different side when something bad is on the way.
    fn avoid(&self, i: usize, race: &Race, side: f32, room: f32) -> f32 {
        let (car, length) = (&race.cars[i], race.track.length);
        let reach = 12.0 + 28.0 * self.skill;
        let gap = |along: f32| (along - car.along).rem_euclid(length);
        let patches = race.track.patches.iter().filter(|p| gap(p.along) < reach);
        for patch in patches {
            if patch.kind == PatchKind::Boost {
                if self.skill > 0.3 {
                    return patch.side;
                }
            } else if (patch.side - side).abs() < patch.radius + 1.6 {
                let step = patch.radius + 2.2;
                return if patch.side > 0.0 { patch.side - step } else { patch.side + step }.clamp(-room, room);
            }
        }
        let ahead = heading(car.angle);
        for item in race.items.iter().filter(|item| item.kind != ItemKind::Smoke) {
            let offset = item.position - car.position;
            let (forward, right) = (offset.dot(ahead), offset.dot(ahead.perp()));
            if (0.0..reach).contains(&forward) && right.abs() < item.radius + 1.2 && self.skill > 0.35 {
                let step = item.radius + 2.0;
                return if right > 0.0 { car.side - step } else { car.side + step }.clamp(-room, room);
            }
        }
        side
    }

    fn wants_power(&self, i: usize, race: &Race) -> bool {
        let car = &race.cars[i];
        if car.finish.is_some() {
            return false;
        }
        let behind = |reach: f32| race.cars.iter().any(|c| (2.0..reach).contains(&(car.progress - c.progress)));
        match car.power {
            power if power.is_dropped() => behind(30.0),
            Power::Balloon => race.car_ahead(i, 55.0).is_some(),
            Power::Lightning => car.place > 1,
            Power::Turbo => (0..8).all(|n| race.track.sample(car.along + n as f32 * 6.0).curvature.abs() < 0.02) && !car.is_off_road,
            _ => behind(12.0) || race.car_ahead(i, 12.0).is_some(),
        }
    }
}
