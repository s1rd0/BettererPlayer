[CmdletBinding()]
param([string]$Toolchain, [switch]$Stress, [switch]$Warp, [switch]$Preview, [switch]$Benchmark, [string]$VlcArchive)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot)
try {
    & ./build.ps1 -Diagnostics -Toolchain $Toolchain -VlcArchive $VlcArchive

    # Keep a single flag in an array. Splatting a scalar string sends one
    # argument per character to Python in PowerShell.
    $ffargs = @()
    if ($Stress) { $ffargs += '--stress' }
    py ./tests/make_media.py @ffargs
    if ($LASTEXITCODE) {throw 'Failed to generate media fixtures'}
    $out = Join-Path $PWD ('build/tests-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null = New-Item -ItemType Directory -Path $out
    $sample = Join-Path $PWD 'build/samples/A Lake at Sunset.mp4'
    function Test-BettererPlayer {
        param([string]$Group, [string]$Mode, [string]$Media = $sample, [switch]$Software)
        if (!(Test-Path -LiteralPath $Media -PathType Leaf)) { throw "Missing test media $Media" }
        $folder = Join-Path $out $Group
        $options = "$Mode ""$folder"" --sample ""$Media"""
        if ($Software) { $options += ' --warp' }
        $p = Start-Process -FilePath ./build/BettererPlayer-checks.exe -Wait -WindowStyle Hidden -PassThru -ArgumentList $options
        $summary = Select-String -Path "$folder/*.txt" -Pattern 'FAIL |SUMMARY|messages=' -ErrorAction SilentlyContinue
        Write-Output "$Group exit $($p.ExitCode)"
        $summary | ForEach-Object { $_.Line }
        if ($p.ExitCode -or !($summary | Where-Object Line -Match 'SUMMARY [0-9]+ passed, 0 failed')) {
            if (Test-Path -LiteralPath "$folder/failure.txt") { Get-Content -LiteralPath "$folder/failure.txt" }
            throw "Tests failed. See $folder"
        }
    }
    function Build-PlayerTest {
        param([string]$Name)
        & cl.exe /nologo /std:c++20 /utf-8 /EHsc /MT /W4 /O2 /permissive- /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /D_WIN32_WINNT=0x0A00 /Ivendor /Ibuild /Fo:build/ /Fe:"build/test-$Name.exe" "tests/$Name.cpp" build/player.res /link /SUBSYSTEM:CONSOLE /MACHINE:X64 /MANIFEST:NO d3d11.lib d2d1.lib dwrite.lib dxgi.lib windowscodecs.lib dwmapi.lib user32.lib gdi32.lib ole32.lib uuid.lib shell32.lib shlwapi.lib comctl32.lib advapi32.lib
        if ($LASTEXITCODE) {throw "Compilation failed for $Name"}
    }
    Test-BettererPlayer 'ui' '--verify'
    Test-BettererPlayer 'window' '--window-test'
    if ($Warp) { Test-BettererPlayer 'software' '--verify' -Software }
    if ($Stress) {
        Test-BettererPlayer 'hd' '--window-test' (Join-Path $PWD 'build/stress/1080p60 H264.mp4')
        Test-BettererPlayer 'uhd' '--window-test' (Join-Path $PWD 'build/stress/4K H264.mp4')
    }
    Build-PlayerTest 'engine'
    & ./build/test-engine.exe $sample (Join-Path $out 'engine')
    $code = $LASTEXITCODE
    Get-Content "$out/engine/engine-log.txt" | Where-Object {$_ -match 'FAIL|RESULT|EXCEPTION'}
    if ($code) {throw "Engine test failed. See $out/engine"}
    if ($Benchmark) {
        Build-PlayerTest 'benchmark'
        $report=Join-Path $out 'benchmark-ms.csv'
        $columns='Init,FirstView,FirstFrame,VideoUI,Prefs,Glass,Queue'
        $columns | Set-Content -Encoding ascii -LiteralPath $report
        $null=& ./build/test-benchmark.exe $sample
        if ($LASTEXITCODE) {throw 'Benchmark warm-up failed'}
        foreach ($i in 1..7) {
            $line=& ./build/test-benchmark.exe $sample
            if ($LASTEXITCODE) {throw 'Benchmark failed'}
            $line | Add-Content -Encoding ascii -LiteralPath $report
        }
        $rows=Import-Csv -LiteralPath $report
        Write-Output 'Median of seven warm runs in milliseconds'
        foreach ($column in $columns.Split(',')) {
            $sorted=$rows | ForEach-Object {[double]::Parse($_.$column,[cultureinfo]::InvariantCulture)} | Sort-Object
            Write-Output "$column $($sorted[3])"
        }
    }
    if ($Preview) {
        Build-PlayerTest 'showcase'
        py ./tests/preview.py
        if ($LASTEXITCODE) {throw 'Preview export failed'}
    }
    Write-Output "Results saved in $out"
} finally { Pop-Location }
