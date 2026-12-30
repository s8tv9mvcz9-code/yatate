#!/usr/bin/env python3
"""書記の「Word で出す」の檔を、zip・XML と、繋がりの行き先の在る事で確かめる。"""
import posixpath
import sys
import xml.etree.ElementTree as ET
import zipfile

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def main(michi: str) -> None:
    with zipfile.ZipFile(michi) as z:
        assert z.testzip() is None, "zip が壞れてゐる"
        na = set(z.namelist())
        ki = {n: ET.fromstring(z.read(n)) for n in na if n.endswith((".xml", ".rels"))}
    for n, t in ki.items():
        if n.endswith(".rels"):
            moto = posixpath.dirname(posixpath.dirname(n))
            for r in t:
                assert posixpath.join(moto, r.get("Target")) in na, f"{n}: {r.get('Target')} が無い"
    bun = ki["word/document.xml"]
    kumi = bun.find(f".//{W}sectPr/{W}textDirection")
    assert kumi is not None and kumi.get(W + "val") == "tbRl", "縱書きでない"
    ari = {x.get(W + "id") for x in ki["word/footnotes.xml"].iter(W + "footnote")}
    assert {x.get(W + "id") for x in bun.iter(W + "footnoteReference")} <= ari, "註の行き先が無い"
    kata = {x.get(W + "styleId") for x in ki["word/styles.xml"].iter(W + "style")}
    assert {x.get(W + "val") for t in ki.values() for x in t.iter(W + "pStyle")} <= kata, "書式の行き先が無い"
    zentai = "".join(x.text or "" for x in bun.iter(W + "t"))
    for go in sys.argv[2:]:
        assert go in zentai, f"「{go}」が無い"
    print(f"[OK] {michi}: {len(na)} 件・字 {len(zentai)}・ふりがな {len(list(bun.iter(W + 'ruby')))}・註 {len(ari) - 2}")


main(sys.argv[1])
