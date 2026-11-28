<# 
.SYNOPSIS
Build OpenSimFarm for Windows (Visual Studio or MinGW)

.DESCRIPTION
Detects toolchain, downloads SDL2 if needed, builds, and runs tests.
Default: Visual Studio 2022 + static SDL2 (no DLL needed).
#>

param(
    [Parameter()]
    [ValidateSet('vs', 'mingw', 'auto')]
    [string]$Toolchain = 'auto',   # vs, mingw, or auto-detect

    [string]$SimFarmPath = 'E:\PC\DOSBox\simfarm\SimFarm',

    [string]$SDL2Version = '2.30.9',

    [switch]$RunTests,
    [switch]$Clean,
    [switch]$Package
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Definition
$engineDir = Join-Path $repoRoot 'engine'
$toolsDir = Join-Path $env:USERPROFILE 'tools'
$sdl2Dir = Join-Path $toolsDir "SDL2-$SDL2Version"
$sdl2MingwDir = Join-Path $toolsDir "sdl2-mingw\SDL2-$SDL2Version\x86_64-w64-mingw32"

function Write-Header { param($msg) Write-Host "`n=== $msg ===" -ForegroundColor Cyan }
function Write-Ok { param($msg) Write-Host "  ✓ $msg" -ForegroundColor Green }
function Write-Warn { param($msg) Write-Host "  ⚠ $msg" -ForegroundColor Yellow }
function Write-Err { param($msg) Write-Host "  ✗ $msg" -ForegroundColor Red }

# ─── Detect toolchain ───
Write-Header 'Detecting toolchain'
$hasVS = $false
$vsWhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vsWhere) {
    $vsPath = & $vsWhere -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vsPath) { $hasVS = $true; Write-Ok "Visual Studio: $vsPath" }
}
$hasMingw = $false
$mingwPaths = @(
    "${env:USERPROFILE}\scoop\apps\msys2\current\ucrt64\bin",
    "C:\msys64\ucrt64\bin",
    "C:\msys2\ucrt64\bin",
    "${env:ProgramFiles}\msys2\ucrt64\bin"
)
foreach ($p in $mingwPaths) {
    if (Test-Path (Join-Path $p 'gcc.exe')) { $hasMingw = $true; $mingwBin = $p; Write-Ok "MinGW (MSYS2): $p"; break }
}

$useVS = $false
$useMingw = $false
if ($Toolchain -eq 'vs' -or ($Toolchain -eq 'auto' -and $hasVS)) { $useVS = $true }
elseif ($Toolchain -eq 'mingw' -or ($Toolchain -eq 'auto' -and $hasMingw)) { $useMingw = $true }
else { Write-Err "No supported toolchain found. Install Visual Studio 2019+ or MSYS2/MinGW."; exit 1 }

# ─── Ensure CMake ───
Write-Header 'Checking CMake'
if (-not (Get-Command cmake -ea 0)) {
    Write-Warn 'CMake not in PATH. Trying winget...'
    winget install --id Kitware.CMake --source winget --accept-source-agreements --accept-package-agreements
    $env:PATH = [Environment]::GetEnvironmentVariable('PATH','Machine') + ';' + [Environment]::GetEnvironmentVariable('PATH','User')
}
Write-Ok "CMake: $(cmake --version | Select-Object -First 1)"

