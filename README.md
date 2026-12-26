# Speeders

Speeders is a car race for the whole family on one keyboard. Up to 6 people can race at the same time. Each person has a part of the screen and three keys.

## Build and play

Install Rust from <https://rustup.rs>. Then run this command in this folder:

```bash
cargo run --release
```

On Linux, install the package `libasound2-dev` (Debian, Ubuntu) or `alsa-lib-devel` (Fedora) first.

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
