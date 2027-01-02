"""Puts words that others have counted into a list of the Android keyboard.

    python tools/words/counted.py <folder> [<language> ...]

`make.py` only reads the beginning of the subtitles, as it needs whole sentences for the words that follow each other.
OPUS has also counted the single words of much more text. The folder needs, for each language, two of these lists:

- `web.<language>.freq.gz`: HPLT v3, texts of the web, https://object.pouta.csc.fi/OPUS-HPLT/v3/freq/<language>.freq.gz
- `sub.<language>.freq.gz`: OpenSubtitles v2024, https://object.pouta.csc.fi/OPUS-OpenSubtitles/v2024/freq/<language>.freq.gz

`rough.<language>` in the same folder may hold regular expressions, one in each line, for words nobody wants to be offered.
Run this after `make.py` and before `more.py`.
"""

import collections
import gzip
import math
import pathlib
import re
import sys

from make import LETTERS, NAMES, OUT, lower, plain, rare, shorter
from more import place_in, unpack

MOST = {"tr": 210_000}
# How much films, the web and what make.py has found count for a word.
SHARES = {"sub": 0.45, "web": 0.25, "make": 0.30}


def read(file: pathlib.Path, language: str):
    """How often each word is there, and how it is written."""
    good = re.compile(f"[{LETTERS[language]}]{{2,24}}")
    words, forms = collections.Counter(), collections.defaultdict(collections.Counter)
    with gzip.open(file, "rt", encoding="utf-8", errors="replace") as lines:
        for line in lines:
            times, _, form = line.strip().partition(" ")
            word = lower(form, language)
            if good.fullmatch(word):
                words[word] += int(times)
                forms[word][form] += int(times)
    return words, forms


def add(folder: pathlib.Path, language: str) -> str:
    file = OUT / f"words_{language}.bin"
    words, after = unpack(file.read_bytes())
    there = {lower(word[0], language): word for word in reversed(words)}
    counts = {name: read(folder / f"{name}.{language}.freq.gz", language) for name in ("sub", "web")}
    sums = {name: sum(words.values()) for name, (words, _) in counts.items()}
    share = lambda name, word: counts[name][0][word] / sums[name]
    rough = folder / f"rough.{language}"
    rough = re.compile("|".join(rough.read_text(encoding="utf-8").split())) if rough.exists() else re.compile("$^")
    # What is as rare as this next to another language comes from there.
    english = {}
    if language != "en":
        english = {word[0].lower(): math.exp(-word[1] / 12) for word in unpack((OUT / "words_en.bin").read_bytes())[0]}

    def likely(word: str) -> float:
        return SHARES["sub"] * share("sub", word) + SHARES["web"] * share("web", word)

    def form(word: str) -> str | None:
        """How a new word is written, or `None` if it is nothing for the keyboard."""
        if len(word) < 4 or word in NAMES or rough.search(word) or re.search(r"(.)\1\1", word):
            return None
        chance = likely(word)
        # Short words are near to many others, so they have to be worth it.
        if len(word) == 4 and (rare(chance) > 165 or word in english) or chance < 0.7 * english.get(word, 0):
            return None
        if any(likely(other) > 60 * chance for other in shorter(word)):
            return None
        seen = counts["sub"][1][word] + counts["web"][1][word]
        best = seen.most_common(1)[0][0]
        if language == "tr" and "I" in best and not best.isupper() or best.isupper():
            # An I of another language has lost its dot, and short forms in capitals are seldom meant.
            return None
        if best[1:] == word[1:] and best != word and seen[word] < 0.25 * sum(seen.values()):
            # Films are full of names nobody here has, and the web of hotels and shops.
            films, web = share("sub", word), share("web", word)
            isOwn = bool(set(word) - set("abcdefghijklmnopqrstuvwxyz"))
            return best if web > 0.5 * films and rare(web) < 160 and word not in english and (isOwn or web < 20 * films) else None
        return word

    for word, entry in there.items():
        # Endings that stand alone after an apostrophe were counted as words, and they are short.
        if len(word) > 4 and likely(word) > 0:
            entry[1] = rare(SHARES["make"] * math.exp(-entry[1] / 12) + likely(word))
    new = []
    every = counts["sub"][0] + counts["web"][0]
    for word in sorted((word for word, times in every.items() if times >= 40 and word not in there), key=likely, reverse=True):
        if len(words) + len(new) >= MOST[language]:
            break
        written = form(word)
        if written:
            new.append((plain(word), [written, rare(likely(word)), []]))
    data, count = place_in(words, after, new, language)
    file.write_bytes(data)
    return f"{language}: {len(new)} words more, {count} in all, {len(data) / 1e6:.1f} MB"


if __name__ == "__main__":
    for language in sys.argv[2:] or MOST:
        print(add(pathlib.Path(sys.argv[1]), language))
