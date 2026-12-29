# Exercise the exact executable distributed in the ZIP and its app-local DLLs.
[CmdletBinding()]
param(
    [string]$Zip='dist/BettererPlayer-Windows-x64.zip',
    [string]$Video='build/samples/A Lake at Sunset.mp4'
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$archive=(Resolve-Path -LiteralPath $Zip).Path
$sample=(Resolve-Path -LiteralPath $Video).Path
$folder=Join-Path $root ('build/portable-'+[guid]::NewGuid().ToString('N').Substring(0,8))
$destination=Join-Path $folder 'Próba Łódź'
$unbundled=Join-Path $folder 'No runtime'
$null=New-Item -ItemType Directory -Force -Path $destination,$unbundled
[IO.Compression.ZipFile]::ExtractToDirectory($archive,$destination)
$exe=Join-Path $destination 'BettererPlayer/BettererPlayer.exe'
$runtime=Join-Path $destination 'BettererPlayer/runtime'
$manifest=Get-Content -Raw -LiteralPath "$runtime/runtime.json" | ConvertFrom-Json
$plugins=Get-ChildItem -LiteralPath "$runtime/plugins" -Filter '*.dll' -File -Recurse
if ($plugins.Count -ne $manifest.plugins -or $plugins.Count -lt 200 -or
    (Get-ChildItem -LiteralPath $destination -Filter '*.exe' -File -Recurse).Count -ne 1) {
    throw 'Unexpected release contents'
}
function Test-AppLocalEngine([string]$Program, [int]$Expected) {
    $psi=[Diagnostics.ProcessStartInfo]::new()
    $psi.FileName=$Program
    $psi.ArgumentList.Add('--check-runtime')
    $psi.ArgumentList.Add($sample)
    $psi.UseShellExecute=$false
    $psi.CreateNoWindow=$true
    $psi.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $psi.WorkingDirectory=$folder
    # Change only this child's environment. Host settings and VLC stay intact.
    $psi.Environment['PATH']=[Environment]::SystemDirectory
    $psi.Environment['ProgramFiles']=$unbundled
    $psi.Environment['ProgramW6432']=$unbundled
    $psi.Environment['VLC_PLUGIN_PATH']=Join-Path $unbundled 'plugins'
    $psi.Environment['VLC_DATA_PATH']=$unbundled
    $process=[Diagnostics.Process]::Start($psi)
    try {
        if (!$process.WaitForExit(20000)) {
            $process.Kill()
            throw 'The packaged runtime check timed out'
        }
        if ($process.ExitCode -ne $Expected) {
            throw "Expected exit code $Expected, received $($process.ExitCode)"
        }
    } finally { $process.Dispose() }
}
$index=Join-Path $runtime 'plugins/plugins.dat'
$hash=(Get-FileHash -LiteralPath $index).Hash
Test-AppLocalEngine $exe 0
if ((Get-FileHash -LiteralPath $index).Hash -ne $hash) {throw 'The bundled index was modified'}
Write-Host "PASS Decoded a video from a relocated ZIP with libVLC $($manifest.version) and $($plugins.Count) plugins"
# The same executable on its own must report missing files, even on a VLC host.
Copy-Item -LiteralPath $exe -Destination $unbundled
Test-AppLocalEngine (Join-Path $unbundled 'BettererPlayer.exe') 3
Write-Host 'PASS Detected an incomplete extraction without falling back to system VLC'
# A missing cache may be rebuilt by scanning the local modules.
Rename-Item -LiteralPath $index -NewName 'offline-index.bin'
Test-AppLocalEngine $exe 0
Write-Host 'PASS Local plugin discovery without a prebuilt index'
