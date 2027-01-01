"""Makes the word lists of the Android keyboard out of many sentences.

    python tools/words/make.py <folder> [<language> ...]

The folder needs, for each language, `sub.<language>.gz` (the beginning of a file of the OpenSubtitles corpus of
OPUS is enough), `tatoeba.<language>.bz2` (the sentences of Tatoeba) and `bad.<language>` (words nobody wants to be
offered). README.md says where they are. Only counts of words and of pairs of words go into the lists.

What is in a list, all numbers little endian:

    "CYW1", the number of words (u32), the number of pairs (u32)
    for each word: its length in bytes (u8), how rare it is (u8), how many words are known to follow (u8)
    the words, one after the other, in the order of their letters without marks
    for each pair: the number of the word that follows (u24) and how rare that is after the first (u8)

The first word is empty and stands for the beginning of a sentence. `rare` is -12 times the natural logarithm of
how likely something is.
"""

import bz2
import collections
import gzip
import math
import multiprocessing
import pathlib
import re
import struct
import sys
import unicodedata
import zlib

OUT = pathlib.Path(__file__).parents[2] / "android/app/src/main/res/raw"
LETTERS = {
    "tr": "a-zçğıöşüâîû",
    "en": "a-z",
    "de": "a-zäöüß",
    "fr": "a-zàâæçéèêëîïôœùûüÿ",
    "es": "a-záéíñóúü",
    "pt": "a-zàáâãçéêíóôõú",
}
WORDS = {"tr": 110_000, "de": 90_000}
OTHER_WORDS = 70_000
PAIRS = 260_000
# The sentences of Tatoeba are about the same two people again and again.
NAMES = {"tom", "tom'un", "mary", "maria", "marie", "john", "jack", "ali"}


def lower(text: str, language: str) -> str:
    if language == "tr":
        text = text.replace("İ", "i").replace("I", "ı")
    return text.lower()


def plain(word: str) -> str:
    """Without marks, the way the phone compares what somebody types."""
    word = word.replace("ı", "i").replace("ß", "ss").replace("æ", "ae").replace("œ", "oe")
    return "".join(c for c in unicodedata.normalize("NFD", word) if c.isascii() and c.isalpha())


def lines(folder: pathlib.Path, language: str):
    """Each sentence with how much it counts."""
    unzip = zlib.decompressobj(31)
    rest = b""
    with open(folder / f"sub.{language}.gz", "rb") as file:
        while block := file.read(1 << 20):
            parts = (rest + unzip.decompress(block)).split(b"\n")
            rest = parts.pop()
            for part in parts:
                yield part.decode("utf-8", "ignore"), 1
    with bz2.open(folder / f"tatoeba.{language}.bz2", "rt", encoding="utf-8") as file:
        for line in file:
            yield line.rstrip("\n").split("\t")[-1], 2


def count(folder: pathlib.Path, language: str):
    letters = LETTERS[language]
    inner = "'" if language == "en" else ""
    token = re.compile(f"[{letters}{letters.upper()}İI]+(?:[{inner}][{letters}]+)?|[.!?…:]+|[^\\s]" if inner else f"[{letters}{letters.upper()}İI]+['’]?|[.!?…:]+|[^\\s]")
    forms: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    words = collections.Counter()
    pairs = collections.Counter()
    for line, weight in lines(folder, language):
        line = line.strip().lstrip("-–—♪* ").replace("’", "'")
        # Shouted or foreign lines teach nothing.
        if not line or line.isupper() or len(line) > 300:
            continue
        last = ""
        isCut = False
        for found in token.findall(line):
            if not found[0].isalpha():
                last = "" if found[0] in ".!?…" else None
                isCut = False
                continue
            bare = found.rstrip("'")
            word = lower(bare, language)
            if isCut and language == "tr":
                # What follows an apostrophe is an ending, not a word.
                isCut = False
                last = None
                continue
            isCut = bare != found
            if word in NAMES:
                last = None
                continue
            words[word] += weight
            if last != "":
                forms[word][bare] += 1
            if last is not None:
                pairs[last, word] += weight
            last = word
    return words, pairs, forms


