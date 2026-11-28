// OpenSimFarm - an open re-implementation of SimFarm. Copyright (c) 2026 OpenSimFarm developers.
// Licensed under the GNU General Public License version 3 (see LICENSE.txt).
#pragma once
#include "assets/Picture.h"

#include <array>
#include <cstdint>
#include <vector>

namespace osf {

// The fonts on offer in Options > Advanced: the game's own 8 x 8 font, or one of the modern fonts built into the program
// (src/third_party/fonts, SIL Open Font License), drawn at the resolution in use. A modern letter keeps the
// original's place: a cell whose capitals are 7 units tall on the same baseline. Its cell is taller than
// the original's, by kModernFontAbove units over it (accents on capitals) and kModernFontBelow under it (descenders).
constexpr int kModernFontAbove = 4;
constexpr int kModernFontBelow = 2;
constexpr int kModernFontCellH = 8 + kModernFontAbove + kModernFontBelow;
// the monospaced faces use the original's 8-unit cell; the proportional face needs room for its widest letters
constexpr int kModernFontCellW = 8;
constexpr int kModernFontWideCellW = 12;

// the font used when the player has not chosen one (IBM Plex Sans Condensed)
constexpr int kDefaultFont = 5;

// how many fonts are on offer (font 0 is the game's own), and each one's name. The font number is saved in
// data/settings.txt, so append new faces at the end; reordering them would reinterpret existing settings.
int FontCount();
const char* FontName(int font);
// the last face is proportional; the others keep the original's fixed 8-unit advance
bool ProportionalFont(int font);
int FontCellWidth(int font);
// advance in interface units for each Latin-1 code; the game's own symbols keep the 8-unit cell
const std::array<uint8_t, 256>& FontAdvances(int font);

// modern font `font` (1 .. FontCount() - 1) as an ARGB atlas of 16 x 16 cells (codes 0-255, Latin-1), each
// cellW x kModernFontCellH units at `detail` pixels per unit: white, the alpha the letter's cover. Codes the font lacks,
// and the game's own symbols (the tick on '^'), are the game's glyph (font8) with each pixel repeated. Empty if the
// font is not a modern one or cannot be read
struct ModernFontData
{
    std::vector<uint32_t> atlas;
    int cellW = kModernFontCellW;
};
ModernFontData ModernFontAtlas(const Font8& font8, int detail, int font);

} // namespace osf
