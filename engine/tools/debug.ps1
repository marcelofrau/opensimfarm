<# 
.SYNOPSIS
Build with Debug symbols (MinGW + GDB)
#>

param(
    [switch]$Clean
)

$ErrorActionPreference = 'Stop'
$engineDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$engineDir = Split-Path -Parent $engineDir
$buildDir = Join-Path $engineDir 'build-mingw-debug'

$mingwBin = 'C:\Apps\MinGW64\bin'
$sdl2Root = "$env:USERPROFILE\tools\sdl2-mingw\SDL2-2.30.9\x86_64-w64-mingw32"

function Write-Header { param($msg) Write-Host "`n=== $msg ===" -ForegroundColor Cyan }
function Write-Ok { param($msg) Write-Host "  ✓ $msg" -ForegroundColor Green }
function Write-Err { param($msg) Write-Host "  ✗ $msg" -ForegroundColor Red }

if ($Clean) {
    Write-Header 'Cleaning debug build'
    Remove-Item -Recurse -Force $buildDir -ea 0
}

Write-Header 'Configuring CMake (MinGW Debug)'
$env:PATH = "$mingwBin;$env:PATH"

cmake -S $engineDir -B $buildDir -G "MinGW Makefiles" -DCMAKE_BUILD_TYPE=Debug -DSDL2_ROOT="$sdl2Root"
Write-Ok "Configured: $buildDir"

Write-Header 'Building (compile only)'
cmake --build $buildDir -j --target opensimfarm 2>&1 | Out-Null

Write-Header 'Manual relink (MinGW + SDL2main whole-archive fix)'
$sdl2main = Join-Path $sdl2Root 'lib\libSDL2main.a'
$sdl2dll  = Join-Path $sdl2Root 'lib\libSDL2.dll.a'
$objects  = Join-Path $buildDir 'CMakeFiles\opensimfarm.dir\objects.a'
$exe      = Join-Path $buildDir 'opensimfarm.exe'

if (-not (Test-Path $objects)) {
    Write-Err "objects.a not found - compile may have failed"
    exit 1
}

$bat = Join-Path $buildDir 'relink.bat'
@"
@echo off
set PATH=C:\Apps\MinGW64\bin;%PATH%
C:\Apps\MinGW64\bin\c++.exe -g -Wl,--subsystem,windows -Wl,--whole-archive "$objects" "$sdl2main" "$sdl2dll" -Wl,--no-whole-archive -lshell32 -lole32 -lkernel32 -luser32 -lgdi32 -lwinspool -lshell32 -lole32 -loleaut32 -luuid -lcomdlg32 -ladvapi32 -o "$exe"
"@ | Set-Content -Encoding ASCII $bat

Write-Host "  Linking..." -NoNewline
& cmd /c $bat
if ($LASTEXITCODE -ne 0) { Write-Err "Link failed"; exit 1 }
Write-Ok "Linked: $exe"

Copy-Item (Join-Path $sdl2Root 'bin\SDL2.dll') (Join-Path $buildDir 'SDL2.dll') -Force
Write-Ok "Copied SDL2.dll"

Write-Host "`nTo debug:" -ForegroundColor Yellow
Write-Host "  cd $buildDir"
Write-Host "  gdb opensimfarm.exe"
Write-Host "  (gdb) run E:\PC\DOSBox\simfarm\SimFarm"