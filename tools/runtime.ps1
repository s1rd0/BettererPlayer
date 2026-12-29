# Assemble an app-local libVLC from the official Windows x64 distribution.
# This script only runs during a build. Playback never downloads anything.
[CmdletBinding()]
param(
    [ValidateSet('dist','build')][string]$Destination='dist',
    [string]$Archive,
    [switch]$Refresh
)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$root=Split-Path -Parent $PSScriptRoot
$version='3.0.24'
$sha='fcf30850371ad10c9373cc4f0f4501e7dee49e3e9ae9f20c72fb2661a1ca6323'
$name="vlc-$version-win64.zip"
$cache=Join-Path $root 'build/videolan'
$null=New-Item -ItemType Directory -Force -Path $cache
foreach ($folder in (Join-Path $root 'build'),$cache,(Join-Path $root $Destination)) {
    if ((Test-Path -LiteralPath $folder) -and (Get-Item -LiteralPath $folder).LinkType) {
        throw "Expected a local build directory at $folder"
    }
}
$out=Join-Path $root "$Destination/runtime"
$manifest=Join-Path $out 'runtime.json'
$scriptHash=(Get-FileHash -LiteralPath $PSCommandPath).Hash
$ready=Test-Path -LiteralPath $manifest -PathType Leaf
if ($ready -and !$Refresh) {
    $meta=Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json
    if ($meta.version -eq $version -and $meta.build -eq $scriptHash -and $meta.archive -eq $sha -and
        (Test-Path -LiteralPath "$out/libvlc.dll") -and (Test-Path -LiteralPath "$out/libvlccore.dll") -and
        (Test-Path -LiteralPath "$out/plugins/plugins.dat") -and (Get-FileHash -LiteralPath "$out/plugins/plugins.dat").Hash -eq $meta.index -and
        (Get-ChildItem -LiteralPath "$out/plugins" -Filter '*.dll' -File -Recurse).Count -eq $meta.plugins) {
        Write-Host "Using local libVLC $version ($($meta.plugins) plugins)"
        return
    }
}
if (!$Archive) {
    $Archive=Join-Path $cache $name
    if (!(Test-Path -LiteralPath $Archive)) {
        $url="https://download.videolan.org/pub/videolan/vlc/$version/win64/$name"
        Write-Host "Downloading $name from VideoLAN"
        $download=Join-Path $cache ("download-"+[guid]::NewGuid().ToString('N')+'.part')
        try {
            Invoke-WebRequest -Uri $url -OutFile $download -TimeoutSec 300
            if ((Get-FileHash -LiteralPath $download).Hash -ne $sha){throw "SHA-256 mismatch for $name"}
            [IO.File]::Move($download,$Archive)
        } finally {
            if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download }
        }
    }
}
$Archive=(Resolve-Path -LiteralPath $Archive).Path
if ((Get-FileHash -LiteralPath $Archive).Hash -ne $sha) {throw "Expected official VideoLAN $name with SHA-256 $sha"}
# Only retain modules used by playback, local conversion and snapshots.
# Keep demuxers, text renderers, decoders, audio devices and video filters.
$skipFolders=@('gui','services_discovery','visualization','control','video_splitter')
$keepOnly=@{
    access_output=@('file','dummy')
    stream_out=@('standard','transcode','duplicate','dummy','description','display')
    video_output=@('vmem','vdummy','direct3d11','direct3d9','drawable','winhibit')
    misc=@('gnutls','xml','stats','logger')
}
$skipNames=@('libvnc_plugin.dll','libscreen_plugin.dll','libaccess_wasapi_plugin.dll',
    'libsatip_plugin.dll','librist_plugin.dll','libdcp_plugin.dll','libdtv_plugin.dll',
    'libdemux_chromecast_plugin.dll','libx265_plugin.dll','libx26410b_plugin.dll')
