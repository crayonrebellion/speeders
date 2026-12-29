# Speeders

A family car race for up to 6 people on one keyboard. It is a desktop app in Rust with wgpu, winit, egui, and cpal. All tracks, shapes, sounds, and songs come from code. The only asset files are the fonts and the icons, and the game draws its own icons.

## Parts

- `crates/rules`: the complete race without pictures and sound. It runs at 120 steps in one second.
  - `course.rs` has the 10 biomes and the difficulty. `targets.in` has the 50 times to beat.
  - `track.rs` and `land.rs` make the road and the land. `race.rs` has the powers and the events. `bot.rs` drives.
  - `progress.rs` has the rule that opens a biome.
- `crates/audio`: the sounds, the engines, and the four songs.
- `crates/app`: the window, the menus, and the 3D pictures.
  - `session.rs` is the state of the game: screens, keys, and events. It does not draw.
  - `ui.rs` draws the menus and the signs in the race. The design size is 1280 x 860, and all sizes multiply by `k`.
  - `renderer.rs` and `world.wgsl` draw the 3D pictures. `shapes.rs` makes the cars and the scenery. `palette.rs` has the colors of each biome.
- `docs`: the guide for the players. Page 6 explains the build and the release. Change the guide together with the game.
- `packaging`: the files for the players. `game.sh` has the name of the game, and all other scripts read it. `macos/build.sh` makes the Mac app. `build.sh` makes the programs for Windows and Linux in a container.
- `scripts`: `setup-git.sh` selects the GitHub account, and `set-secrets.sh` stores the secrets for a release.

## Commands

```bash
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p speeders --example snapshots -- <folder> [part of a name]
cargo run -p speeders --example snapshots -- <folder> speed
cargo run --release -p speeders-rules --example balance -- [folder]
cargo run -p speeders --example icon
python3 packaging/licenses.py
packaging/macos/build.sh [--notarize | --test]
packaging/build.sh [windows] [linux]
packaging/test.sh [macos] [linux] [windows]
```

- `snapshots` clicks through the game without a window and writes an image of each screen. Look at the images after each change of the menus or the pictures.
- `speed` measures the time of a picture with six views, and the time in a full screen.
- `balance` races bots on all tracks and writes `targets.in` again. Run it after each change of the cars, the tracks, or the powers. Then run the tests.
- `icon` draws the icons in `crates/app/assets` again. Run it after a change of the cars.
- `clippy` must report nothing. `packaging/test.sh` stops at each warning.
- `licenses.py` writes the licenses page again. Run it after each change of `Cargo.lock`. The game has the MIT license. Each new library needs a license from the list `allowed` in this script.
- The two `build.sh` scripts write to `dist/`, and git ignores this folder.
- `packaging/test.sh` runs all tests on this Mac for macOS, Linux, and Windows. Linux uses a container, and Windows uses Wine in a container. Both run only ARM programs, because the processor of the Mac is ARM too. The results are in `packaging/out/tests`. Run it before each release.
- `packaging/build.sh` makes Intel and ARM files for Windows and Linux. No test runs the Intel files. Wine is not the real Windows. It does not test the graphics or the sound output there.
- `.github/workflows/release.yml` makes the files on GitHub. It starts only by hand or with a tag, because the minutes on GitHub cost money. Do not add tests or other automatic starts to GitHub. The user runs `scripts/set-secrets.sh` to store the secrets.

## Keep the three games equal

Glimmerdeep, Loose Threads, and Speeders have the same folders, scripts, and documents. Only the things that belong to one game can be different. When you change one of these files, make the same change in the other two games:

- `.dockerignore`, `.gitattributes`, `.gitignore`, and `.github/workflows/release.yml`
- `packaging/Dockerfile`, `packaging/build.sh`, `packaging/test.sh`, and `packaging/licenses.py`
- `packaging/macos/build.sh`, and `packaging/macos/check-app.sh`
- `packaging/windows/Dockerfile`, `packaging/windows/run-tests.sh`, and `packaging/windows/collect-tests.py`
- `scripts/setup-git.sh` and `scripts/set-secrets.sh`

These files must be identical. The files `README.md`, `CLAUDE.md`, `CHANGELOG.md`, and the page about the build have the same sections in the same order.

Update the libraries of the three games at the same time, for example before a release. Run `cargo update`, `python3 packaging/licenses.py`, and `packaging/test.sh` in each game. Keep the versions of `wgpu`, `winit`, and `egui` in agreement, because a new `egui` usually needs a specific `wgpu`.

## GitHub

- The repository belongs to the GitHub account `vucetica`. The active `gh` account can be a different one, so put the token before each command: `GH_TOKEN=$(gh auth token --user vucetica) gh pr list`.
- Run `./scripts/setup-git.sh` one time after a clone. It selects the author of the commits and the account for `git push`.
- All changes go to `main` through a pull request.
- Do not write a secret, a `.p8` file, or a `.p12` file to the repository.

## How to make a release

Make a release only when the user asks for it. GitHub Actions costs money, so all tests run on this Mac, and GitHub only builds the files.

1. Go to the latest `main`. The folder must have no other changes.
2. Select the new version. New features increase the minor number: `1.0.0` to `1.1.0`. Corrections increase the patch number: `1.1.0` to `1.1.1`. If the present version has no tag, use it. Ask the user if the choice is not clear.
3. Change `version` in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`. In `CHANGELOG.md`, move the entries below `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD`.
4. Run `packaging/test.sh`. It tests the game on macOS, Linux, and Windows. Start it in the background, because it needs some minutes, and more than an hour if the container has no saved results. All three systems must pass. If a test fails, correct the problem and run the script again. Do not make a release with a failed test.
5. Open a pull request, and ask the user to merge it. Then run `git switch main` and `git pull --ff-only`.
6. If `main` has other new changes now, run `packaging/test.sh` again. The tests must see the same code as the release.
7. Start the release on GitHub. The workflow makes the tag, the five files, and the release:

   ```bash
   GH_TOKEN=$(gh auth token --user vucetica) gh workflow run release.yml --repo vucetica/speeders -f release=true
   ```

8. Wait for the run in the background with `gh run watch <id> --interval 60 --exit-status`.
9. Run `gh release view vX.Y.Z --repo vucetica/speeders` with the number of the new version. The release must have five files: one for macOS, two for Windows, and two for Linux.
10. Give the user the link to the release. If the name of the Mac file contains `test`, tell the user that the secrets of Apple are missing.

Do not move or use a tag again. If a release has a defect, make a new release with a higher patch number.

## Conventions

- Map: x goes right and y goes down. In 3D, a point is `vec3(map.x, height, map.y)`. A car looks along +x.
- A material number in `shapes.rs` must be equal to the number in `world.wgsl`.
- `Race::new` makes the same race from the same seed. Do not use the time or another source of random numbers in the rules.
- Only persons can beat a time or win for the family. A bot in the first place takes the win.
- Settings and records on the computers of the players must stay readable. Give each new field a default.
- The numbers of the powers in the guide come from `power.rs` and `race.rs`.
- The game must not use private functions of macOS. Two empty functions at the end of `mac.rs` replace the private functions of `winit`. `packaging/macos/check-app.sh` looks for others.
- `README.md` is short. Put the details in `docs`.
- Do not run `cargo fmt`. The code has longer lines, and the command changes almost all files.
- Write all texts and comments in short, simple sentences. Do not use em dashes.
