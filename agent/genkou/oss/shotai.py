"""書體の附いた字（白拔き・筆記・花文字・獨逸字・角字）の形を shotai.js にする。

元は KaTeX（MIT）の字形。字を借りずに線の形で持つので、何處の端末でも、PDF でも EPUB でも同じ形に出る。
字は枡の眞中に置き、座標は本字一つ分を千とする。作り直し: npm ci の後、pip install fonttools、python3 shotai.py
"""
import json, pathlib
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

KOKO = pathlib.Path(__file__).parent
OO = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
MOTO = {"bb": ("AMS-Regular", OO), "cal": ("Caligraphic-Regular", OO), "scr": ("Script-Regular", OO),
        "frak": ("Fraktur-Regular", OO + OO.lower()), "sf": ("SansSerif-Regular", OO + OO.lower())}
out = {}
for shu, (f, cs) in MOTO.items():
    font = TTFont(KOKO / f"node_modules/katex/dist/fonts/KaTeX_{f}.ttf")
    gs, cmap, em = font.getGlyphSet(), font.getBestCmap(), font["head"].unitsPerEm
    out[shu] = {}
    for c in cs:
        g = gs[cmap[ord(c)]]
        b = BoundsPen(gs); g.draw(b)
        x0, y0, x1, y1 = b.bounds
        s = 1000 / em * 1.08
        s = min(s, 940 / max(x1 - x0, y1 - y0))
        pen = SVGPathPen(gs, ntos=lambda v: str(round(v)))
        g.draw(TransformPen(pen, (s, 0, 0, -s, -(x0 + x1) / 2 * s, 500 + (y0 + y1) / 2 * s)))
        out[shu][c] = [round((x1 - x0) * s / 2), pen.getCommands()]
js = "// shotai.py の作つた物（手で直さない）。書體 → 字 → [幅の半分, 形]。形は KaTeX（MIT）から\nexport const SHOTAI = " + json.dumps(out, separators=(",", ":")) + ";\n"
(KOKO / "shotai.js").write_text(js, encoding="utf-8")
print(len(js))
