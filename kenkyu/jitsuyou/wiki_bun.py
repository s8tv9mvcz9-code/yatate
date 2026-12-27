#!/usr/bin/env python3
"""日本語 Wikipedia の控へを流し読みして、地の文だけを一行一文で書く（控へは手元に置かない）。Mac で回す。

    python3 wiki_bun.py 出口.txt --bun 1000000

控へは分かれて置いてある。頭から一つづつ開き、どれからも同じ数の文を取つたら次へ移る（古い記事に片寄らないやうに）。
止まる所: 文が --bun に届いた時・読んだ圧縮のままの量が --saidai GB に届いた時・空きが --aki GB を切つた時。
落とす物: 記事の名前空間のほか・転送・雛形・表・脚注・見出し・箇条書き・「。」で終はらない行・8 字未満と 120 字越え。
本文は CC BY-SA 4.0。**出口の文も、数へた表も、公の倉や枝に上げない**（mac_1227.md の 2 を見る）。
"""
import argparse, bz2, html, os, re, shutil, sys, urllib.request
from xml.etree.ElementTree import XMLPullParser

NE = 'https://dumps.wikimedia.org/jawiki/latest/'
def hiraku(url): return urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'yatate-kenkyu/1.0'}), timeout=60)

def hadaka(t):
    """印を落として地の文にする。"""
    t = re.sub(r'<!--.*?-->|<ref[^>/]*/>|<ref.*?</ref>|<(math|gallery|code|nowiki|syntaxhighlight|score|timeline)\b.*?</\1>', '', t, flags=re.S)
    for a, b in (('{{', '}}'), ('{|', '|}')):
        out, d, i = [], 0, 0
        while i < len(t):
            if t.startswith(a, i): d += 1; i += 2
            elif d and t.startswith(b, i): d -= 1; i += 2
            else:
                if not d: out.append(t[i])
                i += 1
        t = ''.join(out)
    for _ in range(3): t = re.sub(r'\[\[(?:ファイル|画像|File|Image|Category|カテゴリ)[^\[\]]*(?:\[\[[^\[\]]*\]\][^\[\]]*)*\]\]', '', t, flags=re.I)
    t = re.sub(r'\[\[(?:[^\[\]|]*\|)?([^\[\]|]*)\]\]', r'\1', t)
    t = re.sub(r'\[https?://\S+ ?([^\]]*)\]', r'\1', t)
    return html.unescape(re.sub(r"<[^>]+>|'{2,}|__\w+__", '', t))

def bun(t):
    for l in hadaka(t).split('\n'):
        l = l.strip()
        if not l or l[0] in '=*#:;|!{}': continue
        l = re.sub(r'（[^（）]*）|\([^()]*\)', '', l)
        for s in re.findall(r'[^。]+。', l):
            s = s.strip()
            if 8 <= len(s) <= 120 and len(re.findall(r'[ぁ-ん]', s)) * 5 >= len(s) and not re.search(r'[\[\]{}<>|=]|https?:', s): yield s

def kiji(f, yonda):
    """bz2 の流れから、記事の本文を一つづつ。"""
    d = bz2.BZ2Decompressor(); p = XMLPullParser(['start', 'end']); ns = red = None; root = None
    while True:
        c = f.read(1 << 18)
        if not c: return
        yonda[0] += len(c)
        while c:
            p.feed(d.decompress(c)); c = b''
            if d.eof: c = d.unused_data; d = bz2.BZ2Decompressor()
        for ev, e in p.read_events():
            n = e.tag.rsplit('}', 1)[-1]
            if ev == 'start':
                if root is None: root = e
                if n == 'page': ns = red = None
                continue
            if n == 'ns': ns = e.text
            elif n == 'redirect': red = True
            elif n == 'text' and ns == '0' and not red and e.text: yield e.text
            elif n == 'page': root.clear()

def main():
    A = argparse.ArgumentParser(); A.add_argument('out'); A.add_argument('--bun', type=int, default=1000000)
    A.add_argument('--saidai', type=float, default=1.5); A.add_argument('--aki', type=float, default=10); A.add_argument('--moto', nargs='*', help='手元の .xml.bz2（試し用）'); x = A.parse_args()
    aki = lambda: shutil.disk_usage(os.path.dirname(os.path.abspath(x.out))).free / 1e9
    if aki() < x.aki: sys.exit(f'空きが {aki():.1f} GB しか無いので始めない（{x.aki} GB 要る）')
    if x.moto: src = x.moto
    else:
        l = hiraku(NE).read().decode('utf8', 'ignore')
        src = sorted({m for m in re.findall(r'jawiki-latest-pages-articles\d+\.xml-p\d+p\d+\.bz2', l)}, key=lambda s: int(re.search(r'articles(\d+)', s)[1]))
        if not src: sys.exit('分かれた控へが見つからない')
        src = [NE + s for s in src]
    yonda = [0]; n = 0; why = '控へを読み終へた'
    with open(x.out, 'w', encoding='utf8') as o:
        for i, u in enumerate(src):
            quota = n + (x.bun - n) // (len(src) - i) + 1
            with (open(u, 'rb') if x.moto else hiraku(u)) as f:
                for t in kiji(f, yonda):
                    for s in bun(t): o.write(s + '\n'); n += 1
                    if n >= quota or yonda[0] > x.saidai * 1e9: break
            print(f'{os.path.basename(u)}: 文 {n}・読んだ量 {yonda[0] / 1e6:.0f} MB', flush=True)
            if n >= x.bun: why = '文が足りた'; break
            if yonda[0] > x.saidai * 1e9: why = '読む量の上限'; break
            if aki() < x.aki: why = '空きが減つた'; break
    print(f'文 {n}（{why}）→ {x.out}（{os.path.getsize(x.out) / 1e6:.0f} MB）')

if __name__ == '__main__': main()
