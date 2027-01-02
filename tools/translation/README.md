# Models for the translation

`make.py` writes `android/app/src/main/res/raw/translation.json`, the list of the models the Android app can load. They
are the ones [Mozilla](https://github.com/mozilla/translations) made for Firefox, under the Mozilla Public License 2.0.

```sh
python make.py <folder> [<address>]
```

It puts the files into the folder, about 900 MB for all languages. Mozilla's servers are there for Firefox, so the app
takes them from a release of our own, whose address is the second argument:
`https://github.com/umutkocak/copyard/releases/download/translation-models-1`. New models need a new release, such as
`translation-models-2`, because nobody can change the files of one that is out. Put them into a draft first.
