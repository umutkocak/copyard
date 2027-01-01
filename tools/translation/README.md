# Models for the translation

`make.py` writes `android/app/src/main/res/raw/translation.json`, the list of the models the Android app can load. They
are the ones [Mozilla](https://github.com/mozilla/translations) made for Firefox, under the Mozilla Public License 2.0.

```sh
python make.py <folder> [<address>]
```

It puts the files into the folder, about 800 MB for all languages. Mozilla's servers are there for Firefox. So before a
release, the files have to go to a place of our own, whose address is the second argument.
