//! The colors, the fonts, and the sizes of the menus. The menus look like road signs and license plates.

use crate::shapes::{Rgb, hex};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

/// Asphalt.
pub const INK: Rgb = hex(0x1E2126);
pub const WHITE: Rgb = hex(0xFBFAF5);
pub const YELLOW: Rgb = hex(0xFFC91F);
pub const GREEN: Rgb = hex(0x0F7A4C);
pub const RED: Rgb = hex(0xD8343C);
pub const SOFT: Rgb = hex(0x6B7078);
pub const BLACK: Rgb = [0.0; 3];

/// Makes a color of the interface. The opacity goes from 0 to 1.
pub fn paint(rgb: Rgb, opacity: f32) -> Color32 {
    let [r, g, b] = rgb.map(|x| (x * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A color between two colors.
pub fn blend(from: Rgb, to: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part)
}

/// Selects dark or white letters for a background.
pub fn letters(background: Rgb) -> Rgb {
    let [r, g, b] = background;
    if r * 0.3 + g * 0.59 + b * 0.11 > 0.6 { INK } else { WHITE }
}

const SLAB: &[u8] = include_bytes!("../fonts/Rokkitt-ExtraBold.ttf");
const MEDIUM: &[u8] = include_bytes!("../fonts/NunitoSans-Medium.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/NunitoSans-Bold.ttf");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    Body,
    Heavy,
    /// The font of the title, the names, and the large words.
    Slab,
}

impl Type {
    /// The letters of the slab font are small in their square, so this font needs a larger size.
    pub fn font(self, size: f32) -> FontId {
        match self {
            Type::Body => FontId::new(size, FontFamily::Proportional),
            Type::Heavy => FontId::new(size, FontFamily::Name("heavy".into())),
            Type::Slab => FontId::new(size * 1.17, FontFamily::Name("slab".into())),
        }
    }

    /// The height of a capital letter, as a part of the font size.
    pub fn capital(self) -> f32 {
        if self == Type::Slab { 0.583 } else { 0.705 }
    }
}

pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    for (name, data) in [("slab", SLAB), ("medium", MEDIUM), ("bold", BOLD)] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let mut add = |family: FontFamily, names: &[&str]| fonts.families.insert(family, names.iter().map(|n| (*n).into()).collect());
    add(FontFamily::Proportional, &["medium"]);
    add(FontFamily::Monospace, &["medium"]);
    add(FontFamily::Name("heavy".into()), &["bold"]);
    // The slab font has only Latin letters. The other font has more alphabets.
    add(FontFamily::Name("slab".into()), &["slab", "bold"]);
    fonts
}

/// The menus have one design size of 1280 x 860 points. All text and spaces grow or shrink with the window.
pub fn scale(width: f32, height: f32) -> f32 {
    (width / 1280.0).min(height / 860.0).clamp(0.6, 2.5)
}

/// The parts of the screen for the players, and one part that remains for the map. All values go from 0 to 1.
pub fn split(count: usize) -> (Vec<[f32; 4]>, Option<[f32; 4]>) {
    let (columns, rows) = match count {
        0 | 1 => (1, 1),
        2 => (2, 1),
        3 | 4 => (2, 2),
        _ => (3, 2),
    };
    let cell = |i: usize| [(i % columns) as f32 / columns as f32, (i / columns) as f32 / rows as f32, 1.0 / columns as f32, 1.0 / rows as f32];
    let count = count.max(1);
    ((0..count).map(cell).collect(), (count < columns * rows).then(|| cell(count)))
}

pub fn clock(time: f32) -> String {
    let tenths = (time.max(0.0) * 10.0).floor() as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

pub fn ordinal(place: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th", "6th"][(place - 1).min(5)]
}
