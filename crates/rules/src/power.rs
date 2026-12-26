use serde::{Deserialize, Serialize};

/// The special power that a player selects for the car.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Power {
    Ice,
    Oil,
    Trap,
    Smoke,
    Balloon,
    Lightning,
    Turbo,
    Shield,
}

impl Power {
    pub const ALL: [Power; 8] = [Power::Ice, Power::Oil, Power::Trap, Power::Smoke, Power::Balloon, Power::Lightning, Power::Turbo, Power::Shield];

    pub fn title(self) -> &'static str {
        ["Ice", "Oil Spill", "Trap", "Smoke", "Water Balloon", "Lightning", "Turbo", "Shield"][self as usize]
    }

    pub fn detail(self) -> &'static str {
        match self {
            Power::Ice => "Leaves a long sheet of ice behind you. Cars slide on it.",
            Power::Oil => "Leaves a pool of oil behind you. A car that touches it spins.",
            Power::Trap => "Leaves a trap behind you. It holds a car for a moment.",
            Power::Smoke => "Leaves a thick cloud, so the cars behind you cannot see.",
            Power::Balloon => "Throws a water balloon at the car in front of you.",
            Power::Lightning => "Makes all cars in front of you slow for a moment.",
            Power::Turbo => "Makes your car very fast for a moment.",
            Power::Shield => "Protects you from all powers, and pushes other cars away.",
        }
    }

    /// The time in seconds until the player can use the power again.
    pub fn recharge(self) -> f32 {
        match self {
            Power::Ice | Power::Oil => 9.0,
            Power::Trap | Power::Smoke | Power::Balloon => 10.0,
            Power::Turbo | Power::Shield => 11.0,
            Power::Lightning => 13.0,
        }
    }

    /// The car leaves the power on the road behind it.
    pub fn is_dropped(self) -> bool {
        matches!(self, Power::Ice | Power::Oil | Power::Trap | Power::Smoke)
    }
}
