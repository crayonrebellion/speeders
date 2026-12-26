//! Calculates the time to beat for each race, and shows how bots with different skills do.
//!
//! Usage: `cargo run --release -p speeders-rules --example balance -- [folder for the maps]`
//! The program writes `crates/rules/src/targets.in`. With a folder, it also writes a page with all tracks.

use speeders_rules::*;
use std::fmt::Write;

fn drive(id: RaceId, skill: f32, power: Power) -> f32 {
    let mut race = Race::new(id, &[Entry { kind: CarKind::Classic, power, is_person: false }], 1);
    race.set_bot_skill(0, skill);
    while race.phase != Phase::Over && race.time < 400.0 {
        race.step();
    }
    race.cars[0].finish.unwrap_or(f32::INFINITY)
}

fn main() {
    let mut table = String::from("[\n");
    println!("race                      laps length  target | expert  0.9   0.7   0.5   0.3   0.1  turbo");
    for biome in 0..10 {
        table += "    [";
        for race in 0..5 {
            let id = RaceId::new(biome, race);
            let course = id.course();
            let expert = drive(id, 1.0, Power::Shield);
            let target = (expert * id.slack() * 2.0).round() / 2.0;
            write!(table, "{}{target:.1}", if race > 0 { ", " } else { "" }).unwrap();
            let others: Vec<String> = [0.9, 0.7, 0.5, 0.3, 0.1].iter().map(|s| drive(id, *s, Power::Shield)).map(|t| format!("{t:5.1}{}", if t <= target { ' ' } else { '-' })).collect();
            println!("{biome}.{race} {:<20} {}   {:5.0}   {target:5.1} | {expert:5.1} {} {:5.1}", id.title(), course.laps, course.length, others.concat(), drive(id, 1.0, Power::Turbo));
        }
        table += "],\n";
    }
    table += "]\n";
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/targets.in"), table).expect("The folder accepts files.");
    if let Some(folder) = std::env::args().nth(1) {
        std::fs::write(format!("{folder}/tracks.svg"), maps()).expect("The folder accepts files.");
    }
}

fn maps() -> String {
    let mut out = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1500 3000' style='background:#fff;font:14px sans-serif'>");
    for id in RaceId::all() {
        let track = Track::new(&id.course());
        let (low, high) = track.bounds();
        let center = (low + high) / 2.0;
        let corner = Vec2::new(id.race as f32 * 300.0 + 150.0, id.biome as f32 * 300.0 + 160.0);
        let scale = 1.05;
        let at = |p: Vec2| corner + (p - center) * scale;
        let points: String = track.samples.iter().map(|s| at(s.position)).map(|p| format!("{:.1},{:.1} ", p.x, p.y)).collect();
        write!(out, "<text x='{}' y='{}'>{}.{} {}</text><polygon points='{points}' fill='none' stroke='#555' stroke-width='{}'/>", corner.x - 140.0, corner.y - 138.0, id.biome, id.race, id.title(), track.half_width * 2.0 * scale).unwrap();
        for patch in &track.patches {
            let (p, color) = (at(patch.position), match patch.kind { PatchKind::Boost => "gold", PatchKind::Slow => "saddlebrown", PatchKind::Slip => "deepskyblue" });
            write!(out, "<circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='{color}'/>", p.x, p.y, patch.radius * scale).unwrap();
        }
        let (a, b) = (at(track.place(0.0, -track.half_width)), at(track.place(0.0, track.half_width)));
        write!(out, "<line x1='{:.1}' y1='{:.1}' x2='{:.1}' y2='{:.1}' stroke='red' stroke-width='4'/>", a.x, a.y, b.x, b.y).unwrap();
    }
    out + "</svg>"
}
