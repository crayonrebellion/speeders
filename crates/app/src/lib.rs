//! The game for macOS, Windows, and Linux.

pub mod camera;
pub mod effects;
pub mod garage;
pub mod icons;
pub mod look;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod palette;
pub mod renderer;
pub mod screen;
pub mod session;
pub mod settings;
pub mod shapes;
pub mod ui;
pub mod update;
pub mod window;

/// The name of the game. Change it here, and the window and the menus change too.
pub const NAME: &str = "Speeders";
