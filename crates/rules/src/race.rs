//! One race: the movement of the cars, the powers, and the places.

use crate::{Bot, Car, CarKind, Course, Input, Land, PatchKind, Power, RaceId, Random, Track, Vec2, heading, wrap_angle};
use std::sync::Arc;

/// The time of one step in seconds.
pub const TICK: f32 = 1.0 / 120.0;

/// The largest change of the direction in one second.
const TURN: f32 = 2.05;
/// A car that is farther from the road goes back to the road.
const LOST: f32 = 13.0;
/// The race ends this many seconds after the first person finishes.
const LAST_CALL: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// The start lights are on, and the cars wait.
    Lights,
    Racing,
    Over,
}

/// A driver at the start of a race.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub kind: CarKind,
    pub power: Power,
    pub is_person: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Ice,
    Oil,
    Trap,
    Smoke,
}

/// A power that lies on the road.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: ItemKind,
    pub owner: usize,
    pub position: Vec2,
    pub height: f32,
    pub angle: f32,
    pub radius: f32,
    pub age: f32,
    pub life: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Balloon {
    pub owner: usize,
    pub position: Vec2,
    pub height: f32,
    pub velocity: Vec2,
    pub age: f32,
    sample: usize,
    target: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// The number of start lights that are on.
    Light(usize),
    Go,
    Lap { car: usize, lap: usize },
    Finished { car: usize, place: usize },
    Used { car: usize, power: Power },
    /// A power hit a car.
    Hit { car: usize, power: Power },
    Blocked { car: usize },
    Boosted { car: usize },
    Splashed { car: usize },
    Bumped { at: Vec2, height: f32, force: f32 },
    Crashed { car: usize },
    Landed { car: usize, force: f32 },
    Rescued { car: usize },
    Burst { at: Vec2, height: f32 },
    Over,
}

#[derive(Clone)]
pub struct Race {
    pub course: Course,
    pub track: Arc<Track>,
    pub land: Arc<Land>,
    pub cars: Vec<Car>,
    pub items: Vec<Item>,
    pub balloons: Vec<Balloon>,
    pub phase: Phase,
    /// The time since the start. It is negative while the start lights are on.
    pub time: f32,
    bots: Vec<Bot>,
    events: Vec<Event>,
    first_finish: Option<f32>,
}

impl Race {
    pub const LIGHTS: f32 = 3.6;

    pub fn new(id: RaceId, entries: &[Entry], seed: u64) -> Self {
        let course = id.course();
        let track = Arc::new(Track::new(&course));
        let land = Arc::new(Land::new(&course, &track));
        Self::on(course, track, land, entries, seed)
    }

    /// Starts a race on a track that already exists.
    pub fn on(course: Course, track: Arc<Track>, land: Arc<Land>, entries: &[Entry], seed: u64) -> Self {
        let mut random = Random::new(seed);
        let mut slots: Vec<usize> = (0..entries.len()).collect();
        random.shuffle(&mut slots);
        let skill = course.id.bot_skill();
        let bots = entries.iter().map(|_| Bot::new(skill + random.between(-0.06..=0.06), random.number())).collect();
        let mut race = Self { course, track, land, cars: vec![], items: vec![], balloons: vec![], phase: Phase::Lights, time: -Self::LIGHTS, bots, events: vec![], first_finish: None };
        for (entry, slot) in entries.iter().zip(slots) {
            let mut car = Car::new(entry.kind, entry.power, entry.is_person);
            let along = -5.0 - 4.2 * slot as f32;
            let side = if slot % 2 == 0 { -2.7 } else { 2.7 };
            car.sample = race.track.index(along);
            car.position = race.track.place(along, side);
            car.angle = race.track.sample(along).direction.to_angle();
            (car.along, car.side) = (along + race.track.length, side);
            (car.progress, car.best_progress) = (along, along);
            car.height = race.land.height(car.position, 0.0);
            race.cars.push(car);
        }
        race.rank();
        race
    }

    pub fn set_bot_skill(&mut self, car: usize, skill: f32) {
        self.bots[car] = Bot::new(skill, car as u64);
    }

