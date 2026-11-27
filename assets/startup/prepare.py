#!/usr/bin/env python3
"""Prepare equal-sized startup portraits from the supplied PNG expressions."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT / "rendered"
COLS, ROWS = 54, 17
DOTS = ((1, 2, 4, 64), (8, 16, 32, 128))
THRESHOLDS = ((34, 94), (122, 54), (47, 108), (139, 75))
ASCII = " .,:;irsXA253hMHGS#9B&@"


def magick(*args):
    return subprocess.check_output(["magick", *map(str, args)])


def levels(png, width, height):
    data = magick(png, "-colorspace", "gray", "-resize", f"{width}x{height}!",
                  "-depth", 8, "graya:-")
    return [(gray, alpha) for gray, alpha in zip(data[::2], data[1::2])]


def text(png, braille, cols=COLS, rows=ROWS):
    if braille:
        width = cols * 2
        pixels = levels(png, width, rows * 4)
        def cell(x, y):
            dots = 0
            for dy, thresholds in enumerate(THRESHOLDS):
                for dx, threshold in enumerate(thresholds):
                    gray, alpha = pixels[(y * 4 + dy) * width + x * 2 + dx]
                    if alpha >= 82 and 255 - int((255 - gray) * 0.68) >= threshold + 52:
                        dots |= DOTS[dx][dy]
            return chr(0x2800 + dots)

        return ["".join(cell(x, y) for x in range(cols)) for y in range(rows)]
    pixels = levels(png, cols, rows)
    return [
        "".join(ASCII[0 if alpha < 70 else max(1, (level * alpha * (len(ASCII) - 1)) // 65025)]
                for level, alpha in pixels[y * cols:(y + 1) * cols])
        for y in range(rows)
    ]


def stale(target, *sources):
    return not target.exists() or any(
        source.stat().st_mtime_ns > target.stat().st_mtime_ns for source in sources
    )


def prepare_portrait(source, output):
    bounds = magick(source, "-alpha", "extract", "-threshold", "35%",
                    "-format", "%@", "info:").decode()
    # Keep the desk-footing and dimensions consistent across the five portraits.
    with tempfile.NamedTemporaryFile(dir=OUTPUT, suffix=".png") as temporary:
        magick(source, "-crop", bounds, "+repage", "-resize", "360x224",
               "-background", "none", "-gravity", "south", "-extent", "384x240",
               "+dither", "-colors", 192, "-strip", "-define", "png:compression-level=9",
               f"PNG8:{temporary.name}")
        output.write_bytes(Path(temporary.name).read_bytes())


OUTPUT.mkdir(exist_ok=True)
script = Path(__file__)
sources = [("agnes", "agnes.png")] + [(f"agnes-{i}", f"spotty_{i}.png") for i in range(1, 5)]
for name, image in sources:
    source = ROOT / image
    png = OUTPUT / f"{name}.png"
    if stale(png, source, script):
        prepare_portrait(source, png)
    for mode in ("ascii", "braille"):
        output = OUTPUT / f"{name}.{mode}"
        if stale(output, png, script):
            output.write_text("\n".join(text(png, mode == "braille")) + "\n", encoding="utf-8")
