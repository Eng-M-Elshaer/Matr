<p align="center">
  <img src="assets/matr.png" width="88" alt="Matr icon">
</p>
<h1 align="center">Matr</h1>
<p align="center">Rain on your desktop, over the wallpaper you already use.</p>
<p align="center">
  <a href="https://github.com/Eng-M-Elshaer/Matr/actions/workflows/build.yml"><img src="https://github.com/Eng-M-Elshaer/Matr/actions/workflows/build.yml/badge.svg" alt="Desktop build status"></a>
  <img src="https://img.shields.io/badge/Rust-native-CE422B?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-supported-326888" alt="Desktop platforms">
</p>
<p align="center"><a href="README.ar.md">العربية</a> · <a href="#download">Download</a> · <a href="#build-from-source">Build from source</a></p>

![Illustrated desktop preview composited with a frame of Matr's realistic rain animation](docs/images/matr-preview.png)

*Illustrated preview using a frame of the actual rain animation.*

## What is Matr?

Matr is a small native Rust desktop app that draws animated rain over your current wallpaper. Your wallpaper stays in place. The transparent layer lets you interact with the desktop and other apps normally.

- Choose cartoon or realistic rain.
- Choose silence, rain, or a recorded rain and thunder soundscape.
- Control the effect from the system tray or macOS menu bar.
- Pause, resume, hide the rain, or quit from the menu.
- Optionally start Matr when you sign in. This setting is off by default.

## Download

Open [Releases](https://github.com/Eng-M-Elshaer/Matr/releases) for packaged builds. You can also download platform packages from the **Artifacts** section of a successful [build](https://github.com/Eng-M-Elshaer/Matr/actions/workflows/build.yml).

| Platform | Package | Getting started |
| --- | --- | --- |
| Windows | `Matr-windows.zip` | Extract and run `matr.exe`. |
| macOS | `Matr-macos-arm64.zip` or `Matr-macos-x86_64.zip` | Extract and open `Matr.app`. |
| Linux | `Matr-linux-x86_64.tar.gz` | Extract, enter the folder, and run `./matr`. |

Keep the `assets` folder next to the executable on Windows and Linux. On macOS, move Matr.app to Applications before enabling startup. Builds are ad hoc signed and are not notarized by Apple. If macOS blocks the first launch, use the approval option in System Settings → Privacy & Security if you trust the build.

## Using Matr

Open the Matr tray icon, or the menu bar icon on macOS. Select a rain style and sound from the menu. Use **إيقاف مؤقت** to pause and **استئناف التشغيل** to resume. **التشغيل عند بدء النظام** enables launch at sign-in. Disable and re-enable this option if you move the app to a new location.

## Platform notes

- **Windows** uses a transparent, click-through desktop overlay.
- **macOS** uses a transparent AppKit window and a menu bar icon.
- **Linux** requires GTK 3, AppIndicator, and ALSA. X11 needs a composited desktop. Wayland requires the layer-shell protocol. GNOME Wayland does not currently support this protocol, so use an X11 session or a compatible compositor. GNOME may need an AppIndicator extension to show the tray icon.

## Build from source

Install stable Rust and Cargo. Windows also requires the Visual Studio Build Tools and Windows SDK.

**Windows**

```powershell
./scripts/package-windows.ps1
```

**macOS**

```sh
xcode-select --install
bash scripts/package-macos.sh
```

**Ubuntu / Debian**

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libgtk-layer-shell-dev libayatana-appindicator3-dev libasound2-dev libxdo-dev
bash scripts/package-linux.sh
```

Packages are written to `dist/`. For a development build, run `cargo build --release --locked`.

## Project layout

| Path | Purpose |
| --- | --- |
| `src/` | Native desktop integration, rain rendering, audio, and startup settings |
| `assets/` | Rain animation frames, audio recordings, and icons |
| `scripts/` | Platform packaging and preview generation |
| `.github/workflows/` | Builds for Windows, macOS, and Linux |

Audio and animation attribution is in [NOTICE.txt](NOTICE.txt). The preview can be regenerated with `python scripts/make-preview.py` using Pillow and NumPy.
