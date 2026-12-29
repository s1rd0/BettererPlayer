#Requires -Version 7.0
# Compare the packaged player and a separate portable copy of VLC.
[CmdletBinding()]
param(
    [ValidateRange(1, 60)] [int]$IdleRounds = 12,
    [ValidateRange(1, 60)] [int]$VideoRounds = 8,
    [string]$VlcArchive,
    [switch]$DirectVideo,
    [switch]$Pilot
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows' }
$root = Split-Path -Parent $PSScriptRoot
$build = Get-Item -LiteralPath (Join-Path $root 'build')
if ($build.LinkType) { throw 'Expected a local build directory' }
if (!$VlcArchive) { $VlcArchive = Join-Path $build.FullName 'videolan/vlc-3.0.24-win64.zip' }
$zip = (Resolve-Path -LiteralPath $VlcArchive).Path
if ((Get-FileHash -LiteralPath $zip).Hash -ne 'fcf30850371ad10c9373cc4f0f4501e7dee49e3e9ae9f20c72fb2661a1ca6323') {
    throw 'Expected the original VideoLAN VLC 3.0.24 win64 ZIP'
}
$betterer = (Resolve-Path -LiteralPath (Join-Path $root 'dist/BettererPlayer-Rust.exe')).Path
$cases = [ordered]@{
    'idle' = ''
    '1080p60' = (Resolve-Path -LiteralPath (Join-Path $root 'build/stress/1080p60 H264.mp4')).Path
    '2160p24' = (Resolve-Path -LiteralPath (Join-Path $root 'build/stress/4K H264.mp4')).Path
}
if (!('PlayerProbe' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'PlayerProbe.cs') }
$runId = [guid]::NewGuid().ToString('N')
$temp = Join-Path $build.FullName ('vlc-test-' + $runId)
$results = Join-Path $build.FullName 'rust-tests'
$null = [IO.Directory]::CreateDirectory($results)
if ((Get-Item -LiteralPath $results).LinkType) { throw 'Expected a local results directory' }
$out = Join-Path $results ('comparison-' + $runId + '.csv')
$options = @(
    '--ignore-config', '--intf qt', '--no-one-instance', '--no-qt-privacy-ask',
    '--no-qt-updates-notif', '--no-qt-system-tray', '--no-qt-recentplay',
    '--no-qt-video-autoresize', '--no-metadata-network-access', '--no-media-library',
    '--no-video-title-show'
) -join ' '

# Record increasing Windows counters without interpreting them as GPU load.
# A missing or unchanged counter does not rule out hardware acceleration.
function Get-EngineActivity($before, $after, [int]$processId) {
    $activity = @{ Video = $null; Graphics = $null }
    if ($null -eq $before -or $null -eq $after) { return $activity }
    $prefix = 'pid_' + $processId + '_'
    foreach ($entry in $before.Values) {
        $key = $entry.InstanceName
        if (!$key.StartsWith($prefix) -or !$after.Contains($key)) { continue }
        if ($key -match 'engtype_Video\s*(Codec|Decode)') { $kind = 'Video' }
        elseif ($key -match 'engtype_3D$') { $kind = 'Graphics' }
        else { continue }
        if ($after[$key].RawValue -gt $entry.RawValue) { $activity[$kind] = $true }
        elseif ($null -eq $activity[$kind]) { $activity[$kind] = $false }
    }
    return $activity
}

function Measure-PlayerRun([string]$name, [string]$scene, [int]$round, [int]$position) {
    $file = $cases[$scene]
    $clip = [IO.Path]::GetFileNameWithoutExtension($file)
    if ($name.StartsWith('BP')) {
        $preset = @('welcome=1', 'language=1', 'winW=1280', 'winH=720', 'maximize=0', 'rememberSize=0')
        if ($name -ne 'BP-direct') { $preset += 'gpuVideo=0' }
        if ($name -eq 'BP-auto') { $preset += 'hwDecode=1', 'subEnabled=0' }
        [IO.File]::WriteAllLines((Join-Path $profileDir 'settings.txt'), [string[]]$preset)
        $exe = $betterer
        $parameters = '--profile-dir "' + $profileDir + '"'
        $title = 'Betterer Player'
    } else {
        $exe = $vlc
        $parameters = $options
        if ($name -eq 'VLC-cpu') { $parameters += ' --avcodec-hw=none' }
        $title = 'VLC'
    }
    if ($file) { $parameters += ' "' + $file + '"' }
    Write-Verbose "Launching $scene $name, round $round"
    try {
        $start = $probe.Start($exe, $parameters, $title)
        $process = $probe.Child
        [Threading.Thread]::Sleep(1000)
        $probe.CheckWindow($clip)
        $privateTotal = $workingTotal = 0L
        if ($gpu) { $before = $gpu.ReadCategory()['Running Time'] }
        $process.Refresh()
        $cycles = $probe.Cycles()
        $cpu = $process.TotalProcessorTime.TotalMilliseconds
        $watch = [Diagnostics.Stopwatch]::StartNew()
        for ($i = 1; $i -le 12; ++$i) {
            [Threading.Thread]::Sleep([Math]::Max(0, [int](250 * $i - $watch.Elapsed.TotalMilliseconds)))
            $process.Refresh()
            $privateTotal += $process.PrivateMemorySize64
            $workingTotal += $process.WorkingSet64
        }
        $used = $process.TotalProcessorTime.TotalMilliseconds - $cpu
        $watch.Stop()
        $cycles = $probe.Cycles() - $cycles
        if ($gpu) { $after = $gpu.ReadCategory()['Running Time'] }
        $usage = Get-EngineActivity $before $after $process.Id
        $probe.CheckWindow($clip)
        $dll = $process.Modules.ModuleName
        if ($dll -notcontains 'libvlc.dll') { throw 'Missing playback engine' }
        $output = $dll -match '^lib(vmem|direct3d11|direct3d9|glwin32|wingdi|drawable)_plugin\.dll$'
        $accel = $dll -match '^lib(d3d11va|dxva2)_plugin\.dll$'
        if ($file -and ($cycles -le 0 -or $watch.Elapsed.TotalSeconds -gt 3.2)) {
            throw 'Playback stalled or sampling interval too long'
        }
        if ($file -and ($dll -notcontains 'libavcodec_plugin.dll' -or !$output)) {
            throw "$name did not load a decoder and video output"
        }
        $row = [PSCustomObject]@{
            Case = $scene
            Round = $round
            Position = $position
            Player = $name
            ReadyMs = [Math]::Round($start, 2)
            SampleMs = [Math]::Round($watch.Elapsed.TotalMilliseconds, 2)
            CpuMsPerSec = [Math]::Round($used / $watch.Elapsed.TotalSeconds, 2)
            PrivateMiB = [Math]::Round($privateTotal / 12 / 1MB, 2)
            WorkingMiB = [Math]::Round($workingTotal / 12 / 1MB, 2)
            VideoActive = $usage.Video
            GraphicsActive = $usage.Graphics
            OutputModule = ($output -replace '^lib|_plugin\.dll$', '') -join '+'
            AccelModule = ($accel -replace '^lib|_plugin\.dll$', '') -join '+'
        }
        foreach ($prop in $row.PSObject.Properties) {
            if ($prop.Value -is [double]) {
                $prop.Value = $prop.Value.ToString('0.00', [Globalization.CultureInfo]::InvariantCulture)
            }
        }
        $row
    } finally {
        $probe.Stop()
    }
}

$null = New-Item -ItemType Directory -Path $temp
$probe = $null
try {
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $temp)
    $vlcDir = Join-Path $temp 'vlc-3.0.24'
    $vlc = (Get-Item -LiteralPath (Join-Path $vlcDir 'vlc.exe')).FullName
    $portable = Join-Path $vlcDir 'portable'
    $profileDir = Join-Path $temp 'profile'
    $null = New-Item -ItemType Directory -Path $portable, $profileDir
    $generator = Start-Process -FilePath (Join-Path $vlcDir 'vlc-cache-gen.exe') -WorkingDirectory $vlcDir `
        -ArgumentList '""' -PassThru -Wait -WindowStyle Hidden
    if ($generator.ExitCode -or (Get-Item -LiteralPath (Join-Path $vlcDir 'plugins/plugins.dat')).Length -lt 100000) {
        throw 'VLC plug-in cache generation failed'
    }
    $gpu = $null
    if ([Diagnostics.PerformanceCounterCategory]::Exists('GPU Engine')) {
        $gpu = [Diagnostics.PerformanceCounterCategory]::new('GPU Engine')
        $null = $gpu.ReadCategory()
    }
    $probe = [PlayerProbe]::new()
    foreach ($scene in $cases.Keys) {
        $players = @('BP-default', 'VLC-auto')
        $rounds = $IdleRounds
        if ($cases[$scene]) {
            $players += $(if ($DirectVideo) { 'BP-direct' } else { 'BP-auto' }), 'VLC-cpu'
            $rounds = $VideoRounds
        }
        if ($Pilot) { $rounds = 0 }
        # Round zero warms the engine files and plug-in caches. Cyclic shifts
        # put each player in each position equally often across four rounds.
        for ($r = 0; $r -le $rounds; ++$r) {
            for ($j = 0; $j -lt $players.Count; ++$j) {
                $name = $players[($r + $j) % $players.Count]
                $run = Measure-PlayerRun $name $scene $r ($j + 1)
                Write-Host ("{0} {1,2} {2,-10} {3,6} ms {4,7} CPU ms/s {5,6} MiB {6} {7} V:{8} 3D:{9}" -f
                    $scene, $r, $name, $run.ReadyMs, $run.CpuMsPerSec, $run.PrivateMiB, $run.OutputModule, $run.AccelModule, $run.VideoActive, $run.GraphicsActive)
                if ($r -gt 0) { $run | Export-Csv -LiteralPath $out -Append }
            }
        }
    }
    if (!$Pilot) { Write-Host "Measured samples saved to $out" }
} finally {
    if ($null -ne $probe) { $probe.Dispose() }
    $dir = Get-Item -LiteralPath $temp -Force
    if ($dir.Parent.FullName -ne $build.FullName -or $dir.Name -cne "vlc-test-$runId" -or $dir.LinkType -or
        (Get-ChildItem -LiteralPath $dir.FullName -Force -Recurse -Attributes ReparsePoint)) {
        throw 'Unexpected test path. Check the temporary directory manually.'
    }
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
