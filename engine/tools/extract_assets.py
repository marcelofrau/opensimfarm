#!/usr/bin/env python3
"""
Extract all assets from SimFarm MEGADATA archive.
Usage: python extract_assets.py <simfarm_folder> <output_folder>
"""

import os
import sys
import struct
import argparse
from pathlib import Path
from typing import Dict, Tuple, List, Optional

class MegadataExtractor:
    def __init__(self, game_dir: str):
        self.game_dir = Path(game_dir)
        self.idx_path = self._find_file("MEGADATA.IDX")
        self.eea_path = self._find_file("MEGADATA.EEA")
        self.entries: Dict[str, Tuple[int, int]] = {}  # lower_name -> (offset, size)
        self.data: bytes = b""
        self._load()
    
    def _find_file(self, name: str) -> Optional[Path]:
        for p in self.game_dir.rglob(name):
            if p.name.upper() == name.upper():
                return p
        return None
    
    def _load(self):
        if not self.idx_path or not self.eea_path:
            raise FileNotFoundError("MEGADATA.IDX or MEGADATA.EEA not found")
        
        # Read IDX
        with open(self.idx_path, "rb") as f:
            idx_data = f.read()
        
        if len(idx_data) < 40 or len(idx_data) % 20 != 0:
            raise ValueError("MEGADATA.IDX has unexpected size")
        
        count = len(idx_data) // 20
        
        def get_offset(i: int) -> int:
            p = idx_data[i * 20 + 16 : i * 20 + 20]
            return struct.unpack("<I", p)[0]
        
        if get_offset(count - 1) == 0:
            # Some versions might have different format
            pass
        
        # Read EEA
        with open(self.eea_path, "rb") as f:
            self.data = f.read()
        
        # Parse entries
        for i in range(count - 1):
            name_bytes = idx_data[i * 20 : i * 20 + 16]
            name = name_bytes.split(b'\x00')[0].decode('ascii', errors='ignore')
            offset = get_offset(i)
            size = get_offset(i + 1) - get_offset(i)
            self.entries[name.lower()] = (offset, size)
        
        print(f"Loaded {len(self.entries)} entries from MEGADATA")
        print(f"Total data size: {len(self.data)} bytes")
    
    def has(self, name: str) -> bool:
        return name.lower() in self.entries
    
    def read(self, name: str) -> bytes:
        key = name.lower()
        if key not in self.entries:
            return b""
        offset, size = self.entries[key]
        return self.data[offset : offset + size]
    
    def extract_all(self, output_dir: Path, categories: Optional[List[str]] = None):
        output_dir.mkdir(parents=True, exist_ok=True)
        
        # Group by extension
        by_ext: Dict[str, List[str]] = {}
        for name in self.entries.keys():
            ext = Path(name).suffix.lower()
            if ext not in by_ext:
                by_ext[ext] = []
            by_ext[ext].append(name)
        
        print("\nFile types found:")
        for ext, files in sorted(by_ext.items()):
            print(f"  {ext}: {len(files)} files")
        
        # Filter by category if specified
        if categories:
            filtered_entries = {k: v for k, v in self.entries.items() 
                              if any(k.endswith(cat) for cat in categories)}
        else:
            filtered_entries = self.entries
        
        extracted = 0
        for name in sorted(filtered_entries.keys()):
            data = self.read(name)
            if not data:
                continue
            
            # Create subdirectory based on extension
            ext = Path(name).suffix.lower().lstrip('.')
            if not ext:
                ext = "bin"
            
            out_dir = output_dir / ext
            out_dir.mkdir(exist_ok=True)
            
            out_path = out_dir / name
            with open(out_path, "wb") as f:
                f.write(data)
            extracted += 1
        
        print(f"\nExtracted {extracted} files to {output_dir}")
        return extracted


