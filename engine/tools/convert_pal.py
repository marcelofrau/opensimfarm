#!/usr/bin/env python3
"""
Convert SimFarm .pal palette files to PNG swatches for reference.
"""

import struct
import argparse
from pathlib import Path
from PIL import Image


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
    parser = argparse.ArgumentParser(description="Convert SimFarm .pal palettes to PNG swatches")
    parser.add_argument("input_dir", help="Directory with .pal files")
    parser.add_argument("output_dir", help="Output directory for PNG swatches")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    pal_files = list(Path(args.input_dir).glob("*.pal"))
    print(f"Found {len(pal_files)} PAL files to convert")
    
    for pal in pal_files:
        with open(pal, "rb") as f:
            data = f.read()
        
        colors = []
        for i in range(0, min(len(data), 768), 3):
            colors.append((data[i] << 2, data[i+1] << 2, data[i+2] << 2))
        while len(colors) < 256:
            colors.append((0, 0, 0))
        colors = colors[:256]
        
        # Create a 16x16 swatch
        swatch_size = 16
        img = Image.new("RGB", (swatch_size * 16, swatch_size * 16))
        pixels = img.load()
        
        for i, color in enumerate(colors):
            x = (i % 16) * swatch_size
            y = (i // 16) * swatch_size
            for dx in range(swatch_size):
                for dy in range(swatch_size):
                    pixels[x + dx, y + dy] = color
        
        out_name = f"{pal.stem}_palette.png"
        out_path = Path(args.output_dir) / out_name
        img.save(out_path)
        print(f"  Converted {pal.name} -> {out_name}")
    
    print("Done!")


if __name__ == "__main__":
    main()