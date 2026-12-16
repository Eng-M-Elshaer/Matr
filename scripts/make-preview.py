"""Generate the README illustration using Matr's actual rain animation.

Optional dependencies: Pillow and NumPy. Run from any directory.
"""
from pathlib import Path
import random
import struct
import zlib

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
W, H = 1440, 810
rng = random.Random(28)

# An original illustrated wallpaper for the preview.
y, x = np.mgrid[0:H, 0:W]
top = np.array([17, 30, 51])
horizon = np.array([100, 139, 157])
bottom = np.array([13, 32, 48])
t = np.minimum(y / 460, 1)[..., None]
sky = top * (1 - t) + horizon * t
t = np.clip((y - 460) / 350, 0, 1)[..., None]
sky = sky * (1 - t) + bottom * t
glow = np.exp(-((x - 970) / 390) ** 2 - ((y - 305) / 125) ** 2)[..., None]
sky += glow * np.array([30, 24, 12])
im = Image.fromarray(np.uint8(np.clip(sky, 0, 255)), "RGB").convert("RGBA")

def ridge(base, amplitude, color, seed):
    local = random.Random(seed)
    points = []
    for step, strength in [(300, 1), (130, .48), (55, .23), (22, .1)]:
        xx = np.arange(-step, W + 2 * step, step)
        yy = [local.uniform(-1, 1) * amplitude * strength for _ in xx]
        points.append((xx, yy))
    line = [(i, int(base + sum(np.interp(i, xx, yy) for xx, yy in points)))
            for i in range(0, W + 1, 4)]
    layer = Image.new("RGBA", (W, H))
    ImageDraw.Draw(layer).polygon(line + [(W, H), (0, H)], fill=color)
    im.alpha_composite(layer)
    return line

ridge(390, 85, (70, 100, 123, 255), 10)
ridge(435, 75, (48, 78, 101, 255), 18)
ridge(485, 64, (29, 58, 78, 255), 25)

# A still lake and fine horizontal reflections.
draw = ImageDraw.Draw(im)
for row in range(510, H):
    t = (row - 510) / (H - 510)
    draw.line((0, row, W, row), fill=(int(32 - 18*t), int(65 - 32*t), int(84 - 35*t), 255))
water = Image.new("RGBA", (W, H))
wd = ImageDraw.Draw(water)
for _ in range(3600):
    yy = rng.randrange(515, H)
    xx = rng.randrange(W)
    length = rng.randrange(3, 42) * (0.4 + (yy - 510) / 300)
    alpha = rng.randrange(8, 43)
    wd.line((xx, yy, xx + length, yy), fill=(125, 164, 179, alpha), width=1)
im.alpha_composite(water)

# Forested banks frame the lake.
forest = Image.new("RGBA", (W, H))
fd = ImageDraw.Draw(forest)
for side in (0, 1):
    bank = [(0, 442), (90, 457), (180, 489), (280, 514), (390, 533),
            (485, 542), (380, 551), (190, 583), (0, 623)]
    if side:
        bank = [(W - xx, yy + 18) for xx, yy in bank]
    fd.polygon(bank, fill=(18, 42, 52, 255))
    for _ in range(290):
        xx = rng.randrange(0, 470)
        yy = 451 + xx * .20 + rng.uniform(-8, 18) + (18 if side else 0)
        height = rng.uniform(12, 55) * (1 - xx / 750)
        if side:
            xx = W - xx
        shade = rng.randrange(0, 12)
        color = (15 + shade, 35 + shade, 44 + shade, 255)
        fd.polygon([(xx, yy-height), (xx-height*.21, yy), (xx+height*.21, yy)], fill=color)
im.alpha_composite(forest)

# Composite one real animation frame using the same tint as the application.
data = (ROOT / "assets/realistic-mask.matr").read_bytes()
magic, width, height, _, _ = struct.unpack_from("<4sIIII", data)
assert magic == b"MATR"
pos = 20
for _ in range(37):
    size, = struct.unpack_from("<I", data, pos)
    pos += 4
    frame = data[pos:pos+size]
    pos += size
mask = Image.frombytes("L", (width, height), zlib.decompress(frame)).resize((W, H), Image.Resampling.LANCZOS)
rain = Image.new("RGBA", (W, H), (215, 232, 245, 0))
rain.putalpha(mask)
im.alpha_composite(rain)
out = ROOT / "docs/images/matr-preview.png"
out.parent.mkdir(parents=True, exist_ok=True)
im.convert("RGB").save(out, optimize=True)
print(out)
