"""Draws Lanty's mark: sound bars turning into a text cursor.

Writes the tray icons and the 1024 px master for `tauri icon`.
Run from the repository root: py -3 scripts/lanty/make_icons.py
"""
from PIL import Image, ImageDraw

LIME, INK, WHITE, AMBER = "#a3e635", "#17200a", "#ffffff", "#f59e0b"
S = 8  # supersampling

# (x, y, width, height, radius) on a 64 px grid.
CARET = [(45, 9, 5, 46, 2.5), (39.5, 9, 16, 5, 2.5), (39.5, 50, 16, 5, 2.5)]
BARS = [(7, 24, 6, 16, 3), (17, 14, 6, 36, 3), (27, 21, 6, 22, 3)]
DOTS = [(5, 28, 8, 8, 4), (16, 28, 8, 8, 4), (27, 28, 8, 8, 4)]


def draw(shapes, color, size=64, scale=1.0, base=None):
    k = S * size / 64
    img = base or Image.new("RGBA", (int(64 * k),) * 2, (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # The mark spans x 5..55.5; center it.
    off = 32 - (5 + 55.5) / 2
    for x, y, w, h, r in shapes:
        x += off
        x, y = 32 + (x - 32) * scale, 32 + (y - 32) * scale
        w, h, r = w * scale, h * scale, r * scale
        d.rounded_rectangle(
            [x * k, y * k, (x + w) * k - 1, (y + h) * k - 1], r * k, fill=color
        )
    return img


def tile(color, inset, radius, size=64):
    k = S * size / 64
    img = Image.new("RGBA", (int(64 * k),) * 2, (0, 0, 0, 0))
    ImageDraw.Draw(img).rounded_rectangle(
        [inset * k, inset * k, (64 - inset) * k - 1, (64 - inset) * k - 1],
        radius * k,
        fill=color,
    )
    return img


def warn(img):
    k = S
    d = ImageDraw.Draw(img)
    d.ellipse([34 * k, 34 * k, 64 * k, 64 * k], fill=(0, 0, 0, 0))
    d.ellipse([37 * k, 37 * k, 63 * k, 63 * k], fill=AMBER)
    d.rounded_rectangle([48 * k, 42 * k, 52 * k, 52 * k], 2 * k, fill=INK)
    d.ellipse([48 * k, 54 * k, 52 * k, 58 * k], fill=INK)
    return img


def save(img, path, size=64):
    img.resize((size, size), Image.LANCZOS).save(path)


R = "src-tauri/resources/"
IDLE, BUSY = BARS + CARET, DOTS + CARET
for suffix, color in (("", WHITE), ("_dark", "#000000")):
    save(draw(IDLE, color), f"{R}tray_idle{suffix}.png")
    save(draw(BUSY, color), f"{R}tray_transcribing{suffix}.png")
    save(warn(draw(IDLE, color)), f"{R}tray_idle_warning{suffix}.png")
    # Recording: the mark cut out of a solid tile.
    save(
        draw(IDLE, (0, 0, 0, 0), scale=0.72, base=tile(color, 1, 14)),
        f"{R}tray_recording{suffix}.png",
    )
save(draw(IDLE, LIME), f"{R}lanty.png")
save(warn(draw(IDLE, LIME)), f"{R}lanty_warning.png")
save(draw(BUSY, LIME), f"{R}transcribing.png")
save(draw(IDLE, INK, scale=0.72, base=tile(LIME, 1, 14)), f"{R}recording.png")
save(
    draw(IDLE, INK, 1024, 0.62, tile(LIME, 4, 14, 1024)),
    "src-tauri/icons/logo.png",
    1024,
)
