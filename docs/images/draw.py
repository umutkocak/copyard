"""Draws the pictures of the README and of the web page again.

    pip install pillow
    python docs/images/draw.py

Copyard draws its own windows into files, with invented clips in them. This script puts them over a
wallpaper and adds what the system adds on a real screen: the blurred glass, the shadows and the
pointer. Every picture is made in a light and a dark version, and every moving one also as a still
for people who do not want things to move. All of them together take some minutes, and up to 1 GB of
space for the time.

Name one or more pictures to draw only those: tour, menu, screenshot, or one from the guide.
"""

import functools
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

HERE = Path(__file__).resolve().parent
THEMES = ("light", "dark")
# Copyard draws its snapshots for a screen with this scale.
SCALE = 1.5


class Picture(NamedTuple):
    film: str
    # How many pixels wide it gets.
    width: int
    # The scene that stands for the film where nothing may move, and its width.
    still: str
    still_width: int | None = None


# `crates/copyard/src/snapshot` has the films and scenes.
PICTURES = {
    "tour": Picture("film-tour-suggest", 1078, "hybrid-suggest"),
    "menu": Picture("film-folders", 1176, "compact-folder"),
    "screenshot": Picture("film-shot", 1200, "shot-drawn", 1600),
}
# Drawings of the guide in the settings: the name of the picture, and the chapter.
CHAPTERS = {
    "ask": "say-what-you-look-for",
    "around": "around-the-same-time",
    "meaning": "find-it-by-meaning",
    "form": "fill-in-a-form",
    "stack": "collect-then-paste",
    "change": "change-it-on-the-way",
    "typing": "type-it-out",
    "words": "words-from-a-picture",
    "keep": "keep-it-in-sight",
    "island": "the-island",
    "folders": "folders-that-learn",
    "rules": "rules-that-sort",
    "passwords": "passwords-do-not-stay",
    "unseen": "unseen-in-meetings",
    "assistants": "assistants",
    "terminal": "terminal",
}
CHAPTER_WIDTH = 860
# How round the corners are, as a part of the width. Two chapters stand side by side in the README, so
# they are shown half as large.
CORNER = 0.012
CHAPTER_CORNER = 0.024
# Milliseconds from one frame to the next, and how long the last one stays before it starts again.
FRAME = 33
REST = 1600
SHADOW = (8, 10, 28)


