# Build the Windows x64 release from the player and a verified VideoLAN archive.
[CmdletBinding()]
param([string]$Toolchain, [string]$VlcArchive, [string]$VlcSource)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$root=Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    & ./build.ps1 -Toolchain $Toolchain -VlcArchive $VlcArchive -RefreshRuntime
    $exe=Get-Item -LiteralPath 'dist/BettererPlayer.exe'
    $version=$exe.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected a semantic release version'}
    $runtime=Get-Content -Raw -LiteralPath 'dist/runtime/runtime.json' | ConvertFrom-Json
    $sourceName="vlc-$($runtime.version).tar.xz"
    $sourceSha='e7cab503d1d7d5849b89d2cf0e1ee60d0ef6d012407791b644b9cfc0cc225fdf'
    if (!$VlcSource) {
        $VlcSource=Join-Path $root "build/videolan/$sourceName"
        if (!(Test-Path -LiteralPath $VlcSource)) {
            $uri="https://download.videolan.org/pub/videolan/vlc/$($runtime.version)/$sourceName"
            $part=Join-Path $root ('build/videolan/'+[guid]::NewGuid().ToString('N')+'.part')
            Invoke-WebRequest -Uri $uri -OutFile $part -TimeoutSec 300
            if ((Get-FileHash -LiteralPath $part).Hash -ne $sourceSha) {throw 'VLC source checksum mismatch'}
            [IO.File]::Move($part,$VlcSource)
        }
    }
    if ((Get-FileHash -LiteralPath $VlcSource).Hash -ne $sourceSha) {throw "Expected the original $sourceName"}
    $sourcePath=Join-Path $root "dist/$sourceName"
    if ((Resolve-Path -LiteralPath $VlcSource).Path -ne $sourcePath) {
        Copy-Item -LiteralPath $VlcSource -Destination $sourcePath -Force
    }

    $work=Join-Path $root ('build/package-'+[guid]::NewGuid().ToString('N').Substring(0,8))
    $player=Join-Path $work 'BettererPlayer'
    $null=New-Item -ItemType Directory -Path "$player/licenses" -Force
    # Deliberately exclude prior releases, test outputs and user profiles.
    Copy-Item -LiteralPath $exe.FullName,'LICENSE','ATTRIBUTION.md' -Destination $player
    Copy-Item -LiteralPath 'dist/runtime' -Destination $player -Recurse
    foreach($name in 'gpui-APACHE.txt','libvlc-LGPL.txt','OFL-Inter.txt','tweak-ui-MIT.txt'){
        Copy-Item -LiteralPath "licenses/$name" -Destination "$player/licenses"
    }
    @"
Betterer Player $version for Windows x64

Extract the whole ZIP and start BettererPlayer.exe. Keep the runtime folder
next to it. No separate installation of VLC or a codec pack is required.

Drop a file on the window or press Ctrl+O. Press Ctrl+L for the queue,
Ctrl+P for Preferences, Ctrl+G for ShockGlass or F1 for all shortcuts.
Use Preferences > General > Interface language to switch between English
and Polish. Settings are saved in %LOCALAPPDATA%\BettererPlayer.

Project and release notes
https://github.com/s1rd0/BettererPlayer/releases/tag/v$version

Player source
https://github.com/s1rd0/BettererPlayer/archive/refs/tags/v$version.zip

VideoLAN source for the included libVLC $($runtime.version) and plugins
https://github.com/s1rd0/BettererPlayer/releases/download/v$version/$sourceName

See LICENSE, ATTRIBUTION.md, licenses and runtime/COPYING.txt for credits
and license texts. This independent project is unaffiliated with VideoLAN.
"@ | Set-Content -LiteralPath "$player/README.txt" -Encoding utf8NoBOM
    $zipName='BettererPlayer-Windows-x64.zip'
    $zipPath=Join-Path $root "dist/$zipName"
    $tempZip=Join-Path $work $zipName
    [IO.Compression.ZipFile]::CreateFromDirectory($player,$tempZip,[IO.Compression.CompressionLevel]::Optimal,$true)
    [IO.File]::Move($tempZip,$zipPath,$true)
    @($zipPath,$sourcePath) | ForEach-Object {
        (Get-FileHash -LiteralPath $_).Hash.ToLowerInvariant()+'  '+[IO.Path]::GetFileName($_)
    } | Set-Content -Encoding ascii -LiteralPath 'dist/SHA256SUMS.txt'
    Write-Host "Release $version"
    Get-Content -LiteralPath 'dist/SHA256SUMS.txt'
} finally { Pop-Location }
