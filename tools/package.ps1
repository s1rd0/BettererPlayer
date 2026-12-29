#Requires -Version 7.0
# Write the portable archive directly. Do not retain unpacked package copies.
[CmdletBinding()]
param([string]$Toolchain, [string]$VlcArchive, [string]$VlcSource)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$root=Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    & ./build.ps1 -Toolchain $Toolchain -VlcArchive $VlcArchive -RefreshRuntime
    & ./tools/notices.ps1 -Check
    $exe=Get-Item -LiteralPath 'dist/BettererPlayer-Rust.exe'
    $version=$exe.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+(-[a-z0-9.-]+)?$') {throw 'Invalid player version'}
    $runtime=Get-Content -Raw -LiteralPath 'dist/runtime/runtime.json' | ConvertFrom-Json
    $sourceName="vlc-$($runtime.version).tar.xz"
    $sourceSha='e7cab503d1d7d5849b89d2cf0e1ee60d0ef6d012407791b644b9cfc0cc225fdf'
    if (!$VlcSource) {
        $VlcSource=Join-Path $root "build/videolan/$sourceName"
        if (!(Test-Path -LiteralPath $VlcSource)) {
            $uri="https://download.videolan.org/pub/videolan/vlc/$($runtime.version)/$sourceName"
            $part=Join-Path $root ('build/videolan/'+[guid]::NewGuid().ToString('N')+'.part')
            try {
                Invoke-WebRequest -Uri $uri -OutFile $part -TimeoutSec 300
                if ((Get-FileHash -LiteralPath $part).Hash -ne $sourceSha) {throw 'VLC source checksum mismatch'}
                [IO.File]::Move($part,$VlcSource)
            } finally {
                if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part }
            }
        }
    }
    if ((Get-FileHash -LiteralPath $VlcSource).Hash -ne $sourceSha) {throw "Expected the original $sourceName"}
    $sourcePath=Join-Path $root "dist/$sourceName"
    if (!(Test-Path -LiteralPath $sourcePath) -or (Get-FileHash -LiteralPath $sourcePath).Hash -ne $sourceSha) {
        Copy-Item -LiteralPath $VlcSource -Destination $sourcePath
    }

    $readme=@"
Betterer Player $version for Windows x64

Run BettererPlayer-Rust.exe on its own. It includes libVLC $($runtime.version).
No VLC installation or internet connection is required. The first launch
saves the engine in %LOCALAPPDATA%\BettererPlayer\engines (about 90 MiB).
Later launches reuse these files and repair any missing or damaged files.
Use --vlc-dir "C:\path\to\runtime" to select another compatible engine.

Drop a file on the window or press Ctrl+O. Use Ctrl+L for the queue,
Ctrl+P for Preferences, Ctrl+G for ShockGlass or F1 for all shortcuts.
To change between English and Polish, open Preferences > General >
Interface language. Settings are saved in %LOCALAPPDATA%\BettererPlayer.

Choose the full logo or blue lettering under Preferences > General >
Appearance > App icon. To use the lettering on a Windows shortcut,
open Properties > Change Icon and choose the second icon in the EXE.

Project and Rust source
https://github.com/s1rd0/BettererPlayer/tree/rust

VideoLAN source for the bundled playback libraries and plugins
https://download.videolan.org/pub/videolan/vlc/$($runtime.version)/$sourceName

See LICENSE, ATTRIBUTION.md and the licenses directory for credits and
license texts. This independent project is unaffiliated with VideoLAN.
"@
    $zipName='BettererPlayer-Rust-Windows-x64.zip'
    $zipPath=Join-Path $root "dist/$zipName"
    $tempZip=Join-Path $root ('build/'+[guid]::NewGuid().ToString('N')+'.zip')
    $prefix='BettererPlayer/'
    $dist=Join-Path $root 'dist'
    try {
        $zip=[IO.Compression.ZipFile]::Open($tempZip,[IO.Compression.ZipArchiveMode]::Create)
        try {
            $inputFiles=@($exe) + @(Get-Item -LiteralPath 'LICENSE','ATTRIBUTION.md','assets/brand/betterer.svg','assets/brand/wordmark.svg') +
                @(Get-Item -LiteralPath 'licenses/gpui-APACHE.txt','licenses/libvlc-LGPL.txt','licenses/OFL-Inter.txt','licenses/tweak-ui-MIT.txt','licenses/rust-dependencies.txt') +
                @(Get-Item -LiteralPath 'dist/runtime/COPYING.txt','dist/runtime/AUTHORS.txt','dist/runtime/README.txt','dist/runtime/THANKS.txt')
            foreach ($item in $inputFiles) {
                if ($item.LinkType) { throw "Unexpected link at $($item.Name)" }
                $base=if ($item.FullName.StartsWith($dist+'\')) { $dist } else { $root }
                $path=[IO.Path]::GetRelativePath($base,$item.FullName).Replace('\','/')
                if ($path.StartsWith('runtime/')) { $path='licenses/videolan/'+$item.Name }
                $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$item.FullName,$prefix+$path,[IO.Compression.CompressionLevel]::Optimal)
            }
            $copyright=Join-Path (rustc.exe --print sysroot) 'share/doc/rust/COPYRIGHT-library.html'
            if (Test-Path -LiteralPath $copyright) {
                $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$copyright,$prefix+'licenses/rust-standard-library.html')
            }
            $writer=[IO.StreamWriter]::new($zip.CreateEntry($prefix+'README.txt').Open())
            try { $writer.WriteLine($readme) } finally { $writer.Dispose() }
        } finally { $zip.Dispose() }
        [IO.File]::Move($tempZip,$zipPath,$true)
    } finally {
        if (Test-Path -LiteralPath $tempZip) { Remove-Item -LiteralPath $tempZip }
    }
    $checksums='dist/BettererPlayer-Rust-SHA256SUMS.txt'
    @($exe.FullName,$zipPath,$sourcePath) | ForEach-Object {
        (Get-FileHash -LiteralPath $_).Hash.ToLowerInvariant()+'  '+[IO.Path]::GetFileName($_)
    } | Set-Content -Encoding ascii -LiteralPath $checksums
    Write-Host "Portable build $version"
    Get-Content -LiteralPath $checksums
} finally { Pop-Location }
