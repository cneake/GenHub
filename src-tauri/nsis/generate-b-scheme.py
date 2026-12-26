#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Generate GenHub installer assets for B scheme (dark single-column).
Pages: License -> Welcome -> Confirm -> Install
Outputs:
  - brand-background.bmp      680x480  welcome page background
  - license-background.bmp    680x480  license page background
  - confirm-background.bmp    680x480  confirm page background
  - install-button.bmp        140x40   install (cyan->purple)
  - next-button.bmp           140x40   next (cyan->purple)
  - cancel-button.bmp         140x40   cancel (dark gray)
  - back-button.bmp           140x40   back (dark gray, brighter)
  - agree-enabled.bmp         140x40   agree & continue (cyan->purple)
  - agree-disabled.bmp        140x40   agree & continue (gray, disabled)
"""
import os
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUTPUT_DIR = HERE
LOGO_PATH = os.path.join(HERE, '..', 'icons', 'Square310x310Logo.png')

BG = (10, 12, 18)
PANEL_BG = (18, 22, 30)
# 品牌青绿系（稳重、与深色界面协调）
BRAND_CYAN = (36, 180, 200)
BRAND_CYAN_LIGHT = (48, 210, 230)
BRAND_YELLOW = (255, 185, 50)
WHITE = (255, 255, 255)
TEXT_DIM = (140, 155, 180)
BORDER = (50, 60, 75)
PANEL_BORDER = (70, 85, 105)


def load_font(pt, bold=False, chinese=False):
    if chinese:
        name = "C:/Windows/Fonts/AdobeHeitiStd-Regular.otf"
        if not os.path.exists(name):
            name = "C:/Windows/Fonts/HYZhongHeiTi-197.ttf"
    else:
        name = "C:/Windows/Fonts/arialbd.ttf" if bold else "C:/Windows/Fonts/arial.ttf"
    try:
        return ImageFont.truetype(name, pt)
    except Exception:
        return ImageFont.load_default()


def load_logo(size):
    img = Image.open(LOGO_PATH).convert("RGBA")
    return img.resize((size, size), Image.LANCZOS)


def gradient(draw, x1, y1, x2, y2, c1, c2):
    for y in range(y1, y2):
        t = (y - y1) / max(1, y2 - y1)
        draw.line([(x1, y), (x2, y)], fill=tuple(int(c1[i] + (c2[i] - c1[i]) * t) for i in range(3)))


def hex_gradient(c1, c2, t):
    return tuple(int(c1[i] + (c2[i] - c1[i]) * t) for i in range(3))


def draw_top_bar(draw, W):
    bar_h = 4
    # 顶部装饰条：品牌青绿色系单方向渐变，稳重不跳
    for x in range(W):
        t = x / W
        c = hex_gradient(BRAND_CYAN, BRAND_CYAN_LIGHT, t)
        draw.line([(x, 0), (x, bar_h)], fill=c)


def _center(draw, text, font, y, W):
    tw = draw.textbbox((0, 0), text, font=font)[2]
    draw.text(((W - tw) // 2, y), text, font=font, fill=WHITE)


def make_background():
    """Welcome page background."""
    W, H = 680, 480
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)
    draw_top_bar(draw, W)

    logo = load_logo(44)
    lx, ly = 28, 24
    img.paste(logo, (lx, ly), logo)
    draw.text((lx + 52, ly + 2), "GenHub", font=load_font(18, bold=True), fill=WHITE)
    draw.text((lx + 52, ly + 26), "智能体平台", font=load_font(10, chinese=True), fill=TEXT_DIM)

    big = load_font(22, bold=True, chinese=True)
    _center(draw, "欢迎使用 GenHub 安装程序", big, 110, W)

    sub = load_font(11, chinese=True)
    for i, line in enumerate(["本向导将引导您完成 GenHub 的安装。", "建议关闭其他应用程序后再继续。"]):
        _center(draw, line, sub, 155 + i * 22, W)

    draw.text((50, 238), "安装位置", font=load_font(10, chinese=True), fill=TEXT_DIM)
    draw.rounded_rectangle([50, 260, 630, 300], radius=6, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((64, 270), "C:\\Program Files\\GenHub", font=load_font(10), fill=TEXT_DIM)
    draw.rounded_rectangle([540, 260, 625, 300], radius=6, fill=(35, 42, 55), outline=PANEL_BORDER, width=1)
    tw = draw.textbbox((0, 0), "浏览", font=load_font(10, chinese=True))[2]
    draw.text((540 + (85 - tw) // 2, 270), "浏览", font=load_font(10, chinese=True), fill=WHITE)

    draw.text((50, H - 28), "GenHub 安装程序 v0.1.8", font=load_font(9, chinese=True), fill=TEXT_DIM)
    img.save(os.path.join(OUTPUT_DIR, "brand-background.bmp"), "BMP")
    print("  brand-background.bmp")


def make_license_background():
    W, H = 680, 480
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)
    draw_top_bar(draw, W)
    logo = load_logo(40)
    img.paste(logo, (28, 22), logo)
    draw.text((78, 26), "GenHub", font=load_font(17, bold=True), fill=WHITE)
    big = load_font(20, bold=True, chinese=True)
    draw.text((28, 78), "许可协议", font=big, fill=WHITE)
    sub = load_font(10, chinese=True)
    draw.text((28, 112), "请阅读以下许可条款，勾选同意后方可继续安装。", font=sub, fill=TEXT_DIM)
    draw.rounded_rectangle([28, 140, 652, 392], radius=8, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((50, H - 28), "GenHub 安装程序 v0.1.8", font=load_font(9, chinese=True), fill=TEXT_DIM)
    img.save(os.path.join(OUTPUT_DIR, "license-background.bmp"), "BMP")
    print("  license-background.bmp")


def make_confirm_background():
    W, H = 680, 480
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)
    draw_top_bar(draw, W)
    logo = load_logo(40)
    img.paste(logo, (28, 22), logo)
    draw.text((78, 26), "GenHub", font=load_font(17, bold=True), fill=WHITE)
    big = load_font(20, bold=True, chinese=True)
    draw.text((28, 78), "确认安装", font=big, fill=WHITE)
    sub = load_font(10, chinese=True)
    draw.text((28, 112), "请确认以下安装信息，点击「安装」开始安装。", font=sub, fill=TEXT_DIM)

    label = load_font(10, chinese=True)
    draw.text((28, 170), "安装位置", font=label, fill=TEXT_DIM)
    draw.rounded_rectangle([28, 192, 652, 232], radius=6, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((42, 202), "C:\\Program Files\\GenHub", font=load_font(10), fill=TEXT_DIM)

    draw.text((28, 262), "所需空间", font=label, fill=TEXT_DIM)
    draw.rounded_rectangle([28, 284, 652, 324], radius=6, fill=PANEL_BG, outline=BORDER, width=1)

    draw.text((28, H - 28), "GenHub 安装程序 v0.1.8", font=load_font(9, chinese=True), fill=TEXT_DIM)
    img.save(os.path.join(OUTPUT_DIR, "confirm-background.bmp"), "BMP")
    print("  confirm-background.bmp")


def make_uninstall_background():
    W, H = 680, 480
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)
    draw_top_bar(draw, W)
    logo = load_logo(40)
    img.paste(logo, (28, 22), logo)
    draw.text((78, 26), "GenHub", font=load_font(17, bold=True), fill=WHITE)
    big = load_font(20, bold=True, chinese=True)
    draw.text((28, 78), "卸载 GenHub", font=big, fill=WHITE)
    sub = load_font(10, chinese=True)
    draw.text((28, 112), "您正在卸载 GenHub，点击「卸载」开始。卸载后可随时重新安装。", font=sub, fill=TEXT_DIM)

    label = load_font(10, chinese=True)
    draw.text((28, 170), "安装位置", font=label, fill=TEXT_DIM)
    draw.rounded_rectangle([28, 192, 652, 232], radius=6, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((42, 202), "C:\\Program Files\\GenHub", font=load_font(10), fill=TEXT_DIM)

    draw.text((28, 262), "同时删除用户数据和配置文件", font=label, fill=TEXT_DIM)
    draw.rounded_rectangle([28, 284, 652, 324], radius=6, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((46, 296), "（聊天记录、AI 历史、登录缓存等，删除后不可恢复）", font=load_font(9, chinese=True), fill=TEXT_DIM)

    draw.text((28, H - 28), "GenHub 安装程序 v0.1.8", font=load_font(9, chinese=True), fill=TEXT_DIM)
    img.save(os.path.join(OUTPUT_DIR, "uninstall-background.bmp"), "BMP")
    print("  uninstall-background.bmp")


def make_progress_background():
    W, H = 680, 480
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)
    draw_top_bar(draw, W)
    logo = load_logo(40)
    img.paste(logo, (28, 22), logo)
    draw.text((78, 26), "GenHub", font=load_font(17, bold=True), fill=WHITE)
    big = load_font(20, bold=True, chinese=True)
    draw.text((28, 78), "正在卸载 GenHub", font=big, fill=WHITE)
    draw.text((28, 112), "请稍候，正在清理程序文件与配置……", font=load_font(10, chinese=True), fill=TEXT_DIM)
    # progress bar track placeholder
    draw.rounded_rectangle([28, 250, 652, 278], radius=6, fill=PANEL_BG, outline=BORDER, width=1)
    draw.text((28, H - 28), "GenHub 安装程序 v0.1.8", font=load_font(9, chinese=True), fill=TEXT_DIM)
    img.save(os.path.join(OUTPUT_DIR, "progress-background.bmp"), "BMP")
    print("  progress-background.bmp")


def make_brand_logo():
    """Brand logo overlay (220x60) used by BScheme welcome/confirm pages.

    Must match the page background so the opaque BMP blends seamlessly.
    """
    W, H = 220, 60
    img = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(img)

    # Real logo icon, sized to fit the short banner
    logo = load_logo(46)
    logo_y = (H - 46) // 2
    img.paste(logo, (30, logo_y), logo)

    # Wordmark next to the icon
    font = load_font(30, bold=True, chinese=False)
    text = "GenHub"
    bbox = draw.textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    text_x = 30 + 46 + 10
    text_y = (H - th) // 2 - 2
    draw.text((text_x, text_y), text, font=font, fill=WHITE)

    img.save(os.path.join(OUTPUT_DIR, "brand-logo.bmp"), "BMP")
    print("  brand-logo.bmp")


def make_button(name, width, height, bg_top, bg_bot, text, text_color=WHITE, border_color=None):
    img = Image.new("RGB", (width, height), bg_top)
    draw = ImageDraw.Draw(img)
    gradient(draw, 0, 0, width, height, bg_top, bg_bot)
    if border_color:
        draw.rounded_rectangle([0, 0, width - 1, height - 1], radius=6, outline=border_color, width=1)
    font = load_font(12, bold=True, chinese=True)
    bbox = draw.textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    draw.text(((width - tw) // 2, (height - th) // 2 - 1), text, font=font, fill=text_color)
    img.save(os.path.join(OUTPUT_DIR, name), "BMP")
    print(f"  {name}")


if __name__ == "__main__":
    print("Generating B-scheme installer assets...")
    make_background()
    make_license_background()
    make_confirm_background()
    brand_teal_top = (28, 165, 185)
    brand_teal_bot = (36, 199, 218)
    make_button("install-button.bmp", 140, 40, brand_teal_top, brand_teal_bot, "安装")
    make_button("next-button.bmp", 140, 40, brand_teal_top, brand_teal_bot, "下一步")
    make_button("cancel-button.bmp", 140, 40, (45, 50, 60), (30, 34, 42), "取消", border_color=(70, 80, 95))
    make_button("back-button.bmp", 140, 40, (45, 50, 60), (38, 44, 54), "上一步", border_color=(80, 92, 110))
    make_button("agree-enabled.bmp", 140, 40, brand_teal_top, brand_teal_bot, "同意并继续")
    make_button("agree-disabled.bmp", 140, 40, (45, 50, 60), (34, 38, 46), "同意并继续", border_color=(60, 68, 82))
    make_uninstall_background()
    make_progress_background()
    make_button("uninstall-button.bmp", 140, 40, (210, 70, 60), (150, 40, 50), "卸载", border_color=(230, 100, 90))
    make_button("finish-button.bmp", 140, 40, brand_teal_top, brand_teal_bot, "完成")
    make_brand_logo()
    print("Done.")
