# Emojis

`make.py` writes `android/app/src/main/res/raw/emoji.txt`, the emojis of the Android keyboard in the order of Unicode.
To run it, get [`emoji-test.txt`](https://unicode.org/Public/emoji/16.0/emoji-test.txt) and give it the path:

```sh
python make.py emoji-test.txt
```

The list is © Unicode, Inc., under the [Unicode License](https://www.unicode.org/license.txt).
