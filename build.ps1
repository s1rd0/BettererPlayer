[CmdletBinding()]
param([string]$Toolchain, [switch]$DebugBuild, [switch]$Diagnostics, [string]$Name='BettererPlayer', [string]$VlcArchive, [switch]$RefreshRuntime)
$ErrorActionPreference = 'Stop'
if ($Name -notmatch '^[A-Za-z0-9._-]+$') { throw 'Invalid build name' }
Push-Location -LiteralPath $PSScriptRoot
try {
    if ($Toolchain) {
        $Toolchain = (Resolve-Path -LiteralPath $Toolchain).Path
        Push-Location -LiteralPath (Split-Path (Split-Path (Split-Path $Toolchain)))
        try { . $Toolchain } finally { Pop-Location }
    }
    if (!(Get-Command cl.exe -ErrorAction SilentlyContinue) -or $env:VSCMD_ARG_TGT_ARCH -eq 'x86') {
        $where = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
        if (Test-Path -LiteralPath $where) {
            $vs = & $where -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
            if ($vs) {
                Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
                Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
            }
        }
    }
    if (!(Get-Command cl.exe -ErrorAction SilentlyContinue) -or !(Get-Command fxc.exe -ErrorAction SilentlyContinue)) {
        throw 'Use an x64 Developer PowerShell with MSVC and the Windows SDK (cl.exe, rc.exe and fxc.exe).'
    }
    $null = Get-Command cl.exe, link.exe, rc.exe, fxc.exe
    $null = New-Item -ItemType Directory -Force -Path 'build','dist'
    $destination=if ($Diagnostics) {'build'} else {'dist'}
    & ./tools/runtime.ps1 -Destination $destination -Archive $VlcArchive -Refresh:$RefreshRuntime
    foreach ($stage in 'vs','ps') {
        $entry = if ($stage -eq 'vs') {'morph_vertex'} else {'morph_fragment'}
        $sym = 'shock' + $stage.ToUpperInvariant()
        $header = "build/morph_$stage.h"
        if (!(Test-Path $header) -or (Get-ChildItem shockglass/*.hlsl | Where-Object LastWriteTime -GT (Get-Item $header).LastWriteTime)) {
            & fxc.exe /nologo /T "$($stage)_5_0" /E $entry /O3 /Fh $header /Vn $sym shockglass/morph.hlsl
            if ($LASTEXITCODE) {throw 'HLSL build failed'}
        }
    }
    # Store the original PNG verbatim in a Windows icon container.
    $icon = [IO.File]::ReadAllBytes((Resolve-Path ./assets/title-logo.png).Path)
    $stream = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $PSScriptRoot 'build/player.ico')))
    try {
        $stream.Write([byte[]](0,0,1,0,1,0,24,24,0,0,1,0,32,0))
        $stream.Write([int]$icon.Length)
        $stream.Write([int]22)
        $stream.Write($icon)
    } finally { $stream.Dispose() }
    $lines = @('1 ICON "build/player.ico"','1 24 "src/player.manifest"','10 RCDATA "assets/Inter-Regular.ttf"','#include "src/version.rc"')
    $map = @()
    $i=101
    foreach ($asset in (Get-ChildItem assets/*.png | Sort-Object Name)) {
        $lines += "$i RCDATA ""assets/$($asset.Name)"""
        $map += "{""$($asset.BaseName)"",$i},"
        $i++
    }
    $lines | Set-Content -Encoding ascii -LiteralPath build/player.rc
    $map | Set-Content -Encoding ascii -LiteralPath build/resources.inc
    & rc.exe /nologo /fo build/player.res build/player.rc
    if ($LASTEXITCODE) {throw 'Resource build failed'}
    $flags = if ($DebugBuild) { @('/Zi','/Od','/D_DEBUG') } else { @('/O2','/DNDEBUG','/Gy') }
    $target = "dist/$Name.exe"
    if ($Diagnostics) {
        $flags += '/DBETTERER_DIAGNOSTICS'
        $target = "build/$Name-checks.exe"
    }
    & cl.exe /nologo /std:c++20 /utf-8 /EHsc /MT /W4 /permissive- /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /D_WIN32_WINNT=0x0A00 /Ivendor /Ibuild @flags /Fo:build/ /Fd:build/ /Fe:"$target" src/main.cpp build/player.res /link /SUBSYSTEM:WINDOWS /MACHINE:X64 /MANIFEST:NO /DYNAMICBASE /HIGHENTROPYVA /NXCOMPAT /OPT:REF /OPT:ICF d3d11.lib d2d1.lib dwrite.lib dxgi.lib windowscodecs.lib dwmapi.lib user32.lib gdi32.lib ole32.lib uuid.lib shell32.lib shlwapi.lib comctl32.lib advapi32.lib
    if ($LASTEXITCODE) {throw 'C++ build failed'}
    Get-Item -LiteralPath $target | Select-Object Name,Length,LastWriteTime
} finally { Pop-Location }