def shorter(word: str) -> set[str]:
    """What a word is without the letters somebody drew out, as in `sooo` and `güzeel`."""
    once = re.sub(r"(.)\1+", r"\1", word)
    twice = re.sub(r"(.)\1{2,}", r"\1\1", word)
    singles = {word[:at] + word[at + 1 :] for at in range(1, len(word)) if word[at] == word[at - 1]}
    return ({once, twice} | singles) - {word}


def rare(share: float) -> int:
    return min(255, max(0, round(-12 * math.log(share))))


def make(folder: pathlib.Path, language: str) -> str:
    words, pairs, forms = count(folder, language)
    bad = {lower(line.strip(), language) for line in (folder / f"bad.{language}").read_text(encoding="utf-8").splitlines()}
    good = re.compile(f"[{LETTERS[language]}']+")
    single = {"tr": "o", "en": "ai", "de": "", "fr": "aày", "es": "aeoyu", "pt": "aeoàé"}[language]
    most = [
        (word, times)
        for word, times in words.most_common()
        if times >= 4
        and not re.search(r"(.)\1\1", word)
        and all(words[other] < 60 * times for other in shorter(word))
        and word not in bad and good.fullmatch(word) and len(word) <= 24 and (len(word) > 1 or word in single) and plain(word)
    ][: WORDS.get(language, OTHER_WORDS)]
    total = sum(times for _, times in most)

    def form(word: str) -> str:
        # Names and German nouns have a large letter, as long as they are seldom seen without one.
        seen = forms.get(word)
        if not seen:
            return word
        best, times = seen.most_common(1)[0]
        return best if best[1:] == word[1:] and times > 3 and seen[word] < 0.25 * sum(seen.values()) else word

    listed = sorted(most, key=lambda entry: (plain(entry[0]), -entry[1]))
    numbers = {"": 0} | {word: at + 1 for at, (word, _) in enumerate(listed)}
    follow: dict[str, list] = collections.defaultdict(list)
    sums = collections.Counter()
    for (first, second), times in pairs.items():
        sums[first] += times
        if times >= 4 and first in numbers and second in numbers:
            follow[first].append((times, second))
    kept = []
    for first, entries in follow.items():
        entries.sort(key=lambda entry: -entry[0])
        for at, (times, second) in enumerate(entries[:200]):
            # A pair is worth its place if it says more than the word alone.
            gain = times * math.log((times / sums[first]) / (words[second] / total))
            kept.append((gain if at >= 3 else gain + 1e6 * (times >= 6), first, second, times))
    kept.sort(key=lambda entry: -entry[0])
    chosen = collections.defaultdict(list)
    for _, first, second, times in kept[:PAIRS]:
        chosen[first].append((times, second))

    table, blob, tail = bytearray(), bytearray(), bytearray()
    amount = 0
    for word, times in [("", total)] + listed:
        text = form(word).encode() if word else b""
        entries = sorted(chosen.get(word, []), key=lambda entry: -entry[0])[:200]
        table += struct.pack("<BBB", len(text), rare(times / total), len(entries))
        blob += text
        for pair_times, second in entries:
            tail += struct.pack("<I", numbers[second])[:3] + bytes([rare(pair_times / sums[word])])
        amount += len(entries)
    data = b"CYW1" + struct.pack("<II", len(listed) + 1, amount) + table + blob + tail
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"words_{language}.bin").write_bytes(data)
    return f"{language}: {len(listed)} words, {amount} pairs, {len(data) / 1e6:.1f} MB, {len(zlib.compress(data, 9)) / 1e6:.1f} MB packed, from {total / 1e6:.0f} million words"


if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1])
    with multiprocessing.Pool(3) as pool:
        for line in pool.starmap(make, [(folder, language) for language in sys.argv[2:] or LETTERS]):
            print(line)
