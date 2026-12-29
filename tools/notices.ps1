#Requires -Version 7.0
# Collect the notices of the locked Windows packages from Cargo's local cache.
[CmdletBinding()]
param([switch]$Check)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $metadata = cargo.exe metadata --offline --locked --features standalone --format-version 1 --filter-platform x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Build the player before collecting license notices.' }
    $licenses = [ordered]@{}
    foreach ($package in ($metadata | ConvertFrom-Json).packages) {
        if (!$package.source) { continue }
        $folder = Split-Path -Parent $package.manifest_path
        $names = switch ($package.name) {
            'unicode-ident' { 'LICENSE-MIT','LICENSE-UNICODE' }
            'simd-adler32' { 'LICENSE.md' }
            'zlib-rs' { 'LICENSE' }
            'miniz_oxide' { 'LICENSE-MIT.md' }
            default {
                if ($package.license -notmatch '\bMIT\b') { throw "Check the license for $($package.name)" }
                'LICENSE-MIT'
            }
        }
        foreach ($name in $names) {
            $notice = (Get-Content -Raw -LiteralPath (Join-Path $folder $name)).TrimEnd().Replace("`r",'')
            $notice = ($notice.Split("`n") | ForEach-Object { $_.TrimEnd() }) -join "`n"
            if (!$licenses.Contains($notice)) { $licenses.Add($notice,[Collections.Generic.List[string]]::new()) }
            $licenses[$notice].Add("$($package.name) $($package.version)    https://crates.io/crates/$($package.name)/$($package.version)")
        }
    }
    $lines = @('Betterer Player | Rust dependencies','',
        'The following notices are from the crates locked in Cargo.lock.',
        'Where a choice is available, this list uses the MIT terms.')
    foreach ($notice in $licenses.Keys) {
        $lines += @('',('-' * 72),'') + $licenses[$notice].ToArray() + @('',$notice)
    }
    $content = ($lines -join "`n") + "`n"
    $path = Join-Path $PWD 'licenses/rust-dependencies.txt'
    if ($Check) {
        if ([IO.File]::ReadAllText($path).Replace("`r",'') -cne $content) {
            throw 'The dependency notices are out of date. Run ./tools/notices.ps1.'
        }
    } else {
        [IO.File]::WriteAllText($path,$content)
    }
} finally { Pop-Location }
