//! Draws the icon of the game with the cars and the land of the game.
//!
//! Usage: `cargo run -p speeders --example icon`
//! It writes `crates/app/assets/icon.png` and `crates/app/assets/icon.ico`. Run it again after a change of the cars.

use glam::{Vec3, vec3};
use image::imageops::{FilterType, resize};
use image::{ImageFormat, RgbaImage};
use speeders::camera::Camera;
use speeders::effects::place;
use speeders::garage::{Pattern, Ride, Topper};
use speeders::screen::{Interface, Screen};
use speeders::session::Session;
use speeders::settings::{Role, Store};
use speeders_audio::Audio;
use speeders_rules::{Bot, CarKind, Power, RaceId, TICK};
use std::io::Cursor;
use std::path::Path;

/// The icon has this size. The picture in it is smaller, as Apple recommends.
const SIZE: u32 = 1024;
const INNER: u32 = 824;
const CORNER: f32 = 185.0;

fn main() {
    let (mut screen, _) = Screen::without_window().expect("The computer has a graphics device.");
    let mut session = Session::new(Store::default(), Audio::silent());
    for (i, player) in session.settings.players.iter_mut().enumerate() {
        player.role = if i == 0 { Role::Person } else { Role::Off };
    }
    session.settings.players[0].ride = Ride { kind: CarKind::Classic, color: 0, accent: 11, pattern: Pattern::Stripes, topper: Topper::Nothing, power: Power::Turbo };
    session.id = RaceId::new(0, 0);
    session.start_race();
    let mut bot = Bot::new(0.9, 1);
    for _ in 0..(9.0 / TICK) as usize {
        let input = bot.decide(0, &session.race);
        let keys = session.settings.players[0].keys.clone();
        for (key, is_down) in keys.into_iter().zip([input.steer < 0.0, input.steer > 0.0, false]) {
            if is_down {
                session.key_down(key, false);
            } else {
                session.key_up(key.code);
            }
        }
        session.advance(TICK);
    }

    // The camera is in front of the car, on its left side.
    let car = &session.race.cars[0];
    let center = place(car) + Vec3::Y * 0.75;
    let angle = car.angle - 0.62;
    let eye = center + vec3(angle.cos(), 0.0, angle.sin()) * 8.6 + Vec3::Y * 2.5;
    session.cameras[0].1.camera = Camera { eye, target: center, angle: 0.44, wide: 0.0 };

    // A large picture that becomes smaller has smooth edges.
    let empty = Interface { shapes: vec![], textures: Default::default(), points: 1.0 };
    let picture = screen.capture(&session, empty, (INNER * 2, INNER * 2)).expect("The device draws a picture.");
    let picture = resize(&picture, INNER, INNER, FilterType::Triangle);
    let border = (SIZE - INNER) / 2;
    let icon = RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let (Some(u), Some(v)) = (x.checked_sub(border), y.checked_sub(border)) else { return image::Rgba([0; 4]) };
        if u >= INNER || v >= INNER {
            return image::Rgba([0; 4]);
        }
        let half = INNER as f32 / 2.0;
        let out = |p: u32| ((p as f32 + 0.5 - half).abs() - half + CORNER).max(0.0);
        let cover = (CORNER - out(u).hypot(out(v)) + 0.5).clamp(0.0, 1.0);
        let mut pixel = *picture.get_pixel(u, v);
        pixel[3] = (cover * 255.0).round() as u8;
        pixel
    });
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    std::fs::create_dir_all(&folder).expect("The folder can exist.");
    icon.save(folder.join("icon.png")).expect("The folder accepts files.");
    // Windows and Linux do not use the empty border of a Mac icon.
    let full = image::imageops::crop_imm(&icon, border, border, INNER, INNER).to_image();
    std::fs::write(folder.join("icon.ico"), ico(&full)).expect("The folder accepts files.");
    resize(&full, 256, 256, FilterType::Lanczos3).save(folder.join("window.png")).expect("The folder accepts files.");
    println!("Wrote the icons to {}", folder.display());
}

/// An icon file of Windows contains one PNG picture for each size.
fn ico(picture: &RgbaImage) -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let pictures = sizes.map(|size| {
        let mut bytes = Cursor::new(vec![]);
        resize(picture, size, size, FilterType::Lanczos3).write_to(&mut bytes, ImageFormat::Png).expect("The memory accepts a picture.");
        bytes.into_inner()
    });
    let mut file = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len();
    for (size, picture) in sizes.iter().zip(&pictures) {
        // The value 0 means 256.
        file.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        file.extend((picture.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += picture.len();
    }
    pictures.iter().for_each(|picture| file.extend(picture));
    file
}
