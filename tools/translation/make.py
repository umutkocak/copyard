"""Writes the list of the translation models for the Android app.

    python tools/translation/make.py <folder> [<address>]

The models come from Mozilla, who made them for Firefox. They are put into the folder, because their size and
their hash go into the list. Mozilla's servers are there for Firefox, so a release has to take them from a place
of our own: put the files of the folder there, and give its address. Without one, the list points to Mozilla,
which is only right to try something out.
"""

import concurrent.futures
import hashlib
import json
import pathlib
import sys
import urllib.request

SOURCE = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data"
OUT = pathlib.Path(__file__).parents[2] / "android/app/src/main/res/raw/translation.json"

# English is on one side of every model.
LANGUAGES = "ar de el es fa fr hi id it ja ko nl pl pt ro ru tr uk zh".split()
NAMES = {"model": "model", "lexicalShortlist": "words", "vocab": "vocab", "srcVocab": "vocab.from", "trgVocab": "vocab.to"}
# What Firefox takes for phones, or for everything.
STATES = ["Release Android", "Release"]


def main(folder: pathlib.Path, address: str | None) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    with urllib.request.urlopen(f"{SOURCE}/db/models.json") as answer:
        models = json.load(answer)["models"]

    def chosen(pair: str) -> dict:
        found = [model for state in STATES for model in models[pair] if model["releaseStatus"] == state]
        # Of two that are out, the larger one translates better.
        return max((m for m in found if m["releaseStatus"] == found[0]["releaseStatus"]), key=lambda m: m["files"]["model"]["uncompressedSize"])

    def describe(name: str, path: str) -> dict:
        file = folder / path.rsplit("/", 1)[1]
        if not file.exists():
            part = file.with_suffix(".part")
            urllib.request.urlretrieve(f"{SOURCE}/{path}", part)
            part.rename(file)
        return {
            "name": name,
            "url": f"{address.rstrip('/')}/{file.name}" if address else f"{SOURCE}/{path}",
            "size": file.stat().st_size,
            "sha256": hashlib.sha256(file.read_bytes()).hexdigest(),
        }

    pairs = [pair for language in LANGUAGES for pair in (f"{language}-en", f"en-{language}")]
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        jobs = {pair: [pool.submit(describe, NAMES[kind], file["path"]) for kind, file in sorted(chosen(pair)["files"].items()) if kind in NAMES] for pair in pairs}
        listed = {pair: [job.result() for job in files] for pair, files in jobs.items()}
    names = [file["url"].rsplit("/", 1)[1] for files in listed.values() for file in files]
    assert len(names) == len(set(names)), "two files have the same name"
    OUT.write_text(json.dumps(listed, indent=1) + "\n", encoding="utf-8", newline="\n")
    print({pair: round(sum(file["size"] for file in files) / 1e6) for pair, files in listed.items()})


main(pathlib.Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else None)
