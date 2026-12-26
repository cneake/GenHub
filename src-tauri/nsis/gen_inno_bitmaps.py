#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""生成 GenHub Inno Setup 向导左侧深色品牌位图（192x320）。"""
import os

OUT = os.path.dirname(os.path.abspath(__file__))

try:
    from PIL import Image, ImageDraw, ImageFont
except ImportError:
    # 尝试使用隔离环境
    import subprocess, sys
    print("PIL not available in this interpreter; will retry with managed venv")
    raise

# 深色主题色（与 NSIS 主题一致）
APP_BG = (0x0A, 0x0C, 0x12)
SURFACE = (0x12, 0x16, 0x1E)
ACCENT = (0x3D, 0x7F, 0xD7)
CYAN = (0x2E, 0xC4, 0xB6)
YELLOW = (0xF2, 0xB8, 0x41)
TEXT_DIM = (0x8A, 0x94, 0xA6)

W, H = 192, 320


def load_font(size):
    candidates = [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/arial.ttf",
        "C:/Windows/Fonts/segoeui.ttf",
    ]
    for p in candidates:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                continue
    return ImageFont.load_default()


def make_wizard_image():
    img = Image.new("RGB", (W, H), APP_BG)
    px = img.load()
    # 垂直渐变 SURFACE(顶) -> APP_BG(底)
    top = SURFACE
    bot = APP_BG
    for y in range(H):
        t = y / (H - 1)
        r = int(top[0] + (bot[0] - top[0]) * t)
        g = int(top[1] + (bot[1] - top[1]) * t)
        b = int(top[2] + (bot[2] - top[2]) * t)
        for x in range(W):
            px[x, y] = (r, g, b)

    draw = ImageDraw.Draw(img, "RGBA")

    # 品牌 logo：优先用 Square310 真实 logo（带透明），否则画抽象环
    logo_src = os.path.join(
        os.path.dirname(OUT), "icons", "Square310x310Logo.png"
    )
    pasted = False
    if os.path.exists(logo_src):
        try:
            logo = Image.open(logo_src).convert("RGBA")
            # 居中偏上
            lw = int(W * 0.62)
            lh = lw
            logo = logo.resize((lw, lh), Image.LANCZOS)
            # 若 logo 无透明通道，用白色像素作为近似mask
            if logo.mode != "RGBA":
                logo = logo.convert("RGBA")
            lx = (W - lw) // 2
            ly = int(H * 0.16)
            img.paste(logo, (lx, ly), logo)
            pasted = True
        except Exception as e:
            print("logo paste failed:", e)

    if not pasted:
        # 抽象：青色圆环 + 黄橙弧
        cx, cy = W // 2, int(H * 0.34)
        r = int(W * 0.26)
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline=CYAN + (255,), width=6)
        draw.arc([cx - r, cy - r, cx + r, cy + r], 20, 200, fill=YELLOW + (255,), width=6)

    # 分隔细线
    line_y = int(H * 0.62)
    draw.line([(W * 0.18, line_y), (W * 0.82, line_y)], fill=ACCENT + (180,), width=2)

    # 文字标
    font_big = load_font(34)
    font_small = load_font(13)
    name = "GenHub"
    # 计算文字宽度（兼容旧 Pillow）
    try:
        bb = draw.textbbox((0, 0), name, font=font_big)
        tw = bb[2] - bb[0]
    except Exception:
        tw = int(len(name) * 20)
    tx = (W - tw) // 2
    ty = int(H * 0.66)
    draw.text((tx, ty), name, font=font_big, fill=(235, 240, 248, 255))

    sub = "AI 智能体工作台"
    try:
        bb = draw.textbbox((0, 0), sub, font=font_small)
        sw = bb[2] - bb[0]
    except Exception:
        sw = int(len(sub) * 12)
    sx = (W - sw) // 2
    sy = ty + 44
    draw.text((sx, sy), sub, font=font_small, fill=TEXT_DIM + (255,))

    ver = "v0.1.8"
    try:
        bb = draw.textbbox((0, 0), ver, font=font_small)
        vw = bb[2] - bb[0]
    except Exception:
        vw = int(len(ver) * 12)
    vx = (W - vw) // 2
    vy = H - 34
    draw.text((vx, vy), ver, font=font_small, fill=TEXT_DIM + (200,))

    out_path = os.path.join(OUT, "wizard-image.bmp")
    img.save(out_path, "BMP")
    print("wrote", out_path)


if __name__ == "__main__":
    make_wizard_image()
