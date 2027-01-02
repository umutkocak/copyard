"""Writes the emojis of the Android keyboard, one line for each group of Unicode, and what they are called.

    python tools/emoji/make.py emoji-test.txt <folder with names>

The list is https://unicode.org/Public/emoji/16.0/emoji-test.txt. README.md says where the names are. They go into
`emoji_<language>.txt`, with one line for each emoji, in the same order, and the words of one between bars. A `+` after an emoji says that it has skin
tones. They are not in the file, because the keyboard can make them: the tone goes after each code point that
takes one. An emoji for which that is not true, such as two people with different tones, stays as it is.
"""

import json
import pathlib
import re
import sys

TONES = [chr(tone) for tone in range(0x1F3FB, 0x1F400)]
OUT = pathlib.Path(__file__).parents[2] / "android/app/src/main/res/raw"
LANGUAGES = ["en", "tr", "de", "es", "fr", "pt", "zh"]


def names(folder: pathlib.Path, language: str) -> dict[str, list[str]]:
    """The words for each emoji, its name first. Unicode leaves out the sign for “as a picture”."""
    found = {}
    for kind, outer in (("a", "annotations"), ("d", "annotationsDerived")):
        listed = json.loads((folder / f"{language}.{kind}.json").read_text(encoding="utf-8"))[outer]["annotations"]
        for emoji, words in listed.items():
            all_words = [word.lower() for word in words.get("tts", []) + words.get("default", [])]
            found[emoji] = [word for at, word in enumerate(all_words) if word not in all_words[:at]][:9]
    return found


def main(source: str, folder: str) -> None:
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
    (OUT / "emoji.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    for language in LANGUAGES:
        known = names(pathlib.Path(folder), language)
        words = [known.get(emoji.rstrip("+")) or known.get(emoji.rstrip("+").replace("\ufe0f", "")) or [] for line in lines for emoji in line.split(" ")]
        (OUT / f"emoji_{language}.txt").write_text("\n".join("|".join(word) for word in words) + "\n", encoding="utf-8", newline="\n")
        print(language, sum(not word for word in words), "without a name")
    print({name: len(line.split()) for name, line in zip(groups, lines)})


main(sys.argv[1], sys.argv[2])
