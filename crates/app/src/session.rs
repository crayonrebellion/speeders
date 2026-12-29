//! The state of the game: the present screen, the race, and the keyboard.

use crate::camera::{Camera, Chase, flight, orbit};
use crate::effects::{Effects, place};
use crate::garage::Ride;
use crate::look::{RED, YELLOW, split};
use crate::palette::palette;
use crate::renderer::{Area, Scene};
use crate::settings::{Action, Key, Player, Role, Settings, Store};
use crate::shapes::{Rgb, hex};
use crate::update::{Step, Updates};
use glam::{Vec3, vec3};
use speeders_audio::{Audio, Effect as Sound, Engine, Track as Song};
use speeders_rules::{Biome, CARS, Entry, Event, Input, Pass, Phase as RacePhase, Power, Race, RaceId, Random, Result, TICK, heading};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

/// The screen that the players see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// The start screen with the six players.
    Players,
    /// The garage of one player.
    Garage(usize),
    /// The biome with its five races.
    Biome,
    Racing,
    Paused,
    Results,
}

/// The parts of the garage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Car,
    Paint,
    Power,
}

/// The game waits for a new key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Capture {
    pub player: usize,
    pub action: Action,
}

/// A short text in the view of one player.
#[derive(Clone, Debug)]
pub struct Message {
    pub text: String,
    pub color: Rgb,
    pub age: f32,
}

impl Message {
    pub const LIFE: f32 = 1.7;
}

const ENTER: [KeyCode; 2] = [KeyCode::Enter, KeyCode::NumpadEnter];
/// The time from the end of the race to the results.
const END: f32 = 1.6;

fn is_reserved(code: KeyCode) -> bool {
    use KeyCode::*;
    matches!(code, Escape | Space | Enter | NumpadEnter | Tab | F11 | SuperLeft | SuperRight | CapsLock | Fn)
}

pub struct Session {
    pub settings: Settings,
    saved: Settings,
    store: Store,
    pub audio: Audio,
    pub phase: Phase,
    pub tab: Tab,
    /// The race that the family selected.
    pub id: RaceId,
    pub race: Race,
    /// The number changes when the race has a new track, so the renderer makes a new land.
    world: u64,
    /// The player of each car.
    pub drivers: Vec<usize>,
    /// The cameras of the persons, with the number of the car.
    pub cameras: Vec<(usize, Chase)>,
    pub effects: Effects,
    pub messages: Vec<Option<Message>>,
    /// The number of start lights that are on. 4 is green.
    pub lights: usize,
    pub results: Vec<Result>,
    pub pass: Pass,
    pub capture: Option<Capture>,
    pub naming: Option<usize>,
    pub draft: String,
    pub notice: Option<String>,
    /// The players clicked "Start over" one time.
    pub asks_reset: bool,
    pub updates: Updates,
    pressed: HashSet<KeyCode>,
    random: Random,
    clock: f32,
    pub time: f32,
    since_over: f32,
    since_results: f32,
}

impl Session {
    pub fn new(store: Store, audio: Audio) -> Self {
        let settings = store.load();
        let biome = settings.progress.last_open();
        let id = RaceId::new(biome, settings.progress.next_race(biome));
        let mut session = Self {
            saved: settings.clone(),
            settings,
            store,
            audio,
            phase: Phase::Players,
            tab: Tab::Car,
            id,
            race: Race::new(id, &[], 1),
            world: 1,
            drivers: vec![],
            cameras: vec![],
            effects: Effects::default(),
            messages: vec![],
            lights: 0,
            results: vec![],
            pass: Pass::default(),
            capture: None,
            naming: None,
            draft: String::new(),
            notice: None,
            asks_reset: false,
            updates: Updates::default(),
            pressed: HashSet::new(),
            random: Random::from_system(),
            clock: 0.0,
            time: 0.0,
            since_over: 0.0,
            since_results: 0.0,
        };
        session.start_demo();
        session
    }

    // Updates

    /// The message about a new version. It shows only on the start screen, and it waits until nobody types.
    pub fn update(&self) -> Option<Step> {
        let is_free = self.phase == Phase::Players && self.naming.is_none() && self.capture.is_none();
        is_free.then(|| self.updates.step()).filter(|step| *step != Step::None)
    }

