# OpenSimFarm — Agent Instructions

## Project Overview
OpenSimFarm is a C++17 reimplementation of the 1993 SimFarm game (Maxis). It reads the player's own SimFarm files at runtime — **no game assets in this repo**. Builds for Linux, Windows, and browser (WebAssembly via Emscripten).

## Key Directories
```
engine/          # C++ source, CMake, build tools, packaging
site/            # Browser version (site/play/ = page + .js/.wasm)
engine/lang/     # .po translation files (built into binary)
engine/music/    # .mid songs (built into binary)
engine/src/third_party/fonts/  # Fonts (built into binary)
```

## Build Commands

### Desktop (Linux)
```bash
cd engine
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
./build/opensimfarm /path/to/SimFarm
```

### Desktop (Windows, cross-compiled on Linux)
```bash
cd engine
cmake -S . -B build-win -DCMAKE_TOOLCHAIN_FILE=packaging/toolchains/windows.cmake \
      -DCMAKE_BUILD_TYPE=Release -DSDL2_ROOT=/path/to/SDL2-mingw
cmake --build build-win
```

### Browser (WebAssembly)
```bash
# One-time: install Emscripten SDK 6.0.13
engine/tools/build_web.sh
# Output: site/play/opensimfarm.js + opensimfarm.wasm
# Test locally: python3 -m http.server 8000 --directory site  →  http://localhost:8000/play/
```

### Packaging (all installers, on Linux)
```bash
cd engine
tools/package.sh [windows] [rpm] [deb] [tar]   # default: all four
# Output: engine/dist/
```

## Test Commands (headless, Linux)

### Desktop game
```bash
cd engine
export SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy
./build/opensimfarm --selftest [/path/to/SimFarm]      # round-trip all prebuilt farms
./build/opensimfarm --toolstest [/path/to/SimFarm]     # tools, machines, disasters, save/reload
./build/opensimfarm --newgametest [/path/to/SimFarm]   # generated worlds
./build/opensimfarm --dragtest                         # drag-to-build L path (no game folder needed)
./build/opensimfarm --audiotest                        # Modern Sound: every song/effect
./build/opensimfarm --graphicstest                     # Modern Render: upscaling
./build/opensimfarm --langtest                         # all languages: letters, placeholders, fit
./build/opensimfarm --touchtest                        # touch gestures
./build/opensimfarm --simulate 400                     # 400 game days with report
```

### Browser version
```bash
# Requires: build_web.sh first, Firefox installed
python3 engine/tools/webtest.py [--game /path/to/SimFarm] [--out DIR] [--keep]
python3 engine/tools/webtouchtest.py [--game /path/to/SimFarm]  # touch gestures
```

### Hidden X display (screenshots, manual clicks)
```bash
engine/tools/play.sh start          # starts Xvfb :78, clicks intro
engine/tools/play.sh c 320 240      # left click at 640x480 coords (rc = right)
engine/tools/play.sh key space
engine/tools/play.sh shot NAME
engine/tools/play.sh stop
```

## Architecture Notes

### Entry Points
- `engine/src/main.cpp` — desktop `main()`, also `--selftest`, `--toolstest`, etc.
- `site/play/play.js` — browser bootstrap: loads WASM, handles file drop, IDBFS persistence

### Embedded Resources (built at CMake time)
- Languages: `engine/lang/*.po` → `lang_builtin.cpp` via `tools/EmbedLang.cmake`
- Music: `engine/music/*.mid` → `music_builtin.cpp` via `tools/EmbedMusic.cmake`
- Fonts: `engine/src/third_party/fonts/*/*.ttf` → `font_builtin.cpp` via `tools/EmbedFont.cmake`

### SimFarm File Handling
- Reads `MEGADATA.IDX` + `MEGADATA.EEA` (DOS) or Windows edition files
- Also accepts: Windows CD folder, `.iso`, `.bin`/`.cue` CD images
- Settings/saves stored in `data/` beside executable (or `~/.config/opensimfarm/` for rpm/deb)

### Cross-Platform Quirks
- **Windows**: SDL2 linked statically (`OSF_SDL2_STATIC=ON`), no `SDL2.dll`; uses NSIS installer
- **Linux packages**: built with `linux-glibc235.cmake` toolchain for glibc 2.35 compat
- **Browser**: Emscripten with ASYNCIFY, IDBFS for persistence, no threads

## Adding/Updating Languages
```bash
# Extract texts from source
python3 engine/tools/lang_extract.py --update
# Edit engine/lang/<code>.po, then build
./build/opensimfarm --langtest   # verifies letters, placeholders, fit
```

## Common Gotchas
- **SimFarm folder required** for almost all tests and runs — no game files in repo
- **Browser build needs `site/` served**, not opened as file (CORS/WASM)
- **Windows cross-compile** needs Zig (`pip install ziglang`) and SDL2 MinGW unpacked
- **Package script** validates tools upfront; fails fast with actionable messages
- **Font licences** bundled into packages via `fontLicences()` in `package.sh`

## Verification Checklist (before submitting changes)
- `engine/build/opensimfarm --selftest` passes
- `engine/build/opensimfarm --toolstest` passes
- `engine/build/opensimfarm --langtest` passes (if touching strings or languages)
- `engine/tools/build_web.sh` succeeds
- `python3 engine/tools/webtest.py` passes (if touching browser/UI)