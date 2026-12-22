#!/usr/bin/env python3
"""Render a captured terminal output file to a PNG.

The text is whatever the program actually printed (ANSI colours included);
this script only draws the window around it.
"""
import argparse
import re

from PIL import Image, ImageDraw, ImageFont

FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
FONT_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"

BG = (24, 26, 32)
BAR = (38, 42, 51)
FG = (222, 226, 232)
PALETTE = {
    "31": (240, 113, 120),   # red
    "32": (126, 209, 138),   # green
    "33": (240, 198, 116),   # yellow
    "36": (124, 196, 226),   # cyan
    "1;36": (140, 210, 240),
    "2": (146, 154, 168),    # dim
    "1": (255, 255, 255),
}

SGR = re.compile(r"\x1b\[([0-9;]*)m")


def parse(line):
    """Split a line into (text, colour-key) runs."""
    runs, pos, key = [], 0, None
    for m in SGR.finditer(line):
        if m.start() > pos:
            runs.append((line[pos:m.start()], key))
        code = m.group(1) or "0"
        key = None if code == "0" else code
        pos = m.end()
    if pos < len(line):
        runs.append((line[pos:], key))
    return runs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--input", required=True)
    ap.add_argument("--output", required=True)
    ap.add_argument("--title", default="miyar")
    ap.add_argument("--cmd", default=None, help="command line to show above the output")
    ap.add_argument("--size", type=int, default=15)
    args = ap.parse_args()

    text = open(args.input, encoding="utf-8").read().rstrip("\n").split("\n")
    if args.cmd:
        text = ["\x1b[2m$ \x1b[0m" + args.cmd, ""] + text

    font = ImageFont.truetype(FONT, args.size)
    bold = ImageFont.truetype(FONT_BOLD, args.size)
    char_w = font.getbbox("M")[2]
    line_h = int(args.size * 1.55)
    pad = 26
    bar_h = 40
    cols = max(len(SGR.sub("", l)) for l in text)
    width = pad * 2 + cols * char_w + 10
    height = bar_h + pad * 2 + len(text) * line_h

    img = Image.new("RGB", (width, height), BG)
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, width, bar_h], fill=BAR)
    for i, colour in enumerate([(255, 95, 86), (255, 189, 46), (39, 201, 63)]):
        cx = 20 + i * 20
        d.ellipse([cx - 6, bar_h // 2 - 6, cx + 6, bar_h // 2 + 6], fill=colour)
    d.text((width / 2, bar_h / 2), args.title, font=bold, fill=(200, 206, 216), anchor="mm")

    y = bar_h + pad
    for line in text:
        x = pad
        for chunk, key in parse(line):
            if not chunk:
                continue
            colour = PALETTE.get(key, FG)
            use = bold if key in ("1", "1;36") else font
            d.text((x, y), chunk, font=use, fill=colour)
            x += len(chunk) * char_w
        y += line_h
    img.save(args.output)
    print("wrote", args.output, img.size)


if __name__ == "__main__":
    main()
