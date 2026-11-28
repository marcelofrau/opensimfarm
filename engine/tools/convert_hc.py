#!/usr/bin/env python3
"""
Convert SimFarm .hc (help card) files to text/JSON for reference.
"""

import struct
import argparse
import json
from pathlib import Path


def parse_hc(data: bytes):
    """Parse .hc help card file"""
    # Based on the C++ code, .hc files have a specific format
    # This is a basic parser - may need adjustment
    result = {"raw_size": len(data), "raw_hex": data[:100].hex()}
    
    # Try to find text strings
    strings = []
    current = ""
    for b in data:
        if 32 <= b <= 126:  # printable ASCII
            current += chr(b)
        else:
            if len(current) > 3:
                strings.append(current)
            current = ""
    if len(current) > 3:
        strings.append(current)
    
    result["strings"] = strings[:50]  # limit
    return result


def main():
    parser = argparse.ArgumentParser(description="Parse SimFarm .hc help card files")
    parser.add_argument("input_dir", help="Directory with .hc files")
    parser.add_argument("output_dir", help="Output directory for JSON files")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    hc_files = list(Path(args.input_dir).glob("*.hc"))
    print(f"Found {len(hc_files)} HC files to parse")
    
    for hc in hc_files:
        with open(hc, "rb") as f:
            data = f.read()
        
        result = parse_hc(data)
        out_path = Path(args.output_dir) / f"{hc.stem}.json"
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2, ensure_ascii=False)
        print(f"  Parsed {hc.name} -> {hc.stem}.json")
    
    print("Done!")


if __name__ == "__main__":
    main()