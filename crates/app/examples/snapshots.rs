//! Tests the menus without a window, and writes an image of each screen.
//!
//! Usage: `cargo run -p speeders --example snapshots -- <folder> [part of a name]`
//! The second value selects the images, for example `race` or `biome`.
//! The value `speed` writes no images. It measures the time of a picture with six views, and the time in a full screen.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use speeders::screen::{Interface, Screen};
use speeders::session::{Phase, Session};
use speeders::settings::{Key, Role, Store};
use speeders::ui;
use speeders::update::{Place, Release, Step, Updates};
use speeders_audio::Audio;
use speeders_rules::{Bot, Phase as RacePhase, Power, RaceId, TICK};
use std::path::PathBuf;
use std::time::Instant;
use winit::keyboard::{Key as Meaning, KeyCode, NamedKey};

struct Stage {
    session: Session,
    screen: Screen,
    ctx: egui::Context,
    /// The size of the window in points, and the number of pixels in one point.
    size: (f32, f32),
    points: f32,
    time: f64,
    folder: PathBuf,
    filter: String,
}

const NAMES: [&str; 6] = ["Mia", "Leo", "Grandpa", "Ana", "Max", "Mom"];

impl Stage {
    fn frame(&mut self, events: Vec<Event>) -> Interface {
        self.time += 1.0 / 60.0;
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.size.0, self.size.1))), time: Some(self.time), events, focused: true, ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.points);
        let (output, _) = ui::run(&self.ctx, input, &mut self.session, self.screen.room);
        let points = output.pixels_per_point;
        Interface { shapes: self.ctx.tessellate(output.shapes, points), textures: output.textures_delta, points }
    }

    /// Draws two pictures, because some parts of the interface need the sizes of the first one.
    fn shoot(&mut self, name: &str) {
        if !name.contains(&self.filter) {
            return;
        }
        let size = ((self.size.0 * self.points) as u32, (self.size.1 * self.points) as u32);
        for _ in 0..2 {
            let interface = self.frame(vec![]);
            let picture = self.screen.capture(&self.session, interface, size).expect("The device draws a picture.");
            image::DynamicImage::from(picture).into_rgb8().save(self.folder.join(format!("{name}.png"))).expect("The folder accepts files.");
        }
    }

    /// Runs the interface with some events. The picture is small, because nobody looks at it.
    fn send(&mut self, events: Vec<Event>) {
        let interface = self.frame(events);
        self.screen.capture(&self.session, interface, (1280, 832)).expect("The device draws a picture.");
    }

    /// Clicks at a point of the design size of 1280 x 860.
    fn click(&mut self, x: f32, y: f32) {
        let k = (self.size.0 / 1280.0).min(self.size.1 / 860.0);
        let pos = pos2(self.size.0 / 2.0 + (x - 640.0) * k, self.size.1 / 2.0 + (y - 430.0) * k);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for events in [vec![Event::PointerMoved(pos)], vec![button(true)], vec![button(false)], vec![Event::PointerGone]] {
            self.send(events);
        }
    }

    fn press(&mut self, code: KeyCode, meaning: Meaning) {
        self.session.key_down(Key::new(code, &meaning), false);
        self.session.key_up(code);
    }

    fn space(&mut self) {
        self.press(KeyCode::Space, Meaning::Named(NamedKey::Space));
    }

    /// Runs the game. Bots press the keys of the persons.
    fn play(&mut self, seconds: f32) {
        let mut bots: Vec<Bot> = (0..6).map(|i| Bot::new(0.72 + i as f32 * 0.05, i)).collect();
        for _ in 0..(seconds / TICK) as usize {
            if self.session.phase == Phase::Racing {
                for (car, player) in self.session.drivers.clone().into_iter().enumerate() {
                    let input = bots[car].decide(car, &self.session.race);
                    for (key, is_down) in self.session.settings.players[player].keys.clone().into_iter().zip([input.steer < 0.0, input.steer > 0.0, input.uses_power]) {
                        if is_down {
                            self.session.key_down(key, false);
                        } else {
                            self.session.key_up(key.code);
                        }
                    }
                }
            }
            self.session.advance(TICK);
        }
    }

    fn set_players(&mut self, persons: usize, bots: usize) {
        for (i, player) in self.session.settings.players.iter_mut().enumerate() {
            player.name = NAMES[i].into();
            player.role = if i < persons { Role::Person } else if i < persons + bots { Role::Bot } else { Role::Off };
        }
    }

    fn open_all(&mut self, biomes: usize) {
        for biome in &mut self.session.settings.progress.biomes[..biomes] {
            (biome.is_done, biome.passed) = (true, [true; 5]);
        }
    }

    fn race(&mut self, id: RaceId, persons: usize, bots: usize) {
        self.set_players(persons, bots);
        self.session.id = id;
        self.session.start_race();
    }
}

