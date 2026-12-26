use crate::{Power, Vec2, heading};
use serde::{Deserialize, Serialize};

/// The type of a car. The differences are small, so each type can win each race.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum CarKind {
    Classic,
    Sport,
    Formula,
    Buggy,
    Pickup,
    HotRod,
}

impl CarKind {
    pub const ALL: [CarKind; 6] = [CarKind::Classic, CarKind::Sport, CarKind::Formula, CarKind::Buggy, CarKind::Pickup, CarKind::HotRod];

    pub fn title(self) -> &'static str {
        ["Classic", "Sport", "Formula", "Buggy", "Pickup", "Hot Rod"][self as usize]
    }

    pub fn detail(self) -> &'static str {
        match self {
            CarKind::Classic => "Good at everything.",
            CarKind::Sport => "Holds the road well in the turns.",
            CarKind::Formula => "Has the highest speed, but the grass slows it a lot.",
            CarKind::Buggy => "Drives well on grass and sand.",
            CarKind::Pickup => "Heavy and strong. It pushes other cars away.",
            CarKind::HotRod => "Reaches its speed quickly after a stop.",
        }
    }

    /// Multiplies the top speed of the race.
    pub fn top_speed(self) -> f32 {
        [1.0, 0.997, 1.022, 0.993, 0.995, 0.992][self as usize]
    }

    pub fn acceleration(self) -> f32 {
        [14.0, 13.8, 13.0, 14.6, 13.6, 16.5][self as usize]
    }

    pub fn grip(self) -> f32 {
        [1.0, 1.06, 1.0, 0.98, 0.98, 0.97][self as usize]
    }

    /// The part of the top speed that remains beside the road.
    pub fn off_road(self) -> f32 {
        [0.58, 0.55, 0.5, 0.74, 0.66, 0.57][self as usize]
    }

    pub fn weight(self) -> f32 {
        [1.0, 1.0, 0.9, 0.9, 1.6, 1.05][self as usize]
    }

    /// The four values that the garage shows, from 0 to 1: speed, start, turns, and grass.
    pub fn stats(self) -> [f32; 4] {
        let part = |x: f32, low: f32, high: f32| 0.35 + 0.65 * (x - low) / (high - low);
        [part(self.top_speed(), 0.992, 1.022), part(self.acceleration(), 13.0, 16.5), part(self.grip(), 0.97, 1.06), part(self.off_road(), 0.5, 0.74)]
    }
}

/// The orders of a driver. The car always drives forward, so there is no gas key.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Input {
    /// -1 is left and 1 is right.
    pub steer: f32,
    pub uses_power: bool,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub kind: CarKind,
    pub power: Power,
    pub is_person: bool,
    pub input: Input,
    pub position: Vec2,
    pub height: f32,
    pub climb: f32,
    pub angle: f32,
    pub velocity: Vec2,
    pub steer: f32,
    /// The slope of the ground in the direction of the car, and to its right.
    pub slope: Vec2,
    pub is_flying: bool,
    pub is_off_road: bool,

    /// The number of the nearest sample of the track.
    pub sample: usize,
    pub along: f32,
    pub side: f32,
    /// The distance that the car drove since the start line. It is negative before the line.
    pub progress: f32,
    pub best_progress: f32,
    /// 1 is the first place.
    pub place: usize,
    pub finish: Option<f32>,

    /// The power is ready when this value is 1.
    pub charge: f32,
    // The remaining seconds of each effect.
    pub spin: f32,
    pub held: f32,
    pub slide: f32,
    pub shocked: f32,
    pub turbo: f32,
    pub boost: f32,
    pub shield: f32,
    /// No power can hit the car during this time.
    pub safe: f32,

    pub(crate) wrong_way: f32,
    pub(crate) stuck: f32,
}

impl Car {
    /// The length of a spin in seconds.
    pub const SPIN: f32 = 1.1;
    pub const HELD: f32 = 1.2;
    pub const RADIUS: f32 = 1.35;

    pub(crate) fn new(kind: CarKind, power: Power, is_person: bool) -> Self {
        Self {
            kind,
            power,
            is_person,
            input: Input::default(),
            position: Vec2::ZERO,
            height: 0.0,
            climb: 0.0,
            angle: 0.0,
            velocity: Vec2::ZERO,
            steer: 0.0,
            slope: Vec2::ZERO,
            is_flying: false,
            is_off_road: false,
            sample: 0,
            along: 0.0,
            side: 0.0,
            progress: 0.0,
            best_progress: 0.0,
            place: 1,
            finish: None,
            charge: 0.5,
            spin: 0.0,
            held: 0.0,
            slide: 0.0,
            shocked: 0.0,
            turbo: 0.0,
            boost: 0.0,
            shield: 0.0,
            safe: 0.0,
            wrong_way: 0.0,
            stuck: 0.0,
        }
    }

    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// The speed to the right side of the car.
    pub fn drift(&self) -> f32 {
        self.velocity.dot(heading(self.angle).perp())
    }

    pub fn is_protected(&self) -> bool {
        self.shield > 0.0 || self.safe > 0.0
    }

    /// The angle that the picture of the car adds during a spin.
    pub fn spin_angle(&self) -> f32 {
        let t = 1.0 - self.spin / Self::SPIN;
        if self.spin > 0.0 { std::f32::consts::TAU * 2.0 * (1.0 - (1.0 - t).powi(2)) } else { 0.0 }
    }

    pub fn lap(&self, length: f32) -> usize {
        (self.best_progress / length).max(0.0) as usize
    }
}
