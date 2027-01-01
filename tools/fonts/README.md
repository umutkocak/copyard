# Fonts

Copyard is set in [Inter](https://rsms.me/inter/) on Windows, Linux and Android, and in the font of the
system on a Mac. Its name on the phone is set in [Nunito](https://github.com/googlefonts/nunito). Both are
under the SIL Open Font License.

`make.py` cuts the weights and the letters Copyard needs out of the variable fonts, because the whole fonts
are five times as large. To run it, put `Inter[opsz,wght].ttf` and `Nunito[wght].ttf` from
[Google Fonts](https://github.com/google/fonts/tree/main/ofl) next to it as `Inter.ttf` and `Nunito.ttf`:

```sh
pip install fonttools
python make.py
```

Letters of other scripts, such as Chinese, come from a font of the system.
