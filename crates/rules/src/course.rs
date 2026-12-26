//! The ten biomes and their fifty races.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Biome {
    Meadow,
    Beach,
    Autumn,
    Desert,
    Candy,
    Jungle,
    Snow,
    City,
    Volcano,
    Moon,
}

/// A place on the road that changes a car.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatchKind {
    /// Arrows that make the car faster.
    Boost,
    /// Mud, wet sand, or lava that makes the car slower.
    Slow,
    /// Ice or syrup that makes the car slide.
    Slip,
}

/// The values that are the same for all races of one biome.
struct Facts {
    title: &'static str,
    detail: &'static str,
    races: [&'static str; 5],
    top_speed: f32,
    grip: f32,
    gravity: f32,
    hills: f32,
    hazard: PatchKind,
}

const FACTS: [Facts; 10] = [
    Facts {
        title: "Green Meadow",
        detail: "Wide roads and soft hills. This is a good place to learn how to drive.",
        races: ["Daisy Loop", "Duck Pond", "Windmill Way", "Cow Crossing", "Picnic Run"],
        top_speed: 27.0, grip: 5.2, gravity: 24.0, hills: 1.6, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Sunny Beach",
        detail: "The road goes along the sea. Wet sand on the road makes your car slower.",
        races: ["Sandcastle", "Shell Shore", "Crab Corner", "Surf Street", "Lighthouse"],
        top_speed: 28.5, grip: 5.0, gravity: 24.0, hills: 1.0, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Autumn Woods",
        detail: "The hills are bigger and the trees are close. Look out for the mud.",
        races: ["Acorn Alley", "Red Leaf Road", "Owl Hollow", "Pumpkin Patch", "Foxtail Hill"],
        top_speed: 29.5, grip: 4.9, gravity: 24.0, hills: 3.2, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Dusty Desert",
        detail: "Long, fast roads with sharp turns between the rocks.",
        races: ["Cactus Cut", "Lizard Lane", "Red Rock Run", "Dry River", "Scorpion Tail"],
        top_speed: 31.0, grip: 4.7, gravity: 24.0, hills: 4.0, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Candy Hills",
        detail: "There are many boost arrows here. The spilled syrup makes your car slide.",
        races: ["Lollipop Lane", "Gumdrop Bend", "Syrup Slide", "Candy Cane Curl", "Cake Top"],
        top_speed: 31.5, grip: 4.7, gravity: 24.0, hills: 4.4, hazard: PatchKind::Slip,
    },
    Facts {
        title: "Wild Jungle",
        detail: "The road is narrow, it turns a lot, and deep mud covers parts of it.",
        races: ["Monkey Mile", "Vine Twist", "Parrot Pass", "Lost Temple", "Tiger Track"],
        top_speed: 32.0, grip: 4.5, gravity: 24.0, hills: 3.6, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Snowy Peaks",
        detail: "Snow makes the road slippery, so start each turn early.",
        races: ["Snowman Street", "Icicle Way", "Penguin Path", "Frozen Lake", "Avalanche"],
        top_speed: 32.0, grip: 3.7, gravity: 24.0, hills: 4.6, hazard: PatchKind::Slip,
    },
    Facts {
        title: "Neon City",
        detail: "It is night, so your headlights show the way. The streets are fast.",
        races: ["Taxi Turn", "Subway Swerve", "Bright Lights", "Rooftop Rush", "Midnight Mile"],
        top_speed: 34.5, grip: 4.7, gravity: 24.0, hills: 0.8, hazard: PatchKind::Slip,
    },
    Facts {
        title: "Fire Volcano",
        detail: "Steep hills and sharp turns. Hot lava on the road slows you down a lot.",
        races: ["Ash Avenue", "Ember Edge", "Magma Mile", "Smoke Stack", "Crater Rim"],
        top_speed: 34.5, grip: 4.5, gravity: 24.0, hills: 5.2, hazard: PatchKind::Slow,
    },
    Facts {
        title: "Moon Base",
        detail: "Your car is light on the Moon, so it flies over the hills. This is the last biome.",
        races: ["First Step", "Crater Hop", "Dark Side", "Rover Road", "Earthrise"],
        top_speed: 35.5, grip: 4.1, gravity: 9.0, hills: 5.0, hazard: PatchKind::Slip,
    },
];

impl Biome {
    pub const ALL: [Biome; 10] =
        [Biome::Meadow, Biome::Beach, Biome::Autumn, Biome::Desert, Biome::Candy, Biome::Jungle, Biome::Snow, Biome::City, Biome::Volcano, Biome::Moon];

    fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }

    pub fn title(self) -> &'static str {
        self.facts().title
    }

    pub fn detail(self) -> &'static str {
        self.facts().detail
    }

    /// The height of the sea or of the lava lake. The road is always above it.
    pub fn water(self) -> Option<f32> {
        match self {
            Biome::Meadow => Some(-2.2),
            Biome::Beach | Biome::Jungle | Biome::Volcano => Some(0.0),
            _ => None,
        }
    }
}

/// The number of a biome and of a race in it. Both start at 0.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct RaceId {
    pub biome: usize,
    pub race: usize,
}

/// All values that make one race.
#[derive(Clone, Debug)]
pub struct Course {
    pub id: RaceId,
    pub biome: Biome,
    pub laps: usize,
    /// The length of one lap in meters.
    pub length: f32,
    /// The distance from the center of the road to its edge.
    pub half_width: f32,
    /// The smallest radius of a turn.
    pub radius: f32,
    /// The number of points that make the shape, and the depth of the bends between them.
    pub corners: usize,
    pub twist: f32,
    pub top_speed: f32,
    pub grip: f32,
    pub gravity: f32,
    pub hills: f32,
    pub boosts: usize,
    pub hazards: usize,
    pub hazard: PatchKind,
    pub seed: u64,
}

/// The times to beat, in seconds. The program `cargo run -p speeders-rules --example balance` calculates them.
pub const TARGETS: [[f32; 5]; 10] = include!("targets.in");

impl RaceId {
    pub const COUNT: usize = 50;

    pub fn new(biome: usize, race: usize) -> Self {
        Self { biome, race }
    }

    pub fn all() -> impl Iterator<Item = RaceId> {
        (0..Self::COUNT).map(|i| RaceId::new(i / 5, i % 5))
    }

    pub fn index(self) -> usize {
        self.biome * 5 + self.race
    }

    pub fn biome(self) -> Biome {
        Biome::ALL[self.biome]
    }

    pub fn title(self) -> &'static str {
        self.biome().facts().races[self.race]
    }

    /// One person must finish the race in this time.
    pub fn target(self) -> f32 {
        TARGETS[self.biome][self.race]
    }

    /// The time to beat, as a multiple of the time of a very good driver. A larger number makes the race easier.
    pub fn slack(self) -> f32 {
        // The first race of a new biome is a little easier than the last race of the biome before it.
        let step = self.biome as f32 + self.race as f32 * 0.24;
        1.09 + 0.24 * (1.0 - step / 9.96).powf(1.35)
    }

    /// The skill of the bots in this race, from 0 to 1.
    pub fn bot_skill(self) -> f32 {
        0.2 + 0.75 * (self.index() as f32 / 49.0).powf(0.8)
    }

    pub fn course(self) -> Course {
        let (biome, race) = (self.biome(), self.race as f32);
        let facts = biome.facts();
        let hard = self.biome as f32 / 9.0 + race * 0.028;
        let boosts = match biome {
            Biome::Candy => 4 + self.race / 2,
            Biome::City | Biome::Moon => 3,
            _ => 1 + self.race / 2,
        };
        let hazards = if self.biome == 0 { self.race.saturating_sub(1) } else { 1 + self.race / 2 + self.race % 2 + self.biome / 3 };
        Course {
            id: self,
            biome,
            laps: if self.index() < 3 { 2 } else { 3 },
            length: 430.0 + 190.0 * hard + 26.0 * race,
            half_width: 8.6 - 2.3 * hard,
            radius: 30.0 - 14.0 * hard.min(1.0),
            corners: 6 + (hard * 5.0) as usize + self.race / 2,
            twist: 0.22 + 0.36 * hard.min(1.0) + 0.025 * race,
            top_speed: facts.top_speed + race * 0.2,
            grip: facts.grip,
            gravity: facts.gravity,
            hills: facts.hills,
            boosts,
            hazards,
            hazard: facts.hazard,
            seed: self.index() as u64 * 7919 + 17,
        }
    }
}
