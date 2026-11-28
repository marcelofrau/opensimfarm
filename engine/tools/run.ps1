<# 
.SYNOPSIS
Run OpenSimFarm (builds if needed)
#>

param(
    [string]$SimFarmPath = 'E:\PC\DOSBox\simfarm\SimFarm',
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

Write-Host "Running: $exe $SimFarmPath" -ForegroundColor Cyan
& $exe $SimFarmPath