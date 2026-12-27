# Speeders

Speeders is a car race for the whole family on one keyboard. Up to 6 people can race at the same time. Each person has a part of the screen and three keys.

## Build and play

Install Rust from <https://rustup.rs>. Then run this command in this folder:

```bash
cargo run --release
```

On Linux, install the package `libasound2-dev` (Debian, Ubuntu) or `alsa-lib-devel` (Fedora) first.

## Build the files for the players

Run these commands on a Mac with Apple silicon. They write the files to the folder `dist`. Git ignores this folder.

| Command | Result |
| --- | --- |
| `packaging/macos/build.sh` | The signed app for this Mac: `Speeders 0.1.app` |
| `packaging/macos/build.sh --notarize` | Apple also checks the app. The file `Speeders-0.1-macOS.zip` is for other Macs. |
| `packaging/build.sh` | `Speeders-0.1-Windows.zip` and `Speeders-0.1-Linux.tar.gz`. It needs Docker. |
| `packaging/build.sh windows` | Only the file for Windows. The word `linux` makes only the file for Linux. |
| `packaging/build.sh tests` | All tests on Linux. The results are in `packaging/out/tests`. |

The names contain the version from `Cargo.toml`. The option `--notarize` uses the saved sign-in for `notarytool` with the name `glimmerdeep`.

| System | What a computer needs |
| --- | --- |
| macOS | Version 12 or later, Apple silicon |
| Windows | Version 10 or later, 64-bit, DirectX 12 or Vulkan |
| Linux | 64-bit Intel or AMD processor, glibc 2.35 or later, X11 or Wayland, ALSA, Vulkan or OpenGL |

The Windows program has no signature. At the first start, click **More info**, and then click **Run anyway**.

## Release on GitHub

The workflow `release.yml` makes the files for the three systems with the same scripts. It puts them in a GitHub release:

- `Speeders-0.1-macOS.zip`, which Apple checked
- `Speeders-0.1-Windows.zip`
- `Speeders-0.1-Linux.tar.gz`

GitHub needs your certificate and your key from Apple to sign the Mac app. Do these steps one time:

1. Open Keychain Access, and select **login**, and then **My Certificates**.
2. Export the certificate `Developer ID Application` as a `.p12` file with a password.
3. Find the `AuthKey_XXXX.p8` file of your App Store Connect API key. The issuer ID is on the page [App Store Connect API](https://appstoreconnect.apple.com/access/integrations/api).
4. Run this command, and answer the questions:

   ```bash
   ./scripts/set-secrets.sh
   ```

5. Delete the `.p12` file.

Do these steps for each release:

1. Change `version` in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`.
2. Put the change on `main`.
3. Push a tag with the same version:

   ```bash
   git tag -a v0.1.0 -m "v0.1.0" && git push origin v0.1.0
   ```

The workflow stops a release if the tag and the version in `Cargo.toml` are different, or if a secret is missing.

## Builds without a release

The workflow also makes the files for the three systems after each change of the game on `main`, and after a manual start. It does not make a release then. The files stay on the page of the run for 30 days.

If the secrets of Apple do not exist, the file for macOS has the name `Speeders-0.1-macOS-test.zip`. macOS blocks this app at the first start. To open it, click **Open Anyway** in **System Settings**, **Privacy & Security**.

## How to play

1. Click a name to change it.
2. Click **Race** on the card of each person who will play. Select **Bot** to fill a place with a computer driver.
3. Click the round gear button to change a car.
4. Click the large **Race** button, and then click **Start**.

The car drives by itself. Each person has one key to turn left, one key to turn right, and one key for the special power. Click a key on the card to change it.

| Player | Left | Right | Power |
| --- | --- | --- | --- |
| 1 | ← | → | ↑ |
| 2 | A | D | W |
| 3 | J | L | I |
| 4 | V | N | G |
| 5 | 1 | 3 | 2 |
| 6 | 8 | 0 | 9 |

Many keyboards cannot send more than some keys at the same time. If a key does not work while other persons press keys, select different keys, or connect a second keyboard. The game reads all connected keyboards.

| Key | Action |
| --- | --- |
| Space or Return | The large green button |
| Esc | Pause, or go back |
| F11 | Full screen |

## Biomes

The game has 10 biomes with 5 races each. The first biome is easy, and each biome is a little more difficult than the one before. There are two ways to open the next biome:

- One person beats the time in each of the 5 races. Different persons can beat different times.
- Each person who races has at least one win in the biome. This way needs two or more persons.

You can repeat a race at any time. A bot can take a win away, but a bot cannot beat a time for the family. All players share one progress. **Start over** on the biome screen deletes the progress.

## Special powers

A power is ready again after some seconds. The ring around its picture shows the time.

| Power | Effect |
| --- | --- |
| Ice | Leaves a long sheet of ice. Cars slide on it. |
| Oil Spill | Leaves a pool of oil. A car that touches it spins. |
| Trap | Leaves a trap that holds a car for a moment. |
| Smoke | Leaves a thick cloud, so the cars behind cannot see. |
| Water Balloon | Hits the car in front. |
| Lightning | Makes all cars in front slow for a moment. |
| Turbo | Makes your car very fast for a moment. |
| Shield | Protects you from all powers. |

## Settings

The game saves the players, the cars, and the progress in the file `settings.json`. If the game stops because of a problem, it writes the reason to `last-problem.txt` in the same folder.

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Speeders` |
| Windows | `%APPDATA%\Speeders` |
| Linux | `~/.config/Speeders` |
