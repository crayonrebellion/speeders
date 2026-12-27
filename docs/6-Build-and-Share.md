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

Loose Threads and Glimmerdeep have the same build scripts. Keep the three games equal.
