# Emojis

`make.py` writes `android/app/src/main/res/raw/emoji.txt`, the emojis of the Android keyboard in the order of Unicode.
It also writes `emoji_<language>.txt`, by which one can search them. To run it, get
[`emoji-test.txt`](https://unicode.org/Public/emoji/16.0/emoji-test.txt) and, for each language, `annotations.json` from
[`annotations`](https://github.com/unicode-org/cldr-json/tree/main/cldr-json/cldr-annotations-full/annotations) as
`<language>.a.json` and from
[`annotationsDerived`](https://github.com/unicode-org/cldr-json/tree/main/cldr-json/cldr-annotations-derived-full/annotationsDerived)
as `<language>.d.json`:

```sh
python make.py emoji-test.txt <folder>
```

The lists are © Unicode, Inc., under the [Unicode License](https://www.unicode.org/license.txt).
