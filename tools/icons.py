"""Draws MenYou's icons: assets/menyou.ico (the bar) and assets/settings.ico
(the settings app), plus assets/settings-64.rgba for the settings window.

    python tools/icons.py

Needs Pillow. Drawn at 1024 px and scaled down for each size.
"""

from pathlib import Path

from PIL import Image, ImageDraw

S = 1024
ASSETS = Path(__file__).resolve().parent.parent / "assets"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
TOP_LEFT = (0x16, 0xC6, 0xA6)  # teal
BOTTOM_RIGHT = (0x3A, 0x5B, 0xF0)  # blue
WHITE = (255, 255, 255, 255)
SOFT = (255, 255, 255, 120)


def tile():
    """A rounded square with a diagonal teal-to-blue gradient."""
    gradient = Image.new("RGBA", (S, S))
    px = gradient.load()
    for y in range(S):
        for x in range(S):
            t = (x + y) / (2 * (S - 1))
            px[x, y] = tuple(
                round(a + (b - a) * t) for a, b in zip(TOP_LEFT, BOTTOM_RIGHT)
            ) + (255,)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (40, 40, S - 40, S - 40), radius=230, fill=255
    )
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    out.paste(gradient, mask=mask)
    return out


def bar_icon():
    """A search pill over a bar with three apps: the launcher and the taskbar."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Search pill with a lens.
    d.rounded_rectangle((210, 250, 814, 420), radius=85, fill=SOFT)
    d.ellipse((265, 290, 355, 380), outline=WHITE, width=26)
    d.line((340, 365, 385, 410), fill=WHITE, width=28)
    # The bar and its apps.
    d.rounded_rectangle((170, 620, 854, 800), radius=60, fill=WHITE)
    for i, x in enumerate((300, 452, 604)):
        color = (*BOTTOM_RIGHT, 255) if i == 1 else (*TOP_LEFT, 255)
        d.rounded_rectangle((x, 660, x + 120, 760), radius=26, fill=color)
    return Image.alpha_composite(tile(), img)


def settings_icon():
    """Three sliders: settings, in MenYou's colours."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for y, knob in ((300, 620), (512, 380), (724, 560)):
        d.rounded_rectangle((210, y - 28, 814, y + 28), radius=28, fill=SOFT)
        d.rounded_rectangle((210, y - 28, knob, y + 28), radius=28, fill=WHITE)
        d.ellipse((knob - 78, y - 78, knob + 78, y + 78), fill=WHITE)
        d.ellipse((knob - 36, y - 36, knob + 36, y + 36), fill=(*BOTTOM_RIGHT, 255))
    return Image.alpha_composite(tile(), img)


def save_ico(img, name):
    frames = [img.resize((n, n), Image.LANCZOS) for n in SIZES]
    frames[-1].save(ASSETS / name, sizes=[(n, n) for n in SIZES], append_images=frames[:-1])
    img.resize((256, 256), Image.LANCZOS).save(ASSETS / name.replace(".ico", ".png"))


def main():
    ASSETS.mkdir(exist_ok=True)
    bar = bar_icon()
    settings = settings_icon()
    save_ico(bar, "menyou.ico")
    save_ico(settings, "settings.ico")
    (ASSETS / "settings-64.rgba").write_bytes(
        settings.resize((64, 64), Image.LANCZOS).tobytes()
    )


if __name__ == "__main__":
    main()
