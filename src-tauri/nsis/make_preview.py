#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""合成 B 方案三页完整预览图（含按钮），用于在构建 EXE 前验收外观。
许可协议页 / 欢迎页 / 确认页，按钮坐标与 NSI 脚本完全一致。"""
import os
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))


def load_font(pt, chinese=True):
    name = "C:/Windows/Fonts/AdobeHeitiStd-Regular.otf"
    if not os.path.exists(name):
        name = "C:/Windows/Fonts/HYZhongHeiTi-197.ttf"
    try:
        return ImageFont.truetype(name, pt)
    except Exception:
        return ImageFont.load_default()


def composite(bg_name, buttons, out_name, draw_checkbox=False, size_text=None, note_text=None,
              checkbox_rect=None, checkbox_text=None, progress=None, status_text=None, status_xy=None):
    bg = Image.open(os.path.join(HERE, bg_name)).convert("RGB")
    for bmp, x, y in buttons:
        b = Image.open(os.path.join(HERE, bmp)).convert("RGB")
        bg.paste(b, (x, y))
    d = ImageDraw.Draw(bg)
    if draw_checkbox:
        d.rectangle([50, 408, 68, 426], outline=(130, 145, 170), width=1)
        d.text((76, 409), "我已阅读并同意上述许可条款",
               font=load_font(11), fill=(224, 230, 240))
    if checkbox_rect:
        d.rectangle(checkbox_rect, outline=(130, 145, 170), width=1)
        d.text((checkbox_rect[0] + 26, checkbox_rect[1] + 2), checkbox_text,
               font=load_font(9), fill=(224, 230, 240))
    if size_text:
        d.text((42, 294), size_text, font=load_font(10), fill=(224, 230, 240))
    if note_text:
        d.text((42, 332), note_text, font=load_font(9), fill=(138, 148, 166))
    if progress is not None:
        # track at (28,251,624,24); draw filled portion
        x0, y0, w, h = 28, 251, 624, 24
        d.rounded_rectangle([x0, y0, x0 + w * progress, y0 + h], radius=6,
                            fill=(0, 180, 210), outline=(0, 180, 210), width=1)
    if status_text and status_xy:
        d.text(status_xy, status_text, font=load_font(10), fill=(224, 230, 240))
    out = os.path.join(HERE, out_name)
    bg.save(out, "PNG")
    print(f"  {out}")


if __name__ == "__main__":
    print("Generating B-scheme page previews...")
    # 许可协议页：取消(350,400) + 同意并继续(灰,未勾选)(510,400) + 勾选框
    composite("license-background.bmp",
              [("cancel-button.bmp", 350, 400), ("agree-disabled.bmp", 510, 400)],
              "preview-license.png", draw_checkbox=True)
    # 欢迎页：取消(350,400) + 下一步(510,400)
    composite("brand-background.bmp",
              [("cancel-button.bmp", 350, 400), ("next-button.bmp", 510, 400)],
              "preview-welcome.png")
    # 确认页：上一步(350,400) + 安装(510,400) + 真实占用
    release_dir = "D:/codexhubcn/cc-switch-clone/src-tauri/target/release"
    size_files = ["app.exe", "app_lib.dll", os.path.join("resources", "icon.ico")]
    total = 0
    for fn in size_files:
        fp = os.path.join(release_dir, fn)
        if os.path.exists(fp):
            total += os.path.getsize(fp)
    if total >= 1024 * 1024:
        size_text = f"约 {total // (1024 * 1024)} MB（不含运行时缓存）"
    elif total > 0:
        size_text = f"{total // 1024} KB（不含运行时缓存）"
    else:
        size_text = "约 -- MB（不含运行时缓存）"
    composite("confirm-background.bmp",
              [("back-button.bmp", 350, 400), ("install-button.bmp", 510, 400)],
              "preview-confirm.png", size_text=size_text,
              note_text="注：若系统尚未安装 WebView2 运行时，安装程序将自动为其安装（无需手动操作）。")
    # 卸载确认页：取消(350,400) + 卸载(510,400) + 删除用户数据勾选框
    composite("uninstall-background.bmp",
              [("cancel-button.bmp", 350, 400), ("uninstall-button.bmp", 510, 400)],
              "preview-uninstall-confirm.png",
              checkbox_rect=[46, 296, 64, 314],
              checkbox_text="同时删除用户数据和配置文件（聊天记录、AI 历史等，删除后不可恢复）")
    # 卸载进度页：进度条 45% + 状态 + 完成按钮(510,400)
    composite("progress-background.bmp",
              [("finish-button.bmp", 510, 400)],
              "preview-uninstall-progress.png",
              progress=0.45, status_text="正在删除程序文件…", status_xy=(42, 304))
    print("Done.")
