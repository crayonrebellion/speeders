# 6. Build and share the game

This page is for the person who makes the game. You need Rust from <https://rustup.rs>. Run all commands in the project folder.

## Test on this computer

Start the game:

```bash
cargo run --release
```

On Linux, install the package `libasound2-dev` (Debian, Ubuntu) or `alsa-lib-devel` (Fedora) first.

Run all tests:

```bash
cargo test --workspace
```

## Build the files for the players

Run these commands on a Mac with Apple silicon. They write the files to the folder `dist`. Git ignores this folder. The names have no version, so the links to the newest release always stay the same.

| Command | Result |
| --- | --- |
| `packaging/macos/build.sh` | The signed app for this Mac: `Speeders.app` |
| `packaging/macos/build.sh --notarize` | Apple also checks the app. The disk image `Speeders.dmg` is for other Macs. |
| `packaging/build.sh` | Three files: the installer for Windows, and two AppImage files for Linux. It needs Docker. |
| `packaging/build.sh windows` | Only the installer for Windows. The word `linux` makes only the two files for Linux. |
| `packaging/test.sh` | All tests for macOS, Linux, and Windows on this Mac. The results are in `packaging/out/tests`. It needs Docker. Add `macos`, `linux`, or `windows` to test only one system. |
| `cargo run -p speeders --example icon` | Draws the icons of the game again |
| `python3 packaging/licenses.py` | Makes the page with the licenses again. Run it after each change of `Cargo.lock`. It stops if a library has an unknown license. |

The option `--notarize` uses the saved sign-in for `notarytool` with the name `crayonrebellion`. The Mac must stay unlocked during the check.

The tests for Linux and Windows run in a container, and Wine runs the Windows programs there. These tests use only ARM programs, because the processor of the Mac is ARM too. The Intel files have the same code, but no test runs them. Wine is not the real Windows. It does not test the graphics or the sound output. Install a new version one time on a Windows computer with an Intel or AMD processor before you share it.

## Release on GitHub

A release is a page on GitHub with the files for the three systems:

- `Speeders.dmg` for macOS
- `Speeders-Setup.exe` for Windows. It contains the program for Intel processors and the program for ARM processors.
- `Speeders-Intel.AppImage` and `Speeders-ARM.AppImage` for Linux

The Intel program is also for AMD processors.

Claude can do these steps for you, because `CLAUDE.md` contains them. Ask Claude to make a release.

Do these steps for each release:

1. Change `version` in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`. Also update `CHANGELOG.md`.
2. Run `packaging/test.sh`. All tests must pass on the three systems.
3. Put the change on `main`. The new version starts the release automatically.
4. Wait about 15 minutes. The files are then on the page [Releases](https://github.com/crayonrebellion/speeders/releases).

The page [Actions](https://github.com/crayonrebellion/speeders/actions/workflows/release.yml) shows the progress. If GitHub had no free computer for a job, open the run and click **Re-run failed jobs**.

A change without a new version makes no release. To start a release by hand, click **Run workflow** on the page Actions, and select **Make a release**. This command does the same:

```bash
gh workflow run release.yml --repo crayonrebellion/speeders -f release=true
```

A tag such as `v1.2.0` on `main` also starts a release. The workflow makes no release if the version already has one, or if the tag and the version in `Cargo.toml` are different.

## Updates

Each game asks GitHub for the newest release when it starts. If the release has a higher version than the game, the start screen offers the update. So a release reaches all players at once. Test it well before you make it.

- The game finds its file by the name. Do not change the names of the files in a release.
- The game compares the file with the SHA-256 number from GitHub. On a Mac, the new app must also have the signature of the same Apple developer.
- A version for development does not look for updates.

To test an update on this computer, set the variable `UPDATE_FEED` for the build. Its value is the address of a file with the same data as the answer of GitHub. This build installs the new version without a click. Never share it.

## The certificate for the Mac app

GitHub needs your certificate and your key from Apple to sign the Mac app. Without them, a release has the file `Speeders-test.dmg`. macOS blocks this app at the first start. To open it, click **Open Anyway** in **System Settings**, **Privacy & Security**.

Do these steps one time:

1. Open Keychain Access, and select **login**, and then **My Certificates**.
2. Export the certificate `Developer ID Application` as a `.p12` file with a password.
3. Find the `AuthKey_XXXX.p8` file of your App Store Connect API key. Apple uses this key to check the app. The issuer ID is on the page [App Store Connect API](https://appstoreconnect.apple.com/access/integrations/api).
4. Run this command, and answer the questions:

   ```bash
   ./scripts/set-secrets.sh
   ```

5. Delete the `.p12` file.

The newest certificate ends on 2028-01-27. Make a new one before this date, and do the steps again.

## Builds without a release

Only a new version starts the workflow automatically, and GitHub does not run the tests. To make the four files without a release, click **Run workflow** on the page Actions, and do not select **Make a release**. The files are at the end of the page of the run, below **Artifacts**, for 30 days.

## Problems

| Message | Solution |
| --- | --- |
| `the program imports private functions` | A new version of a library uses a private function of macOS. Look at the end of `crates/app/src/mac.rs` for the solution. |
| The check by Apple has the status `Invalid` | Run `xcrun notarytool log <id>` with the API key to see the reason. |

## The pictures of the installation

The folder `packaging/art` has the pictures of Crayon Rebellion for the disk image and for the Windows installer. `packaging/macos/dmg.py` has the places of the icons, and `packaging/windows/installer.nsi` has the steps of the Windows installer.

## Tools of this game

| Command | Result |
| --- | --- |
| `cargo run -p speeders --example snapshots -- <folder>` | Clicks through the game without a window, and writes an image of each screen |
| `cargo run -p speeders --example snapshots -- <folder> speed` | Measures the time of a picture with six views, and the time in a full screen |
| `cargo run --release -p speeders-rules --example balance` | Races bots on all tracks, and calculates the times to beat again |
