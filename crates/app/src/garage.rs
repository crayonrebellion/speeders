//! The look of a car that a player makes in the garage.

use crate::shapes::{Rgb, hex};
use serde::{Deserialize, Serialize};
use speeders_rules::{CarKind, Power};

/// The colors for the paint and for the pattern.
pub const COLORS: [(&str, Rgb); 14] = [
    ("Red", hex(0xE5343D)),
    ("Orange", hex(0xFF7A1A)),
    ("Yellow", hex(0xFFC91F)),
    ("Lime", hex(0x9BD62E)),
    ("Green", hex(0x1FA35A)),
    ("Mint", hex(0x3FD9BE)),
    ("Sky", hex(0x3DB4F5)),
    ("Blue", hex(0x2A5BE0)),
    ("Purple", hex(0x8447E0)),
    ("Pink", hex(0xFF6FAE)),
    ("Brown", hex(0x8A5A3B)),
    ("White", hex(0xF5F5F2)),
    ("Gray", hex(0x8C96A3)),
    ("Black", hex(0x23262D)),
];

/// The number of each pattern is also its number in the shader.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pattern {
    Plain,
    Stripes,
    TwoTone,
    Flames,
    Dots,
    Checks,
    Zebra,
    Stars,
}

impl Pattern {
    pub const ALL: [Pattern; 8] = [Pattern::Plain, Pattern::Stripes, Pattern::TwoTone, Pattern::Flames, Pattern::Dots, Pattern::Checks, Pattern::Zebra, Pattern::Stars];

    pub fn title(self) -> &'static str {
        ["Plain", "Stripes", "Two Colors", "Flames", "Dots", "Checks", "Zebra", "Stars"][self as usize]
    }
}

/// The thing on the roof.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Topper {
    Nothing,
    Flag,
    Crown,
    Horns,
    Duck,
    Propeller,
    Ears,
    Rocket,
}

impl Topper {
    pub const ALL: [Topper; 8] = [Topper::Nothing, Topper::Flag, Topper::Crown, Topper::Horns, Topper::Duck, Topper::Propeller, Topper::Ears, Topper::Rocket];

    pub fn title(self) -> &'static str {
        ["Nothing", "Flag", "Crown", "Horns", "Duck", "Propeller", "Cat Ears", "Rocket"][self as usize]
    }
}

/// All choices of one player.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Ride {
    pub kind: CarKind,
    /// The numbers of the two colors in [`COLORS`].
    pub color: usize,
    pub accent: usize,
    pub pattern: Pattern,
    pub topper: Topper,
    pub power: Power,
}

impl Ride {
    pub fn rgb(&self) -> Rgb {
        COLORS[self.color % COLORS.len()].1
    }

    pub fn accent_rgb(&self) -> Rgb {
        COLORS[self.accent % COLORS.len()].1
    }

    /// The first cars of the six players.
    pub fn first(player: usize) -> Self {
        let ride = |kind, color, accent, pattern, topper, power| Self { kind, color, accent, pattern, topper, power };
        match player {
            0 => ride(CarKind::Classic, 0, 11, Pattern::Stripes, Topper::Nothing, Power::Oil),
            1 => ride(CarKind::Sport, 6, 7, Pattern::TwoTone, Topper::Flag, Power::Ice),
            2 => ride(CarKind::Buggy, 2, 13, Pattern::Dots, Topper::Duck, Power::Balloon),
            3 => ride(CarKind::Pickup, 4, 3, Pattern::Checks, Topper::Horns, Power::Trap),
            4 => ride(CarKind::Formula, 8, 9, Pattern::Stars, Topper::Nothing, Power::Turbo),
            _ => ride(CarKind::HotRod, 1, 2, Pattern::Flames, Topper::Crown, Power::Lightning),
        }
    }
}
