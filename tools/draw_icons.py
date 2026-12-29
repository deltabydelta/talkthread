"""Draws the icon of the app and the small one for the menu bar: a voice whose bars are already lines of text.

Usage: python tools/draw_icons.py, then `cargo tauri icon icons/source.png` in crates/app for all sizes.
"""
from pathlib import Path

from PIL import Image, ImageDraw

ICONS = Path(__file__).resolve().parent.parent / "crates/app/icons"
FINE = 4  # drawn larger and then made smaller, for smooth edges
VOICE = [0.34, 0.72, 1.0, 0.56, 0.86, 0.42]


def bars(draw, box, thick, colour):
    left, top, right, bottom = box
    for i, loud in enumerate(VOICE):
        y = top + (bottom - top) * i / (len(VOICE) - 1)
        half, middle = (right - left) / 2 * loud, (left + right) / 2
        shape = [middle - half, y - thick / 2, middle + half, y + thick / 2]
        draw.rounded_rectangle([v * FINE for v in shape], radius=thick / 2 * FINE, fill=colour)


def main():
    ICONS.mkdir(exist_ok=True)
    app = Image.new("RGBA", (1024 * FINE, 1024 * FINE))
    draw = ImageDraw.Draw(app)
    draw.rounded_rectangle([v * FINE for v in (100, 100, 924, 924)], radius=186 * FINE, fill="#24282d")
    bars(draw, (252, 302, 772, 722), 46, "#f2b41b")
    app.resize((1024, 1024), Image.LANCZOS).save(ICONS / "source.png")
    small = Image.new("RGBA", (44 * FINE, 44 * FINE))
    bars(ImageDraw.Draw(small), (7, 6, 37, 38), 3.6, "black")
    small.resize((44, 44), Image.LANCZOS).save(ICONS / "tray.png")


if __name__ == "__main__":
    main()
