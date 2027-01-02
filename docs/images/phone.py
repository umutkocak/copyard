"""Draws the pictures of the phone for the README and the web page again.

    python docs/images/phone.py <folder> [<picture> ...]

Unlike the windows that `draw.py` shows, these come from the real app, so somebody has to film it first: on an emulator
with a screen of 1440 by 3200 points and 600 dpi, with the invented clips that `copyard --snapshots <folder> clips` writes, and
in a chat that talks to nobody. The folder needs, each as `-light` and `-dark`:

- `cards.mp4`, `swipe.mp4` and `translate.mp4`, filmed with `adb shell screenrecord --size 1080x2400`
- `phone.png`, the app with its clips, and `look-<name>.png`, the keyboard in the looks below
- `pc/hybrid.png` with its JSON file, from `copyard --snapshots <folder>/pc hybrid`

It needs Pillow and ffmpeg.
"""

import functools
import json
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from typing import NamedTuple

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from draw import CHAPTER_CORNER, CORNER, HERE, REST, SHADOW, THEMES, over_wallpaper, rounded, wallpaper

# Milliseconds from one frame to the next.
FRAME = 40
SIZE = (860, 640)


class Film(NamedTuple):
    # How many seconds of the film are seen, and the one that stands for it where nothing may move.
    begin: float
    end: float
    still: float
    # Whether one sees the upper or the lower end of the phone.
    top: bool


FILMS = {
    "cards": Film(1.3, 8.2, 7.0, True),
    "swipe": Film(1.4, 9.4, 2.9, False),
    "translate": Film(1.5, 7.4, 5.0, False),
}
LOOKS = {"light": ("peach", "mint", "lilac", "sky"), "dark": ("dusk", "ocean", "pink", "forest")}


def main():
    folder = Path(sys.argv[1])
    names = sys.argv[2:] or ["devices", "looks", *FILMS]
    with ProcessPoolExecutor(6) as pool:
        jobs = [pool.submit(draw, name, theme, folder) for name in names for theme in THEMES]
        for job in jobs:
            print(job.result(), flush=True)


def draw(name, theme, folder):
    dark = theme == "dark"
    if film := FILMS.get(name):
        with tempfile.TemporaryDirectory() as frames:
            cut = ["-ss", str(film.begin), "-to", str(film.end), "-i", str(folder / f"{name}-{theme}.mp4")]
            subprocess.run(["ffmpeg", "-v", "error", *cut, "-vf", f"fps={1000 // FRAME}", f"{frames}/%04d.png"], check=True)
            paths = sorted(Path(frames).glob("*.png"))
            images = [film_frame(path, film.top, dark) for path in paths]
        still = images[min(len(images) - 1, int((film.still - film.begin) * 1000 / FRAME))]
        save(images, HERE / f"{name}-{theme}.webp")
    else:
        still = devices(folder, theme) if name == "devices" else looks(folder, theme)
    out = HERE / (f"{name}-{theme}-still.webp" if film else f"{name}-{theme}.webp")
    still.save(out, quality=88, method=6)
    sizes = [f"{path.name}: {path.stat().st_size // 1024} KB" for path in sorted(HERE.glob(f"{name}-{theme}*.webp"))]
    return ", ".join(sizes)


def film_frame(path, top, dark):
    width = 500
    screen = Image.open(path).convert("RGB")
    screen = screen.resize((width, round(screen.height * width / screen.width)), Image.Resampling.LANCZOS)
    left, edge = (SIZE[0] - width) // 2, 34
    canvas = wallpaper(SIZE, dark)[0].copy()
    put_phone(canvas, screen, (left, edge if top else SIZE[1] - edge - screen.height))
    return with_corners(canvas, CHAPTER_CORNER)


