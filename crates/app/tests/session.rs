//! Tests of the complete game without a window and without sound.

use speeders::camera::flight;
use speeders::renderer::picture_size;
use speeders::session::{Phase, Session};
use speeders::settings::{Action, Key, Role, Settings, Store};
use speeders_audio::Audio;
use speeders_rules::{Bot, Power, Race, RaceId, TICK};
use winit::keyboard::{Key as Meaning, KeyCode, NamedKey};

fn session() -> Session {
    Session::new(Store::default(), Audio::silent())
}

fn press(session: &mut Session, code: KeyCode) {
    session.key_down(Key::new(code, &Meaning::Named(NamedKey::Space)), false);
    session.key_up(code);
}

/// Bots press the keys of the persons until the race ends.
fn drive(session: &mut Session, skill: impl Fn(usize) -> f32) {
    let mut bots: Vec<Bot> = (0..6).map(|i| Bot::new(skill(i), i as u64)).collect();
    for _ in 0..(400.0 / TICK) as usize {
        if session.phase == Phase::Results {
            return;
        }
        for (car, player) in session.drivers.clone().into_iter().enumerate() {
            let input = bots[car].decide(car, &session.race);
            for (key, is_down) in session.settings.players[player].keys.clone().into_iter().zip([input.steer < 0.0, input.steer > 0.0, input.uses_power]) {
                if is_down {
                    session.key_down(key, false);
                } else {
                    session.key_up(key.code);
                }
            }
        }
        session.advance(TICK);
    }
    panic!("The race did not end.");
}

#[test]
fn one_person_passes_the_first_biome_with_the_space_key() {
    let mut s = session();
    s.set_role(Role::Bot, 1);
    press(&mut s, KeyCode::Space);
    assert_eq!(s.phase, Phase::Biome);
    press(&mut s, KeyCode::Space);
    for race in 0..5 {
        assert_eq!((s.phase, s.id), (Phase::Racing, RaceId::new(0, race)));
        drive(&mut s, |_| 0.8);
        assert!(s.pass.beat_time);
        for _ in 0..200 {
            s.advance(TICK);
        }
        if race < 4 {
            press(&mut s, KeyCode::Space);
        }
    }
    assert!(s.pass.opened);
    press(&mut s, KeyCode::Space);
    assert_eq!((s.phase, s.id), (Phase::Biome, RaceId::new(1, 0)));
}

#[test]
fn a_win_for_each_person_opens_the_next_biome() {
    let mut s = session();
    // Without the powers that hit other cars, the better driver wins.
    for player in 0..2 {
        s.change_ride(player, |ride| ride.power = Power::Shield);
    }
    for winner in 0..2 {
        s.show_biome();
        s.start_race();
        drive(&mut s, |car| if car == winner { 0.9 } else { 0.2 });
        assert_eq!(s.results[0].player, winner, "{:?}", s.results);
    }
    assert!(s.pass.by_wins && s.pass.opened);
}

#[test]
fn a_race_needs_a_person() {
    let mut s = session();
    for player in 0..6 {
        s.set_role(Role::Bot, player);
    }
    s.show_biome();
    assert_eq!(s.phase, Phase::Players);
    assert!(s.notice.is_some());
}

#[test]
fn two_persons_cannot_use_the_same_key() {
    let mut s = session();
    let other = s.settings.players[1].key(Action::Left).code;
    s.begin_capture(0, Action::Left);
    press(&mut s, other);
    assert!(s.notice.is_some() && s.capture.is_some());
    press(&mut s, KeyCode::KeyQ);
    assert_eq!(s.settings.players[0].key(Action::Left).code, KeyCode::KeyQ);
    // A player who joins later can bring the same key.
    s.settings.players[2].keys[0].code = KeyCode::KeyQ;
    assert!(s.shared_key().is_none());
    s.set_role(Role::Person, 2);
    assert!(s.shared_key().is_some());
}

#[test]
fn all_default_keys_are_different() {
    let players = Settings::default().players;
    let mut keys: Vec<String> = players.iter().flat_map(|p| p.keys.iter().map(|k| format!("{:?}", k.code))).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 18);
}

#[test]
fn the_race_stops_when_the_window_loses_focus() {
    let mut s = session();
    s.start_race();
    for _ in 0..600 {
        s.advance(TICK);
    }
    s.window_lost_focus();
    let time = s.race.time;
    s.advance(0.05);
    assert_eq!((s.phase, s.race.time), (Phase::Paused, time));
    press(&mut s, KeyCode::Escape);
    assert_eq!(s.phase, Phase::Biome);
}

#[test]
fn a_new_start_needs_two_clicks() {
    let mut s = session();
    s.settings.progress.biomes[0].is_done = true;
    s.reset_progress();
    assert_eq!(s.settings.progress.last_open(), 1);
    s.reset_progress();
    assert_eq!(s.settings.progress.last_open(), 0);
}

#[test]
fn the_camera_behind_the_menus_moves_without_jumps() {
    for biome in 0..10 {
        let race = Race::new(RaceId::new(biome, 0), &[], 1);
        let eyes: Vec<_> = (0..3600).map(|i| flight(&race, i as f32 / 60.0).eye).collect();
        for pair in eyes.windows(2) {
            let step = pair[0].distance(pair[1]);
            assert!((0.1..0.3).contains(&step), "The camera moves {step} m in one picture in biome {}.", biome + 1);
        }
    }
}

#[test]
fn only_a_very_large_window_gets_a_smaller_picture() {
    assert_eq!(picture_size((2880, 1726)), (2880, 1726));
    assert_eq!(picture_size((5120, 2880)), (3200, 1800));
    assert_eq!(picture_size((1, 1)), (1, 1));
}