    /// The game does not show this version again, but it shows the version after it.
    pub fn skip_update(&mut self) {
        if let Step::Ready(release) = self.updates.step() {
            self.settings.skipped_version = Some(release.version);
        }
        self.updates.close();
        self.tap();
    }

    // Players

    pub fn player(&self, car: usize) -> &Player {
        &self.settings.players[self.drivers[car]]
    }

    /// The numbers of the players who race.
    pub fn racers(&self) -> Vec<usize> {
        (0..CARS).filter(|i| self.settings.players[*i].role != Role::Off).collect()
    }

    fn tap(&self) {
        self.audio.play(Sound::Tap, 0.5, 0.0);
    }

    pub fn begin_naming(&mut self, player: usize) {
        self.finish_naming();
        (self.capture, self.notice) = (None, None);
        self.draft = self.settings.players[player].name.clone();
        self.naming = Some(player);
        self.tap();
    }

    /// Stores the typed name. An empty name keeps the old name.
    pub fn finish_naming(&mut self) {
        if let (Some(player), Some(name)) = (self.naming.take(), Player::clean(&self.draft)) {
            self.settings.players[player].name = name;
        }
    }

    pub fn set_role(&mut self, role: Role, player: usize) {
        self.finish_naming();
        self.settings.players[player].role = role;
        (self.capture, self.notice) = (None, None);
        self.tap();
    }

    pub fn begin_capture(&mut self, player: usize, action: Action) {
        self.finish_naming();
        (self.capture, self.notice) = (Some(Capture { player, action }), None);
        self.tap();
    }

    pub fn open_garage(&mut self, player: usize) {
        self.finish_naming();
        (self.capture, self.notice) = (None, None);
        self.phase = Phase::Garage(player);
        self.tap();
    }

    pub fn change_ride(&mut self, player: usize, change: impl FnOnce(&mut Ride)) {
        change(&mut self.settings.players[player].ride);
        self.tap();
    }

    // Screens

    pub fn show_players(&mut self) {
        self.phase = Phase::Players;
        self.asks_reset = false;
        self.start_demo();
        self.tap();
    }

    /// The players clicked "Race" on the start screen.
    pub fn show_biome(&mut self) {
        self.finish_naming();
        self.capture = None;
        if !self.settings.players.iter().any(|p| p.role == Role::Person) {
            self.notice = Some("Select at least one person to race.".into());
            return;
        }
        self.notice = None;
        if !self.settings.progress.is_open(self.id) {
            self.id.race = self.settings.progress.next_race(self.id.biome);
        }
        self.phase = Phase::Biome;
        self.asks_reset = false;
        self.start_demo();
        self.tap();
    }

    pub fn select(&mut self, id: RaceId) {
        if self.settings.progress.is_open(id) && id != self.id {
            self.id = id;
            self.start_demo();
            self.tap();
        }
    }

    pub fn select_biome(&mut self, biome: usize) {
        if biome <= self.settings.progress.last_open() {
            self.select(RaceId::new(biome, self.settings.progress.next_race(biome)));
        }
    }

    /// Deletes the progress. The first click only asks.
    pub fn reset_progress(&mut self) {
        if !self.asks_reset {
            self.asks_reset = true;
            return;
        }
        self.asks_reset = false;
        self.settings.progress = Default::default();
        self.id = RaceId::default();
        self.start_demo();
    }

    // Races

    /// Loads a track only when it is different from the present track.
    fn load(&mut self, entries: &[Entry]) {
        let seed = self.random.number();
        self.race = if self.race.course.id == self.id {
            Race::on(self.id.course(), self.race.track.clone(), self.race.land.clone(), entries, seed)
        } else {
            self.world += 1;
            Race::new(self.id, entries, seed)
        };
        self.effects = Effects::default();
        self.messages = vec![None; entries.len()];
        (self.clock, self.lights, self.since_over, self.since_results) = (0.0, 0, 0.0, 0.0);
    }

