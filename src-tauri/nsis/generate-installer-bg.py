#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Generate NSIS installer background bitmaps matching GenHub's product launch page.
Official brand colors from src/App.css:
  --bg #0a0a0f, --bg2 #111119, --bg3 #1a1a28, --border #3a3a5c
  --accent #00f0ff, --purple #a855f7, --text #e4e4ed, --text2 #7a7a96
"""
import os
from PIL import Image, ImageDraw, ImageFont

OUTPUT_DIR = os.path.dirname(os.path.abspath(__file__))

BG = (10, 10, 15)
BG2 = (17, 17, 25)
BG3 = (26, 26, 40)
BORDER = (58, 58, 92)
CYAN = (0, 240, 255)
PURPLE = (168, 85, 247)
TEXT2 = (122, 122, 150)

def lerp(a, b, t):
    return a + (b - a) * t

def lerp_color(c1, c2, t):
    return tuple(int(lerp(c1[i], c2[i], t)) for i in range(3))

def draw_gradient_text(img, pos, text, font, colors=(CYAN, PURPLE)):
    draw = ImageDraw.Draw(img)
    bbox = draw.textbbox((0, 0), text, font=font)
    w, h = bbox[2] - bbox[0], bbox[3] - bbox[1]
    x, y = pos
    mask = Image.new('L', (w + 4, h + 4), 0)
    mdraw = ImageDraw.Draw(mask)
    mdraw.text((2 - bbox[0], 2 - bbox[1]), text, font=font, fill=255)
    grad = Image.new('RGB', (w + 4, h + 4))
    gdraw = ImageDraw.Draw(grad)
    for ix in range(w + 4):
        t = ix / max(1, w + 3)
        c = lerp_color(colors[0], colors[1], t)
        gdraw.line([(ix, 0), (ix, h + 3)], fill=c)
    grad_rgba = grad.convert('RGBA')
    grad_rgba.putalpha(mask)
    img.paste(grad_rgba, (x + bbox[0] - 2, y + bbox[1] - 2), grad_rgba)
    return w, h

def add_soft_glow(base, center, color, opacity=0.08):
    """Add a soft radial glow centered at (cx,cy). The glow layer is made
    larger than the base image so its square edges are off-canvas."""
    w, h = base.size
    cx, cy = center
    # Make radius large enough so the glow layer edges sit outside the canvas
    radius = max(w, h) + 100
    layer_size = radius * 2
    grad = Image.radial_gradient('L').resize((layer_size, layer_size), Image.Resampling.BILINEAR)
    grad = grad.point(lambda v: int(v * opacity))
    glow = Image.new('RGBA', (layer_size, layer_size), color)
    glow.putalpha(grad)
    # paste centered so the radial gradient center aligns with (cx, cy)
    base.paste(glow, (cx - radius, cy - radius), glow)
    return base

def make_bg(width, height, subtitle_text, progress=False, status_text=None, done=False):
    img = Image.new('RGB', (width, height), BG)

    # Soft off-canvas glows
    add_soft_glow(img, (-60, height // 2 - 70), CYAN, opacity=0.10)
    add_soft_glow(img, (width + 60, height // 2 + 60), PURPLE, opacity=0.08)

    draw = ImageDraw.Draw(img)
    logo_font = ImageFont.truetype(r"C:\Windows\Fonts\ariblk.ttf", 52)
    sub_font = ImageFont.truetype(r"C:\Windows\Fonts\arial.ttf", 16)
    status_font = ImageFont.truetype(r"C:\Windows\Fonts\arial.ttf", 13)

    # Official GenHub gradient logo
    text = "GenHub"
    bbox = draw.textbbox((0, 0), text, font=logo_font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    tx = (width - tw) // 2
    ty = (height - th) // 2 - 55
    draw_gradient_text(img, (tx, ty), text, logo_font)

    # Subtitle
    sw = draw.textlength(subtitle_text, font=sub_font)
    sx = (width - sw) // 2
    sy = ty + th + 20
    draw.text((sx, sy), subtitle_text, font=sub_font, fill=TEXT2)

    if progress:
        bar_w = 360
        bar_h = 10
        bx = (width - bar_w) // 2
        by = sy + 68
        draw.rounded_rectangle([bx, by, bx + bar_w, by + bar_h], radius=bar_h//2, fill=BG2, outline=BORDER)
        fill_w = int(bar_w * 0.64)
        for x in range(fill_w):
            t = x / max(1, fill_w - 1)
            c = lerp_color(CYAN, PURPLE, t)
            draw.line([(bx + x, by + 1), (bx + x, by + bar_h - 1)], fill=c)
        if status_text:
            st_w = draw.textlength(status_text, font=status_font)
            stx = (width - st_w) // 2
            draw.text((stx, by + 22), status_text, font=status_font, fill=TEXT2)

    if done:
        badge_font = ImageFont.truetype(r"C:\Windows\Fonts\arialbd.ttf", 16)
        badge_text = "?"
        bw = draw.textlength(badge_text, font=badge_font)
        draw.text(((width - bw)//2, ty - 42), badge_text, font=badge_font, fill=CYAN)

    return img

def main():
    W, H = 740, 420
    welcome = make_bg(W, H, "AI CLI ����ͳһ���ù�����")
    welcome.save(os.path.join(OUTPUT_DIR, "brand-welcome-bg.bmp"), "BMP")
    print("  generated brand-welcome-bg.bmp")

    finish = make_bg(W, H, "AI CLI ����ͳһ���ù�����", progress=True, status_text="��װ��ɣ��������� GenHub��", done=True)
    finish.save(os.path.join(OUTPUT_DIR, "brand-finish-bg.bmp"), "BMP")
    print("  generated brand-finish-bg.bmp")

    limg = Image.new('RGB', (220, 60), BG)
    draw_gradient_text(limg, (10, 10), "GenHub", ImageFont.truetype(r"C:\Windows\Fonts\ariblk.ttf", 32))
    limg.save(os.path.join(OUTPUT_DIR, "brand-logo.bmp"), "BMP")
    print("  generated brand-logo.bmp")

if __name__ == "__main__":
    main()
