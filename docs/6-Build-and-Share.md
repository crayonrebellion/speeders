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

Run these commands on a Mac with Apple silicon. They write the files to the folder `dist`. Git ignores this folder.

| Command | Result |
| --- | --- |
| `packaging/macos/build.sh` | The signed app for this Mac: `Speeders 0.1.app` |
| `packaging/macos/build.sh --notarize` | Apple also checks the app. The file `Speeders-0.1-macOS.zip` is for other Macs. |
| `packaging/build.sh` | `Speeders-0.1-Windows.zip` and `Speeders-0.1-Linux.tar.gz`. It needs Docker. |
| `packaging/build.sh windows` | Only the file for Windows. The word `linux` makes only the file for Linux. |
| `packaging/build.sh tests` | All tests on Linux. The results are in `packaging/out/tests`. |

The names contain the version from `Cargo.toml`. The option `--notarize` uses the saved sign-in for `notarytool` with the name `glimmerdeep`.

## Release on GitHub

A release is a page on GitHub with the files for the three systems:

- `Speeders-0.1-macOS.zip`
- `Speeders-0.1-Windows.zip`
- `Speeders-0.1-Linux.tar.gz`

Do these steps for each release:

1. Change `version` in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`.
2. Put the change on `main`.
3. Open the page [Actions](https://github.com/vucetica/speeders/actions/workflows/release.yml) on GitHub.
4. Click **Run workflow**, and select **Make a release**. Then click the green button **Run workflow**.
5. Wait about 15 minutes. The files are then on the page [Releases](https://github.com/vucetica/speeders/releases).

This command does the same as steps 3 and 4:

```bash
gh workflow run release.yml --repo vucetica/speeders -f release=true
```

A tag such as `v0.1.0` on `main` also starts a release. The workflow stops if the version already has a release, or if the tag and the version in `Cargo.toml` are different.

## The certificate for the Mac app

GitHub needs your certificate and your key from Apple to sign the Mac app. Without them, a release has the file `Speeders-0.1-macOS-test.zip`. macOS blocks this app at the first start. To open it, click **Open Anyway** in **System Settings**, **Privacy & Security**.

Do these steps one time:

1. Open Keychain Access, and select **login**, and then **My Certificates**.
2. Export the certificate `Developer ID Application` as a `.p12` file with a password.
3. Find the `AuthKey_XXXX.p8` file of your App Store Connect API key. Apple uses this key to check the app. The issuer ID is on the page [App Store Connect API](https://appstoreconnect.apple.com/access/integrations/api).
4. Run this command, and answer the questions:

   ```bash
   ./scripts/set-secrets.sh
   ```

5. Delete the `.p12` file.

The present certificate ends on 2027-02-01. Make a new one before this date, and do the steps again.

## Builds without a release

The workflow also makes the three files after each change of the game on `main`. They are at the end of the page of the run, below **Artifacts**, for 30 days.

The workflow `tests.yml` runs all tests on macOS, Windows, and Linux for each pull request and each change of the game on `main`.

Loose Threads and Glimmerdeep have the same build scripts and the same workflows. Keep the three games equal.
