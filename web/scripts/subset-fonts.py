"""Makes web/src/ui/fonts/*.woff2 from the full fonts: `python web/scripts/subset-fonts.py FOLDER`, with saira.woff2 (variable) and
michroma.woff2 from Google Fonts in FOLDER. Needs fonttools and brotli. A new sign in the interface that is not in TEXT: add it here."""
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

TEXT = "".join(map(chr, range(0x20, 0x7F))) + "\u00a0°²³·×–—‘’“”…−"
OUT = Path(__file__).resolve().parents[1] / "src/ui/fonts"
for name, axes in {"saira": {"wght": (400, 600), "wdth": (100, 112)}, "michroma": None}.items():
    font = TTFont(Path(sys.argv[1]) / f"{name}.woff2")
    if axes:
        font = instantiateVariableFont(font, axes)
    options = Options()
    options.layout_features = ["kern", "liga", "tnum", "mark", "ccmp", "locl"]
    subsetter = Subsetter(options)
    subsetter.populate(text=TEXT)
    subsetter.subset(font)
    font.flavor = "woff2"
    font.save(OUT / f"{name}.woff2")
    print(name, (OUT / f"{name}.woff2").stat().st_size, "bytes")
