#!/usr/bin/env python3
"""
Convert SimFarm .spr (sprite) files to PNG.
Format: frames, height, bytes_per_row, plane_bytes_per_plane
Each frame has 5 planes: 4 color planes + 1 mask plane
"""

import struct
import argparse
from pathlib import Path
from PIL import Image


def decode_sprite_frame(data: bytes, frame: int, palette: list, h: int, bpr: int) -> Image.Image:
    """Decode a single sprite frame"""
    plane_size = bpr * h
    # 5 planes per frame: 4 color + 1 mask
    frame_size = plane_size * 5
    frame_base = 10 + frame * frame_size
    
    if frame_base + frame_size > len(data):
        raise ValueError(f"Frame {frame} data out of bounds")
    
    width = 8 * (plane_size // h)  # bpr * 8
    
    # Decode 4 color planes
    pixels = bytearray(width * h)
    
    for plane in range(4):
        plane_data = data[frame_base + plane * plane_size : frame_base + (plane + 1) * plane_size]
        for y in range(h):
            row_start = y * plane_size // h  # plane_size / h = width_bytes
            # Actually width_bytes = plane_size // h
            width_bytes = plane_size // h
            for x_byte in range(width_bytes):
                byte = plane_data[y * width_bytes + x_byte]
                for bit in range(8):
                    x = x_byte * 8 + bit
                    if x < width:
                        idx = y * width + x
                        if byte & (0x80 >> bit):
                            pixels[idx] |= (1 << plane)
    
    # Apply mask from plane 4 (transparency)
    mask_data = data[frame_base + 4 * plane_size : frame_base + 5 * plane_size]
    width_bytes = plane_size // h
    for y in range(h):
        for x_byte in range(width_bytes):
            byte = mask_data[y * width_bytes + x_byte]
            for bit in range(8):
                x = x_byte * 8 + bit
                if x < width:
                    idx = y * width + x
                    if not (byte & (0x80 >> bit)):
                        pixels[idx] = 255  # transparent (magenta usually)
    
    img = Image.frombytes("P", (width, h), bytes(pixels))
    flat_pal = [c for color in palette for c in color]
    img.putpalette([c for color in palette for c in color])
    return img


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
    parser = argparse.ArgumentParser(description="Convert SimFarm .spr files to PNG")
    parser.add_argument("input_dir", help="Directory with .spr files")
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
    
    with open(pal_path, "rb") as f:
        pal_data = f.read()
    palette = []
    for i in range(0, min(len(pal_data), 768), 3):
        palette.append((pal_data[i] << 2, pal_data[i+1] << 2, pal_data[i+2] << 2))
    while len(palette) < 256:
        palette.append((0, 0, 0))
    palette = palette[:256]
    
    spr_files = list(Path(args.input_dir).glob("*.spr"))
    print(f"Found {len(spr_files)} SPR files to convert")
    
    for spr in spr_files:
        with open(spr, "rb") as f:
            data = f.read()
        
        if len(data) < 10:
            print(f"  {spr.name}: too small")
            continue
        
        frames, h, bpr, plane_bytes = struct.unpack("<HHHH", data[:8])
        plane_size = bpr * h
        frame_size = plane_size * 5  # 5 planes
        expected = 10 + frames * frame_size
        
        if len(data) < expected:
            print(f"  {spr.name}: size {len(data)} < expected {expected}")
            continue
        
        print(f"  {spr.name}: {frames} frames, {plane_size//h*8}x{h}")
        
        for frame in range(frames):
            try:
                frame_base = 10 + frame * frame_size
                width = (plane_size // h) * 8
                
                pixels = bytearray(width * h)
                
                for plane in range(4):
                    plane_data = data[frame_base + plane * plane_size : frame_base + (plane + 1) * plane_size]
                    for y in range(h):
                        for x_byte in range(bpr):
                            byte = plane_data[y * bpr + x_byte]
                            for bit in range(8):
                                x = x_byte * 8 + (7 - bit)
                                if x < width:
                                    idx = y * width + x
                                    if byte & (0x80 >> bit):
                                        pixels[idx] |= (1 << plane)
                
                # Apply mask
                mask_data = data[frame_base + 4 * plane_size : frame_base + 5 * plane_size]
                for y in range(h):
                    for x_byte in range(bpr):
                        byte = mask_data[y * bpr + x_byte]
                        for bit in range(8):
                            x = x_byte * 8 + (7 - bit)
                            if x < width:
                                idx = y * width + x
                                if not (byte & (0x80 >> bit)):
                                    pixels[idx] = 255
                
                img = Image.frombytes("P", (width, h), bytes(pixels))
                img.putpalette([c for color in palette for c in color])
                out_name = f"{spr.stem}_frame{frame:02d}.png"
                out_path = Path(args.output_dir) / out_name
                img.save(out_path)
            except Exception as e:
                print(f"  Failed to decode frame {frame}: {e}")
    
    print("Done!")


if __name__ == "__main__":
    main()