<a href="assets/brand/betterer.svg"><img src="assets/brand/betterer.svg" alt="Betterer Player BPLYR logo" align="left" width="64" height="64"></a>

# Betterer Player

A native Windows x64 media player written in Rust. Browse video thumbnails, reorder the queue and switch subtitles without leaving the player. The standalone EXE includes libVLC and works offline.

**[Download BettererPlayer-Rust.exe for Windows x64](https://github.com/s1rd0/BettererPlayer/releases/download/v1.2.0-dev.3/BettererPlayer-Rust.exe)** · [Optional ZIP with licenses](https://github.com/s1rd0/BettererPlayer/releases/download/v1.2.0-dev.3/BettererPlayer-Rust-Windows-x64.zip) · [Release notes and checksums](https://github.com/s1rd0/BettererPlayer/releases/tag/v1.2.0-dev.3)

Run the EXE directly. No installer, separate VLC download or adjacent `runtime` folder is required. On first launch the player saves about 90 MiB of engine files in `%LOCALAPPDATA%\BettererPlayer\engines`. It reuses them on later launches and repairs missing or damaged files. This preview is unsigned.

![Betterer Player showing the thumbnail library and a floating video](docs/Library.png)

**Rust** is the default development branch. [C++ source](https://github.com/s1rd0/BettererPlayer/tree/cpp) and the [Windows x64 release v1.1.0 (C++)](https://github.com/s1rd0/BettererPlayer/releases/tag/v1.1.0) remain available.

[Watch the Rust demo](docs/BettererPlayer.mp4) · [Player](docs/Player.png) · [Open a file](docs/Open-file.png) · [Subtitles](docs/Subtitles.png) · [ShockGlass](docs/ShockGlass.png)

## Build from source

Use Windows x64, PowerShell 7, stable Rust 1.88 or later (`x86_64-pc-windows-msvc`), the Visual Studio build tools and the Windows SDK. Run these commands in an x64 Developer PowerShell.

```powershell
./build.ps1
./dist/BettererPlayer-Rust.exe
```

The first build fetches the locked Rust dependencies and verifies the [VideoLAN 3.0.24 archive](https://download.videolan.org/pub/videolan/vlc/3.0.24/win64/) by SHA-256. To use a local archive, pass `-VlcArchive` with the path to `vlc-3.0.24-win64.zip`.

The script prepares `dist/runtime` as a build input and compiles with `--features standalone`. Only `dist/BettererPlayer-Rust.exe` is needed to run the player. Run `./tools/package.ps1` to create the optional ZIP and SHA-256 checksums for the EXE, ZIP and VLC source archive in `dist/`.

## Controls

Drop a file onto the window or press `Ctrl+O`. Use `Ctrl+L` for the queue, `Ctrl+P` for preferences, `Ctrl+G` for ShockGlass and `F1` for all shortcuts. Choose English or Polish in **Preferences > General > Interface language**.

Press `Ctrl+P` and open [General > Appearance > App icon](docs/Appearance.png) to switch between the full logo and [blue gradient lettering](docs/Wordmark.png). The player remembers your choice. File Explorer keeps the full icon for the EXE. For a Windows shortcut, open **Properties > Change Icon** and select the second icon in `BettererPlayer-Rust.exe`.

[Tests and benchmarks](tests/README.md) · [SVG logo](assets/brand/betterer.svg) · [Text-only SVG](assets/brand/wordmark.svg) · [Credits and third-party licenses](ATTRIBUTION.md) · [GPL 3.0](LICENSE)

Interface adapted from [VLC Redesign by Juxtopposed](https://www.figma.com/community/file/1691465999134370980/vlc-redesign) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Betterer Player is an independent project.
