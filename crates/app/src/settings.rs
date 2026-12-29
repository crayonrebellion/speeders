//! The players, their cars, the progress, and the options. The game keeps them in one JSON file.

use crate::NAME;
use crate::garage::Ride;
use serde::{Deserialize, Serialize};
use speeders_rules::{CARS, Progress};
use std::fs;
use std::path::PathBuf;
use winit::keyboard::{Key as Meaning, KeyCode};

/// A key of the keyboard. The place of the key is important, and the label shows it to the player.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Key {
    pub code: KeyCode,
    pub label: String,
}

impl Key {
    pub fn new(code: KeyCode, meaning: &Meaning) -> Self {
        let is_mac = cfg!(target_os = "macos");
        let label = match (code, meaning) {
            (KeyCode::ArrowLeft, _) => "Left".into(),
            (KeyCode::ArrowRight, _) => "Right".into(),
            (KeyCode::ArrowUp, _) => "Up".into(),
            (KeyCode::ArrowDown, _) => "Down".into(),
            (KeyCode::ShiftLeft, _) => "L Shift".into(),
            (KeyCode::ShiftRight, _) => "R Shift".into(),
            (KeyCode::ControlLeft, _) => "L Ctrl".into(),
            (KeyCode::ControlRight, _) => "R Ctrl".into(),
            (KeyCode::AltLeft, _) => if is_mac { "L Option" } else { "L Alt" }.into(),
            (KeyCode::AltRight, _) => if is_mac { "R Option" } else { "R Alt" }.into(),
            (_, Meaning::Character(text)) if text.chars().all(|c| !c.is_control() && !c.is_whitespace()) => text.to_uppercase(),
            (other, _) => format!("{other:?}").trim_start_matches("Key").trim_start_matches("Digit").into(),
        };
        Self { code, label }
    }

    fn letter(code: KeyCode, label: &str) -> Self {
        Self { code, label: label.into() }
    }
}

/// The three keys of a player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Left,
    Right,
    Power,
}

impl Action {
    pub const ALL: [Action; 3] = [Action::Left, Action::Right, Action::Power];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    Off,
    Person,
    Bot,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Off, Role::Person, Role::Bot];

    pub fn title(self) -> &'static str {
        ["Off", "Race", "Bot"][self as usize]
    }
}

/// One player account.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Player {
    pub role: Role,
    pub name: String,
    /// The keys in the order of [`Action::ALL`].
    pub keys: [Key; 3],
    pub ride: Ride,
}

impl Player {
    pub const NAME_LIMIT: usize = 12;

    /// Removes line breaks and outer spaces, and limits the length. Returns `None` for an empty name.
    pub fn clean(text: &str) -> Option<String> {
        let line: String = text.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(Self::NAME_LIMIT).collect();
        Some(line.trim().to_string()).filter(|name| !name.is_empty())
    }

    pub fn key(&self, action: Action) -> &Key {
        &self.keys[action as usize]
    }
}

/// The size of the window in points, and its place on the screens in pixels.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub size: (f64, f64),
    pub corner: Option<(i32, i32)>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub players: [Player; CARS],
    pub progress: Progress,
    pub music_on: bool,
    pub sound_on: bool,
    pub window: Option<Place>,
    /// The players do not want this new version of the game.
    pub skipped_version: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        use KeyCode::*;
        // Each group of three keys is in a different part of the keyboard, so six people have space for their hands.
        let keys = [
            [(ArrowLeft, "Left"), (ArrowRight, "Right"), (ArrowUp, "Up")],
            [(KeyA, "A"), (KeyD, "D"), (KeyW, "W")],
            [(KeyJ, "J"), (KeyL, "L"), (KeyI, "I")],
            [(KeyV, "V"), (KeyN, "N"), (KeyG, "G")],
            [(Digit1, "1"), (Digit3, "3"), (Digit2, "2")],
            [(Digit8, "8"), (Digit0, "0"), (Digit9, "9")],
        ];
        let mut number = 0;
        Self {
            players: keys.map(|keys| {
                number += 1;
                let role = if number <= 2 { Role::Person } else { Role::Off };
                Player { role, name: format!("Player {number}"), keys: keys.map(|(code, label)| Key::letter(code, label)), ride: Ride::first(number - 1) }
            }),
            progress: Progress::default(),
            music_on: true,
            sound_on: true,
            window: None,
            skipped_version: None,
        }
    }
}

/// The file with the settings. The tests use a store without a file.
#[derive(Clone, Default, Debug)]
pub struct Store {
    pub file: Option<PathBuf>,
}

impl Store {
    pub fn usual() -> Self {
        Self { file: Some(folder().join("settings.json")) }
    }

    /// Reads the settings. The game keeps a damaged file under a different name, so the progress is not lost.
    pub fn load(&self) -> Settings {
        let Some(file) = &self.file else { return Settings::default() };
        let Ok(data) = fs::read(file) else { return Settings::default() };
        serde_json::from_slice(&data).unwrap_or_else(|_| {
            let _ = fs::rename(file, file.with_extension("damaged"));
            Settings::default()
        })
    }

    /// Writes the settings. A new file replaces the old file in one step, so a crash cannot damage the settings.
    pub fn save(&self, settings: &Settings) {
        let Some(file) = &self.file else { return };
        let draft = file.with_extension("new");
        let Ok(data) = serde_json::to_vec_pretty(settings) else { return };
        let _ = file.parent().map(fs::create_dir_all);
        if fs::write(&draft, data).is_ok() {
            let _ = fs::rename(draft, file);
        }
    }
}

/// The folder of the game for the present user. A version for development has a separate folder.
pub fn folder() -> PathBuf {
    let variable = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = variable("HOME").or_else(|| variable("USERPROFILE")).unwrap_or_else(|| ".".into());
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        variable("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"))
    } else {
        variable("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
    };
    base.join(if cfg!(debug_assertions) { format!("{NAME} Debug") } else { NAME.into() })
}