# ─── Download SDL2 if needed ───
Write-Header "Checking SDL2 $SDL2Version"
if ($useVS) {
    $sdl2Lib = Join-Path $sdl2Dir 'lib\x64\SDL2.lib'
    $sdl2Dll = Join-Path $sdl2Dir 'lib\x64\SDL2.dll'
    $sdl2Inc = Join-Path $sdl2Dir 'include\SDL2\SDL.h'
    if (-not (Test-Path $sdl2Lib)) {
        Write-Warn "Downloading SDL2-VC..."
        $url = "https://github.com/libsdl-org/SDL/releases/download/release-$SDL2Version/SDL2-devel-$SDL2Version-VC.zip"
        $zip = Join-Path $toolsDir "SDL2-$SDL2Version-VC.zip"
        Invoke-WebRequest $url -OutFile $zip
        Expand-Archive $zip -DestinationPath $toolsDir -Force
        Rename-Item (Join-Path $toolsDir "SDL2-$SDL2Version") $sdl2Dir -Force
        Remove-Item $zip
    }
    Write-Ok "SDL2 (VC): $sdl2Dir"
}
elseif ($useMingw) {
    $sdl2Lib = Join-Path $sdl2MingwDir 'lib\libSDL2.a'
    $sdl2Inc = Join-Path $sdl2MingwDir 'include\SDL2\SDL.h'
    if (-not (Test-Path $sdl2Lib)) {
        Write-Warn "Downloading SDL2-MinGW..."
        $url = "https://github.com/libsdl-org/SDL/releases/download/release-$SDL2Version/SDL2-devel-$SDL2Version-mingw.tar.gz"
        $tgz = Join-Path $toolsDir "SDL2-$SDL2Version-mingw.tar.gz"
        Invoke-WebRequest $url -OutFile $tgz
        $mingwToolsDir = Join-Path $toolsDir 'sdl2-mingw'
        New-Item -ItemType Directory -Force -Path $mingwToolsDir | Out-Null
        tar -xzf $tgz -C $mingwToolsDir
        Remove-Item $tgz
    }
    Write-Ok "SDL2 (MinGW): $sdl2MingwDir"
}

# ─── Clean if requested ───
if ($Clean) {
    Write-Header 'Cleaning build directories'
    Remove-Item -Recurse -Force (Join-Path $engineDir 'build*') -ea 0
    Remove-Item -Recurse -Force (Join-Path $engineDir 'dist') -ea 0
}

# ─── Configure & Build ───
Write-Header 'Configuring with CMake'
Push-Location $engineDir
try {
    if ($useVS) {
        $buildDir = 'build'
        $cmakeArgs = @(
            '-S', '.', '-B', $buildDir
            '-DCMAKE_BUILD_TYPE=Release'
            "-DSDL2_ROOT=$sdl2Dir"
            '-DOSF_SDL2_STATIC=ON'   # static link: no SDL2.dll needed
        )
        cmake @cmakeArgs
        cmake --build $buildDir --config Release -j
        $exe = Join-Path $buildDir 'Release\opensimfarm.exe'
    } else {
        $buildDir = 'build-mingw'
        $env:PATH = "$mingwBin;$env:PATH"
        $cmakeArgs = @(
            '-S', '.', '-B', $buildDir
            '-G', 'MinGW Makefiles'
            '-DCMAKE_BUILD_TYPE=Release'
            "-DSDL2_ROOT=$sdl2MingwDir"
        )
        cmake @cmakeArgs
        cmake --build $buildDir -j
        $exe = Join-Path $buildDir 'opensimfarm.exe'
        # Copy SDL2.dll next to exe for distribution
        Copy-Item (Join-Path $sdl2MingwDir 'bin\SDL2.dll') (Join-Path $buildDir 'SDL2.dll') -Force
    }
    Write-Ok "Built: $exe"
} finally { Pop-Location }

# ─── Run tests ───
if ($RunTests) {
    Write-Header 'Running headless tests'
    $env:SDL_VIDEODRIVER = 'dummy'
    $env:SDL_AUDIODRIVER = 'dummy'
    & (Join-Path $engineDir 'tools\test.ps1') -SimFarmPath $SimFarmPath -NoBuild
    if (-not $?) { Write-Err 'Tests failed'; exit 1 }
    Write-Ok 'All tests passed'
}

# ─── Package (Windows installer + zip) ───
if ($Package) {
    Write-Header 'Building Windows packages (requires NSIS, 7z, Zig)'
    # This runs on Linux only per BUILDING.md; skip on Windows
    Write-Warn 'package.sh builds Windows installers on Linux only (cross-compile).'
    Write-Warn 'Use the cross-compile path (Opção 3 in AGENTS.md) or run package.sh on Linux/WSL.'
}

Write-Host "`nDone. Run: $exe $SimFarmPath" -ForegroundColor Green