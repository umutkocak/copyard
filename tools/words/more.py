"""Puts the words of `more/` into the lists of the Android keyboard, where they are missing.

    python tools/words/more.py [<language> ...]

Films hardly talk about a `kombi`, WhatsApp or the chat of a bank, so `make.py` does not find such words, and a word
that is not in the list cannot be written with one swipe. `more/all.txt` is for every language, and `more/<language>.txt`
for one. They are written by hand.

A line like `= 122 noun` says how rare the words below it are, in the numbers of `make.py`, and what they are: a Turkish
`noun`, `compound` or `verb` takes its usual endings, and everything else stays as it is. Words that are there already keep what is
known about them, unless films say that they are much rarer. It does no harm to run this twice.
"""

import pathlib
import struct
import sys

from make import LETTERS, OUT, lower, plain

HERE = pathlib.Path(__file__).parent / "more"
VOWELS = "aeıioöuü"
MARKS = "*!~"
# The endings of a noun with how much rarer each is than the noun. A stands for a or e, I for ı, i, u or ü, and D for d or
# t. What is in brackets is only there after a vowel, and with a dash in front after a consonant.
NOUN = {
    "(y)I": 14, "(y)A": 15, "DA": 18, "DAn": 20, "(n)In": 20, "lAr": 13, "lArI": 18, "lArA": 26, "lArDA": 30, "lArDAn": 29,
    "lArIn": 27, "(s)I": 11, "(s)InI": 20, "(s)InA": 22, "(s)IndA": 24, "(s)IndAn": 27, "(-I)m": 18, "(-I)mI": 24, "(-I)mA": 28,
    "(-I)mdA": 32, "(-I)mIz": 27, "(-I)n": 24, "(-I)nI": 30, "(-I)nIz": 30, "lArIm": 30, "lArImI": 34, "(y)lA": 21, "lI": 24, "sIz": 28,
}
# What already ends like `buzdolabı` takes others.
COMPOUND = {"nI": 12, "nA": 15, "ndA": 15, "ndAn": 18, "nIn": 20, "mIz": 28}
# The same for a verb. R is the ending of `yapar` and `gelir`, and Y the vowel in front of -yor.
VERB = {
    "": 12, "mAk": 8, "mA": 14, "mAyI": 24, "mAm": 22, "mAn": 22, "mAsI": 22, "DI": 8, "DIm": 8, "DIn": 16, "DIk": 18, "DIlAr": 20,
    "Yyor": 8, "Yyorum": 9, "Yyorsun": 16, "Yyoruz": 18, "Yyorlar": 20, "(y)AcAk": 18, "(y)AcAğIm": 14, "(y)AcAksIn": 24,
    "(y)AcAğIz": 21, "(y)Ip": 16, "(y)An": 20, "mIş": 18, "sAn": 20, "sAnA": 20, "sAm": 22, "sIn": 22, "(y)AyIm": 16, "(y)AlIm": 18, "(y)In": 22,
    "DIğIm": 20, "DIğIn": 24, "mAdI": 18, "mAdIm": 18, "mAdAn": 24, "mIyor": 16, "mIyorum": 18, "R": 16, "RIm": 16, "RsIn": 22, "RIz": 20,
    "RsAn": 24, "mAz": 24, "mAyAcAk": 30, "mAlI": 24, "mAlIsIn": 28, "mAlIyIm": 26,
}
FEW = {"al", "bil", "bul", "dur", "gel", "gör", "kal", "ol", "öl", "san", "var", "ver", "vur"}


def ended(stem: str, ending: str, sound: str = "", isSoft: bool = False, isFront: bool = False) -> str:
    """A Turkish word with an ending that fits its vowels. `sound` is how it ends when somebody says it."""
    spoken = sound or stem
    vowels = [letter for letter in spoken if letter in VOWELS]
    last = vowels[-1] if vowels else "e"
    if isFront:
        last = {"a": "e", "ı": "i", "o": "ö", "u": "ü"}.get(last, last)
    out, end = "", spoken[-1]
    isStem = True

    def add(letter: str) -> None:
        nonlocal out, end, last, stem, isStem
        if isStem and isSoft and letter in VOWELS:
            stem = stem[:-1] + {"k": "ğ", "g": "ğ", "p": "b", "ç": "c", "t": "d"}[stem[-1]]
        isStem = False
        out += letter
        end = letter
        if letter in VOWELS:
            last = letter

    wide = lambda: "a" if last in "aıou" else "e"
    narrow = lambda: {"a": "ı", "ı": "ı", "e": "i", "i": "i", "o": "u", "u": "u", "ö": "ü", "ü": "ü"}[last]
    at = 0
    while at < len(ending):
        letter = ending[at]
        if letter == "(":
            close = ending.index(")", at)
            inner = ending[at + 1 : close]
            if inner[0] == "-":
                if end not in VOWELS:
                    add(narrow())
            elif end in VOWELS:
                add(inner)
            at = close + 1
            continue
        if letter == "Y":
            # `bekle` becomes `bekliyor`.
            if end in VOWELS:
                stem, vowels = stem[:-1], vowels[:-1]
                last = vowels[-1] if vowels else last
                end = stem[-1]
            add(narrow())
        elif letter == "R":
            if end not in VOWELS:
                add(wide() if len(vowels) == 1 and stem not in FEW else narrow())
            add("r")
        elif letter == "A":
            add(wide())
        elif letter == "I":
            add(narrow())
        elif letter == "D":
            add("t" if end in "fstkçşhp" else "d")
        else:
            add(letter)
        at += 1
    return stem + out


