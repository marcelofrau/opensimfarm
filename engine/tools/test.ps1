<# 
.SYNOPSIS
Run headless tests (no window, no sound)
#>

param(
    [string]$SimFarmPath = 'E:\PC\DOSBox\simfarm\SimFarm',
    [string[]]$Tests = @('dragtest', 'selftest', 'toolstest', 'langtest', 'newgametest', 'graphicstest'),
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$engineDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$engineDir = Split-Path -Parent $engineDir
$buildDir = Join-Path $engineDir 'build-mingw'
$exe = Join-Path $buildDir 'opensimfarm.exe'

if (-not $NoBuild -or -not (Test-Path $exe)) {
    Write-Host "Building first..." -ForegroundColor Yellow
    & (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'build.ps1')
}

$env:SDL_VIDEODRIVER = 'dummy'
$env:SDL_AUDIODRIVER = 'dummy'

$needsGameDir = @('selftest', 'toolstest', 'newgametest')
foreach ($t in $Tests) {
    Write-Host "`n=== $t ===" -ForegroundColor Cyan
    $log = Join-Path ([System.IO.Path]::GetTempPath()) "opensimfarm_$t.log"
    # only the farm-loading tests need an explicit path; the others resolve gamepath.txt themselves
    if ($needsGameDir -contains $t) { & $exe "--$t" $SimFarmPath *>&1 | Tee-Object -FilePath $log }
    else { & $exe "--$t" *>&1 | Tee-Object -FilePath $log }
    $code = $LASTEXITCODE
    $failLines = Select-String -Path $log -Pattern '^FAIL' -SimpleMatch:$false
    if ($code -ne 0 -or $failLines) {
        Write-Host "FAILED: $t (exit $code, $($failLines.Count) FAIL lines)" -ForegroundColor Red
        exit $(if ($code -ne 0) { $code } else { 1 })
    }
    Write-Host "OK: $t" -ForegroundColor Green
    Remove-Item $log -ErrorAction SilentlyContinue
}
Write-Host "`nAll tests passed!" -ForegroundColor Green