    /// Bots race behind the menus.
    fn start_demo(&mut self) {
        let players = &self.settings.players;
        let entries: Vec<Entry> = players.iter().map(|p| Entry { kind: p.ride.kind, power: p.ride.power, is_person: false }).collect();
        self.drivers = (0..CARS).collect();
        self.load(&entries);
        self.cameras.clear();
        while self.race.phase == RacePhase::Lights {
            self.race.step();
        }
        self.race.take_events();
        self.audio.track = Song::PitLane;
        self.audio.intensity = 0.75;
    }

    pub fn start_race(&mut self) {
        self.drivers = self.racers();
        let entries: Vec<Entry> = self
            .drivers
            .iter()
            .map(|i| &self.settings.players[*i])
            .map(|p| Entry { kind: p.ride.kind, power: p.ride.power, is_person: p.role == Role::Person })
            .collect();
        self.load(&entries);
        self.cameras = (0..entries.len()).filter(|i| entries[*i].is_person).map(|i| (i, Chase::new(&self.race.cars[i]))).collect();
        self.phase = Phase::Racing;
        self.pressed.clear();
        self.audio.track = Song::of(self.id.biome());
        self.audio.intensity = 0.8;
    }

    /// The main button of the results.
    pub fn go_on(&mut self) {
        let Some(next) = self.next() else { return self.show_biome() };
        let is_new_biome = next.biome != self.id.biome;
        self.id = next;
        if is_new_biome { self.show_biome() } else { self.start_race() }
    }

    /// The race after the present race. It is the same race when nobody beat the time.
    pub fn next(&self) -> Option<RaceId> {
        if self.pass.opened && self.id.biome + 1 < Biome::ALL.len() {
            return Some(RaceId::new(self.id.biome + 1, 0));
        }
        if !self.pass.beat_time {
            return Some(self.id);
        }
        let next = RaceId::new(self.id.biome, self.id.race + 1);
        (next.race < 5 && self.settings.progress.is_open(next)).then_some(next)
    }

    pub fn pause(&mut self) {
        if self.phase == Phase::Racing {
            self.phase = Phase::Paused;
            self.audio.intensity = 0.35;
            self.audio.set_engines(&[]);
        }
    }

    pub fn resume(&mut self) {
        if self.phase == Phase::Paused {
            self.phase = Phase::Racing;
            self.audio.intensity = 1.0;
        }
    }

    /// The game ends: the race stops, the audio stops, and the file gets the settings.
    pub fn shut_down(&mut self) {
        self.finish_naming();
        self.pause();
        self.apply_settings();
        self.audio.shut_down();
    }

    pub fn window_lost_focus(&mut self) {
        self.pressed.clear();
        self.pause();
    }

    fn apply_settings(&mut self) {
        (self.audio.music_on, self.audio.effects_on) = (self.settings.music_on, self.settings.sound_on);
        if self.settings != self.saved {
            self.store.save(&self.settings);
            self.saved = self.settings.clone();
        }
    }

    // Keyboard

    /// Returns true when the game used the key.
    pub fn key_down(&mut self, key: Key, repeats: bool) -> bool {
        let code = key.code;
        if let Some(player) = self.naming {
            // The text field gets all keys except these.
            match code {
                KeyCode::Escape => self.naming = None,
                KeyCode::Tab => self.begin_naming((player + 1) % CARS),
                _ if ENTER.contains(&code) => self.finish_naming(),
                _ => return false,
            }
            return true;
        }
        if repeats {
            return true;
        }
        self.pressed.insert(code);
        if let Some(slot) = self.capture {
            self.bind(key, slot);
            return true;
        }
        let is_main = code == KeyCode::Space || ENTER.contains(&code);
        let is_escape = code == KeyCode::Escape;
        // Only a click starts an update, because a child can press a key by accident.
        if let Some(step) = self.update() {
            if is_escape && step != Step::Installed {
                self.updates.close();
            }
            return true;
        }
        match self.phase {
            Phase::Players if is_main => self.show_biome(),
            Phase::Garage(_) if is_main || is_escape => self.show_players(),
            Phase::Biome if is_main => self.start_race(),
            Phase::Biome if is_escape => self.show_players(),
            Phase::Racing if is_escape => self.pause(),
            Phase::Paused if is_main => self.resume(),
            Phase::Paused if is_escape => self.show_biome(),
            Phase::Results if is_main && self.since_results > 0.6 => self.go_on(),
            Phase::Results if is_escape => self.show_biome(),
            _ => {}
        }
        true
    }

