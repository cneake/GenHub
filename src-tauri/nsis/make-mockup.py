"""GenHub NSIS installer look-and-feel mockup (compare two directions)."""
from PIL import Image, ImageDraw, ImageFont
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mockup-compare.png")

CYAN = (0, 212, 255)
PURPLE = (168, 85, 247)
WHITE = (255, 255, 255)
BLACK = (20, 24, 33)
GRAY = (120, 128, 140)


def lerp(a, b, t):
    return int(a + (b - a) * t)


def lerp_c(c1, c2, t):
    return (lerp(c1[0], c2[0], t), lerp(c1[1], c2[1], t), lerp(c1[2], c2[2], t))


def font(sz, bold=True):
    cands = ["C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/msyh.ttc",
             "C:/Windows/Fonts/simhei.ttf"] if bold else [
        "C:/Windows/Fonts/msyh.ttc", "C:/Windows/Fonts/simsun.ttc"]
    for f in cands:
        try:
            return ImageFont.truetype(f, sz)
        except Exception:
            continue
    return ImageFont.load_default()


def rounded_gradient(img, box, c1, c2, radius, vertical=False):
    x0, y0, x1, y1 = box
    w = x1 - x0
    h = y1 - y0
    grad = Image.new("RGB", (w, h))
    gd = ImageDraw.Draw(grad)
    if vertical:
        for y in range(h):
            gd.line([(0, y), (w, y)], fill=lerp_c(c1, c2, y / h))
    else:
        for x in range(w):
            gd.line([(x, 0), (x, h)], fill=lerp_c(c1, c2, x / w))
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    img.paste(grad, (x0, y0), mask)


def rounded_fill(img, box, color, radius, outline=None, width=1):
    ImageDraw.Draw(img).rounded_rectangle(box, radius=radius, fill=color,
                                          outline=outline, width=width)


def make_window(dark):
    W, H = 380, 470
    bg = (16, 18, 27) if dark else (255, 255, 255)
    img = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(img)
    oc = (60, 66, 84) if dark else (220, 224, 232)
    d.rounded_rectangle([2, 2, W - 3, H - 3], radius=14, outline=oc, width=1)
    # top accent bar
    rounded_gradient(img, (14, 14, W - 14, 22), CYAN, PURPLE, 4)
    # logo block
    rounded_gradient(img, (28, 34, 72, 78), CYAN, PURPLE, 12)
    gf = font(30, bold=True)
    d.text((40, 38), "G", font=gf, fill=WHITE)
    # brand text
    tf = font(22, bold=True)
    sf = font(12, bold=False)
    d.text((84, 38), "GenHub", font=tf, fill=(WHITE if dark else BLACK))
    d.text((85, 64), "智能体平台", font=sf,
           fill=(GRAY if dark else (130, 138, 150)))
    # heading
    hf = font(18, bold=True)
    sub = (WHITE if dark else BLACK)
    d.text((28, 98), "欢迎使用 GenHub 安装程序", font=hf, fill=sub)
    bf = font(12, bold=False)
    dim = (GRAY if dark else (110, 118, 130))
    d.text((28, 128), "本向导将引导您完成 GenHub 的安装。", font=bf, fill=dim)
    d.text((28, 150), "建议关闭其他应用程序后再继续。", font=bf, fill=dim)
    # install path card
    card_y = 190
    card_c = (30, 34, 46) if dark else (244, 247, 252)
    rounded_fill(img, (28, card_y, W - 28, card_y + 58), card_c, 8,
                 outline=(50, 56, 72) if dark else (225, 229, 237))
    lf = font(11, bold=False)
    d.text((44, card_y + 12), "安装位置", font=lf,
           fill=(GRAY if dark else (120, 128, 140)))
    mf = font(12, bold=True)
    d.text((44, card_y + 32), "C:\\Program Files\\GenHub", font=mf,
           fill=(WHITE if dark else BLACK))
    rounded_fill(img, (W - 120, card_y + 18, W - 44, card_y + 40),
                 (40, 44, 56) if dark else (230, 234, 240), 6,
                 outline=(60, 66, 84) if dark else (210, 215, 224))
    d.text((W - 104, card_y + 22), "浏览", font=lf,
           fill=(WHITE if dark else (80, 86, 98)))
    # install button
    rounded_gradient(img, (200, 392, W - 28, 432), CYAN, PURPLE, 8)
    ibf = font(15, bold=True)
    tw = d.textlength("安装", font=ibf)
    d.text(((200 + W - 28) // 2 - tw / 2, 402), "安装", font=ibf, fill=WHITE)
    # cancel button
    rounded_fill(img, (28, 392, 150, 432),
                 (40, 44, 56) if dark else (235, 238, 244), 8,
                 outline=(60, 66, 84) if dark else (215, 220, 228))
    cbf = font(15, bold=True)
    tw2 = d.textlength("取消", font=cbf)
    d.text(((28 + 150) // 2 - tw2 / 2, 402), "取消", font=cbf,
           fill=(WHITE if dark else (70, 76, 88)))
    # footer
    d.text((28, 444), "GenHub 安装程序  v0.1.8", font=font(10, bold=False),
           fill=(GRAY if dark else (150, 156, 166)))
    return img


light = make_window(False)
dark = make_window(True)
CW = 380
CH = 470
canvas = Image.new("RGB", (CW * 2 + 60, CH + 50), (245, 247, 250))
cd = ImageDraw.Draw(canvas)
cd.text((20, 14), "方案 A · 浅色现代 (低风险，可立即构建)", font=font(14, bold=True), fill=(30, 34, 44))
cd.text((CW + 40, 14), "方案 B · 深色科技 (需自定义模板)", font=font(14, bold=True), fill=(30, 34, 44))
canvas.paste(light, (20, 40))
canvas.paste(dark, (CW + 40, 40))
canvas.save(OUT)
print("saved", OUT)
