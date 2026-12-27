# SPDX-License-Identifier: GPL-3.0-only
"""Assemble both guides only after checking the complete set of fresh screenshots."""
from pathlib import Path
import sys
from PIL import Image

PAGES = "written marked riffle glitter both three".split()
SCREENS = "play albums search lyrics themes drawer cassette book films pc".split()
GAP = 24


def read(path, size):
    if not path.is_file():
        sys.exit(f"guide: missing picture {path}")
    with Image.open(path) as im:
        if im.size != size:
            sys.exit(f"guide: {path} is {im.size}, expected {size}")
        return im.convert("RGB")


def assemble(work, screens):
    ready = {}
    for lang in ("ko", "en"):
        dest = Path("docs/images") / lang
        sheet = Image.new("RGBA", (3 * 400 + 2 * GAP, 2 * 480 + GAP))
        for i, page in enumerate(PAGES):
            both = read(work / f"pages-{lang}/{page}.png", (400, 480))
            x, y = i % 3 * (400 + GAP), i // 3 * (480 + GAP)
            sheet.paste(both.crop((0, 0, 400, 240)), (x, y))
            sheet.paste(both.crop((40, 240, 360, 480)), (x + 40, y + 240))
        ready[dest / "pages.png"] = sheet
        if screens:
            for name in SCREENS:
                pair = Image.new("RGB", (400, 480))
                pair.paste(read(work / lang / f"{name}-top.png", (400, 240)))
                pair.paste(read(work / lang / f"{name}-bottom.png", (320, 240)), (40, 240))
                ready[dest / f"{name}.png"] = pair.resize((800, 960), Image.Resampling.NEAREST)
    for path, image in ready.items():
        image.save(path, optimize=path.name == "pages.png")


if __name__ == "__main__":
    assemble(Path(sys.argv[1]), "--screens" in sys.argv)
