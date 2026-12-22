#!/usr/bin/env python3
"""Generate the M1 SC3000-style starter sprites from scratch.

No source art is read. Every pixel is drawn procedurally to keep the
repository free of assets derived from the original SimFarm files.
"""

from pathlib import Path
from math import sin, cos, tau, exp
from random import Random
from PIL import Image, ImageDraw

SIZE = (128, 64)
CENTER = (64, 32)
DIAMOND = [(64, 0), (128, 32), (64, 64), (0, 32)]
ROOT = Path(__file__).resolve().parents[1] / "assets" / "sprites"


def new_diamond(color):
    # Keep edge RGB in transparent texels sampled by the opaque ground mesh.
    image = Image.new("RGBA", SIZE, color[:3] + (0,))
    draw = ImageDraw.Draw(image)
    draw.polygon(DIAMOND, fill=color)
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


def ground_textures():
    """Paint the repeating ground only. Seasonal variants share the same relief."""
    rng = Random(3000)

    def mottling(size, step):
        # Wrap the two samples on either side of the bicubic kernel.
        n = size // step
        grid = rng.randbytes(n * n)
        padded = Image.new('L', (n + 4, n + 4))
        padded.putdata([grid[y % n * n + x % n]
                        for y in range(-2, n + 2) for x in range(-2, n + 2)])
        return padded.resize((size, size), Image.Resampling.BICUBIC,
                             box=(2, 2, n + 2, n + 2)).tobytes()

    def stamp(field, size, x, y, rows):
        for dy, row in enumerate(rows):
            for dx, shade in enumerate(row):
                if shade:
                    field[(y + dy) % size * size + (x + dx) % size] += shade

    def paint(path, size, field, base, slope, leaves=False):
        # A repeat boundary should be no sharper than the strongest interior step.
        rows = [field[i:i + size] for i in range(0, len(field), size)]
        for lines in (rows, list(zip(*rows))):
            steps = [sum(abs(a - b) for a, b in zip(line, lines[i - 1]))
                     for i, line in enumerate(lines)]
            assert steps[0] <= max(steps[1:]), f"Visible repeat seam: {path}"
        image = Image.new('RGBA', (size, size))
        image.putdata([tuple(max(0, min(255, round(c + k * shade)))
                             for c, k in zip(base, slope)) + (255,) for shade in field])
        if leaves:
            scatter = Random(1973)
            pixels = image.load()
            for _ in range(125):
                x, y = scatter.randrange(size), scatter.randrange(size)
                for _ in range(scatter.randint(2, 7)):
                    u, v = x + scatter.randint(-9, 9), y + scatter.randint(-6, 6)
                    color = scatter.choice(((193, 123, 44), (161, 79, 35), (214, 162, 56)))
                    for dx, dy, rgb in [(0, 1, (96, 81, 42)), (1, 0, color), (0, 0, color),
                                        (scatter.choice((0, 1)), -1, (222, 173, 71))]:
                        pixels[(u + dx) % size, (v + dy) % size] = rgb + (255,)
        save(image.resize((size * 2, size * 2), Image.Resampling.NEAREST), path)

    size = 512
    broad, patch, leaf = (mottling(size, step) for step in (64, 16, 4))
    field = [round((a - 128) / 49 + (b - 128) / 78 + (c - 128) / 112)
             for a, b, c in zip(broad, patch, leaf)]
    for _ in range(1250):
        x, y = rng.randrange(size), rng.randrange(size)
        for _ in range(rng.randint(2, 6)):
            stamp(field, size, x + rng.randint(-7, 7), y + rng.randint(-4, 4),
                  rng.choice([((3, 0, 2), (1, -3, -2), (0, -2, 0)),
                              ((0, 2, 3, 1), (-2, -2, 0, 0)), ((2, 1), (-2, 0))]))
    paint('terrain/meadow.png', size, field, (109, 141, 72), (8, 5, 1))
    paint('terrain/meadow_autumn.png', size, field, (112, 133, 69), (12, 5, 1), leaves=True)
    paint('terrain/meadow_winter.png', size, field, (224, 230, 232), (5, 4, 3))

    size = 128
    earth, grit = (mottling(size, step) for step in (16, 4))
    field = [round((a - 128) / 84 + (b - 128) / 83) for a, b in zip(earth, grit)]
    for _ in range(380):
        stamp(field, size, rng.randrange(size), rng.randrange(size),
              rng.choice([((2, 1), (-2, -1)), ((0, 4, 2), (1, 0, -2), (-2, -3, 0)),
                          ((-2, -1, 0), (0, 1, 2)), ((-2,),)]))
    paint('textures/soil.png', size, field, (146, 103, 68), (8, 7, 5))
    ridge = (-4, -4, -2, 0, 2, 3, 4, 4, 3, 2, 2, 1, 0, -1, -2, -3)
    for i, value in enumerate(earth):
        field[i] += ridge[(i // size + round((value - 128) / 90)) % len(ridge)]
    paint('textures/plowed.png', size, field, (118, 77, 50), (8, 7, 5))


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


def ditch():
    image, draw = new_diamond((194, 166, 125, 255))
    draw.line([(10, 32), (118, 32)], fill=(110, 82, 59, 255), width=7)
    draw.line([(12, 32), (116, 32)], fill=(82, 133, 155, 255), width=3)
    save(image, "props/ditch.png")


def building_art(town_variants=(False, True)):
    for town in town_variants:
        prefix = "town_hall" if town else "farmhouse"
        plaster = (202, 180, 139, 255) if town else (235, 215, 164, 255)
        seam = (176, 154, 119, 255) if town else (214, 188, 135, 255)
        trim = (232, 214, 171, 255) if town else (252, 236, 190, 255)
        for front in (False, True):
            image = Image.new("RGBA", (40, 40), plaster)
            draw = ImageDraw.Draw(image)
            for y in (range(5, 37, 5) if town else (8, 24, 34)):
                draw.line((0, y, 39, y), fill=seam)
                if town:
                    for x in range((y % 2) * 5, 40, 10):
                        draw.line((x, y - 4, x, y), fill=seam)
            draw.rectangle((0, 0, 39, 2), fill=seam)
            draw.rectangle((0, 36, 39, 39), fill=(146, 128, 104, 255))
            if not town:
                draw.rectangle((0, 0, 39, 4), fill=(180, 147, 112, 255))
                draw.line((0, 35, 39, 35), fill=(175, 140, 101, 255))
            for x in (4, 25):
                draw.rectangle((x, 10, x + 10, 23), fill=trim)
                draw.rectangle((x + 2, 12, x + 8, 21), fill=(52, 72, 81, 255))
                draw.rectangle((x + 2, 12, x + 4, 16), fill=(118, 153, 151, 255))
                draw.line((x + 5, 12, x + 5, 21), fill=(192, 182, 152, 255))
                draw.line((x + 2, 17, x + 8, 17), fill=(192, 182, 152, 255))
                draw.line((x - 1, 23, x + 11, 23), fill=(132, 109, 84, 255))
                if front and not town:
                    draw.rectangle((x - 1, 26, x + 11, 28), fill=(143, 84, 58, 255))
                    draw.line((x, 25, x + 9, 25), fill=(114, 139, 64, 255))
                    for dx in (2, 6, 8):
                        draw.point((x + dx, 24), fill=(199, 110, 75, 255))
            if front:
                draw.rectangle((15, 22, 24, 39), fill=trim)
                draw.rectangle((17, 24, 22, 39), fill=(101, 81, 65, 255))
                draw.line((18, 25, 18, 37), fill=(149, 115, 77, 255))
                draw.point((22, 33), fill=(227, 190, 99, 255))
            save(image, f"buildings/{prefix}_{'front' if front else 'side'}.png")

        base = (77, 108, 121) if town else (161, 82, 58)
        image = Image.new("RGBA", (32, 48), base + (255,))
        draw = ImageDraw.Draw(image)
        rng = Random(21)
        if not town:
            for x in range(0, 32, 4):
                for y in range(-4 * (x // 4 % 2), 48, 9):
                    tile = rng.choice(("#b66a47", "#a95c40", "#bc7150", "#ac6149"))
                    draw.rectangle((x, y, x + 3, y + 8), fill=tile)
                    draw.line((x + 3, y, x + 3, y + 8), fill="#904b37")
                    draw.line((x, y, x + 2, y), fill="#c47b53")
            for x, y in ((4, 33), (17, 40), (25, 16)):
                draw.line((x, y, x + 3, y + 1), fill="#836f48", width=2)
                draw.point((x + 2, y), fill="#a08954")
            save(image, f"buildings/{prefix}_roof.png")
            continue
        for y in range(0, 48, 4):
            for x in range(-4 * (y // 4 % 2), 32, 8):
                offset = rng.choice((-8, 0, 7, 14))
                tile = tuple(c + offset for c in base)
                draw.rectangle((x, y, x + 7, y + 3), fill=tile + (255,))
                draw.line((x, y + 3, x + 7, y + 3), fill=tuple(c - 19 for c in tile) + (255,))
                draw.point((x + 1, y + 1), fill=tuple(c + 10 for c in tile) + (255,))
        save(image, f"buildings/{prefix}_roof.png")


def small_details():
    image = Image.new("RGBA", (16, 9))
    draw = ImageDraw.Draw(image)
    for points in [
        [(7, 8), (6, 4), (3, 2)],
        [(8, 8), (9, 3), (9, 1)],
        [(9, 8), (11, 5), (14, 4)],
        [(6, 8), (4, 6), (2, 6)],
    ]:
        draw.line(points, fill="#49683c")
    draw.line([(7, 7), (7, 4), (5, 2)], fill="#879651")
    draw.line([(9, 7), (11, 5), (12, 4)], fill="#758b47")
    save(image, "props/grass_tuft.png")

    image = Image.new("RGBA", (20, 12))
    draw = ImageDraw.Draw(image)
    draw.line([(2, 10), (7, 8), (12, 5), (16, 4)], fill="#6c5638", width=2)
    for x, y in ((7, 6), (10, 4), (13, 6), (16, 3)):
        draw.polygon([(x - 2, y + 1), (x, y - 2), (x + 3, y - 1), (x + 2, y + 1)],
                     fill="#56753c")
        draw.line((x, y - 1, x + 2, y - 1), fill="#839d52")
    save(image, "props/leaf_sprig.png")

    for name, stems in (
        ("grass_reeds", [(3, 5), (5, 2), (8, 1), (12, 3), (14, 5)]),
        ("grass_flowers", [(3, 4), (6, 2), (10, 4), (13, 3)]),
    ):
        image = Image.new("RGBA", (16, 9))
        draw = ImageDraw.Draw(image)
        for i, (x, y) in enumerate(stems):
            draw.line([(7 + i % 3, 8), (x, y)], fill="#647b43")
            draw.point((x, y), fill="#cfb267" if name.endswith("flowers") else "#a29b58")
        save(image, f"props/{name}.png")

    image = Image.new("RGBA", (32, 32))
    for y in range(32):
        for x in range(32):
            nx, ny = (x - 15.5) / 10, (y - 15.5) / 10
            cloud = exp(-1.05 * (nx * nx + ny * ny))
            image.putpixel((x, y), (241, 238, 230, round(max(cloud - 0.09, 0) * 255)))
    save(image, "props/chimney_smoke.png")


def water_current():
    image = Image.new("RGBA", (64, 64))
    for y in range(64):
        for x in range(64):
            u, v = x / 64 * tau, y / 64 * tau
            ripples = sin(v * 2 + sin(u) * 0.65) * 2.7 + sin(u + v) * 2
            crest = max(0, sin(v + sin(u * 2) * 0.37) - 0.76) * 15
            tint = round(ripples + crest)
            image.putpixel((x, y), (54 + tint, 100 + tint, 117 + tint, 255))
    save(image, "terrain/current.png")


def painted_surfaces():
    rng = Random(231)

    def swatch(base):
        image = Image.new("RGBA", (64, 64), (*base, 255))
        return image, ImageDraw.Draw(image)

    bark, draw = swatch((239, 230, 215))
    for x in range(4, 63, 5):
        start = rng.randrange(-18, 9)
        tilt = rng.randrange(-3, 4)
        groove = [(x, start), (x + tilt, 18), (x + 1, 38), (x - tilt, 60), (x, 68)]
        draw.line(groove, fill=rng.choice(("#beb2a0", "#cec4b4", "#d9cdb9")), width=rng.choice((1, 2)))
        draw.line([(px + 1, py) for px, py in groove], fill="#f8efdf")
    for x, y in ((18, 29), (43, 48)):
        draw.ellipse((x - 3, y - 5, x + 3, y + 5), fill="#cfbfaa")
        draw.line([(x - 1, y + 3), (x + 1, y), (x, y - 3)], fill="#aaa090")

    pale, draw = swatch((247, 241, 225))
    for _ in range(35):
        x, y = rng.randrange(3, 57), rng.randrange(64)
        width = rng.randrange(2, 8)
        draw.line((x, y, x + width, y), fill=rng.choice(("#ada397", "#cfc2ae", "#ded2bc")),
                  width=rng.choice((1, 1, 2)))
    draw.line([(30, 0), (27, 21), (33, 33), (28, 62)], fill="#e1d7c7", width=2)

    palm, draw = swatch((236, 224, 204))
    for y in range(4, 63, 6):
        draw.line([(0, y), (18, y + 1), (44, y - 1), (63, y)], fill="#bdad9a", width=2)
        draw.line((0, y + 2, 63, y + 2), fill="#faf2df")

    leaves, draw = swatch((231, 234, 213))
    for _ in range(58):
        x, y = rng.randrange(4, 59), rng.randrange(2, 64)
        w, h = rng.randrange(3, 7), rng.randrange(2, 5)
        draw.polygon([(x - w, y), (x - 1, y - h), (x + w, y - h + 1),
                      (x + w - 1, y + 1), (x + 1, y + h)],
                     fill=rng.choice(("#bcc8a4", "#ced6b8", "#dce2c6", "#f0efcf", "#f9f6db")))
        if rng.randrange(3) == 0:
            draw.line((x - 2, y + 1, x + 2, y - 1), fill="#fbf8de")

    needles, draw = swatch((221, 231, 211))
    for _ in range(46):
        x, y = rng.randrange(5, 59), rng.randrange(2, 63)
        spread = rng.randrange(3, 7)
        drop = rng.randrange(3, 8)
        draw.polygon([(x - spread, y), (x - 1, y - 2), (x + spread, y + 1),
                      (x + 1, y + drop), (x - 3, y + drop - 2)],
                     fill=rng.choice(("#aaba9f", "#c9d6b8", "#e7ebcf", "#f0efcf")))
        draw.line([(x - spread + 1, y), (x, y + 2), (x + 2, y + drop - 1)],
                  fill=rng.choice(("#bfd0ac", "#eff0d0")))

    frond, draw = swatch((229, 233, 199))
    for y in range(1, 62, 5):
        for edge in (2, 61):
            draw.line((31, y, edge, y + 9), fill="#b9c9a0", width=2)
            draw.line((31, y + 2, edge, y + 11), fill="#e8e9ba")
    draw.line((31, 0, 31, 63), fill="#f8edc3", width=2)

    atlas = Image.new("RGBA", (192, 128))
    for i, image in enumerate((bark, pale, palm, leaves, needles, frond)):
        atlas.paste(image, ((i % 3) * 64, (i // 3) * 64))
    save(atlas, "textures/trees.png")

    stone, draw = swatch((233, 229, 222))
    for _ in range(38):
        x, y = rng.randrange(64), rng.randrange(64)
        draw.polygon([(x - 6, y + 4), (x + 1, y - 3), (x + 8, y - 2), (x + 5, y + 3)],
                     fill=rng.choice(("#cec9c1", "#e0d9ce", "#f1ece2", "#dbd8cb")))
    for x, y in ((20, 32), (49, 21)):
        draw.line([(x - 4, y - 6), (x + 1, y), (x - 2, y + 4), (x + 3, y + 11)],
                  fill="#a9a197")
    for x, y in ((12, 42), (16, 45), (42, 34), (45, 37), (38, 35)):
        draw.ellipse((x - 4, y - 2, x + 4, y + 2), fill="#bec69b")
    save(stone, "textures/stone.png")

    wood, draw = swatch((240, 230, 213))
    for x in range(2, 63, 4):
        bend = rng.randrange(-2, 3)
        draw.line([(x, -2), (x + bend, 25), (x - bend, 40), (x, 65)],
                  fill=rng.choice(("#b9a991", "#d7c6ad", "#f5ebdb")))
    draw.ellipse((37, 20, 43, 32), outline="#c7b59d")
    draw.line((40, 23, 40, 29), fill="#b39f85")
    save(wood, "textures/wood.png")

    fur, draw = swatch((241, 231, 214))
    for x, y in ((7, 9), (33, 6), (50, 20), (17, 26), (31, 42), (10, 52), (49, 56)):
        draw.polygon([(x - 8, y + 3), (x, y - 4), (x + 12, y - 1),
                      (x + 17, y + 5), (x + 3, y + 4)],
                     fill=rng.choice(("#d6c3a9", "#e7d5bb", "#f7edd9")))
    for _ in range(52):
        x, y = rng.randrange(64), rng.randrange(64)
        draw.line((x, y, x + 4, y + 2), fill=rng.choice(("#dfceba", "#f6ecda", "#e9dac4")))
    save(fur, "textures/fur.png")

    feathers, draw = swatch((235, 236, 227))
    for y in range(8, 63, 10):
        for x in range(4 + y % 3, 62, 9):
            draw.line([(x - 4, y - 4), (x, y + 3), (x + 4, y - 4)], fill="#b8bdb3", width=2)
    save(feathers, "textures/feathers.png")


def paved_surfaces():
    """One painted tile per E/S/W/N connection mask, with a two-pixel gutter."""
    asphalt = Image.new('RGB', (512, 512))
    dirt = Image.new('RGB', asphalt.size)
    for mask in range(16):
        rng = Random(218)
        arms = [(dx, dy) for bit, dx, dy in [(1, 1, 0), (2, 0, 1), (4, -1, 0), (8, 0, -1)]
                if mask & bit]
        street = Image.new('RGB', (128, 128), '#454851')
        trail = Image.new('RGB', street.size, '#ad6637')
        paint, soil = ImageDraw.Draw(street), ImageDraw.Draw(trail)
        for _ in range(840):
            x, y = rng.randrange(128), rng.randrange(128)
            paint.line((x, y, x + rng.randrange(3), y), rng.choice(('#565962', '#383943', '#65656a')))
        if len(arms) == 2:
            (ax, ay), (bx, by) = arms
            # A quadratic arc meets the adjacent straight at a right angle to its boundary.
            arc = [(64 + round(62 * (ax * (1-t)**2 + bx * t**2)),
                    64 + round(62 * (ay * (1-t)**2 + by * t**2))) for t in (i / 32 for i in range(33))]
            paint.line(arc[10:23], '#ffd16a', 5, joint='curve')
        elif len(arms) == 1:
            dx, dy = arms[0]
            paint.line((64 + dx * 8, 64 + dy * 8, 64 + dx * 28, 64 + dy * 28), '#ffd16a', 5)

        # Broad sandy strokes drift across the trail and fade into junctions.
        for y in range(128):
            for x in range(128):
                u, v = x - 64, y - 64
                if len(arms) == 2 and mask not in (5, 10):
                    cx, cy = (ax + bx) * 62, (ay + by) * 62
                    band = abs(((u - cx)**2 + (v - cy)**2)**0.5 - 62)
                    fade = 1
                else:
                    along, across = max(((u*dx + v*dy, v*dx - u*dy) for dx, dy in arms), default=(0, 0))
                    band = abs(across - 3 * sin(along * tau / 62))
                    fade = min(1, max(0, along / 40)) if len(arms) != 2 else 1
                wear = max(0, 1 - abs(band - 16) / 9)
                shade = round((-26 * wear - min(36, max(0, band - 27) * 2.2)) * fade)
                trail.putpixel((x, y), (182 + shade, 133 + shade, 80 + shade))
        for _ in range(820):
            x, y = rng.randrange(128), rng.randrange(128)
            shade = rng.choice((-23, -14, 10, 21))
            color = tuple(c + shade for c in trail.getpixel((x, y)))
            soil.line((x, y, x + rng.randrange(4), y), color)
        for _ in range(24):
            x, y = rng.randrange(6, 120), rng.randrange(6, 120)
            soil.ellipse((x, y, x + 4, y + 3), '#805536')
            soil.line((x + 1, y, x + 3, y), '#deac6d')
        offset = (mask % 4 * 128, mask // 4 * 128)
        asphalt.paste(street, offset)
        dirt.paste(trail, offset)
    save(asphalt.convert('RGBA'), 'textures/asphalt.png')
    save(dirt.convert('RGBA'), 'textures/dirt_road.png')


def scenery_shadow():
    image = Image.new("RGBA", (48, 48), (35, 44, 44, 0))
    draw = ImageDraw.Draw(image)
    draw.ellipse((6, 6, 43, 40), fill=(35, 44, 44, 31))
    draw.ellipse((9, 9, 41, 37), fill=(35, 44, 44, 54))
    draw.ellipse((13, 12, 38, 34), fill=(35, 44, 44, 72))
    save(image, "props/shadow.png")


def painted_scenery():
    # Each object's four views share a ground pivot.
    for view in range(4):
        image = Image.new("RGBA", (80, 80))
        draw = ImageDraw.Draw(image)

        def at(x, z, height=0):
            for _ in range(view):
                x, z = -z, x
            return (40 + 1.65 * (x - z), 60 + x + z - height)

        def face(points, color, outline=None):
            draw.polygon([at(*point) for point in points], fill=color, outline=outline)

        left, right, back, front = -10, 10, -8, 8
        corners = [(left, back), (right, back), (right, front), (left, front)]
        walls = ["#a08c79", "#b09b83", "#f0d7a4", "#d8b78b"]
        bands = ["#79685f", "#867263", "#ba9264", "#a67f60"]
        for side, (a, b) in enumerate(zip(corners, corners[1:] + corners[:1])):
            if (side + view) % 4 not in (1, 2):
                continue
            face([(*a, 0), (*b, 0), (*b, 24), (*a, 24)], walls[side], "#584339")

            def panel(start, end, bottom, top, color, outline=None):
                ax, az = a
                bx, bz = b
                p = (ax + (bx - ax) * start, az + (bz - az) * start)
                q = (ax + (bx - ax) * end, az + (bz - az) * end)
                face([(*p, bottom), (*q, bottom), (*q, top), (*p, top)], color, outline)

            panel(0, 1, 1, 4, bands[side])
            panel(0, 1, 21, 24, "#675149")
            for start in (0.10, 0.67):
                panel(start, start + 0.23, 10, 21, "#fff0cd")
                panel(start + 0.04, start + 0.19, 12, 19, "#304a58")
                panel(start + 0.04, start + 0.11, 16, 19, "#83abb0")
                panel(start - 0.02, start + 0.25, 9, 11, "#8f6549")
            if side == 2:
                panel(0.36, 0.64, 1, 17, "#fff0cd")
                panel(0.40, 0.60, 2, 15, "#71462f")
                panel(0.42, 0.47, 3, 14, "#a36b40")
                panel(0.51, 0.56, 7, 9, "#efb75b")
                panel(0.37, 0.63, 0, 3, "#806757")

        for z, side in ((back, 0), (front, 2)):
            if (side + view) % 4 in (1, 2):
                face([(left, z, 24), (right, z, 24), (0, z, 39)], walls[side], "#755749")
                face([(-2, z, 28), (2, z, 28), (2, z, 32), (-2, z, 32)], "#795d46")

        slopes = [(-12, "#bd6545", "#e6955b"), (12, "#8f4844", "#bf6555")]
        if view in (2, 3):
            slopes.reverse()
        for edge, tile, shine in slopes:
            face([(0, -10, 40), (edge, -10, 23), (edge, 10, 23), (0, 10, 40)], tile, "#512e33")
            for step in (0.29, 0.57, 0.85):
                x, height = edge * step, 40 - 17 * step
                draw.line([at(x, -9, height), at(x, 9, height)], fill=shine)
                for z in (-6, 1, 6):
                    draw.line([at(x, z, height), at(x, z + 1.3, height)], fill="#efae76")
        draw.line([at(0, -10, 40), at(0, 10, 40)], fill="#f3a268", width=2)
        face([(3, -4, 36), (6, -4, 36), (6, -4, 47), (3, -4, 47)], "#92523f")
        face([(3, -4, 47), (6, -4, 47), (6, -1, 47), (3, -1, 47)], "#e3b18a")
        save(image, f"buildings/farmhouse_view_{view}.png")

        image = Image.new("RGBA", (80, 80))
        draw = ImageDraw.Draw(image)
        lean = (3, -5, -3, 5)[view]
        light = (-1, -1, 1, 1)[view]
        draw.polygon([(32, 69), (36, 64), (37 + lean, 43), (28 + lean, 35),
                      (33 + lean, 33), (40 + lean, 39), (46 + lean, 33), (50 + lean, 35),
                      (44 + lean, 44), (44, 64), (49, 69), (43, 68), (38, 71)],
                     fill="#674635", outline="#44372c")
        draw.line([(40 + light * 3, 65), (41 + lean + light * 2, 44),
                   (41 + lean + light * 10, 36)], fill="#be915d", width=3)
        clusters = [(-17, 35, 14), (16, 35, 14), (0, 39, 15), (-10, 24, 17),
                    (12, 25, 15), (0, 17, 15)]
        for i, (offset, y, radius) in enumerate(clusters):
            x = 40 + offset + (lean if i % 2 == 0 else -lean)
            draw.polygon([(x - radius, y), (x - radius + 3, y - 6), (x - 6, y - 9),
                          (x - 2, y - 12), (x + 5, y - 10), (x + 10, y - 7),
                          (x + radius, y - 1), (x + radius - 2, y + 5),
                          (x + 6, y + 8), (x - 3, y + 7), (x - 9, y + 5)],
                         fill="#344c35")
            draw.polygon([(x - radius + 2, y - 1), (x - 6, y - 8), (x - 2, y - 10),
                          (x + 5, y - 8), (x + radius - 3, y - 2), (x + 6, y + 4),
                          (x + 1, y + 2), (x - 4, y + 4), (x - 10, y + 2)],
                         fill="#59763e" if i < 3 else "#6c8c42")
            draw.polygon([(x + light * 10, y - 4), (x + light * 6, y - 8),
                          (x - light * 2, y - 8), (x - light * 5, y - 4),
                          (x + light, y - 5), (x + light * 3, y - 1),
                          (x + light * 7, y - 2)],
                         fill="#8ca44f" if i < 3 else "#adba60")
            if i >= 3:
                draw.line([(x + light, y - 8), (x + light * 5, y - 8)],
                          fill="#cfce7c", width=2)
        save(image, f"props/oak_view_{view}.png")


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
    ground_textures()
    building_art()
    small_details()
    water_current()
    painted_surfaces()
    paved_surfaces()
    scenery_shadow()
    painted_scenery()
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
    ditch()
    overlay("tile_valid", (96, 210, 120, 90))
    overlay("tile_invalid", (224, 84, 72, 90))
    overlay("tile_hover", (244, 230, 150, 70))
    cursor("selection", (255, 245, 170, 255), (62, 30))
    cursor("hover", (255, 255, 255, 230), (48, 22))


if __name__ == "__main__":
    main()