    pub fn key_up(&mut self, code: KeyCode) {
        self.pressed.remove(&code);
    }

    fn bind(&mut self, key: Key, slot: Capture) {
        if key.code == KeyCode::Escape {
            self.capture = None;
            return;
        }
        if is_reserved(key.code) {
            self.notice = Some("The game uses that key. Press a different key.".into());
            return;
        }
        for (i, player) in self.settings.players.iter().enumerate() {
            for action in Action::ALL {
                if player.key(action).code != key.code || (i == slot.player && action == slot.action) {
                    continue;
                }
                if player.role == Role::Person || i == slot.player {
                    self.notice = Some(format!("{} already uses the key {}. Press a different key.", player.name, key.label));
                    return;
                }
            }
        }
        self.settings.players[slot.player].keys[slot.action as usize] = key;
        self.notice = None;
        self.tap();
        // The game asks for all three keys, one after the other.
        self.capture = Action::ALL.get(slot.action as usize + 1).map(|action| Capture { action: *action, ..slot });
    }

    /// Two persons cannot use the same key. This can happen after a player with changed keys joins.
    pub fn shared_key(&self) -> Option<String> {
        let persons: Vec<&Player> = self.settings.players.iter().filter(|p| p.role == Role::Person).collect();
        for (i, a) in persons.iter().enumerate() {
            for b in &persons[i + 1..] {
                if let Some(key) = a.keys.iter().find(|k| b.keys.iter().any(|other| other.code == k.code)) {
                    return Some(format!("{} and {} both use the key {}. Click a key to change it.", a.name, b.name, key.label));
                }
            }
        }
        None
    }

    // Time

    pub fn advance(&mut self, dt: f32) {
        self.apply_settings();
        self.audio.update();
        if self.phase == Phase::Paused {
            return;
        }
        self.time += dt;
        if self.phase == Phase::Results {
            self.since_results += dt;
        }
        self.clock += dt;
        while self.clock >= TICK {
            self.clock -= TICK;
            if self.phase == Phase::Racing {
                self.read_keys();
            }
            self.race.step();
            for event in self.race.take_events() {
                self.handle(event);
            }
        }
        for message in &mut self.messages {
            if let Some(m) = message {
                m.age += dt;
            }
            message.take_if(|m| m.age > Message::LIFE);
        }
        for (car, chase) in &mut self.cameras {
            let car = &self.race.cars[*car];
            let back = car.position - heading(car.angle) * 7.0;
            chase.advance(dt, car, self.race.land.height(back, self.race.land.edge(back)));
        }
        let eyes: Vec<(Vec3, Vec3)> = self.shots().iter().map(|c| (c.eye, (c.target - c.eye).normalize_or(Vec3::X))).collect();
        self.effects.advance(dt, &self.race, &eyes);
        self.set_engines();
        if self.phase == Phase::Racing && self.race.phase == RacePhase::Over {
            self.since_over += dt;
            if self.since_over > END {
                self.show_results();
            }
        }
        // A demo race starts again before its cars stop.
        if !matches!(self.phase, Phase::Racing | Phase::Results) && self.race.phase == RacePhase::Over {
            self.start_demo();
        }
    }

    fn read_keys(&mut self) {
        for (car, player) in self.drivers.iter().enumerate() {
            let player = &self.settings.players[*player];
            if player.role == Role::Person && self.race.cars[car].finish.is_none() {
                let is_down = |action: Action| self.pressed.contains(&player.key(action).code);
                let steer = is_down(Action::Right) as i32 - is_down(Action::Left) as i32;
                self.race.set_input(car, Input { steer: steer as f32, uses_power: is_down(Action::Power) });
            }
        }
    }

    fn set_engines(&mut self) {
        let is_on = self.phase == Phase::Racing;
        let top = self.race.course.top_speed;
        let volume = if is_on { 0.17 / (self.cameras.len().max(1) as f32).sqrt() } else { 0.0 };
        let engines: Vec<Engine> = self
            .cameras
            .iter()
            .enumerate()
            .map(|(i, (car, _))| {
                let car = &self.race.cars[*car];
                // The left player hears the car on the left side.
                let pan = if self.cameras.len() < 2 { 0.0 } else { split(self.cameras.len()).0[i][0] * 1.2 - 0.4 };
                Engine { pitch: 0.62 + 0.95 * car.speed() / top + i as f32 * 0.03, volume: volume * if car.finish.is_some() { 0.4 } else { 1.0 }, pan }
            })
            .collect();
        self.audio.set_engines(&engines);
    }

