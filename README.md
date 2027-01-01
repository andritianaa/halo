[![Halo: all of Windows in one notch. Free and open source, for Windows 10 and 11](docs/halo-cover.jpg)](https://halo.araylab.com)

# Halo

[Français](README.fr.md)

Halo is a free and open-source app for Windows. It adds a notch to your screen, with your music, your tasks and your files in it. It also brings screenshots, search, translation, an encrypted vault and a notes app.

There is no account, no advertising and no usage statistics. A new copy only says once that it was installed, with nothing that identifies your PC. If it crashes, Halo sends a small technical report, which you can turn off.

[Website](https://halo.araylab.com) · [Documentation](https://halo.araylab.com/en/docs/) · [Changelog](CHANGELOG.md)

![The open notch, with the cover, the title and the controls of the current song](server/site/static/img/en/notch-media.webp)

## What it does

**The notch.** It stays small until you move the mouse over it. It can sit in twelve places, along any edge of the screen, and shows as many icons as you choose; hover over one to see its name and its shortcut. It closes as soon as the mouse leaves, or when you click. You can also turn it off and keep only the tools and their shortcuts.

**Music.** Cover, controls, a stop button, lyrics and a volume slider for each app. It works with Spotify, browsers and any player that Windows recognises. Playlists play the music stored on your PC.

**Tasks and focus.** A task list, focus sessions, a timer and, if you turn it on, a summary of the time spent in each app.

![The Productivity page, with the task list and the focus session](server/site/static/img/en/app-productivity.webp)

**Files and clipboard.** Drop files on the notch and take them back in another window. A clipboard history can be turned on, with optional encryption.

**Screenshots and images.** Capture an area, record a video or sound, pick a colour, convert images to WebP, JPEG, PNG or AVIF, and shake the mouse to find the pointer. Everything is saved in `Documents\Halo`.

**Search and text.** Find apps, files and calculations from one bar. Type accents by holding a letter. Translate the selected text on your PC, without sending it. The search bar can also ask an AI, with your own key. Type `/mop` to lock the keyboard and the mouse while you clean them.

**Vault.** Encrypted files, names included. Without the password or the recovery key, nobody can open them.

**Network and PC.** Data used by each app, saved Wi-Fi passwords, processor, memory, battery and Bluetooth devices. Limiting the speed of an app needs administrator rights and [WinDivert](https://github.com/basil00/WinDivert), which Halo does not include.

**Notes.** Halo notes is installed with Halo and opens in its own window. Your notes are files in a folder on your PC. The same AI can correct, summarise or translate them when you ask. See [its page](https://halo.araylab.com/en/halo-notes).

![The Halo tab of the notch, with today's tasks and the state of the PC](server/site/static/img/en/notch-halo.webp)

### Shortcuts

| Shortcut | Effect |
| --- | --- |
| `Alt+Space` | Search |
| `Ctrl+Alt+S` | Capture an area |
| `Ctrl+Alt+R` | Start or stop a video |
| `Ctrl+Alt+C` | Pick a colour |
| `Ctrl+Alt+V` | Open the clipboard in the notch |
| `Ctrl+Alt+H` | Open the tools |
| `Shift` twice | Translate the selected text |
| `Ctrl+Alt+Shift+I` | Hide the notch from screenshots and screen sharing |

Every other page and tool has one too, with `Ctrl+Alt+Shift` and a letter or a digit: see [the full list](https://halo.araylab.com/en/docs/shortcuts). To change one, click it and press other keys.

## Install

You need Windows 11, or Windows 10 version 2004 or later, on a 64-bit PC (x64).

Download the installer from [halo.araylab.com](https://halo.araylab.com). Halo then updates itself. Windows may show a warning, because the project has no paid certificate. The [installation guide](https://halo.araylab.com/en/docs/install) explains how to check the file.

### What else is in it

- Notch: weather, calendar, camera view, quick settings for Wi-Fi, Bluetooth, brightness and night light, gestures, liquid glass and floating island.
- Sound: the output device, a volume slider for each app, ambient sounds with the timer.
- PC: performance profiles, limits of your AI subscriptions, a dot when the microphone or the camera is in use.
- 17 languages.

## Privacy

Your data stays on your PC. Some features ask an online service for something: weather, lyrics, covers, background videos, AI answers and updates. The [privacy policy](docs/PRIVACY_POLICY.md) lists each of them, what it sends and whether it is on at first. One switch, Strict Local-Only Mode, stops them all in Halo. Halo notes has its own settings.

## Build

Build on Windows, with:

- [Rust](https://rustup.rs), 1.100 or later. The `notes` folder pins its own version, which rustup installs.
- Visual Studio 2022 or its Build Tools, with "Desktop development with C++", the Windows SDK and the CMake tools.

To build Halo and run it:

```powershell
.\scripts\r.ps1
```

To build the installer:

```powershell
.\scripts\b.ps1
```

This builds Halo, Halo notes and the translation engine, downloads the machine learning libraries and NSIS if they are missing, and writes `installers\Halo-Setup.exe`. On Linux, `scripts/build-release.sh` makes the same installer with Docker: see [Building on Linux](docs/BUILD_ON_LINUX.md). The update manifest is signed only if you have the private key of the project.

`.\scripts\t.ps1` runs the tests, and `.\scripts\f.ps1 -Clippy` checks the format and the code.

| Folder | Contents |
| --- | --- |
| `rust` | Halo. The `vnotch-*` crates hold the notch and its settings, the `halo-*` crates hold the tools |
| `notes` | Halo notes |
| `Locales` | Translations of the notch and the settings |
| `Tools/TranslationRuntime` | Translation engine |
| `server` | Website and update feed |
| `docs` | Policies, notices and technical notes |

## Help

Report a problem or suggest something in [the issues](https://github.com/andritianaa/halo/issues). For a security problem, follow [SECURITY.md](SECURITY.md).

## Licence

You can use, copy, change, share and sell Halo. Keep the licence and the authors' notices with your copies.

Halo is under the [Apache License 2.0](LICENSE), and Halo notes under the [MIT licence](notes/LICENSE). [NOTICE](NOTICE) and the [third-party notices](docs/THIRD_PARTY_NOTICES.md) list the work of others that Halo contains.
