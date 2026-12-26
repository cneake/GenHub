#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Generate NSIS MUI2 brand bitmaps using the real GenHub logo (cyan ring + yellow arc).

Outputs (next to this script):
  - brand-header.bmp   150 x 57  (MUI2 header image)
  - brand-sidebar.bmp  164 x 314 (MUI2 welcome/finish sidebar)
  - brand-preview.png            (combined preview)
"""
import os
import math
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUTPUT_DIR = HERE

LOGO_PATH = os.path.join(HERE, '..', 'icons', 'Square310x310Logo.png')
BG_DEEP = (10, 12, 18)          # near-black, matches app background #0a0a0f
BRAND_CYAN = (0, 200, 230)      # from logo cyan ring
BRAND_YELLOW = (255, 185, 50)   # from logo yellow arc
TEXT_DIM = (140, 155, 180)      # muted subtext
WHITE = (255, 255, 255)


def load_logo(size: int):
    img = Image.open(LOGO_PATH).convert("RGBA")
    img = img.resize((size, size), Image.LANCZOS)
    return img


def load_font(pt, bold=True, chinese=False):
    # Use Microsoft YaHei for CJK text, Arial for Latin text
    if chinese:
        name = "C:/Windows/Fonts/msyhbd.ttc" if bold else "C:/Windows/Fonts/msyh.ttc"
    else:
        name = "C:/Windows/Fonts/arialbd.ttf" if bold else "C:/Windows/Fonts/arial.ttf"
    try:
        return ImageFont.truetype(name, pt)
    except Exception:
        return ImageFont.load_default()


def make_header():
    W, H = 150, 57
    img = Image.new("RGB", (W, H), BG_DEEP)
    draw = ImageDraw.Draw(img)

    # bottom accent line: cyan -> yellow
    for x in range(W):
        t = x / W
        r = int(BRAND_CYAN[0] + (BRAND_YELLOW[0] - BRAND_CYAN[0]) * t)
        g = int(BRAND_CYAN[1] + (BRAND_YELLOW[1] - BRAND_CYAN[1]) * t)
        b = int(BRAND_CYAN[2] + (BRAND_YELLOW[2] - BRAND_CYAN[2]) * t)
        draw.line([(x, H - 2), (x, H - 1)], fill=(r, g, b))

    # small logo on left
    logo = load_logo(38)
    lx, ly = 10, (H - 38) // 2
    img.paste(logo, (lx, ly), logo)

    # text
    title_font = load_font(16, bold=True)
    draw.text((54, 11), "GenHub", font=title_font, fill=WHITE)
    sub_font = load_font(8, bold=False, chinese=True)
    draw.text((54, 30), "智能体平台", font=sub_font, fill=TEXT_DIM)

    out = os.path.join(OUTPUT_DIR, "brand-header.bmp")
    img.save(out, "BMP")
    print(f"  {out} ({W}x{H})")


def make_sidebar():
    W, H = 164, 314
    img = Image.new("RGB", (W, H), BG_DEEP)
    draw = ImageDraw.Draw(img)

    # subtle soft glow behind logo (cyan+yellow off-canvas)
    glow = Image.new("RGBA", (W * 3, H * 3), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    cx, cy = W * 3 // 2, H * 3 // 2
    for i in range(60, 0, -1):
        t = i / 60
        alpha = int(18 * (1 - t))
        rr = int(min(W, H) * (0.1 + 1.2 * t))
        # blend cyan+yellow based on angle
        c = BRAND_CYAN + (alpha,)
        gd.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=c)
    img.paste(glow, (-W, -H), glow)

    # medium logo centered
    logo_size = 92
    logo = load_logo(logo_size)
    lx = (W - logo_size) // 2
    ly = 55
    img.paste(logo, (lx, ly), logo)

    # brand name
    title_font = load_font(18, bold=True)
    bbox = draw.textbbox((0, 0), "GenHub", font=title_font)
    tw = bbox[2] - bbox[0]
    draw.text(((W - tw) // 2, 155), "GenHub", font=title_font, fill=WHITE)

    # version
    ver_font = load_font(9, bold=False)
    bbox = draw.textbbox((0, 0), "v0.1.8", font=ver_font)
    tw = bbox[2] - bbox[0]
    draw.text(((W - tw) // 2, 183), "v0.1.8", font=ver_font, fill=TEXT_DIM)

    # tagline
    tag_font = load_font(7, bold=False, chinese=True)
    tag = "智能体平台 · 即刻启动"
    bbox = draw.textbbox((0, 0), tag, font=tag_font)
    tw = bbox[2] - bbox[0]
    draw.text(((W - tw) // 2, 205), tag, font=tag_font, fill=TEXT_DIM)

    out = os.path.join(OUTPUT_DIR, "brand-sidebar.bmp")
    img.save(out, "BMP")
    print(f"  {out} ({W}x{H})")


def make_preview():
    W, H = 400, 250
    img = Image.new("RGB", (W, H), (245, 247, 250))
    draw = ImageDraw.Draw(img)

    # header preview
    hdr = Image.open(os.path.join(OUTPUT_DIR, "brand-header.bmp"))
    img.paste(hdr, (20, 20))

    # sidebar preview
    sbr = Image.open(os.path.join(OUTPUT_DIR, "brand-sidebar.bmp"))
    img.paste(sbr, (20, 90))

    # label
    font = load_font(11, bold=False)
    draw.text((20, 410), "GenHub NSIS brand images (real logo)", font=font, fill=(40, 40, 45))

    out = os.path.join(OUTPUT_DIR, "brand-preview.png")
    img.save(out, "PNG")
    print(f"  {out}")


if __name__ == "__main__":
    print("Generating NSIS brand images with real GenHub logo...")
    make_header()
    make_sidebar()
    make_preview()
    print("Done.")