def read(file: pathlib.Path):
    """Each word with how rare it is, and what it is."""
    rare, kind = 0, "word"
    for line in file.read_text(encoding="utf-8").splitlines():
        if line.startswith("="):
            _, number, kind = line.split()
            rare = int(number)
        elif not line.startswith("#"):
            for word in line.split():
                yield word, rare, kind


def forms(word: str, kind: str):
    """What a word looks like with its endings, with how much rarer each form is."""
    stem, _, sound = word.rstrip(MARKS).partition("/")
    yield stem, 0
    if kind == "noun":
        syllables = sum(letter in VOWELS for letter in stem)
        isSoft = "~" in word or not sound and "!" not in word and stem[-1] in "kpç" and syllables > 1 and stem[-2] in VOWELS
        for ending, more in NOUN.items():
            yield ended(stem, ending, sound, isSoft, "*" in word), more
    elif kind == "compound" or kind == "verb":
        for ending, more in (VERB if kind == "verb" else COMPOUND).items():
            yield ended(stem, ending), more


def unpack(data: bytes):
    count, _, places, _ = struct.unpack("<IIII", data[4:20])
    at = 20 + 3 * count
    words, heads = [], [data[20 + 3 * i : 23 + 3 * i] for i in range(count)]
    for length, rare, _ in heads:
        words.append([data[at : at + length].decode(), rare, []])
        at += length
    number = lambda place: int.from_bytes(data[place : place + 3], "little")
    for word, (_, _, follows) in zip(words, heads):
        word[2] = [(number(at + 4 * i), data[at + 4 * i + 3]) for i in range(follows)]
        at += 4 * follows
    table = [(number(at + 7 * i), number(at + 7 * i + 3), data[at + 7 * i + 6]) for i in range(places)]
    at += 7 * places
    after = []
    for older, last, follows in table:
        after.append((older, last, [(number(at + 4 * i), data[at + 4 * i + 3]) for i in range(follows)]))
        at += 4 * follows
    assert at == len(data)
    return words, after


def pack(words, after) -> bytes:
    short = lambda number: number.to_bytes(3, "little")
    pairs = lambda entries: b"".join(short(number) + bytes([rare]) for number, rare in entries)
    texts = [word[0].encode() for word in words]
    head = struct.pack("<IIII", len(words), sum(len(word[2]) for word in words), len(after), sum(len(place[2]) for place in after))
    return b"".join([
        b"CYW2", head,
        b"".join(bytes([len(text), word[1], len(word[2])]) for text, word in zip(texts, words)),
        *texts,
        *(pairs(word[2]) for word in words),
        *(short(older) + short(last) + bytes([len(entries)]) for older, last, entries in after),
        *(pairs(entries) for *_, entries in after),
    ])


def place_in(words, after, new, language: str) -> tuple[bytes, int]:
    """Puts new words where their letters belong. What follows a word is known by numbers, so these change."""
    whole = [(plain(lower(word[0], language)), at, word) for at, word in enumerate(words)]
    whole += [(letters, len(words) + word[1], word) for letters, word in new]
    first, rest = whole[0], sorted(whole[1:], key=lambda entry: entry[:2])
    place = {at: to for to, (_, at, word) in enumerate([first] + rest) if at < len(words) and word is words[at]}
    moved = lambda entries: [(place[number], rare) for number, rare in entries]
    done = [[text, rare, moved(entries)] for _, _, (text, rare, entries) in [first] + rest]
    after = sorted((place[older], place[last], moved(entries)) for older, last, entries in after)
    return pack(done, after), len(done) - 1


def add(language: str) -> str:
    file = OUT / f"words_{language}.bin"
    data = file.read_bytes()
    words, after = unpack(data)
    assert pack(words, after) == data
    known = {lower(word[0], language): word for word in reversed(words)}
    new: dict[str, tuple[str, int]] = {}
    for source in (HERE / "all.txt", HERE / f"{language}.txt"):
        if not source.exists():
            continue
        for word, rare, kind in read(source):
            if source.stem == "all" and language == "tr" and "I" in word:
                # In Turkish, this would be the letter without a dot.
                word = word.lower()
            elif source.stem == "all" and language == "de" and word not in ("online", "offline"):
                word = word[0].upper() + word[1:]
            stem = word.rstrip(MARKS).partition("/")[0]
            # A word that is there says itself how rare its forms are.
            there = known.get(lower(stem, language))
            base = max(rare - 12, min(rare + 12, there[1] if there else rare))
            if there and source.stem == "all" and (there[1] > base or any(map(str.isupper, stem[1:]))):
                there[0] = stem
            if there and there[1] > base:
                there[1] = base
            for form, more in forms(word, kind):
                small = lower(form, language)
                entry = (form, min(215, base + more))
                if small not in known and (small not in new or entry[1] < new[small][1]):
                    new[small] = entry
    data, count = place_in(words, after, [(plain(small), [form, rare, []]) for small, (form, rare) in new.items()], language)
    file.write_bytes(data)
    return f"{language}: {len(new)} words more, {count} in all, {len(data) / 1e6:.1f} MB"


if __name__ == "__main__":
    for language in sys.argv[1:] or LETTERS:
        print(add(language))
