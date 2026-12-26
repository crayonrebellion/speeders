//! Drives complete races without a window.

use speeders_rules::*;
use std::thread;

fn entry(kind: CarKind, power: Power, is_person: bool) -> Entry {
    Entry { kind, power, is_person }
}

/// The time of one car alone on the track.
fn alone(id: RaceId, skill: f32) -> f32 {
    let mut race = Race::new(id, &[entry(CarKind::Classic, Power::Shield, false)], 1);
    race.set_bot_skill(0, skill);
    while race.phase != Phase::Over && race.time < 300.0 {
        race.step();
    }
    race.cars[0].finish.unwrap_or(f32::INFINITY)
}

/// Runs a test for many races at the same time.
fn for_each_race(ids: impl Iterator<Item = RaceId>, test: impl Fn(RaceId) + Send + Sync) {
    let test = &test;
    thread::scope(|scope| {
        for id in ids {
            scope.spawn(move || test(id));
        }
    });
}

#[test]
fn a_good_driver_beats_each_time() {
    for_each_race(RaceId::all(), |id| {
        let time = alone(id, 0.9);
        assert!(time < id.target(), "{} needs {time}, but the time to beat is {}.", id.title(), id.target());
    });
}

#[test]
fn a_beginner_passes_the_first_biome() {
    for_each_race((0..5).map(|race| RaceId::new(0, race)), |id| {
        let time = alone(id, 0.15);
        assert!(time < id.target(), "{} needs {time}, but the time to beat is {}.", id.title(), id.target());
    });
}

#[test]
fn a_beginner_does_not_pass_the_last_biome() {
    for_each_race((0..5).map(|race| RaceId::new(9, race)), |id| assert!(alone(id, 0.3) > id.target()));
}

#[test]
fn six_cars_finish_each_race() {
    for_each_race(RaceId::all().step_by(4), |id| {
        let entries: Vec<Entry> = (0..CARS).map(|i| entry(CarKind::ALL[i], Power::ALL[(i + id.race) % 8], false)).collect();
        let mut race = Race::new(id, &entries, 3);
        let mut used = 0;
        while race.phase != Phase::Over && race.time < 300.0 {
            race.step();
            used += race.take_events().iter().filter(|e| matches!(e, Event::Used { .. })).count();
        }
        assert!(used > 6, "The bots use their powers.");
        assert!(race.cars.iter().all(|c| c.finish.is_some()), "All cars finish {}.", id.title());
        let order = race.order();
        assert!(order.windows(2).all(|w| race.cars[w[0]].finish <= race.cars[w[1]].finish));
        assert!(race.cars.iter().all(|c| c.position.is_finite() && c.height.is_finite()));
    });
}

/// Puts a second car 12 meters behind the first car, and uses the power of one of them.
fn duel(power: Power, user: usize) -> (Race, Vec<Event>) {
    let id = RaceId::new(0, 0);
    let mut race = Race::new(id, &[entry(CarKind::Classic, power, true), entry(CarKind::Classic, power, true)], 1);
    while race.phase == Phase::Lights {
        race.step();
    }
    let track = race.track.clone();
    for (car, along) in race.cars.iter_mut().zip([60.0, 48.0]) {
        (car.position, car.sample, car.along, car.progress, car.side) = (track.place(along, 0.0), track.index(along), along, along, 0.0);
        car.angle = track.sample(along).direction.to_angle();
        car.velocity = track.sample(along).direction * 20.0;
        car.height = race.land.height(car.position, 0.0);
        car.charge = 1.0;
    }
    race.set_input(user, Input { steer: 0.0, uses_power: true });
    let mut events = vec![];
    for _ in 0..240 {
        race.step();
        events.extend(race.take_events());
    }
    (race, events)
}

#[test]
fn each_power_hits_the_other_car() {
    for power in [Power::Ice, Power::Oil, Power::Trap] {
        let (_, events) = duel(power, 0);
        assert!(events.contains(&Event::Hit { car: 1, power }), "{power:?} hits the car behind: {events:?}");
    }
    for power in [Power::Balloon, Power::Lightning] {
        let (_, events) = duel(power, 1);
        assert!(events.contains(&Event::Hit { car: 0, power }), "{power:?} hits the car in front: {events:?}");
        assert!(!events.contains(&Event::Hit { car: 1, power }));
    }
}

#[test]
fn a_power_needs_time_to_recharge() {
    let (race, events) = duel(Power::Turbo, 0);
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Used { .. })).count(), 1);
    assert!(race.cars[0].charge < 0.5 && race.cars[0].progress > race.cars[1].progress + 14.0);
}

#[test]
fn a_car_that_leaves_the_road_comes_back() {
    let mut race = Race::new(RaceId::new(2, 0), &[entry(CarKind::Sport, Power::Oil, true)], 1);
    let mut rescues = 0;
    // The person holds one key during the complete race.
    race.set_input(0, Input { steer: 1.0, uses_power: false });
    for _ in 0..120 * 40 {
        race.step();
        rescues += race.take_events().iter().filter(|e| matches!(e, Event::Rescued { .. })).count();
        assert!(race.cars[0].side.abs() < race.track.half_width + 16.0);
    }
    assert!(rescues > 2);
}

#[test]
fn the_race_ends_when_a_person_stops() {
    let entries = [entry(CarKind::Classic, Power::Oil, true), entry(CarKind::Classic, Power::Oil, true)];
    let mut race = Race::new(RaceId::new(0, 0), &entries, 1);
    let mut bot = Bot::new(0.9, 1);
    while race.phase != Phase::Over && race.time < 200.0 {
        let input = bot.decide(0, &race);
        race.set_input(0, input);
        race.set_input(1, Input { steer: 1.0, uses_power: false });
        race.step();
    }
    assert_eq!(race.phase, Phase::Over);
    assert!(race.cars[0].finish.is_some() && race.cars[1].finish.is_none() && race.cars[0].place == 1);
}
