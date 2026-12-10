"""Store listing images (tiles, box art, poster art, super hero art) from rendered icon PNGs.

Render first:
    pnpm tauri icon design/icon/master.svg -o <render> -p 71 -p 150 -p 300 -p 400 -p 560 -p 600 -p 800 -p 1120 -p 1200
then run:
    python tools/make-listing-images.py <render> design/store-assets/store-listing-images
"""

import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

TOP = (11, 30, 60)
BOTTOM = (20, 46, 88)
TRACE = (28, 56, 98)
PAD = (38, 72, 120)


def icon(render: Path, size: int) -> Image.Image:
    return Image.open(render / f"{size}x{size}.png").convert("RGBA")


def background(w: int, h: int, seed: int) -> Image.Image:
    """Navy gradient with faint circuit traces, drawn at 2x and reduced for smooth lines."""
    W, H = w * 2, h * 2
    grad = Image.new("RGB", (1, H))
    for y in range(H):
        t = y / max(H - 1, 1)
        grad.putpixel((0, y), tuple(int(TOP[i] + (BOTTOM[i] - TOP[i]) * t) for i in range(3)))
    img = grad.resize((W, H)).convert("RGBA")
    d = ImageDraw.Draw(img)
    rnd = random.Random(seed)
    unit = max(W, H) // 24
    lw = max(2, unit // 10)
    for _ in range(26):
        x = rnd.randrange(0, W // unit) * unit
        y = rnd.randrange(0, H // unit) * unit
        pts = [(x, y)]
        for _ in range(rnd.randint(2, 4)):
            dx, dy = rnd.choice([(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (1, -1)])
            n = rnd.randint(1, 4) * unit
            x, y = x + dx * n, y + dy * n
            pts.append((x, y))
        d.line(pts, fill=TRACE, width=lw, joint="curve")
        r = lw * 2
        for px, py in (pts[0], pts[-1]):
            d.ellipse((px - r, py - r, px + r, py + r), outline=PAD, width=lw)
    return img.resize((w, h), Image.LANCZOS)


def centred(render: Path, w: int, h: int, glyph: int, seed: int) -> Image.Image:
    img = background(w, h, seed)
    g = icon(render, glyph)
    # Soft shadow so the navy tile stands off the navy background.
    sh = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    a = g.split()[3].point(lambda v: v * 0.55)
    shadow = Image.new("RGBA", g.size, (0, 0, 0, 255))
    shadow.putalpha(a)
    x, y = (w - glyph) // 2, (h - glyph) // 2
    sh.alpha_composite(shadow, (x, y + glyph // 40))
    img.alpha_composite(sh.filter(ImageFilter.GaussianBlur(glyph // 30)))
    img.alpha_composite(g, (x, y))
    return img.convert("RGB")


def main() -> None:
    render, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for s in (300, 150, 71):
        icon(render, s).save(out / f"AppTile-{s}x{s}.png")
    jobs = [
        ("BoxArt-1080x1080", 1080, 1080, 600),
        ("BoxArt-2160x2160", 2160, 2160, 1200),
        ("PosterArt-720x1080", 720, 1080, 400),
        ("PosterArt-1440x2160", 1440, 2160, 800),
        ("SuperHero-1920x1080", 1920, 1080, 560),
        ("SuperHero-3840x2160", 3840, 2160, 1120),
    ]
    for name, w, h, g in jobs:
        centred(render, w, h, g, seed=7).save(out / f"{name}.png", optimize=True)
    for f in sorted(out.glob("*.png")):
        im = Image.open(f)
        print(f"{f.name}: {im.size[0]}x{im.size[1]}, {f.stat().st_size / 1024:.0f} KB")


if __name__ == "__main__":
    main()
