#Requires -Version 7.0
# Test the shipping EXE by itself before opening the optional ZIP.
[CmdletBinding()]
param(
    [string]$Program='dist/BettererPlayer-Rust.exe',
    [string]$Zip='dist/BettererPlayer-Rust-Windows-x64.zip',
    [string]$Video='build/samples/A Lake at Sunset.mp4'
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$binary=(Resolve-Path -LiteralPath $Program).Path
$archive=(Resolve-Path -LiteralPath $Zip).Path
$sample=(Resolve-Path -LiteralPath $Video).Path

function Start-EngineCheck([string]$Exe, [string[]]$Flags=@('--check-runtime')) {
    $psi=[Diagnostics.ProcessStartInfo]::new()
    $psi.FileName=$Exe
    foreach ($flag in $Flags) { $psi.ArgumentList.Add($flag) }
    $psi.ArgumentList.Add($sample)
    $psi.UseShellExecute=$false
    $psi.CreateNoWindow=$true
    $psi.RedirectStandardError=$true
    $psi.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $psi.WorkingDirectory=$folder
    # Change only this child's environment. Host settings and VLC stay intact.
    $psi.Environment['PATH']=[Environment]::SystemDirectory
    $psi.Environment['ProgramFiles']=$single
    $psi.Environment['ProgramW6432']=$single
    $psi.Environment['VLC_PLUGIN_PATH']=Join-Path $single 'plugins'
    $psi.Environment['VLC_DATA_PATH']=$single
    $psi.Environment['BETTERER_TEST_CACHE']=$cache
    $process=[Diagnostics.Process]::Start($psi)
    [pscustomobject]@{ Process=$process; Errors=$process.StandardError.ReadToEndAsync() }
}
function Wait-EngineCheck($Check, [int]$Expected=0) {
    $process=$Check.Process
    try {
        if (!$process.WaitForExit(70000)) {
            $process.Kill()
            $process.WaitForExit()
            throw 'The packaged runtime check timed out'
        }
        if ($process.ExitCode -ne $Expected) {
            throw "Expected exit code $Expected, received $($process.ExitCode). $($Check.Errors.Result)"
        }
    } finally { $process.Dispose() }
}

$build=Get-Item -LiteralPath (Join-Path $root 'build')
if ($build.LinkType) { throw 'Expected a local build directory' }
$folder=Join-Path $build.FullName ('portable-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $folder
try {
    $single=Join-Path $folder 'Próba Łódź'
    $cache=Join-Path $folder 'Local AppData'
    $null=New-Item -ItemType Directory -Path $single,$cache
    $exe=Join-Path $single 'BettererPlayer-Rust.exe'
    Copy-Item -LiteralPath $binary -Destination $exe
    $first=Start-EngineCheck $exe
    try { Wait-EngineCheck (Start-EngineCheck $exe) }
    finally { Wait-EngineCheck $first }

    $store=Join-Path $cache 'BettererPlayer/engines'
    $engines=@(Get-ChildItem -LiteralPath $store -Directory)
    if ($engines.Count -ne 1 -or $engines[0].Name -notmatch '^vlc-3\.0\.24-[0-9a-f]{24}$' -or
        (Get-ChildItem -LiteralPath $cache -Attributes ReparsePoint -Force -Recurse)) {
        throw 'Expected one private engine directory'
    }
    $runtime=$engines[0].FullName
    $manifest=Get-Content -Raw -LiteralPath "$runtime/runtime.json" | ConvertFrom-Json
    $plugins=Get-ChildItem -LiteralPath "$runtime/plugins" -Filter '*.dll' -File -Recurse
    if ($plugins.Count -ne $manifest.plugins -or $plugins.Count -lt 200 -or
        !(Test-Path -LiteralPath "$runtime/licenses/rust-dependencies.txt") -or
        !(Test-Path -LiteralPath "$runtime/COPYING.txt") -or
        (Get-ChildItem -LiteralPath $single -Force).Count -ne 1) {
        throw 'Incomplete engine or unexpected files beside the standalone EXE'
    }
    Write-Host "PASS Two simultaneous first launches decoded a video with libVLC $($manifest.version) and $($plugins.Count) plugins"

    # A warm launch must leave all verified files in place.
    $index=Join-Path $runtime 'plugins/plugins.dat'
    $plugin=Join-Path $runtime 'plugins/video_output/libvmem_plugin.dll'
    $hash=(Get-FileHash -LiteralPath $plugin).Hash
    $times=@{}
    foreach ($item in Get-ChildItem -LiteralPath $runtime -Recurse -File) {
        $times[$item.FullName]=$item.LastWriteTimeUtc
    }
    Wait-EngineCheck (Start-EngineCheck $exe @('--window-test'))
    Wait-EngineCheck (Start-EngineCheck $exe @('--window-test','--warp'))
    foreach ($name in $times.Keys) {
        if ((Get-Item -LiteralPath $name).LastWriteTimeUtc -ne $times[$name]) { throw "Rewrote a valid file at $name" }
    }
    Write-Host 'PASS Hidden window with hardware or fallback graphics, forced WARP and unchanged warm cache'

    # Keep the byte count intact to make sure the digest is actually checked.
    $bytes=[IO.File]::ReadAllBytes($plugin)
    $bytes[0]=$bytes[0] -bxor 255
    [IO.File]::WriteAllBytes($plugin,$bytes)
    Remove-Item -LiteralPath $index
    Wait-EngineCheck (Start-EngineCheck $exe)
    if ((Get-FileHash -LiteralPath $index).Hash -ne $manifest.index -or (Get-FileHash -LiteralPath $plugin).Hash -ne $hash) {
        throw 'Missing index or damaged DLL was not repaired'
    }
    Write-Host 'PASS Recovered the missing index and restored a modified DLL from the EXE'

    Wait-EngineCheck (Start-EngineCheck $exe @('--check-runtime','--vlc-dir',$single)) 3
    Wait-EngineCheck (Start-EngineCheck $exe @('--check-runtime','--vlc-dir',$runtime))
    Write-Host 'PASS Rejected an incomplete explicit engine and accepted a valid one'

    $destination=Join-Path $folder 'Optional ZIP'
    [IO.Compression.ZipFile]::ExtractToDirectory($archive,$destination)
    $unzipped=Join-Path $destination 'BettererPlayer/BettererPlayer-Rust.exe'
    if ((Get-FileHash -LiteralPath $unzipped).Hash -ne (Get-FileHash -LiteralPath $exe).Hash -or
        (Get-ChildItem -LiteralPath $destination -Filter '*.exe' -File -Recurse).Count -ne 1 -or
        (Get-ChildItem -LiteralPath $destination -Filter '*.dll' -File -Recurse) -or
        (Test-Path -LiteralPath "$destination/BettererPlayer/runtime") -or
        !(Test-Path -LiteralPath "$destination/BettererPlayer/licenses/videolan/COPYING.txt") -or
        !(Test-Path -LiteralPath "$destination/BettererPlayer/assets/brand/betterer.svg") -or
        !(Test-Path -LiteralPath "$destination/BettererPlayer/assets/brand/wordmark.svg") -or
        !(Test-Path -LiteralPath "$destination/BettererPlayer/README.txt")) {
        throw 'Unexpected release contents or mismatched binaries'
    }
    Wait-EngineCheck (Start-EngineCheck $unzipped)
    Write-Host 'PASS ZIP contains the same standalone EXE, instructions and licenses without duplicate libraries'
} finally {
    $path=(Resolve-Path -LiteralPath $folder).Path
    if ([IO.Path]::GetDirectoryName($path) -ne $build.FullName -or [IO.Path]::GetFileName($path) -notmatch '^portable-[0-9a-f]{32}$' -or
        (Get-Item -LiteralPath $path).LinkType) { throw 'Unexpected portable test path' }
    Remove-Item -LiteralPath $path -Recurse
}
