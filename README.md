# Betterer Player

A Windows x64 media player with a thumbnail library, a playback queue and ShockGlass transitions. The ZIP includes libVLC, so you can play local files offline without installing VLC.

**[Download for Windows x64](https://github.com/s1rd0/BettererPlayer/releases/latest/download/BettererPlayer-Windows-x64.zip)** · [Release notes and checksums](https://github.com/s1rd0/BettererPlayer/releases/latest)

Extract the entire ZIP and run `BettererPlayer.exe`. Keep the `runtime` folder beside it. The interface follows Windows and supports English and Polish. Change it in **Preferences > General > Interface language**.

![Betterer Player showing a video library and a floating mini player](docs/Library.png)

Drop a file onto the window or press `Ctrl+O`. Use `Ctrl+L` for the queue, `Ctrl+P` for preferences, `Ctrl+G` for ShockGlass and `F1` for all shortcuts.

[16-second demo](docs/BettererPlayer.mp4) · [File browser](docs/Open-file.png) · [Subtitles](docs/Subtitles.png) · [ShockGlass](docs/ShockGlass.png)

## Build from source

Use PowerShell 7, MSVC with C++20 support and the Windows SDK on Windows x64. The first build downloads the [VideoLAN 3.0.24 archive](https://download.videolan.org/pub/videolan/vlc/3.0.24/win64/) and verifies its SHA-256 hash. For an offline build, pass `-VlcArchive` with the path to `vlc-3.0.24-win64.zip`.

```powershell
./build.ps1
./dist/BettererPlayer.exe
```

[Tests and benchmarks](tests/README.md) · [Credits and third-party licenses](ATTRIBUTION.md) · [GPL 3.0](LICENSE)

Interface adapted from [VLC Redesign by Juxtopposed](https://www.figma.com/community/file/1691465999134370980/vlc-redesign) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Betterer Player is an independent project.
