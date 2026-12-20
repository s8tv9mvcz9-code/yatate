#!/usr/bin/env python3
"""
pe_exports.py — PE（Windows の DLL）のエクスポート表の名前を一行づつ書き出す（依存ゼロ）。

    python3 scripts/pe_exports.py yatate_windows.dll

windows-ci.yml の「エクスポート表に COM の出口が実在するか」が使ふ。以前は
`x86_64-w64-mingw32-objdump -p` の表示を正規表現で読んでゐたが、ubuntu-latest の runner の
binutils が 2.45 に上がつてから、出口が有るのに「無い」と落ちるやうになつた（手元の 2.41 では
同じ DLL で通る）。表示の書式ではなく **PE の構造そのもの**を読めば、道具の版に依らない。
"""
import struct
import sys


def exports(data: bytes) -> list[str]:
    if data[:2] != b"MZ":
        sys.exit("MZ で始まらない（PE ではない）")
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        sys.exit("PE の署名が無い")
    coff = pe + 4
    nsect = struct.unpack_from("<H", data, coff + 2)[0]
    opt_size = struct.unpack_from("<H", data, coff + 16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", data, opt)[0]
    dd = opt + (112 if magic == 0x20B else 96)  # PE32+ / PE32 のデータディレクトリ
    exp_rva, exp_size = struct.unpack_from("<II", data, dd)
    if exp_rva == 0:
        return []
    sects = []
    for i in range(nsect):
        s = opt + opt_size + i * 40
        vsize, vaddr, rsize, rptr = struct.unpack_from("<IIII", data, s + 8)
        sects.append((vaddr, max(vsize, rsize), rptr))

    def off(rva: int) -> int:
        for vaddr, size, rptr in sects:
            if vaddr <= rva < vaddr + size:
                return rva - vaddr + rptr
        sys.exit(f"RVA {rva:#x} がどの節にも無い")

    e = off(exp_rva)
    # IMAGE_EXPORT_DIRECTORY: +24 NumberOfNames, +32 AddressOfNames
    n_names = struct.unpack_from("<I", data, e + 24)[0]
    names_rva = struct.unpack_from("<I", data, e + 32)[0]
    out = []
    for i in range(n_names):
        name_rva = struct.unpack_from("<I", data, off(names_rva) + i * 4)[0]
        p = off(name_rva)
        out.append(data[p:data.index(b"\0", p)].decode("ascii"))
    return out


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__.split("\n\n")[1])
    with open(sys.argv[1], "rb") as f:
        for name in exports(f.read()):
            print(name)


if __name__ == "__main__":
    main()
