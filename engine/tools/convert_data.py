#!/usr/bin/env python3
"""
Convert SimFarm data files (.dat, .voc, .xmi, .int, .epl, .odt, .cmp, .txt) to usable formats.
"""

import struct
import argparse
import json
from pathlib import Path


def parse_dat(data: bytes, name: str):
    """Parse .dat files based on known formats"""
    result = {"name": name, "size": len(data)}
    
    if name.startswith("rain") or name.startswith("temp") or name.startswith("wind"):
        # Climate tables: 240 weeks x 3 values (wind, rain class, temperature)
        if len(data) >= 240 * 3:
            result["format"] = "climate_table"
            result["weeks"] = 240
            values = list(data[:720])
            result["data"] = [values[i:i+3] for i in range(0, len(values), 3)]
    elif name == "events.dat":
        # Event data
        result["format"] = "events"
        result["size"] = len(data)
    elif name == "itemtext.dat":
        # Item text
        result["format"] = "item_text"
    elif name == "qmessage.dat":
        # Quick messages
        result["format"] = "quick_messages"
    else:
        result["format"] = "unknown"
        result["first_64_hex"] = data[:64].hex()
    
    return result


def parse_voc(data: bytes, name: str):
    """Parse Creative Labs VOC audio files"""
    result = {"name": name, "size": len(data)}
    
    if data[:4] == b'VOC ':
        result["format"] = "VOC"
        # Parse VOC header
        if len(data) >= 26:
            version = struct.unpack("<H", data[20:22])[0]
            result["version"] = version
            result["data_start"] = struct.unpack("<H", data[22:24])[0]
    
    return result


def parse_xmi(data: bytes, name: str):
    """Parse XMI (eXtensible Music Interface) files"""
    result = {"name": name, "size": len(data)}
    
    if data[:4] == b'FORM':
        result["format"] = "XMI/RIFF"
        # Basic RIFF parsing
        if len(data) >= 12:
            result["file_size"] = struct.unpack("<I", data[4:8])[0]
            result["type"] = data[8:12].decode('ascii', errors='ignore')
    
    return result


def main():
    parser = argparse.ArgumentParser(description="Parse SimFarm data files")
    parser.add_argument("input_dir", help="Directory with data files")
    parser.add_argument("output_dir", help="Output directory for JSON files")
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    # Parse .dat files
    for dat in Path(args.input_dir).rglob("*.dat"):
        with open(dat, "rb") as f:
            data = f.read()
        result = parse_dat(data, dat.name)
        out_path = Path(args.output_dir) / f"{dat.stem}.json"
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2)
        print(f"  Parsed {dat.name}")
    
    # Parse .voc files
    for voc in Path(args.input_dir).rglob("*.voc"):
        with open(voc, "rb") as f:
            data = f.read()
        result = parse_voc(data, voc.name)
        out_path = Path(args.output_dir) / f"{voc.stem}.json"
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2)
        print(f"  Parsed {voc.name}")
    
    # Parse .xmi files
    for xmi in Path(args.input_dir).rglob("*.xmi"):
        with open(xmi, "rb") as f:
            data = f.read()
        result = parse_xmi(data, xmi.name)
        out_path = Path(args.output_dir) / f"{xmi.stem}.json"
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2)
        print(f"  Parsed {xmi.name}")
    
    # Copy other files for reference
    for ext in [".int", ".epl", ".odt", ".cmp", ".txt"]:
        for f in Path(args.input_dir).rglob(f"*{ext}"):
            import shutil
            if f.name not in ["manifest.txt", "prsnt350.epl", "sftitle.epl", "simfarm.epl", "scenario.odt", "opensimfarm.epl"]:
                try:
                    shutil.copy2(f, Path(args.output_dir) / f.name)
                    print(f"  Copied {f.name}")
                except PermissionError:
                    print(f"  Skipped {f.name} (in use)")
    
    print("Done!")


if __name__ == "__main__":
    main()