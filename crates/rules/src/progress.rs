//! The progress of the family through the biomes.

use crate::{Biome, RaceId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The best time of a race, and the person who drove it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Record {
    pub time: f32,
    pub name: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BiomeProgress {
    /// The races in which a person beat the time.
    pub passed: [bool; 5],
    pub records: [Option<Record>; 5],
    /// The players who won at least one race in this biome.
    pub winners: BTreeSet<usize>,
    pub is_done: bool,
}

/// One person or bot at the end of a race. The first in a list has the first place.
#[derive(Clone, PartialEq, Debug)]
pub struct Result {
    pub player: usize,
    pub name: String,
    pub is_person: bool,
    /// `None` when the driver did not finish.
    pub time: Option<f32>,
}

/// What a race changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pass {
    pub beat_time: bool,
    pub is_record: bool,
    /// The race opened the next biome.
    pub opened: bool,
    /// The next biome is open because each racer has a win, and not because of the times.
    pub by_wins: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub biomes: [BiomeProgress; 10],
}

impl Progress {
    /// The number of the last open biome.
    pub fn last_open(&self) -> usize {
        self.biomes.iter().take_while(|b| b.is_done).count().min(Biome::ALL.len() - 1)
    }

    pub fn is_complete(&self) -> bool {
        self.biomes.iter().all(|b| b.is_done)
    }

    /// The first race of a biome that nobody passed. After that, all races are open.
    pub fn next_race(&self, biome: usize) -> usize {
        self.biomes[biome].passed.iter().position(|p| !p).unwrap_or(0)
    }

    /// The races of a biome open one after the other. A complete biome has only open races.
    pub fn is_open(&self, id: RaceId) -> bool {
        let biome = &self.biomes[id.biome];
        id.biome <= self.last_open() && (biome.is_done || biome.passed[..id.race].iter().all(|p| *p))
    }

    /// Adds the results of a race. There are two ways to the next biome:
    /// a person beats the time in each of the five races, or each person of the race has a win in this biome.
    pub fn add(&mut self, id: RaceId, results: &[Result]) -> Pass {
        let biome = &mut self.biomes[id.biome];
        let persons = || results.iter().filter(|r| r.is_person);
        let mut pass = Pass::default();
        if let Some((best, time)) = persons().find_map(|r| Some((r, r.time?))) {
            pass.beat_time = time <= id.target();
            pass.is_record = biome.records[id.race].as_ref().is_none_or(|old| time < old.time);
            if pass.is_record {
                biome.records[id.race] = Some(Record { time, name: best.name.clone() });
            }
        }
        biome.passed[id.race] |= pass.beat_time;
        // A win against nobody has no value, and a bot in the first place takes the win.
        if let Some(first) = results.first().filter(|r| r.is_person && r.time.is_some() && results.len() > 1) {
            biome.winners.insert(first.player);
        }
        let by_times = biome.passed.iter().all(|p| *p);
        // One person alone must beat the times.
        let by_wins = persons().count() > 1 && persons().all(|r| biome.winners.contains(&r.player));
        if !biome.is_done && (by_times || by_wins) {
            biome.is_done = true;
            (pass.opened, pass.by_wins) = (true, !by_times);
        }
        pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(player: usize, is_person: bool, time: f32) -> Result {
        Result { player, name: format!("P{player}"), is_person, time: Some(time) }
    }

    #[test]
    fn five_good_times_open_the_next_biome() {
        let mut progress = Progress::default();
        for race in 0..5 {
            let id = RaceId::new(0, race);
            assert!(progress.is_open(id) && !progress.is_open(RaceId::new(1, 0)));
            let slow = progress.add(id, &[result(0, true, id.target() + 1.0)]);
            assert!(!slow.beat_time && slow.is_record);
            let good = progress.add(id, &[result(0, true, id.target() - 1.0)]);
            assert!(good.beat_time && good.is_record && good.opened == (race == 4) && !good.by_wins);
        }
        assert_eq!(progress.last_open(), 1);
        assert!(progress.is_open(RaceId::new(1, 0)) && !progress.is_open(RaceId::new(1, 1)));
    }

    #[test]
    fn a_win_for_each_racer_opens_the_next_biome() {
        let (mut progress, id) = (Progress::default(), RaceId::new(0, 0));
        assert!(!progress.add(id, &[result(0, true, 900.0), result(1, true, 901.0)]).opened);
        // A bot in the first place takes the win.
        assert!(!progress.add(id, &[result(2, false, 899.0), result(1, true, 900.0), result(0, true, 902.0)]).opened);
        let last = progress.add(id, &[result(1, true, 900.0), result(0, true, 901.0)]);
        assert!(last.opened && last.by_wins && !last.beat_time);
        // All races of a complete biome are open.
        assert!(progress.is_open(RaceId::new(0, 4)) && progress.is_open(RaceId::new(1, 0)));
    }

    #[test]
    fn one_person_alone_needs_the_times() {
        let mut progress = Progress::default();
        assert!(!progress.add(RaceId::new(0, 0), &[result(0, true, 900.0), result(1, false, 901.0)]).opened);
        assert!(!progress.add(RaceId::new(0, 0), &[result(0, true, 900.0)]).opened);
    }
}