def devices(folder, theme):
    """The same clips on a computer and on a phone."""
    panel = Image.open(folder / "pc" / f"hybrid-{theme}.png").convert("RGBA")
    panes = json.loads((folder / "pc" / f"hybrid-{theme}.json").read_text())
    dark = theme == "dark"
    size = (1760, 1130)
    # The panel is drawn in the middle of its picture. Here it stands on the left, and the phone in front of it.
    window = Image.new("RGBA", size, (0, 0, 0, 0))
    move = (10, (size[1] - panel.height) // 2)
    window.paste(panel, move)
    moved = [[x + move[0] / 1.5, y + move[1] / 1.5, *rest] for x, y, *rest in panes]
    canvas = over_wallpaper(window, moved, dark)
    screen = Image.open(folder / f"phone-{theme}.png").convert("RGB").resize((448, 996), Image.Resampling.LANCZOS)
    put_phone(canvas, screen, (size[0] - 448 - 74, (size[1] - 996) // 2))
    return with_corners(canvas.resize((1320, round(1320 * size[1] / size[0])), Image.Resampling.LANCZOS), CORNER)


def looks(folder, theme):
    canvas = wallpaper(SIZE, theme == "dark")[0].copy()
    width, gap = 384, 24
    for at, name in enumerate(LOOKS[theme]):
        screen = Image.open(folder / f"look-{name}-{theme}.png").convert("RGB")
        # Only the keyboard, without the buttons of Android below it.
        keys = screen.crop((0, round(screen.height * 0.605), screen.width, round(screen.height * 0.9425)))
        keys = keys.resize((width, round(keys.height * width / keys.width)), Image.Resampling.LANCZOS)
        x = (SIZE[0] - 2 * width - gap) // 2 + at % 2 * (width + gap)
        y = (SIZE[1] - 2 * keys.height - gap) // 2 + at // 2 * (keys.height + gap)
        box = (x, y, x + width, y + keys.height)
        shade(canvas, box, 20)
        canvas.paste(keys, (x, y), rounded(SIZE, box, 20).crop(box))
    return with_corners(canvas, CHAPTER_CORNER)


def put_phone(canvas, screen, place):
    """A screen in a plain phone. What does not fit is cut off."""
    (x, y), (width, height) = place, screen.size
    edge, corner = round(width * 0.022), round(width * 0.105)
    body = (x - edge, y - edge, x + width + edge, y + height + edge)
    shade(canvas, body, corner + edge)
    mask = phone_mask(canvas.size, body, corner + edge)
    canvas.paste((16, 17, 22), (0, 0), mask)
    # A thin edge, so that it stands out from a dark wall.
    rim = ImageChops.subtract(mask, phone_mask(canvas.size, tuple(v + d for v, d in zip(body, (1.5, 1.5, -1.5, -1.5))), corner + edge - 1.5))
    canvas.paste((92, 98, 116), (0, 0), rim)
    whole = Image.new("RGB", canvas.size)
    whole.paste(screen, place)
    canvas.paste(whole, (0, 0), phone_mask(canvas.size, (x, y, x + width, y + height), corner))


def shade(canvas, box, radius):
    for drop, blur, strength in ((16, 26, 0.34), (3, 6, 0.18)):
        below = (box[0], box[1] + drop, box[2], box[3] + drop)
        shadow = phone_mask(canvas.size, below, radius, blur).point(lambda value, by=strength: int(value * by))
        canvas.paste(SHADOW, (0, 0), shadow)


@functools.lru_cache(32)
def phone_mask(size, box, radius, blur=0):
    """Like `rounded`, but the box may reach over the edge."""
    mask = Image.new("L", (size[0] * 2, size[1] * 2), 0)
    ImageDraw.Draw(mask).rounded_rectangle([value * 2 for value in box], radius * 2, fill=255)
    mask = mask.resize(size, Image.Resampling.BILINEAR)
    return mask.filter(ImageFilter.GaussianBlur(blur)) if blur else mask


def with_corners(image, corner):
    image.putalpha(rounded(image.size, (0, 0, *image.size), image.width * corner))
    return image


def save(images, out):
    frames, times = [], []
    for image in images:
        if frames and image.tobytes() == frames[-1].tobytes():
            times[-1] += FRAME
        else:
            frames.append(image)
            times.append(FRAME)
    times[-1] += REST
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=times, loop=0, quality=72, method=4, allow_mixed=True)


if __name__ == "__main__":
    main()
