# Speeders

A family car race for up to 6 people on one keyboard. It is a desktop app in Rust with wgpu, winit, egui, and cpal. All tracks, shapes, sounds, and songs come from code. The only asset files are the fonts.

## Parts

- `crates/rules`: the complete race without pictures and sound. It runs at 120 steps in one second.
  - `course.rs` has the 10 biomes and the difficulty. `targets.in` has the 50 times to beat.
  - `track.rs` and `land.rs` make the road and the land. `race.rs` has the powers and the events. `bot.rs` drives.
  - `progress.rs` has the rule that opens a biome.
- `crates/audio`: the sounds, the engines, and the four songs.
- `app`: the window, the menus, and the 3D pictures.
  - `session.rs` is the state of the game: screens, keys, and events. It does not draw.
  - `ui.rs` draws the menus and the signs in the race. The design size is 1280 x 860, and all sizes multiply by `k`.
  - `renderer.rs` and `world.wgsl` draw the 3D pictures. `shapes.rs` makes the cars and the scenery. `palette.rs` has the colors of each biome.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p speeders --example snapshots -- <folder> [part of a name]
cargo run -p speeders --example snapshots -- <folder> speed
cargo run --release -p speeders-rules --example balance -- [folder]
```

- `snapshots` clicks through the game without a window and writes an image of each screen. Look at the images after each change of the menus or the pictures.
- `speed` measures the time of a picture with six views.
- `balance` races bots on all tracks and writes `targets.in` again. Run it after each change of the cars, the tracks, or the powers. Then run the tests.

## Conventions

- Map: x goes right and y goes down. In 3D, a point is `vec3(map.x, height, map.y)`. A car looks along +x.
- A material number in `shapes.rs` must be equal to the number in `world.wgsl`.
- `Race::new` makes the same race from the same seed. Do not use the time or another source of random numbers in the rules.
- Only persons can beat a time or win for the family. A bot in the first place takes the win.
- Settings and records on the computers of the players must stay readable. Give each new field a default.
- Write all texts and comments in short, simple sentences.
