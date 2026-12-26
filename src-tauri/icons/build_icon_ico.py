#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Build a real multi-resolution Windows ICO from PNG frames.
Pillow's ICO writer only keeps the first frame on this platform, so we write the
format manually (each frame is stored as a standalone PNG blob, which Vista+ supports).
"""
import os
import struct
from io import BytesIO
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
LOGO_PATH = os.path.join(HERE, "Square310x310Logo.png")
SIZES = [16, 24, 32, 48, 64, 96, 128, 256]


def build_ico(out_name):
    logo = Image.open(LOGO_PATH).convert("RGBA")
    frames = []
    for size in SIZES:
        img = logo.resize((size, size), Image.LANCZOS)
        buf = BytesIO()
        # Save each frame as a PNG. Vista and later allow PNG-encoded frames inside ICO.
        img.save(buf, format="PNG", optimize=True)
        frames.append(buf.getvalue())

    out_path = os.path.join(HERE, out_name)
    with open(out_path, "wb") as f:
        # ICONDIR: Reserved, Type=1 (icon), Count
        f.write(struct.pack("<HHH", 0, 1, len(frames)))
        offset = 6 + len(frames) * 16  # ICONDIRENTRY is 16 bytes
        # Write directory
        for size, data in zip(SIZES, frames):
            # Width/Height: 0 means 256 for ICO directory entries
            w = size if size < 256 else 0
            h = size if size < 256 else 0
            f.write(struct.pack("<BBBBHHII",
                                w, h,       # Width, Height
                                0,          # Colors (0 = >256 or PNG)
                                0,          # Reserved
                                1,          # Planes
                                32,         # Bit depth (PNG has alpha)
                                len(data),  # BytesInRes
                                offset))   # ImageOffset
            offset += len(data)
        # Write image data
        for data in frames:
            f.write(data)

    # Verify frames
    with Image.open(out_path) as ico:
        count = 0
        for _ in range(100):
            try:
                ico.seek(_)
                count += 1
            except EOFError:
                break
    print(f"  {out_path} ({count} frames, {os.path.getsize(out_path)} bytes)")


if __name__ == "__main__":
    print("Building multi-resolution ICO manually...")
    build_ico("icon.ico")
    build_ico("genhub-icon.ico")
    print("Done.")
