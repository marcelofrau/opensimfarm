#!/usr/bin/env python3
"""
Convert SimFarm planar bitmaps to standard PNG format.
SimFarm uses 4-bit planar bitmaps (4 bitplanes, 16 colors).
"""

import struct
import os
from pathlib import Path
from PIL import Image

def decode_planar_bitmap(data: bytes):
    """Decode SimFarm planar bitmap (4 bitplanes) - matches C++ DecodePlanes"""
    if len(data) < 8:
        raise ValueError("Too small for planar bitmap header")
    
    w, h = struct.unpack("<HH", data[:4])
    # Bytes 4-7: planes=4, reserved
    if data[4] != 4:
        raise ValueError(f"Expected 4 planes, got {data[4]}")
    
    # Bytes per row (rounded up to byte boundary)
    bpr = (w + 7) // 8
    plane_size = bpr * h
    expected_size = plane_size * 4
    
    planes_data = data[8:]
    if len(planes_data) < expected_size:
        raise ValueError(f"Data too small: got {len(planes_data)}, need {expected_size}")
    
    # Combine 4 bitplanes into 8-bit palette indices
    # Matches C++: src[k * bpr * h + y * bpr + x / 8] & (0x80 >> (x & 7))
    # bit 7 (0x80) = pixel 0, bit 6 (0x40) = pixel 1, ..., bit 0 (0x01) = pixel 7
    pixels = bytearray(w * h)
    for plane in range(4):
        plane_data = planes_data[plane * plane_size : (plane + 1) * plane_size]
        for y in range(h):
            for x_byte in range(bpr):
                byte = plane_data[y * bpr + x_byte]
                for bit in range(8):
                    x = x_byte * 8 + bit
                    if x >= w:
                        break
                    if byte & (0x80 >> bit):
                        pixels[y * w + x] |= (1 << plane)
    
    return w, h, bytes(pixels)


def load_palette(pal_path: Path):
    """Load SimFarm palette (.pal) - 256 colors, 3 bytes each (6-bit per channel)"""
    with open(pal_path, "rb") as f:
        data = f.read()
    
    colors = []
    for i in range(0, min(len(data), 768), 3):
        r, g, b = data[i:i+3]
        # SimFarm uses 6-bit color (0-63), scale to 8-bit (0-255)
        colors.append((r << 2, g << 2, b << 2))
    
    # Pad to 256 colors
    while len(colors) < 256:
        colors.append((0, 0, 0))
    
    return colors[:256]


def convert_bmp_to_png(bmp_path: Path, pal_dir: Path, output_dir: Path):
    """Convert a SimFarm .bmp (planar) to PNG using appropriate palette"""
    with open(bmp_path, "rb") as f:
        data = f.read()
    
    try:
        w, h, pixels = decode_planar_bitmap(data)
    except Exception as e:
        print(f"Failed to decode {bmp_path.name}: {e}")
        return False
    
    # Determine which palette to use
    # Most use simfarm.pal, but some have specific palettes
    pal_name = bmp_path.stem.lower() + ".pal"
    pal_path = pal_dir / pal_name
    if not pal_path.exists():
        pal_path = pal_dir / "simfarm.pal"
    
    if not pal_path.exists():
        print(f"No palette found for {bmp_path.name}")
        return False
    
    palette = load_palette(pal_path)
    
    # Create palette mode image
    img = Image.frombytes("P", (w, h), bytes(pixels))
    img.putpalette([c for color in palette for c in color])
    
    # Save as PNG
    out_path = output_dir / (bmp_path.stem + ".png")
    img.save(out_path)
    print(f"  Converted {bmp_path.name} -> {out_path.name} ({w}x{h})")
    return True


def main():
    import argparse
    parser = argparse.ArgumentParser(description="Convert SimFarm planar bitmaps to PNG")
    parser.add_argument("input_dir", help="Directory with extracted .bmp files (planar format)")
    parser.add_argument("pal_dir", help="Directory with .pal palette files")
    parser.add_argument("output_dir", help="Output directory for PNG files")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    pal_dir = Path(args.pal_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    bmp_files = list(input_dir.glob("*.bmp"))
    print(f"Found {len(bmp_files)} BMP files to convert")
    
    success = 0
    for bmp in bmp_files:
        if convert_bmp_to_png(bmp, Path(args.pal_dir), output_dir):
            success += 1
    
    print(f"\nConverted {success}/{len(bmp_files)} files to {output_dir}")


if __name__ == "__main__":
    main()