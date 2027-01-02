# Words for the keyboard

`make.py` counts words, and which words follow one or two others, and writes `words_<language>.bin` for the Android keyboard. To
run it, put these files into a folder, for each of `tr en de fr es pt`:

- `sub.<language>.gz`: the first 160 MB of `mono/<language>.txt.gz` of
  [OpenSubtitles 2018](https://opus.nlpl.eu/OpenSubtitles-v2018.php) at OPUS (`pt_br` for Portuguese)
- `tatoeba.<language>.bz2`: `<language>_sentences.tsv.bz2` from the
  [downloads of Tatoeba](https://tatoeba.org/en/downloads), where languages have three letters
- `bad.<language>`: the list of [LDNOOBW](https://github.com/LDNOOBW/List-of-Dirty-Naughty-Obscene-and-Otherwise-Bad-Words),
  words nobody wants to be offered

```sh
python make.py <folder>
python counted.py <folder>
python more.py
```

`counted.py` takes words from two lists OPUS has counted, one of the web and one of more subtitles, so that less usual
forms are there as well. For now, only the Turkish list has them, as the language has the most forms. It says itself
which files it needs.

`more.py` adds the words of `more/`, which films hardly have: names, apps, and what one writes about a flat, school or
a delivery. In Turkish, they get their endings. They are written by hand, so to add a word, put it there and run only this.

`android/licenses/words/LICENSE` names the sources. The lists only hold words and numbers, no sentence of anybody.
Three words in a row are in them only if they were there at least five times.
