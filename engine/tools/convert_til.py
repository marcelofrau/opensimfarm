#!/usr/bin/env python3
"""
Convert SimFarm .til files (tile/button faces) to PNG.
Each .til contains multiple faces (sub-images) of fixed size.
Format: Sequential faces, each face is widthBytes * height * 4 bytes (4 bitplanes)
"""

import struct
import argparse
from pathlib import Path
from PIL import Image


def decode_planes(data: bytes, width_bytes: int, height: int) -> bytes:
    """Decode 4 planar bitplanes into linear 8-bit pixels"""
    # data = 4 planes concatenated
    # Each plane is width_bytes * height bytes
    plane_size = width_bytes * height
    if len(data) < plane_size * 4:
        return b""
    
    # Output: width_pixels * height pixels, each 0-15
    width_pixels = width_bytes * 8
    pixels = bytearray(width_pixels * height)
    
    for plane in range(4):
        plane_data = data[plane * plane_size : (plane + 1) * plane_size]
        for y in range(height):
            for x_byte in range(width_bytes):
                byte = plane_data[y * width_bytes + x_byte]
                for bit in range(8):
                    x = x_byte * 8 + (7 - bit)
                    if x < 8 * width_bytes:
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


def main():
    parser = argparse.ArgumentParser(description="Convert SimFarm .til files to PNG")
    parser.add_argument("input_dir", help="Directory with .til files")
    parser.add_argument("pal_dir", help="Directory with .pal palette files")
    parser.add_argument("output_dir", help="Output directory for PNG files")
    parser.add_argument("--faces", type=int, default=18, help="Number of faces per tile (default 18)")
    parser.add_argument("--face-w", type=int, default=6, help="Face width in bytes (default 6)")
    parser.add_argument("--face-h", type=int, default=24, help="Face height in pixels (default 24)")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    pal_dir = Path(args.pal_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    pal_path = pal_dir / "simfarm.pal"
    if not pal_path.exists():
        print("No simfarm.pal found!")
        return
    
    with open(pal_path, "rb") as f:
        pal_data = f.read()
    palette = []
    for i in range(0, min(len(pal_data), 768), 3):
        palette.append((pal_data[i] << 2, pal_data[i+1] << 2, pal_data[i+2] << 2))
    while len(palette) < 256:
        palette.append((0, 0, 0))
    palette = palette[:256]
    flat_pal = [c for color in palette for c in color]
    
    til_files = list(Path(args.input_dir).glob("*.til"))
    print(f"Found {len(til_files)} TIL files to convert")
    
    configs = {
        "buttons.til": (18, 6, 24),
        "fldgrph.til": (20, 6, 24),
        "wethvane.til": (2, 4, 32),
        "cursors.til": (6, 4, 16),
        "ega16til.til": (16, 8, 8),
        "twnevent.til": (8, 16, 16),
        "mskdtile.til": (16, 8, 8),
    }
    
    total = 0
    for til in til_files:
        if til.name in configs:
            faces, wb, h = configs[til.name]
        else:
            faces, wb, h = args.faces, args.face_w, args.face_h
        
        with open(til, "rb") as f:
            data = f.read()
        
        face_size = wb * h * 4
        expected = faces * face_size
        
        if len(data) < expected:
            print(f"  {til.name}: size {len(data)} < expected {expected}")
            continue
        
        saved = 0
        for i in range(faces):
            face_data = data[i * face_size : (i + 1) * face_size]
            pixels = bytearray(wb * 8 * h)
            
            for plane in range(4):
                plane_data = face_data[plane * (wb * h) : (plane + 1) * (wb * h)]
                for y in range(h):
                    for x_byte in range(wb):
                        byte = plane_data[y * wb + x_byte]
                        for bit in range(8):
                            x = x_byte * 8 + bit
                            if x < wb * 8:
                                idx = y * (wb * 8) + x
                                if byte & (0x80 >> bit):
                                    pixels[idx] |= (1 << plane)
            
            img = Image.frombytes("P", (wb * 8, h), bytes(pixels))
            img.putpalette([c for color in palette for c in color])
            out_name = f"{til.stem}_face{i:02d}.png"
            out_path = Path(args.output_dir) / out_name
            img.save(out_path)
            total += 1
            saved += 1
        
        print(f"  Converted {til.name} -> {saved} faces")
    
    print(f"\nConverted {total} total faces")


if __name__ == "__main__":
    main()