    pub fn set_input(&mut self, car: usize, input: Input) {
        self.cars[car].input = input;
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The distance of the complete race.
    pub fn distance(&self) -> f32 {
        self.track.length * self.course.laps as f32
    }

    /// The numbers of the cars. The first place is first.
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.cars.len()).collect();
        order.sort_by_key(|i| self.cars[*i].place);
        order
    }

    pub fn step(&mut self) {
        let before = self.time;
        self.time += TICK;
        if self.phase == Phase::Lights {
            for light in 0..3 {
                let moment = light as f32 - 3.0;
                if before < moment && self.time >= moment {
                    self.events.push(Event::Light(light + 1));
                }
            }
            if self.time >= 0.0 {
                self.phase = Phase::Racing;
                self.events.push(Event::Go);
            }
            return;
        }
        for i in 0..self.cars.len() {
            // The bot also drives the car of a person who finished.
            if !self.cars[i].is_person || self.cars[i].finish.is_some() {
                let mut bot = self.bots[i].clone();
                self.cars[i].input = bot.decide(i, self);
                self.bots[i] = bot;
            }
        }
        let leader = self.cars.iter().map(|c| c.progress).fold(f32::MIN, f32::max);
        for i in 0..self.cars.len() {
            self.use_power(i);
            self.drive(i, leader);
            self.touch_patches(i);
            self.follow(i);
        }
        self.bump();
        self.move_items();
        self.rank();
        self.check_end();
    }

    // Movement

    fn drive(&mut self, i: usize, leader: f32) {
        let (course, track, land) = (&self.course, &self.track, &self.land);
        let car = &mut self.cars[i];
        let edge = car.side.abs() - track.half_width;
        car.is_off_road = edge > 0.4;
        let is_lost = car.spin > 0.0 || car.held > 0.0;

        // Steering. The keys are only on or off, so the wheels need a moment to turn.
        let wanted = if is_lost { 0.0 } else { car.input.steer.clamp(-1.0, 1.0) };
        car.steer += (wanted - car.steer).clamp(-7.5 * TICK, 7.5 * TICK);
        let speed = car.velocity.dot(heading(car.angle));
        let turn = TURN * car.steer * (speed / 9.0).clamp(0.0, 1.0) * if car.slide > 0.0 { 0.75 } else { 1.0 };
        car.angle += turn * TICK;
        let along_road = wrap_angle(track.samples[car.sample].direction.to_angle() - car.angle);
        if wanted == 0.0 && along_road.abs() < 0.7 && !car.is_off_road {
            // Without a key, the car turns slowly until it follows the road. This helps small children on the straight parts.
            car.angle += (along_road * 1.1).clamp(-0.45, 0.45) * TICK;
        }
        car.angle = wrap_angle(car.angle);

        // Speed
        let ahead = heading(car.angle);
        let (mut forward, mut side) = (car.velocity.dot(ahead), car.velocity.dot(ahead.perp()));
        let behind = ((leader - car.progress) / 160.0).clamp(0.0, 1.0);
        let mut top = course.top_speed * car.kind.top_speed() * (1.0 + 0.06 * behind);
        top *= if car.is_person { 1.0 } else { self.bots[i].pace() };
        top *= if car.turbo > 0.0 { 1.34 } else if car.boost > 0.0 { 1.26 } else { 1.0 };
        top *= if car.is_off_road && !car.is_flying { car.kind.off_road() } else { 1.0 };
        top *= if car.shocked > 0.0 { 0.5 } else { 1.0 };
        top *= if car.spin > 0.0 { 0.3 } else { 1.0 };
        top *= if car.held > 0.0 { 0.0 } else { 1.0 };
        if !car.is_flying {
            let hill = car.slope.x * 7.0;
            if forward < top {
                let push = car.kind.acceleration() * if car.turbo > 0.0 || car.boost > 0.0 { 2.4 } else { 1.0 };
                forward += (push * (1.0 - (forward / top.max(1.0)).powi(3)).max(0.06) - hill) * TICK;
            } else {
                forward -= (forward - top).min(TICK * if car.held > 0.0 { 60.0 } else { 26.0 });
            }
            let grip = course.grip * car.kind.grip() * if car.slide > 0.0 { 0.3 } else { 1.0 } * if car.is_off_road { 0.85 } else { 1.0 };
            side *= (-grip * TICK).exp();
        }
        car.velocity = ahead * forward + ahead.perp() * side;
        car.position += car.velocity * TICK;

        // Solid things beside the road
        if let Some(prop) = land.hit(car.position, Car::RADIUS * 0.8) {
            let away = (car.position - prop.position).normalize_or(-ahead);
            let force = -car.velocity.dot(away);
            car.position = prop.position + away * (prop.radius() + Car::RADIUS * 0.8);
            if force > 0.0 {
                car.velocity += away * force * 1.35;
                car.velocity *= 0.6;
            }
            if force > 6.0 {
                self.events.push(Event::Crashed { car: i });
            }
        }

        for left in [&mut car.spin, &mut car.held, &mut car.slide, &mut car.shocked, &mut car.turbo, &mut car.boost, &mut car.shield, &mut car.safe] {
            *left = (*left - TICK).max(0.0);
        }
        car.charge = (car.charge + TICK / car.power.recharge()).min(1.0);
    }

    /// Finds the new place of a car on the track, and its height above the ground.
    fn follow(&mut self, i: usize) {
        let (track, land) = (&self.track, &self.land);
        let car = &mut self.cars[i];
        let old = car.along;
        (car.sample, car.along, car.side) = track.locate(car.position, car.sample);
        let change = car.along - old;
        car.progress += change - (change / track.length).round() * track.length;
        let edge = car.side.abs() - track.half_width;

        let ground = land.height(car.position, edge);
        let slope = land.slope(car.position, edge);
        let ahead = heading(car.angle);
        let rise = car.velocity.dot(slope);
        car.climb -= self.course.gravity * TICK;
        car.height += car.climb * TICK;
        if car.height <= ground {
            if car.is_flying && car.climb < rise - 5.0 {
                self.events.push(Event::Landed { car: i, force: rise - car.climb });
            }
            (car.height, car.climb, car.is_flying) = (ground, rise, false);
        } else {
            car.is_flying = car.height > ground + 0.12;
        }
        if !car.is_flying {
            // The body needs a moment to follow the ground.
            let wanted = Vec2::new(slope.dot(ahead), slope.dot(ahead.perp()));
            car.slope += (wanted - car.slope) * 12.0 * TICK;
        }

        let lap = car.lap(track.length);
        car.best_progress = car.best_progress.max(car.progress);
        let new_lap = car.lap(track.length);
        if car.finish.is_none() && new_lap > lap {
            if new_lap >= self.course.laps {
                // Two cars can cross the line in the same step. The position gives the exact time.
                let late = (car.best_progress - self.course.laps as f32 * track.length) / car.speed().max(1.0);
                car.finish = Some(self.time - late.clamp(0.0, TICK));
                let place = self.cars.iter().filter(|c| c.finish.is_some()).count();
                self.events.push(Event::Finished { car: i, place });
            } else {
                self.events.push(Event::Lap { car: i, lap: new_lap });
            }
        }

        let car = &mut self.cars[i];
        let is_wrong = heading(car.angle).dot(track.samples[car.sample].direction) < -0.1;
        car.wrong_way = if is_wrong { car.wrong_way + TICK } else { 0.0 };
        car.stuck = if car.speed() < 3.0 && car.held <= 0.0 { car.stuck + TICK } else { 0.0 };
        let is_in_water = self.course.biome.water().is_some_and(|w| car.height < w + 0.1);
        if edge > LOST || car.wrong_way > 1.4 || car.stuck > 1.6 || is_in_water {
            self.rescue(i);
        }
    }

    /// Puts a car back on the road. It falls from a small height, so the player sees the change.
    fn rescue(&mut self, i: usize) {
        let car = &mut self.cars[i];
        let limit = self.track.half_width * 0.4;
        car.position = self.track.place(car.along, car.side.clamp(-limit, limit));
        let direction = self.track.samples[car.sample].direction;
        car.angle = direction.to_angle();
        car.velocity = direction * 7.0;
        car.height = self.land.height(car.position, 0.0) + 2.6;
        (car.climb, car.is_flying, car.steer) = (0.0, true, 0.0);
        (car.wrong_way, car.stuck, car.spin, car.slide, car.safe) = (0.0, 0.0, 0.0, 0.0, 1.2);
        self.events.push(Event::Rescued { car: i });
    }

    fn touch_patches(&mut self, i: usize) {
        let car = &mut self.cars[i];
        if car.is_flying {
            return;
        }
        for patch in &self.track.patches {
            if patch.position.distance_squared(car.position) > (patch.radius + 0.7).powi(2) {
                continue;
            }
            match patch.kind {
                PatchKind::Boost => {
                    if car.boost < 0.5 {
                        self.events.push(Event::Boosted { car: i });
                    }
                    car.boost = 0.85;
                }
                PatchKind::Slow if car.shield <= 0.0 => {
                    if car.speed() > self.course.top_speed * 0.62 {
                        car.velocity *= 1.0 - 4.6 * TICK;
                        if car.stuck == 0.0 && car.speed() > self.course.top_speed * 0.8 {
                            self.events.push(Event::Splashed { car: i });
                        }
                    }
                }
                PatchKind::Slip if car.shield <= 0.0 => car.slide = car.slide.max(0.45),
                _ => {}
            }
        }
    }

    /// Pushes cars away from each other when they touch.
    fn bump(&mut self) {
        for i in 0..self.cars.len() {
            for j in i + 1..self.cars.len() {
                let (left, right) = self.cars.split_at_mut(j);
                let (a, b) = (&mut left[i], &mut right[0]);
                let (offset, reach) = (b.position - a.position, Car::RADIUS * 2.0);
                if offset.length_squared() > reach * reach || (a.height - b.height).abs() > 1.6 {
                    continue;
                }
                let away = offset.normalize_or(Vec2::X);
                let strength = |c: &Car| c.kind.weight() * if c.shield > 0.0 { 6.0 } else { 1.0 };
                let (weight_a, weight_b) = (strength(a), strength(b));
                let part = weight_b / (weight_a + weight_b);
                let depth = reach - offset.length();
                a.position -= away * depth * part;
                b.position += away * depth * (1.0 - part);
                let force = (a.velocity - b.velocity).dot(away);
                if force > 0.0 {
                    a.velocity -= away * force * 1.25 * part;
                    b.velocity += away * force * 1.25 * (1.0 - part);
                    if force > 2.5 {
                        self.events.push(Event::Bumped { at: (a.position + b.position) / 2.0, height: a.height + 0.6, force });
                    }
                }
            }
        }
    }

    // Powers

    fn use_power(&mut self, i: usize) {
        let car = &self.cars[i];
        if !car.input.uses_power || car.charge < 1.0 || car.spin > 0.0 || car.held > 0.0 {
            return;
        }
        let power = car.power;
        let back = heading(car.angle);
        match power {
            Power::Ice => (0..4).for_each(|n| self.drop_item(i, ItemKind::Ice, 4.6 + 3.6 * n as f32, 3.1, 7.0)),
            Power::Oil => self.drop_item(i, ItemKind::Oil, 4.6, 2.5, 11.0),
            Power::Trap => self.drop_item(i, ItemKind::Trap, 4.4, 1.5, 14.0),
            Power::Smoke => (0..3).for_each(|n| self.drop_item(i, ItemKind::Smoke, 5.0 + 5.0 * n as f32, 5.0, 5.5)),
            Power::Balloon => {
                let target = self.car_ahead(i, 75.0);
                let car = &self.cars[i];
                let velocity = back * (car.speed() + 26.0);
                self.balloons.push(Balloon { owner: i, position: car.position + back * 2.6, height: car.height + 1.3, velocity, age: 0.0, sample: car.sample, target });
            }
            Power::Lightning => {
                let own = car.progress;
                for n in 0..self.cars.len() {
                    if n != i && self.cars[n].progress > own && self.cars[n].finish.is_none() {
                        self.hit(n, Power::Lightning);
                    }
                }
            }
            Power::Turbo => self.cars[i].turbo = 1.7,
            Power::Shield => self.cars[i].shield = 4.5,
        }
        self.cars[i].charge = 0.0;
        self.events.push(Event::Used { car: i, power });
    }

    fn drop_item(&mut self, owner: usize, kind: ItemKind, distance: f32, radius: f32, life: f32) {
        // The item follows the road behind the car, so it also works in a turn.
        let car = &self.cars[owner];
        let position = self.track.place(car.along - distance, car.side);
        let height = self.land.height(position, 0.0);
        let angle = self.track.sample(car.along - distance).direction.to_angle();
        self.items.push(Item { kind, owner, position, height, angle, radius, age: 0.0, life });
    }

    /// The nearest car in front of a car that is not farther than a distance.
    pub fn car_ahead(&self, i: usize, reach: f32) -> Option<usize> {
        let gap = |n: usize| self.cars[n].progress - self.cars[i].progress;
        (0..self.cars.len()).filter(|n| *n != i && self.cars[*n].finish.is_none() && (0.5..reach).contains(&gap(*n))).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
    }

    fn hit(&mut self, i: usize, power: Power) {
        let car = &mut self.cars[i];
        if car.is_protected() {
            if car.shield > 0.0 {
                self.events.push(Event::Blocked { car: i });
            }
            return;
        }
        match power {
            Power::Oil | Power::Balloon => (car.spin, car.safe) = (Car::SPIN, Car::SPIN + 1.3),
            Power::Trap => (car.held, car.safe) = (Car::HELD, Car::HELD + 1.3),
            Power::Lightning => (car.shocked, car.safe) = (1.7, 2.4),
            _ => {}
        }
        self.events.push(Event::Hit { car: i, power });
    }

    fn move_items(&mut self) {
        let mut hits = vec![];
        for item in &mut self.items {
            item.age += TICK;
            for (n, car) in self.cars.iter_mut().enumerate() {
                // The owner does not touch the own item during the first moment.
                if car.is_flying || (n == item.owner && item.age < 1.2) || car.position.distance_squared(item.position) > (item.radius + 0.6).powi(2) {
                    continue;
                }
                match item.kind {
                    ItemKind::Ice if !car.is_protected() => {
                        if car.slide <= 0.0 {
                            hits.push((n, Power::Ice));
                        }
                        car.slide = 0.55;
                    }
                    ItemKind::Oil if car.spin <= 0.0 && car.safe <= 0.0 => {
                        hits.push((n, Power::Oil));
                        item.age = item.life;
                    }
                    ItemKind::Trap if car.held <= 0.0 && car.safe <= 0.0 => {
                        hits.push((n, Power::Trap));
                        item.age = item.life;
                    }
                    _ => {}
                }
            }
        }
        self.items.retain(|i| i.age < i.life);

        let mut bursts = vec![];
        for (b, balloon) in self.balloons.iter_mut().enumerate() {
            balloon.age += TICK;
            // The balloon follows the road until it is near the target.
            let (sample, along, _) = self.track.locate(balloon.position, balloon.sample);
            balloon.sample = sample;
            let goal = match balloon.target.map(|t| &self.cars[t]) {
                Some(car) if car.position.distance(balloon.position) < 22.0 => car.position,
                Some(car) => self.track.place(along + 9.0, car.side * 0.6),
                None => self.track.place(along + 12.0, 0.0),
            };
            let speed = balloon.velocity.length();
            let direction = (balloon.velocity / speed).lerp((goal - balloon.position).normalize_or_zero(), 9.0 * TICK).normalize_or(Vec2::X);
            balloon.velocity = direction * speed;
            balloon.position += balloon.velocity * TICK;
            balloon.height = self.land.height(balloon.position, 0.0) + 1.1 + (balloon.age * 9.0).sin().abs() * 0.5;
            let touched = self.cars.iter().position(|c| c.position.distance_squared(balloon.position) < 5.0 && (c.height - balloon.height).abs() < 3.0);
            if let Some(n) = touched.filter(|n| *n != balloon.owner || balloon.age > 1.0) {
                hits.push((n, Power::Balloon));
                bursts.push(b);
            } else if balloon.age > 3.2 {
                bursts.push(b);
            }
        }
        for b in bursts.into_iter().rev() {
            let balloon = self.balloons.remove(b);
            self.events.push(Event::Burst { at: balloon.position, height: balloon.height });
        }
        for (n, power) in hits {
            self.hit(n, power);
        }
    }

    // Places

    fn rank(&mut self) {
        let mut order: Vec<usize> = (0..self.cars.len()).collect();
        order.sort_by(|a, b| {
            let (a, b) = (&self.cars[*a], &self.cars[*b]);
            match (a.finish, b.finish) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.progress.total_cmp(&a.progress),
            }
        });
        for (place, i) in order.into_iter().enumerate() {
            self.cars[i].place = place + 1;
        }
    }

    fn check_end(&mut self) {
        if self.phase != Phase::Racing {
            return;
        }
        let has_persons = self.cars.iter().any(|c| c.is_person);
        let mut drivers = self.cars.iter().filter(|c| c.is_person || !has_persons);
        let is_done = drivers.clone().all(|c| c.finish.is_some());
        if self.first_finish.is_none() && drivers.any(|c| c.finish.is_some()) {
            self.first_finish = Some(self.time);
        }
        if is_done || self.last_call().is_some_and(|left| left <= 0.0) {
            self.phase = Phase::Over;
            self.events.push(Event::Over);
        }
    }

    /// The seconds that remain for the last drivers. It starts when the first person finishes.
    pub fn last_call(&self) -> Option<f32> {
        self.first_finish.map(|t| t + LAST_CALL - self.time)
    }
}