fn main() {
    let mut values = std::env::args().skip(1);
    let folder = PathBuf::from(values.next().expect("The first value is a folder."));
    std::fs::create_dir_all(&folder).expect("The folder can exist.");
    let (screen, device) = Screen::without_window().expect("The computer has a graphics device.");
    println!("{device}");
    let ctx = egui::Context::default();
    ui::prepare(&ctx);
    let session = Session::new(Store::default(), Audio::silent());
    let mut s = Stage { session, screen, ctx, size: (1280.0, 832.0), points: 1.5, time: 0.0, folder, filter: values.next().unwrap_or_default() };
    let started = Instant::now();

    // The start screen
    s.play(1.0);
    s.shoot("01-players");
    s.set_players(4, 1);
    // A click on the name opens the text field, and the first letter replaces the old name.
    s.click(120.0, 203.0);
    assert_eq!(s.session.naming, Some(0));
    s.send(vec![Event::Text("Zoe".into())]);
    s.press(KeyCode::Enter, Meaning::Named(NamedKey::Enter));
    assert_eq!(s.session.settings.players[0].name, "Zoe");
    // A click on a key waits for the new key. Three keys follow each other.
    s.click(28.0 + 212.0 + 27.0, 164.0 + 230.0);
    assert!(s.session.capture.is_some());
    s.press(KeyCode::KeyA, Meaning::Character("a".into()));
    assert!(s.session.notice.as_ref().is_some_and(|n| n.contains("Leo")), "Leo uses the key A.");
    s.shoot("02-key-in-use");
    for (code, letter) in [(KeyCode::KeyZ, "z"), (KeyCode::KeyX, "x"), (KeyCode::KeyC, "c")] {
        s.press(code, Meaning::Character(letter.into()));
    }
    assert!(s.session.capture.is_none() && s.session.settings.players[0].keys[2].code == KeyCode::KeyC);

    // The sign about a new version. The keys do not start a race or an update.
    s.session.updates.set(Step::Ready(Release { version: "9.8.7".into(), ..Default::default() }));
    s.shoot("02-update-page");
    s.space();
    assert_eq!(s.session.phase, Phase::Players);
    s.click(640.0 + 90.0, 430.0 + 122.0);
    assert_eq!(s.session.updates.step(), Step::None);
    s.session.updates = Updates::new("", Place::Installed, PathBuf::new());
    s.session.updates.set(Step::Ready(Release { version: "9.8.7".into(), ..Default::default() }));
    s.shoot("02-update-ready");
    s.click(640.0 - 40.0, 430.0 + 122.0);
    assert_eq!((s.session.updates.step(), s.session.settings.skipped_version.as_deref()), (Step::None, Some("9.8.7")));
    s.session.updates.set(Step::Loading(0.4));
    s.shoot("02-update-loading");
    s.session.updates.set(Step::Failed("The download stopped. Look at your internet connection, and try again.".into()));
    s.shoot("02-update-failed");
    s.click(640.0, 430.0 + 122.0);
    assert_eq!(s.session.updates.step(), Step::None);

    // The garage
    s.click(28.0 + 360.0, 164.0 + 40.0);
    assert_eq!(s.session.phase, Phase::Garage(0));
    s.shoot("03-garage-car");
    s.click(702.0 + 178.0 + 85.0, 85.0);
    s.click(702.0 + 36.0 + 75.5 * 6.0, 134.0 + 28.0 + 32.0);
    assert_eq!(s.session.settings.players[0].ride.color, 6);
    s.shoot("04-garage-paint");
    s.click(702.0 + 178.0 * 2.0 + 85.0, 85.0);
    s.click(702.0 + 400.0, 134.0 + 34.0 + 136.0 * 2.0 + 90.0);
    assert_eq!(s.session.settings.players[0].ride.power, Power::Lightning);
    s.shoot("05-garage-power");
    s.click(640.0, 797.0);
    assert_eq!(s.session.phase, Phase::Players);

    // The biome and the race
    s.click(640.0, 797.0);
    assert_eq!(s.session.phase, Phase::Biome);
    s.play(1.0);
    s.shoot("06-biome-first");
    s.space();
    assert_eq!(s.session.phase, Phase::Racing);
    s.play(2.5);
    s.shoot("07-lights-4-players");
    s.play(12.0);
    s.shoot("08-race-4-players");
    s.press(KeyCode::Escape, Meaning::Named(NamedKey::Escape));
    s.shoot("09-pause");
    s.space();
    let mut limit = 200;
    while s.session.phase != Phase::Results && limit > 0 {
        s.play(1.0);
        limit -= 1;
    }
    assert_eq!(s.session.phase, Phase::Results);
    s.play(1.0);
    s.shoot("10-results");
    assert_eq!(s.session.race.phase, RacePhase::Over);

    for (name, id, persons, bots, seconds) in [
        ("11-race-1", RaceId::new(1, 1), 1, 5, 14.0),
        ("12-race-2", RaceId::new(2, 3), 2, 4, 16.0),
        ("13-race-3", RaceId::new(3, 2), 3, 3, 15.0),
        ("14-race-5", RaceId::new(6, 1), 5, 1, 17.0),
        ("15-race-6", RaceId::new(4, 4), 6, 0, 18.0),
    ] {
        if name.contains(&s.filter) {
            s.race(id, persons, bots);
            s.play(seconds);
            s.shoot(name);
        }
    }
    // Two pictures from each biome
    s.open_all(9);
    for biome in 0..10 {
        let name = format!("2{biome}-biome");
        if name.contains(&s.filter) {
            s.race(RaceId::new(biome, 2), 1, 5);
            s.play(9.0);
            s.shoot(&format!("{name}-race"));
            s.session.show_biome();
            s.play(2.0);
            s.shoot(&format!("{name}-sign"));
        }
    }
    if s.filter == "speed" {
        let size = (2880, 1800);
        for (persons, biome) in (0..10).map(|biome| (6, biome)).chain([(1, 0), (2, 7)]) {
            s.race(RaceId::new(biome, 4), persons, 6 - persons);
            s.play(8.0);
            let start = Instant::now();
            for _ in 0..40 {
                s.play(1.0 / 60.0);
                let interface = s.frame(vec![]);
                s.screen.render(&s.session, interface, size).expect("The device draws a picture.");
            }
            println!("{persons} views, biome {}: {:.1} ms for each picture.", biome + 1, start.elapsed().as_secs_f32() * 1000.0 / 40.0);
        }
        // A full screen with many pixels. A picture must be ready in 16 ms.
        s.size = (2560.0, 1440.0);
        s.points = 2.0;
        for (name, persons) in [("The start screen", 0), ("One view", 1), ("Six views", 6)] {
            s.race(RaceId::new(0, 4), persons, 6 - persons);
            if persons == 0 {
                s.session.show_players();
            }
            s.play(8.0);
            let mut times: Vec<f32> = (0..60)
                .map(|_| {
                    let start = Instant::now();
                    s.play(1.0 / 60.0);
                    let interface = s.frame(vec![]);
                    s.screen.render(&s.session, interface, (5120, 2880)).expect("The device draws a picture.");
                    start.elapsed().as_secs_f32() * 1000.0
                })
                .collect();
            times.sort_by(f32::total_cmp);
            println!("{name}, full screen: usually {:.1} ms for each picture.", times[30]);
        }
    }
    println!("All screens work. Time: {:.1} seconds.", started.elapsed().as_secs_f32());
}
