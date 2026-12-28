# 7. Windows, Linux, and macOS

## What a computer needs

| System | Needs |
| --- | --- |
| macOS | Version 14 or later, Apple silicon |
| Windows | Version 10 or later, 64-bit, DirectX 12 or Vulkan |
| Linux | 64-bit Intel or AMD processor, glibc 2.35 or later, X11 or Wayland, ALSA, Vulkan or OpenGL |

## Install

The letters `X.Y` are the version of the game.

| System | File | Steps |
| --- | --- | --- |
| macOS | `Speeders-X.Y-macOS.zip` | Open the zip file. Move **Speeders X.Y** to the Applications folder, and open it. |
| Windows | `Speeders-X.Y-Windows.zip` | Extract all files. Then open **Speeders.exe**. |
| Linux | `Speeders-X.Y-Linux.tar.gz` | Extract all files. Then start **speeders**. |

- **Windows** can show the message **Windows protected your PC**, because the program has no signature. Click **More info**, and then click **Run anyway**.
- **macOS** blocks the file with the name `Speeders-X.Y-macOS-test.zip`, because Apple did not check it. Try to open the app one time. Then open **System Settings**, **Privacy & Security**, and click **Open Anyway**.

## The saved progress

The game saves the players, the cars, and the progress in the file `settings.json`.

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Speeders` |
| Windows | `%APPDATA%\Speeders` |
| Linux | `~/.config/Speeders` |

To move the progress to a different computer, quit the game on both computers, and then copy this file.

If the game cannot read the file, it starts with new settings. It keeps the old file under the name `settings.damaged`.

## Help

- **The game does not start, or it stops:** the file `last-problem.txt` in the same folder contains the reason. Install the newest driver for your graphics card.
- **A key does not work:** read the last part of page [2. Controls](2-Controls.md).
- **There is no sound:** look at the buttons for the music and the sound on the start screen.
