"""Cuts static weights with the letters of our languages out of the variable fonts."""
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.subset import Subsetter, Options

# Latin with all accents, Greek, Cyrillic, punctuation, currency, arrows and a few signs.
RANGES = [(0x20, 0x24F), (0x259, 0x259), (0x2B0, 0x36F), (0x370, 0x3FF), (0x400, 0x4FF), (0x1E00, 0x1EFF),
          (0x2000, 0x206F), (0x2070, 0x209F), (0x20A0, 0x20C0), (0x2100, 0x214F), (0x2190, 0x21FF),
          (0x2200, 0x22FF), (0x2300, 0x23CF), (0x25A0, 0x25FF), (0x2713, 0x2717), (0xFB00, 0xFB06), (0xFFFD, 0xFFFD)]

def cut(source, axes, target, family, style, ranges, features):
    font = instantiateVariableFont(TTFont(source), axes, updateFontNames=False)
    options = Options()
    options.layout_features = features
    options.name_IDs = ['*']; options.hinting = False; options.notdef_outline = True
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=[c for a, b in ranges for c in range(a, b + 1)])
    subsetter.subset(font)
    for record in list(font['name'].names):
        if record.nameID in (16, 17, 21, 22, 25): font['name'].removeNames(nameID=record.nameID)
    regular = style == 'Regular'
    basic = family if style in ('Regular', 'Bold') else f'{family} {style}'
    names = {1: basic, 2: style if style in ('Regular', 'Bold') else 'Regular', 3: f'{family}-{style}', 4: f'{family} {style}', 6: f"{family.replace(' ', '')}-{style}"}
    if basic != family: names.update({16: family, 17: style})
    for number, text in names.items(): font['name'].setName(text, number, 3, 1, 0x409)
    font.save(target)

FEATURES = ['kern', 'liga', 'calt', 'ccmp', 'locl', 'mark', 'mkmk', 'tnum', 'case']
for weight, style in [(400, 'Regular'), (500, 'Medium'), (600, 'SemiBold'), (700, 'Bold')]:
    cut('Inter.ttf', {'wght': weight, 'opsz': 18}, f'Inter-{style}.ttf', 'Inter', style, RANGES, FEATURES)
# The keyboard of the phone, without what makes the letters stronger.
for weight, style in [(400, 'Regular'), (500, 'Medium')]:
    cut('GoogleSans.ttf', {'wght': weight, 'opsz': 17, 'GRAD': 0}, f'GoogleSans-{style}.ttf', 'Google Sans', style, RANGES, ['kern', 'liga', 'ccmp', 'locl', 'mark', 'mkmk'])
cut('Nunito.ttf', {'wght': 800}, 'Nunito-Wordmark.ttf', 'Nunito', 'ExtraBold', [(0x61, 0x7A), (0x43, 0x43)], ['kern'])
