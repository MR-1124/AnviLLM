"""Makes the small copies of Geist and Source Serif 4 in fonts/.

    python3 tools/make_fonts.py FOLDER

FOLDER holds the .ttf files from github.com/vercel/geist-font (fonts/Geist/ttf) and
github.com/adobe-fonts/source-serif (release/TTF). Needs fontTools.
"""

import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

ROOT = Path(__file__).parent.parent
FILES = {
    "Geist-Regular": ("LC Geist", "geist-400"),
    "Geist-Medium": ("LC Geist", "geist-500"),
    "Geist-SemiBold": ("LC Geist", "geist-600"),
    "SourceSerif4-Regular": ("LC Serif", "serif-400"),
    "SourceSerif4-Semibold": ("LC Serif", "serif-600"),
}
# Signs that models write often, and what stands in where a font lacks them.
STAND_INS = {0x2010: 0x2D, 0x2011: 0x2D, 0x2015: 0x2014, 0x202F: 0xA0, 0x2009: 0x20, 0x200A: 0x20, 0x2002: 0x20, 0x2003: 0x20}
# Of the names, only copyright and license stay as they are. The license wants another name for a
# changed font.
KEPT_NAMES = {0, 5, 13, 14}


def wanted():
    """The letters of the built-in Inter, and every sign that a formula can turn into."""
    signs = set(TTFont(ROOT / "fonts/sans-400.ttf").getBestCmap())
    for file in (ROOT / "src/formulas").rglob("*.rs"):
        signs |= {ord(letter) for letter in file.read_text() if ord(letter) > 0x7F}
    return signs


def make(source, family, name):
    font = TTFont(source)
    for table in font["cmap"].tables:
        if table.isUnicode():
            for sign, instead in STAND_INS.items():
                if sign not in table.cmap and instead in table.cmap:
                    table.cmap[sign] = table.cmap[instead]
    options = Options(hinting=False, layout_features=["kern", "liga", "mark", "mkmk", "ccmp", "locl", "calt"])
    options.name_IDs = ["*"]
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=wanted())
    subsetter.subset(font)
    names = font["name"]
    names.names = [entry for entry in names.names if entry.nameID in KEPT_NAMES]
    weight = {400: "Regular", 500: "Medium", 600: "SemiBold"}[font["OS/2"].usWeightClass]
    texts = {1: family, 2: weight, 3: f"{family}-{weight}", 4: f"{family} {weight}", 6: f"{family}-{weight}".replace(" ", "")}
    for identity, text in texts.items():
        names.setName(text, identity, 3, 1, 0x409)
    out = ROOT / "fonts" / f"{name}.ttf"
    font.save(out)
    print(out.name, out.stat().st_size)


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for file, (family, name) in FILES.items():
        make(folder / f"{file}.ttf", family, name)