def main():
    names = sys.argv[1:] or [*PICTURES, *CHAPTERS]
    for name in names:
        if name not in PICTURES and name not in CHAPTERS:
            sys.exit(f"There is no picture with the name {name}. There are {', '.join([*PICTURES, *CHAPTERS])}.")
    copyard = build()
    # One processor out of three is left for the rest of the computer.
    with ProcessPoolExecutor(max(1, (os.cpu_count() or 3) * 2 // 3)) as pool:
        for name in names:
            with tempfile.TemporaryDirectory() as folder:
                draw(name, copyard, Path(folder), pool)


def build():
    """The program that draws, once it is up to date."""
    root = HERE.parents[1]
    subprocess.run(["cargo", "build", "--package", "copyard", "--features", "snapshots"], cwd=root, check=True)
    command = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    about = json.loads(subprocess.run(command, cwd=root, check=True, capture_output=True).stdout)
    name = "copyard.exe" if os.name == "nt" else "copyard"
    return Path(about["target_directory"], "debug", name)


def draw(name, copyard, folder, pool):
    picture = PICTURES.get(name)
    film = picture.film if picture else f"film-guide-{CHAPTERS[name]}"
    scenes = [f"{film}-{theme}" for theme in THEMES] + ([picture.still] if picture else [])
    with ThreadPoolExecutor() as threads:
        list(threads.map(lambda scene: snapshots(copyard, folder, scene), scenes))
    list(pool.map(put_on_screen, sorted(folder.glob("*.png")), chunksize=4))
    saved = []
    for theme in THEMES:
        frames = sorted(path for path in folder.glob(f"{film}-*.png") if theme in path.stem.split("-"))
        frames = [path for path in frames if not path.stem.endswith("rest")]
        if picture:
            still, width, still_width = f"{picture.still}-{theme}", picture.width, picture.still_width
            corner = CORNER
        else:
            still, width, still_width = f"{film}-{theme}-rest", CHAPTER_WIDTH, CHAPTER_WIDTH
            corner = CHAPTER_CORNER
        moving, resting = (HERE / f"{name}-{theme}{end}.webp" for end in ("", "-still"))
        saved.append((moving, pool.submit(save_moving, frames, width, corner, moving)))
        saved.append((resting, pool.submit(save_still, folder / f"{still}.png", still_width, corner, resting)))
    for path, work in saved:
        work.result()
        print(f"{path.name}: {path.stat().st_size // 1024} KB", flush=True)


def snapshots(copyard, folder, scene):
    """Lets Copyard draw every scene and film that has these words in its name."""
    subprocess.run([copyard, "--snapshots", folder, scene], check=True, stdout=subprocess.DEVNULL)


def put_on_screen(path):
    """Puts a window over the wallpaper. One without panes fills the screen itself."""
    image = Image.open(path).convert("RGBA")
    if panes := json.loads(path.with_suffix(".json").read_text()):
        image = over_wallpaper(image, panes, path.stem.endswith("dark"))
    at = path.with_suffix(".pointer")
    if at.exists():
        x, y, sign = at.read_text().split()
        sign, shadow, tip = pointer(sign)
        x, y = (round(float(value) * SCALE) - tip for value in (x, y))
        image.paste(shadow, (x - 8, y - 8), shadow)
        image.paste(sign, (x, y), sign)
    image.save(path, compress_level=1)


def over_wallpaper(window, panes, dark):
    size = window.size
    wall, glass = wallpaper(size, dark)
    screen = wall.copy()
    boxes = [[value * SCALE for value in pane] for pane in panes]
    for x, y, width, height, radius in boxes:
        pane = rounded(size, (x, y, x + width, y + height), radius)
        for drop, blur, strength in ((10, 18, 0.26), (2, 4, 0.12)):
            strength *= 1.5 if dark else 1
            below = (x, y + drop * SCALE, x + width, y + height + drop * SCALE)
            shadow = rounded(size, below, radius).filter(ImageFilter.GaussianBlur(blur * SCALE / 1.4))
            shadow = ImageChops.subtract(shadow, pane).point(lambda value: int(value * strength))
            screen.paste(SHADOW, (0, 0), shadow)
    for x, y, width, height, radius in boxes:
        screen.paste(glass, (0, 0), rounded(size, (x, y, x + width, y + height), radius))
    # The colors of a snapshot are already multiplied with their opacity.
    clear = ImageChops.invert(window.getchannel("A"))
    screen = ImageChops.multiply(screen, Image.merge("RGB", (clear, clear, clear)))
    return ImageChops.add(screen, window.convert("RGB"))


@functools.lru_cache
def wallpaper(size, dark):
    """The wallpaper in this size, and what the glass shows of it."""
    wall = Image.open(HERE / "wallpaper.webp").convert("RGB")
    ratio = max(size[0] / wall.width, size[1] / wall.height)
    wall = wall.resize((round(wall.width * ratio), round(wall.height * ratio)), Image.Resampling.LANCZOS)
    left, top = (wall.width - size[0]) // 2, (wall.height - size[1]) // 2
    wall = wall.crop((left, top, left + size[0], top + size[1]))
    if dark:
        wall = ImageEnhance.Brightness(wall).enhance(0.55)
    glass = wall.filter(ImageFilter.GaussianBlur(34 * SCALE))
    return wall, ImageEnhance.Color(glass).enhance(1.35)


@functools.lru_cache(8)
def rounded(size, box, radius):
    """A mask of a box with round corners, drawn twice as large for smooth edges."""
    mask = Image.new("L", (size[0] * 2, size[1] * 2), 0)
    width, height = box[2] - box[0], box[3] - box[1]
    if width >= 1 and height >= 1:
        radius = min(radius, width / 2, height / 2)
        ImageDraw.Draw(mask).rounded_rectangle([value * 2 for value in box], radius * 2, fill=255)
    return mask.resize(size, Image.Resampling.BILINEAR)


@functools.lru_cache
def pointer(sign):
    """The sign of the mouse, its shadow, and where in it the tip is. Drawn eight times as large for
    smooth edges."""
    fine = 8
    ink = (20, 22, 30)
    size = (26, 26) if sign == "cross" else (18, 26)
    middle = tuple(side / 2 for side in size)
    lines = {
        "cross": [[(3, middle[1]), (23, middle[1])], [(middle[0], 3), (middle[0], 23)]],
        "beam": [[(6, 5), (12, 5)], [(9, 5), (9, 21)], [(6, 21), (12, 21)]],
    }
    drawn = Image.new("RGBA", tuple(round(side * SCALE) * fine for side in size), (*ink, 0))
    draw = ImageDraw.Draw(drawn)

    def large(places, move=0.0):
        return [((x + move) * SCALE * fine, (y + move) * SCALE * fine) for x, y in places]

    if sign == "arrow":
        corners = [(0, 0), (0, 17.2), (4, 13.5), (6.6, 19.6), (9.4, 18.4), (6.9, 12.5), (12.2, 12.1)]
        corners = large(corners, 2)
        draw.polygon(corners, fill=ink)
        draw.line(corners + corners[:2], fill=ink, width=round(2.2 * SCALE * fine), joint="curve")
        draw.polygon(corners, fill="white")
    else:
        for width, color in ((3.4, ink), (1.4, "white")):
            for line in lines[sign]:
                draw.line(large(line), fill=color, width=round(width * SCALE * fine))
    drawn = drawn.resize(tuple(side // fine for side in drawn.size), Image.Resampling.LANCZOS)
    shadow = Image.new("RGBA", (drawn.width + 16, drawn.height + 16), (*SHADOW, 0))
    shadow.paste((*SHADOW, 120), (8, 11), drawn.getchannel("A"))
    tip = 2 if sign == "arrow" else middle[0 if sign == "cross" else 1]
    return drawn, shadow.filter(ImageFilter.GaussianBlur(3)), round(tip * SCALE)


def finished(path, width, corner):
    """A drawn picture in its final size, with round corners."""
    image = Image.open(path).convert("RGB")
    if width:
        image = image.resize((width, round(image.height * width / image.width)), Image.Resampling.LANCZOS)
    image.putalpha(rounded(image.size, (0, 0, *image.size), image.width * corner))
    return image


def save_still(path, width, corner, out):
    finished(path, width, corner).save(out, quality=88, method=6)


def save_moving(paths, width, corner, out):
    frames, times = [], []
    for path in paths:
        frame = finished(path, width, corner)
        # Where nothing moves, the last frame only stays longer.
        if frames and frame.tobytes() == frames[-1].tobytes():
            times[-1] += FRAME
        else:
            frames.append(frame)
            times.append(FRAME)
    times[-1] += REST
    options = {"quality": 80, "method": 4, "allow_mixed": True}
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=times, loop=0, **options)


if __name__ == "__main__":
    main()
