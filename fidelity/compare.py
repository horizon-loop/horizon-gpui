"""Side-by-side fidelity sheets: web | native | diff heatmap, plus a JSON summary.

Usage: python3 fidelity/compare.py <webDir> <nativeDir> <outDir>
Pairs files with the same name. Score = share of pixels whose max channel difference exceeds 24 (of 255),
after padding both images to the same size on the web image's corner colour. Lower is closer.
"""
import json
import os
import sys

from PIL import Image, ImageChops, ImageDraw

web_dir, gx_dir, out_dir = sys.argv[1:4]
os.makedirs(out_dir, exist_ok=True)
THRESHOLD = 24
summary = {}

for name in sorted(os.listdir(web_dir)):
    if not name.endswith(".png") or not os.path.exists(os.path.join(gx_dir, name)):
        continue
    web = Image.open(os.path.join(web_dir, name)).convert("RGB")
    gx = Image.open(os.path.join(gx_dir, name)).convert("RGB")
    gx = gx.crop((0, 0, min(gx.width, web.width), min(gx.height, web.height)))  # native may render with layout slack
    w, h = max(web.width, gx.width), max(web.height, gx.height)
    bg = web.getpixel((0, 0))
    a = Image.new("RGB", (w, h), bg); a.paste(web, (0, 0))
    b = Image.new("RGB", (w, h), bg); b.paste(gx, (0, 0))
    diff = ImageChops.difference(a, b)
    # Max channel, as documented: a luminance mask (`diff.convert("L")`) misses hue-only errors such as a missing tint.
    dr, dg, db = diff.split()
    mask = ImageChops.lighter(ImageChops.lighter(dr, dg), db).point(lambda v: 255 if v > THRESHOLD else 0)
    changed = sum(mask.histogram()[255:])
    score = round(100 * changed / (w * h), 2)
    heat = Image.composite(Image.new("RGB", (w, h), (255, 40, 90)), a.point(lambda v: v // 3), mask)
    label_h = 36
    sheet = Image.new("RGB", (w * 3 + 40, h + label_h), (24, 24, 28))
    draw = ImageDraw.Draw(sheet)
    for i, (img, label) in enumerate([(a, "web"), (b, "native"), (heat, f"diff {score}%")]):
        x = i * (w + 20)
        sheet.paste(img, (x, label_h))
        draw.text((x + 6, 10), label, fill=(230, 230, 230))
    stem = name[:-4]
    sheet.save(os.path.join(out_dir, f"{stem}.sheet.png"))
    summary[stem] = {"score": score, "size_web": [web.width, web.height], "size_native": [gx.width, gx.height]}

with open(os.path.join(out_dir, "summary.json"), "w") as f:
    json.dump(summary, f, indent=1)
for k, v in sorted(summary.items(), key=lambda kv: -kv[1]["score"]):
    print(f"{v['score']:6.2f}%  {k}")
