<# 
.SYNOPSIS
Clean all build directories
#>

$ErrorActionPreference = 'Stop'
$engineDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$engineDir = Split-Path -Parent $engineDir

$dirs = @(
    'build-mingw',
    'build-mingw-debug',
    'build',           # VS build
    'build-win',       # cross-compile
    'build-web',       # emscripten
    'tools\build-mingw', # temp objects used by tools/build.ps1
    'dist'             # packages
)

foreach ($d in $dirs) {
    $path = Join-Path $engineDir $d
    if (Test-Path $path) {
        Write-Host "Removing $path" -ForegroundColor Yellow
        Remove-Item -Recurse -Force $path
    }
}
Write-Host "Done." -ForegroundColor Green