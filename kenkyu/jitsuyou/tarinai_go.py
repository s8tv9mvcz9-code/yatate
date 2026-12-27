#!/usr/bin/env python3
"""青空文庫の本文に出るのに、矢立の辞書に無い語を、多い順に出す（通信なし・sudachipy と sudachidict_core が要る）。

    python3 tarinai_go.py aozora.arpa 出口.tsv

aozora.arpa は枝 data/aozora-arpa（sankumi.py が数へた語の三つ組の表。語の区切りは Sudachi の短い単位）。
出口は `log10 確率<TAB>表記（新字新かな）<TAB>読み（片仮名・現代仮名遣ひ）<TAB>品詞<TAB>終止形`。まだ辞書へは入れてゐない。
"""
import os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, 'ssot'))
from kyuji import to_kyuji  # noqa: E402

def main():
    from sudachipy import dictionary, tokenizer
    have = set()
    for p in ('core/data/azookey/jisho.tsv', 'core/data/jisho.tsv', 'core/data/jisho_unidic.tsv', 'ssot/jisho_hoi.tsv'):
        for l in open(os.path.join(ROOT, p), encoding='utf8'):
            if l[0] != '#' and l.count('\t'): have.add(to_kyuji(l.split('\t')[1]))
    rows, on = [], False
    for l in open(sys.argv[1], encoding='utf8'):
        if l.startswith('\\'):
            if on: break
            on = l.startswith('\\1-grams'); continue
        if on and '\t' in l:
            p, w = l.rstrip('\n').split('\t')[:2]
            if re.search('[一-鿿々]', w) and to_kyuji(w) not in have: rows.append((float(p), w))
    tk = dictionary.Dictionary().create(); n = 0
    with open(sys.argv[2], 'w', encoding='utf8') as f:
        for p, w in sorted(rows, reverse=True):
            t = tk.tokenize(w, tokenizer.Tokenizer.SplitMode.C)
            if len(t) == 1 and not t[0].is_oov():
                f.write(f"{p}\t{w}\t{t[0].reading_form()}\t{'-'.join(t[0].part_of_speech()[:2])}\t{t[0].dictionary_form()}\n"); n += 1
    print(f'本文に在つて辞書に無い漢字の語 {len(rows)}・うち Sudachi の一語 {n}')

if __name__ == '__main__': main()
