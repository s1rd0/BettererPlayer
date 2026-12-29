# Testing Betterer Player

Use the [Windows build tools](../README.md#build-from-source), Python 3, NumPy and FFmpeg. Run these commands from the repository root in PowerShell 7.

```powershell
py -m pip install --target ./build/python numpy imageio-ffmpeg
./tests/run.ps1 -Stress -Warp -Benchmark -Preview
```

An existing FFmpeg executable can be selected with `$env:FFMPEG_EXE`. Both builds and tests accept `-Toolchain` for an x64 MSVC environment script and `-VlcArchive` for a local copy of the official Windows x64 archive. Without an archive, the first build downloads and checks it automatically.

The suite generates silent videos, English and Polish SRT files, a chaptered MKV with multiple tracks and a WAV file. It exercises the offscreen interface, a hidden Win32 window and libVLC. It also converts media to MP4, MP3 and WAV, reopens each file and checks its tracks. Test settings, logs and images stay under `build/`. The suite needs no VLC installation, camera, optical drive or streaming account.

- `-Stress` adds 1080p60 and 4K H.264 playback.
- `-Warp` repeats the native window and screenshot tests with Direct3D software rendering. Both rendering paths test English and Polish.
- The appearance tests switch between both icons in light and dark themes, check the saved preference and query the small and large Win32 window icons after each change.
- `-Preview` creates a 16-second walkthrough at `build/rust-tests/BettererPlayer.mp4` from the native renderer.
- `-Benchmark` runs one warm-up and seven measured processes. It prints median times in milliseconds and saves all runs to `build/rust-tests/benchmark-ms.csv`.

For a quick check without media or libVLC, use the Windows developer shell and run the following commands.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --test-threads=1
```

The generated media tests use the runtime in `dist/`. The packaged EXE checks use an isolated engine cache under `build/` and remove it after the run. They run sequentially because libVLC and the UI language setting share process state. The mouse and keyboard tests click the rendered controls, change tracks while paused, exercise the animation preview and reorder a 10,000-item queue.

## Reading the benchmark

Use the same media, system, display adapter and power settings for both builds. A Direct3D event query waits for queued GPU work to finish. The benchmark renders offscreen without waiting for desktop refresh.

| Column | Work measured |
| --- | --- |
| `Init` | Player construction, test settings, renderer and libVLC initialization |
| `FirstView` | Elapsed time from the same start through the first completed 1280 × 720 draw |
| `FirstFrame` | Opening the generated MP4 through display of its first decoded frame |
| `VideoUI` | Redrawing a paused video with player controls |
| `Prefs` | Drawing ShockGlass preferences |
| `Glass` | Animating the track selector |
| `Queue` | Drawing the visible rows of a 10,000-item queue |

The last four columns average 120 draws at 1920 × 1080 after eight warm-up draws. These measurements exclude real-time video decoding and do not predict a monitor's frame rate. Startup timings begin inside the process. They exclude the Windows process loader and the standalone engine extraction and verification steps.

## Testing the release EXE and ZIP

```powershell
./tools/package.ps1
./tests/portable.ps1
```

Generate the sample video first with `./tests/run.ps1` or `py ./tests/make_media.py`. Packaging creates the player ZIP, the matching VLC source archive and `BettererPlayer-Rust-SHA256SUMS.txt` under `dist/`. For offline packaging, pass both `-VlcArchive` and `-VlcSource`.

The portable test launches the standalone EXE from a directory containing spaces and non-ASCII characters, sets an unrelated working directory and restricts the child process's search paths. It starts two processes with an empty engine cache. Both must decode a frame silently and check the paths of the loaded core libraries and video output module.

The test opens a hidden window with both rendering paths, checks that warm launches leave valid engine files untouched and verifies recovery of a missing plugin index and a corrupted DLL. It tests `--vlc-dir`, compares the EXE with the one in the ZIP and checks the packaged documentation. Use `-Program` and `-Zip` to validate downloaded release files. The temporary folders are removed on exit. The host installation and player profile stay untouched.
