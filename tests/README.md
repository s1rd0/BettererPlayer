# Testing Betterer Player

Use the [Windows build tools](../README.md#build-from-source), Python 3, NumPy and FFmpeg. Run these commands from the repository root in PowerShell 7.

```powershell
py -m pip install --target ./build/python numpy imageio-ffmpeg
./tests/run.ps1 -Stress -Warp -Benchmark -Preview
```

An existing FFmpeg executable can be selected with `$env:FFMPEG_EXE`. Both builds and tests accept `-Toolchain` for an x64 MSVC environment script and `-VlcArchive` for a local copy of the official Windows x64 archive. Without an archive, the first build downloads and checks it automatically.

The suite generates silent videos, English and Polish SRT files, a chaptered MKV with multiple tracks and a WAV file. It exercises the offscreen interface, a hidden Win32 window and libVLC. It also converts media to MP4, MP3 and WAV, reopens each file and checks its tracks. Test settings, logs and images stay under `build/`. The suite needs no VLC installation, camera, optical drive or streaming account.

- `-Stress` adds 1080p60 and 4K H.264 playback.
- `-DirectVideo` tests GPU texture sharing, subtitles, PNG snapshots and automatic recovery after a simulated output failure. It requires a hardware Direct3D 11 adapter.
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

The generated media tests use the runtime in `dist/`. The packaged EXE checks use an isolated engine cache under `build/` and remove it after the run. They run sequentially because libVLC and the UI language setting share process state. The mouse and keyboard tests click each independent video, audio and subtitle menu, change tracks while paused, check the single Close button in About and reorder a 10,000-item queue. The slide tests reverse a transition mid-flight, restore each tab's scroll position and check both library edges and reduced motion.

## Comparing the Windows players

The results below are for [v1.2.0-dev.4](https://github.com/s1rd0/BettererPlayer/tree/v1.2.0-dev.4). Version 1.2.0-dev.5 adds GPU video output. The comparison script keeps the earlier two memory profiles for reproducibility. Use `-DirectVideo` with `compare-vlc.ps1` to replace the hardware-assisted memory profile with the new Direct3D 11 profile.

Run `./tests/run.ps1 -Stress` once to build the standalone EXE and generate the clips. Use the same Windows x64 session, graphics adapter and power plan for every run. Close unrelated heavy workloads.

```powershell
./tests/compare-vlc.ps1 -Pilot
./tests/compare-vlc.ps1
```

The optional pilot runs one unscored round per scene. The full command saves the measured runs to `build/rust-tests/comparison-<id>.csv`. Supply `-VlcArchive` if the original VideoLAN ZIP is outside `build/videolan`. Use `-IdleRounds` and `-VideoRounds` to change the sample counts.

[Recorded runs for v1.2.0-dev.4](benchmarks/v1.2.0-dev.4.csv) compare the packaged Rust EXE with VLC 3.0.24 for Windows x64 using its standard Qt interface. Both use libVLC 3.0.24. The script verifies the official VLC archive, extracts a temporary portable copy and generates its plug-in index with `vlc-cache-gen.exe`. Betterer Player uses its regular engine cache and a separate settings folder passed via `--profile-dir`. First-run prompts are skipped. The script leaves the installed VLC and both user profiles alone.

[PlayerProbe.cs](PlayerProbe.cs) starts one process at a time on a separate Windows desktop. It accepts a visible main window that answers `WM_NULL`, sizes it to 1280 × 720, checks the clip title and verifies that the decoder and video output modules are loaded during playback. This setup measures background playback. It cannot measure what a viewer sees on the active desktop.

Each scene starts with an unscored round. The order rotates across 12 idle rounds and eight rounds per clip. The two seven-second H.264 clips use the same generated landscape with silent AAC audio and no subtitles. They are scaled from a 720p24 source, so their complexity differs from real camera footage. There is a one-second settling period before each three-second sample.

| Profile | Decoder request | Video output |
| --- | --- | --- |
| `BP-default` | Software, subtitles enabled | RV32 memory buffers and a Direct2D texture |
| `BP-auto` | Hardware if available, subtitles disabled | Same memory buffers and texture upload |
| `VLC-auto` | VLC default | Direct3D 11 on the test system |
| `VLC-cpu` | Software via `--avcodec-hw=none` | Direct3D 11 on the test system |

### Measured results

These are medians across eight runs of each clip. CPU time is measured in milliseconds per second of playback. The two memory figures show private bytes and working set respectively.

| Player | 1080p60 CPU (ms/s) | 1080p60 private / resident (MiB) | 4K24 CPU (ms/s) | 4K24 private / resident (MiB) |
| --- | ---: | ---: | ---: | ---: |
| `BP-default` | 347.9 | 299 / 262 | 568.3 | 968 / 645 |
| `BP-auto` | 314.1 | 270 / 177 | 184.3 | 751 / 438 |
| `VLC-auto` | 31.1 | 340 / 115 | 10.4 | 1005 / 181 |
| `VLC-cpu` | 160.6 | 347 / 224 | 186.7 | 873 / 610 |

On both clips, Betterer Player's default profile used less private committed memory than VLC's automatic profile. VLC kept less memory resident and used less CPU time. In Betterer Player, hardware decoding cut median CPU time by 68% on 4K24. The smaller 1080p60 difference (10%) fell within the run-to-run variation.

In 12 idle starts, the Betterer Player window responded in 81 to 97 ms (median 87 ms). VLC took 102 to 133 ms when launched immediately after another VLC run and 1,099 to 1,118 ms after the Betterer Player runs. Reporting a single multiplier would obscure that difference. Median idle working sets were 61 MiB for Betterer Player and 48 MiB for VLC.

The test used the following files. The generated clip hashes can differ with the FFmpeg version and encoder thread count.

| Input | SHA-256 |
| --- | --- |
| Betterer Player EXE | `97d6b4e7319ae4c617ccd48a99b61e36cefc4ddbf6a00955f9da058962e76079` |
| VLC win64 ZIP | `fcf30850371ad10c9373cc4f0f4501e7dee49e3e9ae9f20c72fb2661a1ca6323` |
| 1080p60 H.264 | `2b19e7e761b9b18ad760e94e5dd3a09a9883451429f5d396c34f92da2182bd37` |
| 4K24 H.264 | `24d6a0e2988da41bf8a8139733774bc38c4a8b0e910500194d70579f2fe9f7aa` |

### Reading the results

- `ReadyMs` measures process launch through a responsive window. Use the idle rows for a startup comparison. This excludes first-run setup and does not measure time to the first video frame.
- `CpuMsPerSec` is the change in process CPU time divided by the actual elapsed seconds. Lower values mean less CPU work. One fully occupied logical processor corresponds to 1,000 ms/s. Very small values can round to zero with the Windows process timer.
- `PrivateMiB` and `WorkingMiB` average 12 readings at 250 ms intervals. Private bytes measure committed private memory. The working set includes shared pages resident in RAM. Neither column includes a complete accounting of GPU memory.
- `OutputModule` and `AccelModule` list loaded libVLC plug-ins. `VideoActive` and `GraphicsActive` indicate whether the corresponding per-process Windows GPU counters increased over the interval. A blank means no matching counter was available. An unchanged counter alone cannot rule out hardware acceleration.
- Summary values use the median across runs. Startup times for VLC fell into two groups depending on launch order. The results describe one Windows session and do not establish frame rates, energy consumption or a speed difference between Rust and C++.

## Reading the rendering benchmark

Use the same media, system, display adapter and power settings for both builds. A Direct3D event query waits for queued GPU work to finish. The benchmark renders offscreen without waiting for desktop refresh.

| Column | Work measured |
| --- | --- |
| `Init` | Player construction, test settings, renderer and libVLC initialization |
| `FirstView` | Elapsed time from the same start through the first completed 1280 × 720 draw |
| `FirstFrame` | Opening the generated MP4 through display of its first decoded frame |
| `VideoUI` | Redrawing a paused video with player controls |
| `Prefs` | Drawing ShockGlass preferences |
| `Glass` | Animating a track menu |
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
