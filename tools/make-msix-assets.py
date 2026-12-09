"""Builds the MSIX logo set (packaging/msix/Assets) from rendered icon PNGs.

Render first (sizes up to 32 px come from the simplified drawing):
    pnpm tauri icon design/icon/master.svg -o <render>/big  -p 36 -p 40 ... -p 1240
    pnpm tauri icon design/icon/small.svg  -o <render>/small -p 16 -p 20 -p 24 -p 30 -p 32
then run:
    python tools/make-msix-assets.py <render> packaging/msix/Assets
"""

import sys
from pathlib import Path

from PIL import Image

TILE = (0x1A, 0x3A, 0x6B, 255)  # the navy of the icon tile
SCALES = {100: 1.0, 125: 1.25, 150: 1.5, 200: 2.0, 400: 4.0}


def icon(render: Path, size: int) -> Image.Image:
    folder = "small" if size <= 32 else "big"
    f = render / folder / f"{size}x{size}.png"
    if not f.exists():
        raise SystemExit(f"missing render: {f}")
    return Image.open(f).convert("RGBA")


def square(render: Path, out: Path, name: str, base: int) -> None:
    for scale, k in SCALES.items():
        s = int(base * k + 0.5)
        icon(render, s).save(out / f"{name}.scale-{scale}.png")


def wide(render: Path, out: Path, name: str, w: int, h: int, glyph: float) -> None:
    """Navy canvas with the icon centred (wide tile and splash screen)."""
    for scale, k in SCALES.items():
        W, H = int(w * k + 0.5), int(h * k + 0.5)
        canvas = Image.new("RGBA", (W, H), TILE)
        g = int(H * glyph + 0.5)
        img = icon(render, g)
        canvas.alpha_composite(img, ((W - g) // 2, (H - g) // 2))
        canvas.save(out / f"{name}.scale-{scale}.png")


def main() -> None:
    render, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    square(render, out, "Square44x44Logo", 44)
    square(render, out, "Square150x150Logo", 150)
    square(render, out, "Square310x310Logo", 310)
    square(render, out, "StoreLogo", 50)
    # Small taskbar / Start icons at their exact pixel size, plated and unplated.
    for t in (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 96, 256):
        img = icon(render, t)
        img.save(out / f"Square44x44Logo.targetsize-{t}.png")
        img.save(out / f"Square44x44Logo.targetsize-{t}_altform-unplated.png")
        img.save(out / f"Square44x44Logo.targetsize-{t}_altform-lightunplated.png")
    wide(render, out, "Wide310x150Logo", 310, 150, 0.8)
    wide(render, out, "SplashScreen", 620, 300, 0.5)
    print(f"{len(list(out.glob('*.png')))} files in {out}")


if __name__ == "__main__":
    main()