# Build in an isolated directory and keep the utility out of the shipped folder.
$stage=Join-Path $cache ('stage-'+[guid]::NewGuid().ToString('N'))
$files=Join-Path $stage 'runtime'
$tool=Join-Path $files 'vlc-cache-gen.exe'
$null=New-Item -ItemType Directory -Path $files -Force
$preserveStage=$false
try {
    $zip=[IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        foreach ($entry in $zip.Entries) {
            $path=$entry.FullName.Replace('\','/')
            if (!$path.StartsWith("vlc-$version/") -or !$entry.Name) {continue}
            $path=$path.Substring("vlc-$version/".Length)
            if ($path -eq 'vlc-cache-gen.exe') {
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$tool)
                continue
            }
            if ($path -match '^plugins/([a-z0-9_]+)/lib([a-z0-9_-]+)_plugin\.dll$') {
                $group=$Matches[1];$module=$Matches[2]
                if ($group -in $skipFolders -or $entry.Name -in $skipNames) {continue}
                if ($module.StartsWith($group+'_')) {$module=$module.Substring($group.Length+1)}
                if ($keepOnly.ContainsKey($group) -and $module -notin $keepOnly[$group]) {continue}
            } elseif ($path -notin @('libvlc.dll','libvlccore.dll','COPYING.txt','AUTHORS.txt','THANKS.txt','README.txt') -and
                      $path -notmatch '^hrtfs/[A-Za-z0-9_.-]+\.sofa$' -and
                      $path -notmatch '^plugins/access/libbluray-[A-Za-z0-9_.-]+\.jar$') {continue}
            $target=Join-Path $files $path
            $null=[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$target)
        }
    } finally { $zip.Dispose() }
    foreach ($group in $keepOnly.Keys) {
        foreach ($module in $keepOnly[$group]) {
            $prefix=if ($group -in 'access_output','stream_out') { $group+'_' } else { '' }
            if (!(Test-Path -LiteralPath "$files/plugins/$group/lib$prefix${module}_plugin.dll")) {
                throw "Missing $group module $module"
            }
        }
    }
    # cachegen accepts a narrow argv on Windows. Use its own adjacent plugins
    # directory and an empty extra search path, so Unicode paths stay intact.
    $generator=Start-Process -FilePath $tool -WorkingDirectory $files -ArgumentList '""' -PassThru -Wait -WindowStyle Hidden
    Remove-Item -LiteralPath $tool
    $index=Join-Path $files 'plugins/plugins.dat'
    if ($generator.ExitCode -or !(Test-Path -LiteralPath $index) -or (Get-Item -LiteralPath $index).Length -lt 100000) {
        throw 'VideoLAN plugin cache generation failed'
    }
    $modules=Get-ChildItem -LiteralPath "$files/plugins" -File -Filter '*.dll' -Recurse
    $plugins=$modules.Count
    if($plugins -lt 200){throw 'Incomplete runtime'}
    $names=[Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($index))
    foreach($module in $modules) {
        if (!$names.Contains($module.Name)) {throw "Unindexed plugin $($module.Name)"}
    }
    [ordered]@{version=$version;build=$scriptHash;archive=$sha;plugins=$plugins;index=(Get-FileHash -LiteralPath $index).Hash} | ConvertTo-Json |
        Set-Content -LiteralPath (Join-Path $files 'runtime.json') -Encoding utf8NoBOM
    $null=[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($out))
    if (Test-Path -LiteralPath $out) {
        if (!$ready -or (Get-Item -LiteralPath $out).LinkType) {
            throw "Unrecognized runtime directory at $out. Rename it before building."
        }
        # The previous directory can be discarded only when all old library
        # files match the verified distribution. Leave local additions intact.
        $old=Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json
        if ($old.archive -ne $sha) { throw 'Keep the previous runtime in a separate folder before upgrading.' }
        foreach ($entry in Get-ChildItem -LiteralPath $out -Recurse -Force) {
            $relative=[IO.Path]::GetRelativePath($out,$entry.FullName)
            $fresh=Join-Path $files $relative
            if ($entry.LinkType -or !(Test-Path -LiteralPath $fresh)) {
                throw "Preserving unexpected runtime entry $relative. Move it before building."
            }
            if ($entry.PSIsContainer -or $entry.FullName -eq $manifest) { continue }
            $expected=if ($relative -eq 'plugins\plugins.dat') { $old.index } else { (Get-FileHash -LiteralPath $fresh).Hash }
            if ((Get-FileHash -LiteralPath $entry.FullName).Hash -ne $expected) {
                throw "Preserving changed runtime file $relative. Move it before building."
            }
        }
        $prior=Join-Path $stage 'previous-runtime'
        [IO.Directory]::Move($out,$prior)
        $preserveStage=$true
    }
    try {
        [IO.Directory]::Move($files,$out)
        $preserveStage=$false
    } catch {
        if ($preserveStage -and !(Test-Path -LiteralPath $out)) {
            [IO.Directory]::Move($prior,$out)
            $preserveStage=$false
        }
        throw
    }
    Write-Host "Prepared portable libVLC $version ($plugins plugins)"
} finally {
    if (!$preserveStage -and (Test-Path -LiteralPath $stage)) {
        $path=(Resolve-Path -LiteralPath $stage).Path
        if ([IO.Path]::GetDirectoryName($path) -ne $cache -or [IO.Path]::GetFileName($path) -notmatch '^stage-[0-9a-f]{32}$' -or
            (Get-Item -LiteralPath $path).LinkType) { throw 'Unexpected staging path' }
        Remove-Item -LiteralPath $path -Recurse
    }
}
