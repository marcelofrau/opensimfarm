<# 
.SYNOPSIS
Build OpenSimFarm with MinGW (C:\Apps\MinGW64) + SDL2
#>

param(
    [switch]$Clean,
    [switch]$Debug
)

$ErrorActionPreference = 'Stop'
$engineDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$engineDir = Split-Path -Parent $engineDir  # engine/
$buildDir = Join-Path $engineDir 'build-mingw'

$mingwBin = 'C:\Apps\MinGW64\bin'
$sdl2Root = "$env:USERPROFILE\tools\sdl2-mingw\SDL2-2.30.9\x86_64-w64-mingw32"

function Write-Header { param($msg) Write-Host "`n=== $msg ===" -ForegroundColor Cyan }
function Write-Ok { param($msg) Write-Host "  ✓ $msg" -ForegroundColor Green }
function Write-Err { param($msg) Write-Host "  ✗ $msg" -ForegroundColor Red }

if ($Clean) {
    Write-Header 'Cleaning'
    Remove-Item -Recurse -Force $buildDir -ea 0
}

Write-Header 'Configuring CMake (MinGW)'
$env:PATH = "$mingwBin;$env:PATH"

$cfg = if ($Debug) { '-DCMAKE_BUILD_TYPE=Debug' } else { '-DCMAKE_BUILD_TYPE=Release' }

cmake -S $engineDir -B $buildDir -G "MinGW Makefiles" $cfg -DSDL2_ROOT="$sdl2Root"
Write-Ok "Configured: $buildDir"

Write-Header 'Building (compile only)'
$buildLog = cmake --build $buildDir -j --target opensimfarm 2>&1 | Out-String
Write-Host $buildLog
# The CMake link always fails here (WinMain comes from SDL2main, linked in the manual step below).
# Only a real compile error - one with a source file and line - must stop the build.
$compileErrors = $buildLog -split "`r?`n" | Where-Object { $_ -match '\.(cpp|h|hpp|rc):\d+(:\d+)?: error:' }
if ($compileErrors) {
    Write-Err "Compile failed - not linking stale objects"
    exit 1
}
# Rebuild objects.a from the current .obj files so a failed link can never leave an old archive behind.

Write-Header 'Manual relink (MinGW + SDL2main whole-archive fix)'
$sdl2main = Join-Path $sdl2Root 'lib\libSDL2main.a'
$sdl2dll  = Join-Path $sdl2Root 'lib\libSDL2.dll.a'
$objects  = Join-Path $buildDir 'CMakeFiles\opensimfarm.dir\objects.a'
$exe      = Join-Path $buildDir 'opensimfarm.exe'

$objList = Join-Path $buildDir 'CMakeFiles\opensimfarm.dir\objects1.rsp'
if (-not (Test-Path $objList)) {
    Write-Err "objects1.rsp not found - compile may have failed"
    exit 1
}

# Always rebuild the archive from the current objects. A failed CMake link leaves objects.a stale;
# linking that stale archive is what made builds look successful while running old code.
Write-Host "  Rebuilding objects.a..." -NoNewline
& "$mingwBin\cmake.exe" -E rm -f $objects
Push-Location $buildDir
& "$mingwBin\ar.exe" qc $objects "@$objList"
$arOk = $LASTEXITCODE
Pop-Location
if ($arOk -ne 0) { Write-Err "Archive failed"; exit 1 }
Write-Ok "objects.a rebuilt"

# Write link command to batch file to avoid PowerShell quoting issues
$bat = Join-Path $buildDir 'relink.bat'
@"
@echo off
set PATH=C:\Apps\MinGW64\bin;%PATH%
C:\Apps\MinGW64\bin\c++.exe -O3 -DNDEBUG -Wl,--subsystem,windows -Wl,--whole-archive "$objects" "$sdl2main" "$sdl2dll" -Wl,--no-whole-archive -lshell32 -lole32 -lkernel32 -luser32 -lgdi32 -lwinspool -lshell32 -lole32 -loleaut32 -luuid -lcomdlg32 -ladvapi32 -o "$exe"
"@ | Set-Content -Encoding ASCII $bat

Write-Host "  Linking..." -NoNewline
& cmd /c $bat
if ($LASTEXITCODE -ne 0) { Write-Err "Link failed"; exit 1 }
Write-Ok "Linked: $exe"

# Copy SDL2.dll next to exe for running
Copy-Item (Join-Path $sdl2Root 'bin\SDL2.dll') (Join-Path $buildDir 'SDL2.dll') -Force
Write-Ok "Copied SDL2.dll"