# Decoder functions for various formats
class Decoders:
    @staticmethod
    def decode_planar_bitmap(data: bytes) -> Tuple[int, int, bytes]:
        """Decode SimFarm planar bitmap format (4 bitplanes)"""
        if len(data) < 8:
            raise ValueError("Too small for planar bitmap")
        
        w, h = struct.unpack("<HH", data[:4])
        # Next 4 bytes might be flags/unknown
        planes_data = data[8:]
        
        # Each plane is w * h bits = w * h / 8 bytes
        plane_size = (w * h + 7) // 8
        if len(planes_data) < plane_size * 4:
            # Might be compressed or different format
            return w, h, b""
        
        # Combine 4 bitplanes into 8-bit palette indices
        pixels = bytearray(w * h)
        for plane in range(4):
            plane_data = planes_data[plane * plane_size : (plane + 1) * plane_size]
            for i, byte in enumerate(plane_data):
                for bit in range(8):
                    pixel_idx = i * 8 + bit
                    if pixel_idx >= w * h:
                        break
                    if byte & (0x80 >> bit):
                        pixels[pixel_idx] |= (1 << plane)
        
        return w, h, bytes(pixels)
    
    @staticmethod
    def decode_lzss(data: bytes) -> bytes:
        """Decode LZSS compressed data (SimFarm format)"""
        if len(data) < 2:
            return data
        
        # SimFarm LZSS: first 2 bytes = flags, then data
        # This is a simplified version - may need adjustment
        out = bytearray()
        i = 0
        flags = data[0] | (data[1] << 8)
        i = 2
        
        while i < len(data):
            if flags & 1:
                # Literal byte
                if i >= len(data):
                    break
                out.append(data[i])
                i += 1
            else:
                # Match
                if i + 1 >= len(data):
                    break
                offset = data[i]
                length = data[i + 1]
                i += 2
                
                # SimFarm uses specific offset/length encoding
                # This is a simplified decoder
                for _ in range(length + 2):
                    if offset < len(out):
                        out.append(out[-offset - 1])
        
        return bytes(out)
    
    @staticmethod
    def decode_font(data: bytes) -> Dict:
        """Decode egafont.fnt (8x8 font)"""
        if len(data) < 256 * 8:
            return {}
        
        glyphs = {}
        for ch in range(256):
            glyph = []
            for row in range(8):
                glyph.append(data[ch * 8 + row])
            glyphs[ch] = glyph
        return {"glyphs": glyphs, "width": 8, "height": 8}
    
    @staticmethod
    def decode_sprite(data: bytes, frame: int) -> Tuple[int, int, bytes]:
        """Decode sprite (.spr) - multiple frames"""
        # Simplified - actual format needs more research
        return 0, 0, b""
    
    @staticmethod
    def decode_palette(data: bytes) -> List[Tuple[int, int, int]]:
        """Decode .pal palette (256 colors, 3 bytes each)"""
        colors = []
        for i in range(0, min(len(data), 768), 3):
            r, g, b = data[i:i+3]
            # SimFarm uses 6-bit color (0-63), scale to 8-bit
            colors.append((r << 2, g << 2, b << 2))
        return colors


def main():
    parser = argparse.ArgumentParser(description="Extract SimFarm MEGADATA assets")
    parser.add_argument("game_dir", help="Path to SimFarm folder (with MEGADATA.IDX/.EEA)")
    parser.add_argument("output_dir", help="Output directory for extracted assets")
    parser.add_argument("--ext", nargs="+", help="Only extract specific extensions (e.g., .bmp .til .pal)")
    parser.add_argument("--list", action="store_true", help="Only list assets, don't extract")
    parser.add_argument("--info", action="store_true", help="Show detailed info about each asset")
    
    args = parser.parse_args()
    
    try:
        extractor = MegadataExtractor(args.game_dir)
    except Exception as e:
        print(f"Error loading MEGADATA: {e}")
        sys.exit(1)
    
    if args.list:
        by_ext: Dict[str, List[str]] = {}
        for name in sorted(extractor.entries.keys()):
            ext = Path(name).suffix.lower()
            if ext not in by_ext:
                by_ext[ext] = []
            by_ext[ext].append(name)
        
        for ext, files in sorted(by_ext.items()):
            print(f"\n{ext} ({len(files)} files):")
            for f in files[:20]:
                print(f"  {f}")
            if len(files) > 20:
                print(f"  ... and {len(files) - 20} more")
        return
    
    if args.info:
        # Show detailed info
        for name in sorted(extractor.entries.keys()):
            data = extractor.read(name)
            print(f"{name}: {len(data)} bytes")
            # Try to identify format
            if data[:2] == b'BM':
                print("  -> Windows BMP")
            elif data[:4] == b'RIFF' and data[8:12] == b'WAVE':
                print("  -> WAV audio")
            elif name.endswith('.pal'):
                print("  -> Palette")
        return
    
    categories = args.ext if args.ext else None
    extractor.extract_all(Path(args.output_dir), categories)
    
    # Also save a manifest
    manifest_path = Path(args.output_dir) / "manifest.txt"
    with open(manifest_path, "w") as f:
        for name in sorted(extractor.entries.keys()):
            data = extractor.read(name)
            f.write(f"{name}: {len(data)} bytes\n")
    print(f"Manifest saved to {manifest_path}")


if __name__ == "__main__":
    main()