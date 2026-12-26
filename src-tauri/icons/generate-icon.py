"""
Generate GenHub brand multi-size icon (genhub-icon.ico).
Uses a rounded square with cyan-to-purple gradient + white 'G'.
Large sizes also include the 'GenHub' wordmark underneath.
Writes the .ico manually from PNG bytes to avoid Pillow's multi-size save bug.
"""
from PIL import Image, ImageDraw, ImageFont
import os
import struct

OUT_DIR = os.path.dirname(os.path.abspath(__file__))
OUT_ICO = os.path.join(OUT_DIR, "genhub-icon.ico")

BG_DEEP    = (5, 8, 15)
BRAND_CYAN = (0, 212, 255)
BRAND_PURPLE = (168, 85, 247)
WHITE = (255, 255, 255)
TEXT_DIM   = (139, 163, 199)


def lerp(a, b, t):
    return a + (b - a) * t


def lerp_color(c1, c2, t):
    return (
        int(lerp(c1[0], c2[0], t)),
        int(lerp(c1[1], c2[1], t)),
        int(lerp(c1[2], c2[2], t)),
    )


def hex_gradient(c1, c2, t):
    return lerp_color(c1, c2, max(0.0, min(1.0, t)))


def make_icon(size):
    img = Image.new("RGBA", (size, size), BG_DEEP + (255,))
    draw = ImageDraw.Draw(img)

    # Rounded gradient block (centered, 76% of canvas)
    margin = int(size * 0.12)
    box = [margin, margin, size - margin, size - margin]
    W = box[2] - box[0]
    H = box[3] - box[1]
    radius = max(4, int(size * 0.15))

    grad = Image.new("RGBA", (W, H))
    gd = ImageDraw.Draw(grad)
    for x in range(W):
        t = x / W
        c = hex_gradient(BRAND_CYAN, BRAND_PURPLE, t)
        gd.line([(x, 0), (x, H)], fill=c)

    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius=radius, fill=255)
    img.paste(grad, (box[0], box[1]), mask)

    # White "G" centered in block
    font_size = max(8, int(H * 0.50))
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/arialbd.ttf", font_size)
    except Exception:
        font = ImageFont.load_default()

    bbox = draw.textbbox((0, 0), "G", font=font)
    gw = bbox[2] - bbox[0]
    gh = bbox[3] - bbox[1]
    gx = box[0] + (W - gw) // 2
    gy = box[1] + (H - gh) // 2
    draw.text((gx, gy), "G", font=font, fill=WHITE)

    # For larger sizes add "GenHub" wordmark below
    if size >= 64:
        word_size = max(7, int(size * 0.11))
        try:
            wf = ImageFont.truetype("C:/Windows/Fonts/arialbd.ttf", word_size)
        except Exception:
            wf = ImageFont.load_default()
        bbox = draw.textbbox((0, 0), "GenHub", font=wf)
        ww = bbox[2] - bbox[0]
        wh = bbox[3] - bbox[1]
        wx = (size - ww) // 2 - bbox[0]
        wy = box[3] + max(2, int(size * 0.04))
        if wy + wh <= size - 1:
            draw.text((wx, wy), "GenHub", font=wf, fill=TEXT_DIM)

    return img


def build_ico(images):
    """Build a Windows .ico file from a list of (size, PIL RGBA Image)."""
    png_bytes = []
    for size, img in images:
        # Ensure image is exactly size x size
        if img.width != size or img.height != size:
            img = img.resize((size, size), Image.LANCZOS)
        # Convert to PNG bytes
        from io import BytesIO
        buf = BytesIO()
        img.save(buf, format="PNG")
        png_bytes.append(buf.getvalue())

    count = len(images)
    # ICONDIR: reserved, type(1=icon), count
    header = struct.pack("<HHH", 0, 1, count)

    # Each ICONDIRENTRY is 16 bytes
    offset = 6 + 16 * count
    entries = b""
    data = b""
    for i, (size, _) in enumerate(images):
        w = size if size < 256 else 0
        h = size if size < 256 else 0
        bts = png_bytes[i]
        # Color count 0, reserved 0, planes 1, bitcount 32
        entries += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(bts), offset)
        data += bts
        offset += len(bts)

    with open(OUT_ICO, "wb") as f:
        f.write(header + entries + data)


def main():
    sizes = [16, 24, 32, 48, 64, 96, 128, 256]
    images = []
    for s in sizes:
        img = make_icon(s)
        images.append((s, img))
        print(f"  generated {s}x{s}")

    build_ico(images)
    print(f"\n✓ wrote {OUT_ICO}")

    # Verify
    with open(OUT_ICO, "rb") as f:
        header = f.read(6)
        _, _, count = struct.unpack("<HHH", header)
        print(f"  contains {count} images")
        for i in range(count):
            f.seek(6 + i * 16)
            w, h = struct.unpack("<BB", f.read(2))
            f.seek(6 + i * 16 + 8)
            byte_count = struct.unpack("<I", f.read(4))[0]
            print(f"    entry {i}: {w if w else 256}x{h if h else 256}, {byte_count} bytes")


if __name__ == "__main__":
    main()