    // Events

    /// Plays the sound of an event near a car. The race behind the menus is silent.
    fn play(&self, sound: Sound, volume: f32, at: Option<Vec3>) {
        if self.phase != Phase::Racing {
            return;
        }
        let near = at.map_or(0.0, |at| self.cameras.iter().map(|(car, _)| place(&self.race.cars[*car]).distance(at)).fold(f32::MAX, f32::min));
        let volume = volume / (1.0 + near * 0.05);
        if volume > 0.03 {
            self.audio.play(sound, volume, 0.0);
        }
    }

    fn say(&mut self, car: usize, text: impl Into<String>, color: Rgb) {
        self.messages[car] = Some(Message { text: text.into(), color, age: 0.0 });
    }

    fn handle(&mut self, event: Event) {
        let at = |car: usize| place(&self.race.cars[car]);
        match event {
            Event::Light(n) => {
                self.lights = n;
                self.play(Sound::Light, 0.7, None);
            }
            Event::Go => {
                self.lights = 4;
                self.play(Sound::Go, 0.8, None);
                self.audio.intensity = 1.0;
            }
            Event::Lap { car, lap } => {
                self.play(Sound::Lap, if self.race.cars[car].is_person { 0.7 } else { 0.0 }, None);
                let left = self.race.course.laps - lap;
                self.say(car, if left == 1 { "Last lap!".into() } else { format!("Lap {}", lap + 1) }, YELLOW);
            }
            Event::Finished { car, .. } => {
                if self.race.cars[car].is_person {
                    self.effects.confetti(at(car));
                    self.play(Sound::Finish, 0.9, None);
                }
            }
            Event::Used { car, power } => {
                let sound = match power {
                    Power::Ice => Sound::Ice,
                    Power::Oil => Sound::Oil,
                    Power::Trap => Sound::Ready,
                    Power::Smoke => Sound::Smoke,
                    Power::Balloon => Sound::Throw,
                    Power::Lightning => Sound::Zap,
                    Power::Turbo => Sound::Turbo,
                    Power::Shield => Sound::Shield,
                };
                self.play(sound, 0.7, Some(at(car)));
            }
            Event::Hit { car, power } => {
                self.effects.hit(at(car), power);
                let (sound, text) = match power {
                    Power::Ice => (Sound::Ice, "Ice!"),
                    Power::Oil => (Sound::Oil, "Oil!"),
                    Power::Trap => (Sound::Trap, "Trapped!"),
                    Power::Lightning => (Sound::Zap, "Zap!"),
                    _ => (Sound::Splash, "Splash!"),
                };
                self.play(sound, 0.9, Some(at(car)));
                self.say(car, text, hex(0xFF8A7A));
            }
            Event::Blocked { car } => {
                self.effects.burst(at(car) + Vec3::Y, &[hex(0x62D9FF), hex(0xFFFFFF)], 18, 5.0);
                self.play(Sound::Block, 0.8, Some(at(car)));
                self.say(car, "Blocked!", hex(0x7FE3FF));
            }
            Event::Boosted { car } => self.play(Sound::Boost, 0.5, Some(at(car))),
            Event::Splashed { car } => {
                let color = palette(self.race.course.biome);
                let color = if color.is_lava { hex(0xFF7A2A) } else { hex(0x7A5A3A) };
                self.effects.burst(at(car) + Vec3::Y * 0.3, &[color], 2, 3.5);
            }
            Event::Bumped { at, height, force } => {
                let at = vec3(at.x, height, at.y);
                self.effects.burst(at, &[hex(0xFFE08A), hex(0xFFFFFF)], (force * 1.2) as usize + 3, 4.0);
                self.play(Sound::Bump, (force * 0.07).min(0.8), Some(at));
            }
            Event::Crashed { car } => {
                self.effects.cloud(at(car) + Vec3::Y * 0.6, hex(0xE6E2D8), 9, 0.6);
                self.play(Sound::Crash, 0.8, Some(at(car)));
            }
            Event::Landed { car, force } => {
                self.effects.cloud(at(car), palette(self.race.course.biome).ground[1], 5, 0.45);
                self.play(Sound::Land, (force * 0.06).min(0.7), Some(at(car)));
            }
            Event::Rescued { car } => {
                self.effects.cloud(at(car), hex(0xFFFFFF), 14, 0.7);
                self.play(Sound::Rescue, 0.7, Some(at(car)));
                self.say(car, "Back on the road", YELLOW);
            }
            Event::Burst { at, height } => {
                let at = vec3(at.x, height, at.y);
                self.effects.burst(at, &[hex(0x8FD8FF), hex(0x3DB4F5), hex(0xFFFFFF)], 30, 5.5);
                self.play(Sound::Splash, 0.6, Some(at));
            }
            Event::Over if self.phase == Phase::Racing => self.finish_race(),
            Event::Over => {}
        }
    }

