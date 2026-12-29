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

Run these commands on a Mac with Apple silicon. They write the files to the folder `dist`. Git ignores this folder. The letters `X.Y` are the version from `Cargo.toml`.

| Command | Result |
| --- | --- |
| `packaging/macos/build.sh` | The signed app for this Mac: `Speeders X.Y.app` |
| `packaging/macos/build.sh --notarize` | Apple also checks the app. The file `Speeders-X.Y-macOS.zip` is for other Macs. |
| `packaging/build.sh` | Four files: Windows and Linux, each for Intel and ARM processors. It needs Docker. |
| `packaging/build.sh windows` | Only the two files for Windows. The word `linux` makes only the two files for Linux. |
| `packaging/test.sh` | All tests for macOS, Linux, and Windows on this Mac. The results are in `packaging/out/tests`. It needs Docker. Add `macos`, `linux`, or `windows` to test only one system. |
| `cargo run -p speeders --example icon` | Draws the icons of the game again |
| `python3 packaging/licenses.py` | Makes the page with the licenses again. Run it after each change of `Cargo.lock`. It stops if a library has an unknown license. |

The option `--notarize` uses the saved sign-in for `notarytool` with the name `glimmerdeep`. The Mac must stay unlocked during the check.

The tests for Linux and Windows run in a container, and Wine runs the Windows programs there. These tests use only ARM programs, because the processor of the Mac is ARM too. The Intel files have the same code, but no test runs them. Wine is not the real Windows. It does not test the graphics or the sound output. Start a new version one time on a Windows computer with an Intel or AMD processor before you share it.

## Release on GitHub

A release is a page on GitHub with the files for the three systems:

- `Speeders-X.Y-macOS.zip`
- `Speeders-X.Y-Windows-Intel.zip` and `Speeders-X.Y-Windows-ARM.zip`
- `Speeders-X.Y-Linux-Intel.tar.gz` and `Speeders-X.Y-Linux-ARM.tar.gz`

The Intel files are also for AMD processors.

Claude can do these steps for you, because `CLAUDE.md` contains them. Ask Claude to make a release.

Do these steps for each release:

1. Change `version` in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`. Also update `CHANGELOG.md`.
2. Run `packaging/test.sh`. All tests must pass on the three systems.
3. Put the change on `main`.
4. Open the page [Actions](https://github.com/vucetica/speeders/actions/workflows/release.yml) on GitHub.
5. Click **Run workflow**, and select **Make a release**. Then click the green button **Run workflow**.
6. Wait about 15 minutes. The files are then on the page [Releases](https://github.com/vucetica/speeders/releases).

This command does the same as steps 4 and 5:

```bash
gh workflow run release.yml --repo vucetica/speeders -f release=true
```

A tag such as `v1.2.0` on `main` also starts a release. The workflow stops if the version already has a release, or if the tag and the version in `Cargo.toml` are different.

## The certificate for the Mac app

GitHub needs your certificate and your key from Apple to sign the Mac app. Without them, a release has the file `Speeders-X.Y-macOS-test.zip`. macOS blocks this app at the first start. To open it, click **Open Anyway** in **System Settings**, **Privacy & Security**.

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

GitHub Actions costs money, so nothing starts automatically. To make the five files without a release, click **Run workflow** and do not select **Make a release**. The files are at the end of the page of the run, below **Artifacts**, for 30 days.

## Problems

| Message | Solution |
| --- | --- |
| `the program imports private functions` | A new version of a library uses a private function of macOS. Look at the end of `crates/app/src/mac.rs` for the solution. |
| The check by Apple has the status `Invalid` | Run `xcrun notarytool log <id>` with the API key to see the reason. |

Glimmerdeep and Loose Threads have the same build scripts and the same workflow. Keep the three games equal.

## Tools of this game

| Command | Result |
| --- | --- |
| `cargo run -p speeders --example snapshots -- <folder>` | Clicks through the game without a window, and writes an image of each screen |
| `cargo run -p speeders --example snapshots -- <folder> speed` | Measures the time of a picture with six views, and the time in a full screen |
| `cargo run --release -p speeders-rules --example balance` | Races bots on all tracks, and calculates the times to beat again |
