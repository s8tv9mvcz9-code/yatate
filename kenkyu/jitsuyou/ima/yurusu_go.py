# 變換が候補に出し得る語だけの一覧（新字の形）を作る。平假名と漢字假名交じりは核が活用で作るので全て殘す
import re,sys
G=sys.argv[1]; sys.path.insert(0,G+'/ssot')
from kyuji import KYUJI_MAP
INV={v:k for k,v in KYUJI_MAP.items()}; sh=lambda s:''.join(INV.get(c,c) for c in s)
S=set()
import glob
# 核の辭書と、人が決めた表（宛字の 露西亞・燐寸、補遺の 荒城 は ssot/ にしか無い）の、どの欄の語も
for p in sorted(glob.glob(G+'/core/data/**/*.tsv',recursive=True)+glob.glob(G+'/ssot/*.tsv')):
    for l in open(p,encoding='utf-8'):
        if l[0]!='#': S.update(sh(x) for c in l.rstrip('\n').split('\t') for x in re.split('[|/・ ]',c))
KIGOU=set('、。「」『』（）・？！…―ー'); one=re.compile('^[一-鿿々]+$|^[ァ-ヺー]+$'); maze=re.compile('^[一-鿿々ぁ-ゖァ-ヺー]+$')
out=set()
for p in sys.argv[2:]:
    for l in open(p,encoding='utf-8'):
        if l.startswith('\\2'): break
        c=l.rstrip('\n').split('\t')
        if len(c)<2 or c[0][:1]=='\\': continue
        w=c[1]
        if w in KIGOU or (len(w)==1 and maze.match(w)) or (maze.match(w) and (not one.match(w) or w in S)): out.add(w)
# 假名で書くのが矢立の決まりの語と、青空の本文に平假名でしか出ない語の片假名書き（スゴイ）は、表に置かない
out-={'分から','分かり','分かる','分かっ','分かろう','分かれば'}
ao={l.split('\t')[1] for l in open(sys.argv[2],encoding='utf-8') if l.count('\t')==2 and ' ' not in l}
hira=lambda s:''.join(chr(ord(c)-0x60) if 'ァ'<=c<='ヶ' else c for c in s)
kata={w for w in out if re.match('^[ァ-ヺー]{2,}$',w) and w not in ao and hira(w) in ao}; out-=kata
print(len(kata),sorted(kata)[::max(1,len(kata)//60)],file=sys.stderr)
print('\n'.join(sorted(out)))
