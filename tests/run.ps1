#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$Toolchain,
    [string]$VlcArchive,
    [switch]$Stress,
    [switch]$DirectVideo,
    [switch]$Warp,
    [switch]$Benchmark,
    [switch]$Preview
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$priorWarp = $env:BP_WARP
$priorFFmpeg = $env:FFMPEG_EXE
$priorCache = $env:BETTERER_TEST_CACHE
$cache = $null
Push-Location -LiteralPath $root
try {
    & ./build.ps1 -Toolchain $Toolchain -VlcArchive $VlcArchive
    & ./tools/notices.ps1 -Check
    $samples = @('-X','utf8','tests/make_media.py')
    if ($Stress) { $samples += '--stress' }
    & py.exe @samples
    if ($LASTEXITCODE) { throw 'Test media generation failed' }
    $env:BP_WARP = $null
    $tests = @('test','--locked','--release','--target-dir','target')
    & cargo.exe @tests -- --test-threads=1
    if ($LASTEXITCODE) { throw 'Unit tests failed' }
    $flags = @('--ignored','--test-threads=1','--skip','walkthrough','--skip','benchmark')
    if (!$DirectVideo) { $flags += @('--skip','direct_surface','--skip','direct_video_ui') }
    if (!$Stress) { $flags += @('--skip','high_resolution_and_multitrack') }
    & cargo.exe @tests -- @flags
    if ($LASTEXITCODE) { throw 'Media or interface tests failed' }

    $sample = Join-Path $root 'build/samples/A Lake at Sunset.mp4'
    $program = Join-Path $root 'dist/BettererPlayer-Rust.exe'
    $modes = @('--check-runtime','--window-test')
    if ($Warp) {
        $env:BP_WARP = '1'
        & cargo.exe @tests -- --ignored --test-threads=1 ui::tests::native_views ui::tests::independent_track_menus_and_about ui::tests::sidebar_and_queue_slides
        if ($LASTEXITCODE) { throw 'WARP interface test failed' }
        $env:BP_WARP = $null
        $modes += '--window-test --warp'
    }
    $build = Get-Item -LiteralPath 'build'
    if ($build.LinkType) { throw 'Expected a local build directory' }
    $cache = New-Item -ItemType Directory -Path (Join-Path $build.FullName ('check-'+[guid]::NewGuid().ToString('N')))
    $env:BETTERER_TEST_CACHE = $cache.FullName
    foreach ($mode in $modes) {
        $process = Start-Process -FilePath $program -WindowStyle Hidden -ArgumentList "$mode `"$sample`"" -PassThru
        try {
            if (!$process.WaitForExit(20000)) {
                $process.Kill()
                $process.WaitForExit()
                throw "Timed out running $mode"
            }
            if ($process.ExitCode) { throw "$mode failed with code $($process.ExitCode)" }
            Write-Host "PASS $mode"
        } finally { $process.Dispose() }
    }
    if ($Preview) {
        if (!$env:FFMPEG_EXE) {
            $env:FFMPEG_EXE = py.exe -c "import sys; sys.path.insert(0,'build/python'); from imageio_ffmpeg import get_ffmpeg_exe; print(get_ffmpeg_exe())"
            if ($LASTEXITCODE) { throw 'Set FFMPEG_EXE or install imageio-ffmpeg' }
        }
        & cargo.exe @tests ui::tests::walkthrough -- --ignored --test-threads=1
        if ($LASTEXITCODE) { throw 'Walkthrough failed' }
    }
    if ($Benchmark) {
        $columns = 'Init','FirstView','FirstFrame','VideoUI','Prefs','Glass','Queue'
        $rows = foreach ($run in 0..7) {
            $log = & cargo.exe @tests --quiet ui::tests::benchmark -- --ignored --nocapture --test-threads=1
            $result = $log | Select-String 'timing_ms,([0-9.,]+)'
            if ($LASTEXITCODE -or !$result) { throw "Benchmark $run failed" }
            if ($run -gt 0) { $result.Matches[0].Groups[1].Value }
        }
        $csv = Join-Path $root 'build/rust-tests/benchmark-ms.csv'
        @(($columns -join ',')) + $rows | Set-Content -Encoding ascii -LiteralPath $csv
        $samples = Import-Csv -LiteralPath $csv
        $median = [ordered]@{}
        foreach ($name in $columns) {
            $times = $samples | ForEach-Object { [double]::Parse($_.$name,[CultureInfo]::InvariantCulture) } | Sort-Object
            $median[$name] = $times[3]
        }
        Write-Host "Median times in milliseconds ($csv)"
        [pscustomobject]$median | Format-Table
    }
} finally {
    $env:BP_WARP = $priorWarp
    $env:FFMPEG_EXE = $priorFFmpeg
    $env:BETTERER_TEST_CACHE = $priorCache
    Pop-Location
    if ($cache) {
        $path = (Resolve-Path -LiteralPath $cache.FullName).Path
        if ([IO.Path]::GetDirectoryName($path) -ne $build.FullName -or [IO.Path]::GetFileName($path) -notmatch '^check-[0-9a-f]{32}$' -or
            (Get-Item -LiteralPath $path).LinkType) { throw 'Unexpected engine test path' }
        Remove-Item -LiteralPath $path -Recurse
    }
}
