"""新しく伏せた表と、中身を見て良い練習の表を作る（2026-12-30）。

    python3 mk_fuseta.py        # 作業場 JITSUYOU_W（既定 ~/w）に fuse.tsv（伏せた表）と ren.tsv（練習の表）

元は Anthy 0.4 の corpus.3。前に使つた文（正かなの口語 1,004 文・其の元の 1,500 文・重みを選ぶのに使つた 1,500 文）は除く。
文を核の seiji_seikana で正字正かなへ、讀みを『廣韻』の規則とルビで歷史的假名遣ひへ起こす（mk_seikana.py）。
人の目を通してゐないので、起こし方の殘り（とりあえず・さえ・感じ＝かんじ …）は下の決まりで直し、讀みの決まらない文は除く。
**伏せた表の中身は出さない。** 數だけを區切りごとに一度見る。本文は倉に置かない（LGPL の源に付屬）。
"""
import hashlib, os, re, subprocess, sys
W = os.environ.get('JITSUYOU_W', os.path.expanduser('~/w'))
KOKO = os.path.dirname(os.path.abspath(__file__))
E = os.path.join(KOKO, '..', '..', 'core', 'target', 'release', 'examples')
MAE = sys.argv[1]  # 前に使つた 1,004 文（seikana_1004_minaoshi.tsv。四欄目が元の表記）
KJ = '一-鿿々'
NAOSHI = [
    (r'とりあえず', 'とりあへず'), (r'ゐただ', 'いただ'), (r'ゐたしま', 'いたしま'), (r'かかわらず', 'かかはらず'),
    (r'さえ(?=$|[も、。な' + KJ + r'])', 'さへ'), (r'いえ(?=$|、|ど)', 'いへ'), (r'うわべ', 'うはべ'), (r'そう(?!い)', 'さう'),
    (r'(?<=[のなるいたぬん])よう(?=$|[なにだでと、。])', 'やう'), (r'だろう', 'だらう'), (r'でしよう', 'でせう'), (r'ましよう', 'ませう'),
    (r'つかえ', 'つかへ'), (r'ざなえ', 'ざなへ'), (r'ならえ', 'ならへ'), (r'(?<=[' + KJ + r'])う(?=$|[な、。だべと' + KJ + r'])', 'ふ'),
] + [(r'(?<=[' + KJ + r'ま])' + a + 'う(?=$|[、。とかよぜぞ])', b + 'う') for a, b in zip('こごそとのぼもろ', 'かがさたなばまら')]
rows = [l.rstrip('\n').split('\t') for l in open(W + '/anthy3_rest.tsv')]
mae = {l.split('\t')[3] for l in open(MAE) if l[0] != '#'} | {l.rstrip('\n').split('\t')[1] for l in open(W + '/anthy3.tsv')}
mae |= {s for _, s in rows[:1500]}
new = {}
for y, s in rows[1500:]:
    if s not in mae: new.setdefault(s, y)
open(W + '/shin.tsv', 'w').write(''.join(f'{y}\t{s}\n' for s, y in new.items()))
out = subprocess.run([E + '/seikana_dump', W + '/shin.tsv', '--ookaki'], capture_output=True, text=True, check=True).stdout
sk = []
for l in out.splitlines():
    t = l.split('\t')[1]
    for a, b in NAOSHI: t = re.sub(a, b, t)
    sk.append(t)
open(W + '/shin_sk.txt', 'w').write('\n'.join(sk) + '\n')
subprocess.run([sys.executable, KOKO + '/mk_seikana.py', W + '/shin.tsv', W + '/shin_sk.txt', W + '/shin_out.tsv'], check=True)
fuse, ren = [], []
for l in open(W + '/shin_out.tsv'):
    y, s, gy, gs = l.rstrip('\n').split('\t')
    if '前' in s: y = y.replace('まえ', 'まへ')
    if '感じ' in s: y = y.replace('かんじ', 'かむじ')
    y = y.replace('とちうで', 'とちゆうで').replace('とちうまで', 'とちゆうまで')
    (fuse if int(hashlib.sha1(gs.encode()).hexdigest(), 16) % 3 == 0 else ren).append(f'{y}\t{s}\n')
open(W + '/fuse.tsv', 'w').write(''.join(fuse)); open(W + '/ren.tsv', 'w').write(''.join(ren))
print('伏せた表', len(fuse), '練習の表', len(ren))