    fn finish_race(&mut self) {
        let order = self.race.order();
        self.results = order
            .into_iter()
            .map(|car| {
                let (state, player) = (&self.race.cars[car], self.player(car));
                Result { player: self.drivers[car], name: player.name.clone(), is_person: state.is_person, time: state.finish }
            })
            .collect();
        self.pass = self.settings.progress.add(self.id, &self.results);
    }

    fn show_results(&mut self) {
        let (sound, volume) = if self.pass.opened {
            (Sound::Opened, 1.0)
        } else if self.pass.beat_time {
            (Sound::Victory, 0.9)
        } else {
            (Sound::Lost, 0.7)
        };
        self.play(sound, volume, None);
        self.phase = Phase::Results;
        (self.audio.track, self.audio.intensity) = (Song::PitLane, 0.6);
        let winner = place(&self.race.cars[self.race.order()[0]]);
        if self.pass.beat_time || self.pass.opened {
            for i in 0..if self.pass.opened { 8 } else { 3 } {
                let angle = i as f32 * 0.8;
                self.effects.confetti(winner + vec3(angle.cos() * 3.0, 0.5, angle.sin() * 3.0));
            }
        }
    }

    // Pictures

    /// The cameras of the present screen.
    pub fn shots(&self) -> Vec<Camera> {
        match self.phase {
            Phase::Racing | Phase::Paused => self.cameras.iter().map(|(_, chase)| chase.camera).collect(),
            Phase::Results => vec![orbit(&self.race.cars[self.race.order()[0]], self.since_results)],
            _ => vec![flight(&self.race, self.time)],
        }
    }

    /// Everything that the renderer needs. The size is in pixels.
    pub fn scene(&self, size: (u32, u32)) -> Scene<'_> {
        let (width, height) = (size.0 as f32, size.1 as f32);
        let shots = self.shots();
        // A thin black line goes between the parts of the screen.
        let gap = if shots.len() > 1 { (height / 430.0).max(1.0).round() } else { 0.0 };
        let areas = split(shots.len()).0.into_iter().map(|[x, y, w, h]| Area {
            x: x * width + if x > 0.0 { gap } else { 0.0 },
            y: y * height + if y > 0.0 { gap } else { 0.0 },
            width: w * width - if x > 0.0 { gap } else { 0.0 } - if x + w < 0.99 { gap } else { 0.0 },
            height: h * height - if y > 0.0 { gap } else { 0.0 } - if y + h < 0.99 { gap } else { 0.0 },
        });
        Scene {
            race: &self.race,
            world: self.world,
            rides: self.drivers.iter().map(|i| self.settings.players[*i].ride).collect(),
            views: areas.zip(shots).collect(),
            particles: &self.effects.list,
            rooms: match self.phase {
                Phase::Players => self.settings.players.iter().map(|p| p.ride).collect(),
                Phase::Garage(player) => vec![self.settings.players[player].ride],
                _ => vec![],
            },
        }
    }

    /// The color of the time in the race: it becomes red when the time to beat is over.
    pub fn time_color(&self) -> Rgb {
        if self.race.time > self.id.target() { RED } else { crate::look::WHITE }
    }
}
