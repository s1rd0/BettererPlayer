#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$Toolchain,
    [string]$VlcArchive,
    [switch]$RefreshRuntime,
    [switch]$DebugBuild
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }
if ($Toolchain) { $Toolchain = (Resolve-Path -LiteralPath $Toolchain).Path }
if ($VlcArchive) { $VlcArchive = (Resolve-Path -LiteralPath $VlcArchive).Path }
Push-Location -LiteralPath $PSScriptRoot
try {
    if ($Toolchain) {
        # Support both standalone setup scripts and local target/setup layouts.
        $base = Split-Path -Parent $Toolchain
        if ($base -match '[\\/]target[\\/]setup$') { $base = Split-Path (Split-Path $base) }
        Push-Location -LiteralPath $base
        try { . $Toolchain } finally { Pop-Location }
    }
    if (!(Get-Command fxc.exe -ErrorAction SilentlyContinue) -or $env:VSCMD_ARG_TGT_ARCH -eq 'x86') {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
        if (Test-Path -LiteralPath $vswhere) {
            $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
            if ($vs) {
                Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
                Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
            }
        }
    }
    foreach ($tool in 'cargo.exe','rustc.exe','link.exe','rc.exe','fxc.exe') {
        if (!(Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "Missing $tool. Install Rust (x86_64-pc-windows-msvc), the MSVC linker and Windows SDK, then open an x64 Developer PowerShell."
        }
    }
    & ./tools/runtime.ps1 -Destination dist -Archive $VlcArchive -Refresh:$RefreshRuntime
    $profile = if ($DebugBuild) { 'debug' } else { 'release' }
    $flags = @('build','--locked','--features','standalone','--target-dir','target')
    if (!$DebugBuild) { $flags += '--release' }
    # Rust panic locations can include absolute registry and profile paths.
    # Remap them in portable builds while retaining the caller's other flags.
    $previous = $env:CARGO_ENCODED_RUSTFLAGS
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $extra = if ($previous) { $previous.Split([char]31) } elseif ($env:RUSTFLAGS) { $env:RUSTFLAGS -split '\s+' }
    try {
        $options = @($extra | Where-Object { $_ }) + @(
            '-Ctarget-feature=+crt-static',
            "--remap-path-prefix=$PSScriptRoot=player",
            "--remap-path-prefix=$cargoHome=cargo"
        )
        $env:CARGO_ENCODED_RUSTFLAGS = $options -join [char]31
        & cargo.exe @flags
        if ($LASTEXITCODE) { throw 'Rust build failed' }
    } finally { $env:CARGO_ENCODED_RUSTFLAGS = $previous }
    Copy-Item -LiteralPath "target/$profile/betterer-player.exe" -Destination 'dist/BettererPlayer-Rust.exe'
    Write-Host "Built dist/BettererPlayer-Rust.exe ($profile, x64)"
} finally {
    Pop-Location
}
