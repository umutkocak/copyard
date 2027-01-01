"""Writes the emojis of the Android keyboard, one line for each group of Unicode.

    python tools/emoji/make.py emoji-test.txt

The list is https://unicode.org/Public/emoji/16.0/emoji-test.txt. A `+` after an emoji says that it has skin
tones. They are not in the file, because the keyboard can make them: the tone goes after each code point that
takes one. An emoji for which that is not true, such as two people with different tones, stays as it is.
"""

import pathlib
import re
import sys

TONES = [chr(tone) for tone in range(0x1F3FB, 0x1F400)]
OUT = pathlib.Path(__file__).parents[2] / "android/app/src/main/res/raw/emoji.txt"


def main(source: str) -> None:
    groups: dict[str, list[str]] = {}
    group = ""
    for line in pathlib.Path(source).read_text(encoding="utf-8").splitlines():
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
        found = re.match(r"([0-9A-F ]+?)\s*; fully-qualified", line)
        if found and group != "Component":
            groups.setdefault(group, []).append("".join(chr(int(code, 16)) for code in found[1].split()))

    everything = {emoji for emojis in groups.values() for emoji in emojis}
    takes_tone = {emoji[0] for emoji in everything if len(emoji) > 1 and emoji[1] in TONES}

    def toned(emoji: str, tone: str) -> str:
        out = ""
        for at, code in enumerate(emoji):
            # The tone stands where the sign for “as a picture” would be.
            if code == "\ufe0f" and at and emoji[at - 1] in takes_tone:
                continue
            out += code + (tone if code in takes_tone else "")
        return out

    lines = []
    for emojis in groups.values():
        line = []
        for emoji in emojis:
            # The same people once more, turned to the right, would only make the way longer.
            if any(tone in emoji for tone in TONES) or emoji.endswith("\u200d\u27a1\ufe0f"):
                continue
            has_tones = toned(emoji, TONES[0]) != emoji and all(toned(emoji, tone) in everything for tone in TONES)
            line.append(emoji + ("+" if has_tones else ""))
        lines.append(" ".join(line))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print({name: len(line.split()) for name, line in zip(groups, lines)})


main(sys.argv[1])
