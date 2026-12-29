# Speeders

Speeders is a car race for the whole family on one keyboard. Up to 6 people can race at the same time. Each person has a part of the screen and three keys.

The name, the cars, the tracks, the songs, and the code are original.

## Play

1. Click a name to change it.
2. Click **Race** on the card of each person who will play. Select **Bot** to fill a place with a computer driver.
3. Click the round gear button to change a car and its special power.
4. Click the large **Race** button, and then click **Start**.

The car drives by itself. Each person has one key to turn left, one key to turn right, and one key for the special power.

The folder [docs](docs/README.md) shows all options: the keys, the cars, the special powers, and the 10 biomes with their 50 races.

## Requirements

- macOS 14 or later on a Mac with Apple silicon, Windows 10 or later, or 64-bit Linux. Windows and Linux can have an Intel, AMD, or ARM processor.
- Rust from <https://rustup.rs>, only to build the game
- Docker, only to make the files for Windows and Linux on a Mac, and to run all tests

## Build

| Command | Result |
| --- | --- |
| `cargo run --release` | Starts the game |
| `cargo test --workspace` | Runs the tests on this computer |
| `./packaging/test.sh` | Runs all tests for macOS, Linux, and Windows on a Mac |
| `./packaging/macos/build.sh` | Makes the signed app for this Mac in the folder `dist` |
| `./packaging/macos/build.sh --notarize` | Apple also checks the app. It also makes a disk image for other Macs. |
| `./packaging/build.sh` | Makes the Windows installer and the AppImage files for Linux in the folder `dist` |
| `python3 packaging/licenses.py` | Makes the page with the licenses again after a change of the libraries |

The page [6. Build and share the game](docs/6-Build-and-Share.md) shows all the details.

## Files

| Folder | Contents |
| --- | --- |
| `crates/app` | The game: the window, the menus, the pictures, and the settings |
| `crates/rules` | The rules of the game: tracks, cars, powers, bots, and progress |
| `crates/audio` | The sounds, the engines, and the songs |
| `docs` | Instructions for players and for the person who makes the game |
| `packaging` | Scripts and files for each system: `macos`, `windows`, and `linux`. The folder `art` has the pictures of the installation. The file `game.sh` has the name of the game. |
| `scripts` | The scripts for the Git account and for the secrets of a release on GitHub |
| `dist` | The files for the players, after a build. Git ignores this folder. |

[CHANGELOG.md](CHANGELOG.md) lists the changes of each version.

## License

Speeders has the [MIT license](LICENSE). The fonts have the SIL Open Font License, and its text is in `crates/app/fonts`. The file `packaging/licenses.html` has the licenses of the libraries.
