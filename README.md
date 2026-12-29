# Betterer Player

A native Windows x64 media player written in Rust. Browse video thumbnails, reorder the queue and switch subtitles without leaving the player. The portable build includes libVLC and works offline.

**[Download the portable ZIP for Windows x64](https://github.com/s1rd0/BettererPlayer/releases/download/v1.2.0-dev/BettererPlayer-Rust-Windows-x64.zip)** · [EXE only](https://github.com/s1rd0/BettererPlayer/releases/download/v1.2.0-dev/BettererPlayer-Rust.exe) · [Rust preview 1.2.0-dev and checksums](https://github.com/s1rd0/BettererPlayer/releases/tag/v1.2.0-dev)

For a first run, extract the ZIP and open `BettererPlayer-Rust.exe`. The EXE by itself requires the matching `runtime` folder next to it. This preview is unsigned.

![Betterer Player showing the thumbnail library and a floating video](docs/Library.png)

**Rust** is the default development branch. [C++ source](https://github.com/s1rd0/BettererPlayer/tree/cpp) and the [Windows x64 release v1.1.0 (C++)](https://github.com/s1rd0/BettererPlayer/releases/tag/v1.1.0) remain available.

[Watch the Rust demo](docs/BettererPlayer.mp4) · [Open a file](docs/Open-file.png) · [Subtitles](docs/Subtitles.png) · [ShockGlass](docs/ShockGlass.png)

## Build from source

Use Windows x64, PowerShell 7, stable Rust 1.88 or later (`x86_64-pc-windows-msvc`), the Visual Studio build tools and the Windows SDK. Run these commands in an x64 Developer PowerShell.

```powershell
./build.ps1
./dist/BettererPlayer-Rust.exe
```

The first build fetches the locked Rust dependencies and verifies the [VideoLAN 3.0.24 archive](https://download.videolan.org/pub/videolan/vlc/3.0.24/win64/) by SHA-256. To use a local archive, pass `-VlcArchive` with the path to `vlc-3.0.24-win64.zip`.

Run `./tools/package.ps1` to create the portable ZIP and SHA-256 checksums for the EXE, ZIP and VLC source archive in `dist/`.

## Controls

Drop a file onto the window or press `Ctrl+O`. Use `Ctrl+L` for the queue, `Ctrl+P` for preferences, `Ctrl+G` for ShockGlass and `F1` for all shortcuts. Choose English or Polish in **Preferences > General > Interface language**.

[Tests and benchmarks](tests/README.md) · [Credits and third-party licenses](ATTRIBUTION.md) · [GPL 3.0](LICENSE)

Interface adapted from [VLC Redesign by Juxtopposed](https://www.figma.com/community/file/1691465999134370980/vlc-redesign) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Betterer Player is an independent project.
