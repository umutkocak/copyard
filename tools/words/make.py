"""Makes the word lists of the Android keyboard out of many sentences.

    python tools/words/make.py <folder> [<language> ...]

The folder needs, for each language, `sub.<language>.gz` (the beginning of a file of the OpenSubtitles corpus of
OPUS is enough), `tatoeba.<language>.bz2` (the sentences of Tatoeba) and `bad.<language>` (words nobody wants to be
offered). README.md says where they are. Only counts of words and of pairs of words go into the lists.

What is in a list, all numbers little endian:

    "CYW2", the number of words (u32), of pairs (u32), of places (u32) and of words at these places (u32)
    for each word: its length in bytes (u8), how rare it is (u8), how many words are known to follow (u8)
    the words, one after the other, in the order of their letters without marks
    for each pair: the number of the word that follows (u24) and how rare that is after the first (u8)
    for each place after two words that says more than the last one alone: both words (u24 each) and how many words
    are known to follow (u8), in the order of the two
    for each of those: the number of the word (u24) and how rare it is there (u8)

The first word is empty and stands for the beginning of a sentence. `rare` is -12 times the natural logarithm of
how likely something is.
"""

import bz2
import collections
import functools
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
TRIPLES = 110_000
# The sentences of Tatoeba are about the same two people again and again.
NAMES = {"tom", "tom'un", "mary", "maria", "marie", "john", "jack", "ali"}


@functools.lru_cache(1 << 19)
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


def sentences(folder: pathlib.Path, language: str):
    """The words of each sentence as they are written, with `None` where something is that is no word."""
    letters = LETTERS[language]
    inner = "'" if language == "en" else ""
    word = f"[{letters}{letters.upper()}İI]+"
    token = re.compile(f"{word}(?:[{inner}][{letters}]+)?|[.!?…:]+|[^\\s]" if inner else f"{word}['’]?|[.!?…:]+|[^\\s]")
    for line, weight in lines(folder, language):
        line = line.strip().lstrip("-–—♪* ").replace("’", "'")
        # Shouted or foreign lines teach nothing.
        if not line or line.isupper() or len(line) > 300:
            continue
        found: list[str | None] = []
        isCut = False
        for part in token.findall(line):
            if not part[0].isalpha():
                if part[0] in ".!?…":
                    yield found, weight
                    found = []
                else:
                    found.append(None)
                isCut = False
            elif isCut and language == "tr":
                # What follows an apostrophe is an ending, not a word.
                found.append(None)
                isCut = False
            else:
                bare = part.rstrip("'")
                isCut = bare != part
                found.append(None if lower(bare, language) in NAMES else bare)
        yield found, weight


def count(folder: pathlib.Path, language: str):
    forms: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    words = collections.Counter()
    pairs = collections.Counter()
    for sentence, weight in sentences(folder, language):
        last: str | None = ""
        for bare in sentence:
            word = lower(bare, language) if bare else None
            if word:
                words[word] += weight
                if last != "":
                    forms[word][bare] += 1
                if last is not None:
                    pairs[last, word] += weight
            last = word
    return words, pairs, forms


def count_triples(folder: pathlib.Path, language: str, numbers: dict[str, int], often: set[int]) -> dict[int, collections.Counter]:
    """What follows two words, but only after pairs that are `often` there. Words are their numbers."""
    found: dict[int, collections.Counter] = collections.defaultdict(collections.Counter)
    for sentence, weight in sentences(folder, language):
        older, last = None, 0
        for bare in sentence:
            word = numbers.get(lower(bare, language)) if bare else None
            if word is not None and older is not None and last is not None:
                place = older << 24 | last
                if place in often:
                    found[place][word] += weight
            older, last = last, word
    return found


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

    # A place after two words is worth it if the last one alone would say something else.
    often = {numbers[first] << 24 | numbers[second] for (first, second), times in pairs.items() if times >= 40 and first in numbers and second in numbers}
    triples = count_triples(folder, language, numbers, often)
    names = [""] + [word for word, _ in listed]
    better = []
    for place, after in triples.items():
        whole = sum(after.values())
        last = names[place & 0xFFFFFF]
        for word, times in after.most_common(12):
            usual = pairs.get((last, names[word]), 0) / sums[last]
            gain = times * math.log(times / whole / max(usual, 1e-6))
            if times >= 5 and gain > 0:
                better.append((gain, place, word, times, whole))
    better.sort(reverse=True)
    places = collections.defaultdict(list)
    for _, place, word, times, whole in better[:TRIPLES]:
        places[place].append((times / whole, word))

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
    places_table, places_tail, after_two = bytearray(), bytearray(), 0
    for place in sorted(places):
        places_table += struct.pack("<I", place >> 24)[:3] + struct.pack("<I", place & 0xFFFFFF)[:3] + bytes([len(places[place])])
        for share, word in sorted(places[place], reverse=True):
            places_tail += struct.pack("<I", word)[:3] + bytes([rare(share)])
            after_two += 1
    head = struct.pack("<IIII", len(listed) + 1, amount, len(places), after_two)
    data = b"CYW2" + head + table + blob + tail + places_table + places_tail
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"words_{language}.bin").write_bytes(data)
    return f"{language}: {len(listed)} words, {amount} pairs, {after_two} words after {len(places)} places, {len(data) / 1e6:.1f} MB, {len(zlib.compress(data, 9)) / 1e6:.1f} MB packed, from {total / 1e6:.0f} million words"


if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1])
    with multiprocessing.Pool(3) as pool:
        for line in pool.starmap(make, [(folder, language) for language in sys.argv[2:] or LETTERS]):
            print(line)
