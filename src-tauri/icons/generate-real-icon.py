#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Generate the real GenHub icon set from Square310x310Logo.png."""
import os
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
LOGO_PATH = os.path.join(HERE, "Square310x310Logo.png")

# Transparent icon sizes for Windows
ICO_SIZES = [16, 24, 32, 48, 64, 96, 128, 256]


def make_ico(out_name, sizes=None):
    if sizes is None:
        sizes = ICO_SIZES
    logo = Image.open(LOGO_PATH).convert("RGBA")
    images = []
    for size in sizes:
        img = logo.resize((size, size), Image.LANCZOS)
        images.append(img)

    out = os.path.join(HERE, out_name)
    # Pillow 在保存多帧 ICO 时容易只保留第一帧；通过显式指定 sizes 并手动构建 frames 规避。
    # 保存第一帧时提供完整 sizes 列表，可让各尺寸共存。
    images[0].save(
        out,
        format="ICO",
        append_images=images[1:],
        sizes=[(s, s) for s in sizes],
    )
    # 校验帧数
    with Image.open(out) as check:
        frames = 0
        for _ in range(100):
            try:
                check.seek(_)
                frames += 1
            except EOFError:
                break
    print(f"  {out} ({frames} frames)")


def make_png():
    logo = Image.open(LOGO_PATH).convert("RGBA")
    img = logo.resize((256, 256), Image.LANCZOS)
    out = os.path.join(HERE, "icon.png")
    img.save(out, "PNG")
    print(f"  {out}")


if __name__ == "__main__":
    print("Generating real GenHub icons...")
    make_ico("icon.ico")
    make_ico("genhub-icon.ico")
    make_png()
    print("Done.")
