#!/usr/bin/env python3
"""Arranges the window that opens with the disk image: its size, its picture and its icons.

Usage: arrange.py <mounted image> <picture>

The Finder keeps such things in a file named .DS_Store. It would write that file itself, but only
for somebody who sits at the screen and lets scripts control other apps. So this writes it.

The format is described at https://metacpan.org/dist/Mac-Finder-DSStore/view/DSStoreFormat.pod.
"""

import os
import plistlib
import shutil
import struct
import sys

# Everything in points. The height includes the title bar. The picture is higher than what is left,
# because title bars differ between versions of macOS.
WINDOW = (660, 446)
ICON = 128
PLACES = {"Copyard.app": (180, 190), "Applications": (480, 190)}

# Seconds from the first day of the old Mac calendar, in 1904, to the one of Unix.
CALENDAR = 2082844800


def main():
    volume, picture = sys.argv[1:]
    name = ".background" + os.path.splitext(picture)[1]
    shutil.copyfile(picture, os.path.join(volume, name))
    with open(os.path.join(volume, ".DS_Store"), "wb") as store:
        store.write(file(entries(alias(volume, name))))


def entries(picture):
    """What the Finder should know: about the window, whose name is a dot, and about each icon."""
    left, top = 240, 160
    window = {
        "WindowBounds": f"{{{{{left}, {top}}}, {{{WINDOW[0]}, {WINDOW[1]}}}}}",
        "ShowSidebar": False,
        "ContainerShowSidebar": False,
        "ShowToolbar": False,
        "ShowTabView": False,
        "ShowStatusBar": False,
        "ShowPathbar": False,
        "PreviewPaneVisibility": False,
        "SidebarWidth": 180,
    }
    icons = {
        "viewOptionsVersion": 1,
        "backgroundType": 2,
        "backgroundImageAlias": picture,
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "arrangeBy": "none",
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(ICON),
        "textSize": 13.0,
        "labelOnBottom": True,
        "showIconPreview": True,
        "showItemInfo": False,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
    }
    # Sorted by name, and then by what is told.
    yield ".", b"bwsp", b"blob", binary(window)
    yield ".", b"icvl", b"type", b"icnv"
    yield ".", b"icvp", b"blob", binary(icons)
    yield ".", b"vSrn", b"long", struct.pack(">I", 1)
    for name, (x, y) in sorted(PLACES.items(), key=lambda place: place[0].lower()):
        yield name, b"Iloc", b"blob", struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000)


def binary(settings):
    return plistlib.dumps(settings, fmt=plistlib.FMT_BINARY)


def file(entries):
    """The file is a small store of blocks, each as large as a power of two and starting at a
    multiple of its size. This one has three: the list of all blocks, the root of the tree, and
    the only leaf, which has all entries."""
    leaf, count = b"", 0
    for name, code, kind, value in entries:
        length = struct.pack(">I", len(value)) if kind == b"blob" else b""
        leaf += struct.pack(">I", len(name)) + name.encode("utf-16-be") + code + kind + length + value
        count += 1
    leaf = struct.pack(">II", 0, count) + leaf
    root = struct.pack(">IIIII", 2, 0, count, 1, 4096)

    # A place is its start plus the exponent of its size.
    places = [2048 | 11, 32 | 5, 4096 | 12]
    blocks = struct.pack(">II", len(places), 0) + struct.pack(">256I", *places, *[0] * 253)
    blocks += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    for exponent in range(32):
        # The rest up to two gigabytes is free, in one piece of every size that is left.
        free = [1 << exponent] if exponent in (*range(6, 11), *range(13, 31)) else []
        blocks += struct.pack(f">{1 + len(free)}I", len(free), *free)
    assert len(blocks) <= 2048 and len(leaf) <= 4096, "the entries need more room"

    content = bytearray(8192)
    content[0:32] = struct.pack(">4sIII16x", b"Bud1", 2048, 2048, 2048)
    content[32 : 32 + len(root)] = root
    content[2048 : 2048 + len(blocks)] = blocks
    content[4096 : 4096 + len(leaf)] = leaf
    return struct.pack(">I", 1) + content


def alias(volume, name):
    """The Finder finds the picture with an alias from the time before there were paths. It names
    the volume and the file, and the numbers and dates that both have on an HFS+ volume."""
    title = "Copyard"
    file = os.stat(os.path.join(volume, name))
    root = os.stat(volume)
    created, made = (int(at.st_birthtime) + CALENDAR for at in (root, file))
    fixed = struct.pack(
        ">h28pI2shI64pII8xhhI12x",
        0,  # a file
        title.encode(),
        created,
        b"H+",
        0,  # on a disk
        root.st_ino,
        name.encode(),
        file.st_ino,
        made,
        -1,
        -1,
        0,
    )
    texts = [
        (0, title.encode()),
        (16, struct.pack(">Q", created << 16)),
        (17, struct.pack(">Q", made << 16)),
        (2, f"{title}:{name}".encode()),
        (14, struct.pack(">h", len(name)) + name.encode("utf-16-be")),
        (15, struct.pack(">h", len(title)) + title.encode("utf-16-be")),
        (18, f"/{name}".encode()),
        (19, f"/Volumes/{title}".encode()),
    ]
    for tag, text in texts:
        fixed += struct.pack(">hh", tag, len(text)) + text + b"\0" * (len(text) % 2)
    fixed += struct.pack(">hh", -1, 0)
    return struct.pack(">4xhh", 8 + len(fixed), 2) + fixed


if __name__ == "__main__":
    main()
