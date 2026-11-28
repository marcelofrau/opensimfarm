#!/usr/bin/env python3
"""
Convert SimFarm .btl (tileset/picture bank) files to PNG.
Format: 
- 2 bytes: unknown (0x0001)
- 16 bytes: name (null-padded)
- 2 bytes: unknown (0x0000)
- 2 bytes: count (at offset 18)
- Then for each record: 2 bytes size, then size bytes of planar data (4 planes, 14 bytes wide)
"""

import struct
import argparse
from pathlib import Path
from PIL import Image


def decode_planes(data: bytes, width_bytes: int, height: int) -> bytes:
    """Decode 4 planar bitplanes into linear 8-bit pixels"""
    plane_size = width_bytes * height
    if len(data) < plane_size * 4:
        return b""
    
    width_pixels = width_bytes * 8
    pixels = bytearray(width_pixels * height)
    
    for plane in range(4):
        plane_data = data[plane * plane_size : (plane + 1) * plane_size]
        for y in range(height):
            for x_byte in range(width_bytes):
                byte = plane_data[y * width_bytes + x_byte]
                for bit in range(8):
                    x = x_byte * 8 + bit
                    if x < width_pixels:
                        idx = y * width_pixels + x
                        if byte & (0x80 >> bit):
                            pixels[idx] |= (1 << plane)
    return bytes(pixels)


def load_palette(pal_path: Path):
    with open(pal_path, "rb") as f:
        data = f.read()
    colors = []
    for i in range(0, min(len(data), 768), 3):
        colors.append((data[i] << 2, data[i+1] << 2, data[i+2] << 2))
    while len(colors) < 256:
        colors.append((0, 0, 0))
    return colors[:256]


def decode_btl(data: bytes):
    """Decode .btl file - bank of pictures"""
    if len(data) < 20:
        return []
    
    count = struct.unpack("<H", data[18:20])[0]
    pictures = []
    o = 20
    
    for i in range(count):
        if o + 2 > len(data):
            break
        size = struct.unpack("<H", data[o:o+2])[0]
        if o + 2 + size > len(data):
            break
        pic_data = data[o+2 : o+2+size]
        o += 2 + size
        
        # size = 14 * h * 4 => h = size / (14*4)
        h = size // (14 * 4)
        if h == 0:
            continue
        w_bytes = 14
        w_pixels = w_bytes * 8
        
        pixels = decode_planes(pic_data, w_bytes, h)
        pictures.append((w_pixels, h, pixels))
    
    return pictures


def load_palette(pal_path: Path):
    with open(pal_path, "rb") as f:
        data = f.read()
    colors = []
    for i in range(0, min(len(data), 768), 3):
        colors.append((data[i] << 2, data[i+1] << 2, data[i+2] << 2))
    while len(colors) < 256:
        colors.append((0, 0, 0))
    return colors[:256]


def main():
    parser = argparse.ArgumentParser(description="Convert SimFarm .btl tileset files to PNG")
    parser.add_argument("input_dir", help="Directory with .btl files")
    parser.add_argument("pal_dir", help="Directory with .pal palette files")
    parser.add_argument("output_dir", help="Output directory for PNG files")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    pal_dir = Path(args.pal_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    pal_path = pal_dir / "simfarm.pal"
    if not pal_path.exists():
        print("No simfarm.pal found!")
        return
    
    palette = load_palette(pal_path)
    flat_pal = [c for color in palette for c in color]
    
    btl_files = list(Path(args.input_dir).glob("*.btl"))
    print(f"Found {len(btl_files)} BTL files to convert")
    
    total = 0
    for btl in btl_files:
        with open(btl, "rb") as f:
            data = f.read()
        
        pictures = decode_btl(data)
        print(f"  {btl.name}: {len(pictures)} pictures")
        
        for idx, (w, h, pixels) in enumerate(pictures):
            if w == 0 or h == 0 or len(pixels) != w * h:
                continue
            img = Image.frombytes("P", (w, h), pixels)
            flat_pal = [c for color in palette for c in color]
            img.putpalette(flat_pal)
            out_name = f"{btl.stem}_{idx:03d}.png"
            out_path = Path(args.output_dir) / out_name
            img.save(out_path)
            total += 1
        
        print(f"  Converted {btl.name} -> {len(pictures)} pictures")
    
    print(f"\nConverted {total} total pictures")


if __name__ == "__main__":
    main()