#!/usr/bin/env python3
"""Generate the M1 SC3000-style starter sprites from scratch.

No source art is read. Every pixel is drawn procedurally to keep the
repository free of assets derived from the original SimFarm files.
"""

from pathlib import Path
from PIL import Image, ImageDraw

SIZE = (128, 64)
CENTER = (64, 32)
DIAMOND = [(64, 0), (128, 32), (64, 64), (0, 32)]
ROOT = Path(__file__).resolve().parents[1] / "assets" / "sprites"


def new_diamond(color):
    image = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.polygon(DIAMOND, fill=color)
    draw.line(DIAMOND + [DIAMOND[0]], fill=tuple(max(0, c - 24) for c in color[:3]) + (255,), width=1)
    return image, draw


def speckle(draw, seed, color, count=26):
    state = seed
    for _ in range(count):
        state = (state * 1103515245 + 12345) & 0x7FFFFFFF
        x = 6 + state % 116
        state = (state * 1103515245 + 12345) & 0x7FFFFFFF
        y = 10 + state % 44
        if abs(x - 64) / 64 + abs(y - 32) / 32 < 0.82:
            draw.point((x, y), fill=color)


def save(image, rel_path):
    path = ROOT / rel_path
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path)
    print(path.relative_to(ROOT.parent.parent))


def terrain(name, color, seed):
    image, draw = new_diamond(color)
    speckle(draw, seed, tuple(min(255, c + 18) for c in color[:3]) + (255,), 22)
    speckle(draw, seed ^ 0x5A5A, tuple(max(0, c - 26) for c in color[:3]) + (255,), 14)
    save(image, f"terrain/{name}.png")


def road(name, base, stripe):
    image, draw = new_diamond(base)
    draw.line([(14, 32), (114, 32)], fill=stripe, width=3)
    draw.line([(40, 18), (88, 46)], fill=stripe, width=1)
    save(image, f"roads/{name}.png")


def fence():
    image, draw = new_diamond((110, 146, 78, 255))
    for x in (24, 52, 80, 108):
        half = 28 - abs(x - 64) // 2
        top = 32 - half // 2
        bottom = 32 + half // 2
        draw.line([(x, top), (x, bottom)], fill=(104, 70, 42, 255), width=3)
    draw.line([(12, 32), (116, 32)], fill=(132, 94, 56, 255), width=2)
    save(image, "props/fence_wood.png")


def overlay(name, color):
    image = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.polygon(DIAMOND, fill=color)
    draw.line(DIAMOND + [DIAMOND[0]], fill=(255, 255, 255, 220), width=2)
    save(image, f"overlays/{name}.png")


def cursor(name, color, inset):
    image = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    cx, cy = CENTER
    points = [
        (cx, cy - inset[1]),
        (cx + inset[0], cy),
        (cx, cy + inset[1]),
        (cx - inset[0], cy),
    ]
    draw.line(points + [points[0]], fill=color, width=3)
    save(image, f"cursors/{name}.png")


def main():
    terrain("grass_0", (110, 143, 78, 255), 1)
    terrain("grass_1", (118, 151, 84, 255), 2)
    terrain("grass_2", (103, 136, 74, 255), 3)
    terrain("grass_3", (124, 158, 92, 255), 4)
    terrain("dirt_0", (194, 166, 125, 255), 5)
    terrain("dirt_1", (186, 156, 116, 255), 6)
    terrain("dirt_2", (202, 174, 134, 255), 7)
    terrain("plowed", (110, 74, 47, 255), 8)
    terrain("water", (75, 126, 161, 255), 9)
    road("paved", (126, 132, 138, 255), (222, 220, 200, 255))
    road("dirt", (194, 166, 125, 255), (150, 122, 86, 255))
    fence()
    overlay("tile_valid", (96, 210, 120, 90))
    overlay("tile_invalid", (224, 84, 72, 90))
    overlay("tile_hover", (244, 230, 150, 70))
    cursor("selection", (255, 245, 170, 255), (62, 30))
    cursor("hover", (255, 255, 255, 230), (48, 22))


if __name__ == "__main__":
    main()
