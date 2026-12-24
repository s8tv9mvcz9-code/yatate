# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from sweep import *
def dump(path,env):
    e=dict(os.environ); e.update({k:str(v) for k,v in env.items()})
    return subprocess.run([W+'/target/release/examples/heldout_dump',path],capture_output=True,text=True,env=e).stdout.splitlines()
def reach(gold,segs,k):
    pos={0}
    for s in segs:
        c=s.split(':',2)[2].split('|')[:k]
        pos={p+len(x) for p in pos for x in c if gold.startswith(x,p)}
        if not pos: return False
    return len(gold) in pos
if __name__=='__main__':
    D=REPO+'/core/tests/data/'
    for n,p in [('anthy1',W+'/anthy1.tsv'),('anthy3',W+'/anthy3.tsv'),('heldout_bungo',D+'heldout_bungo.tsv'),('heldout_gendai',D+'heldout_gendai.tsv')]:
        for env in ({},{'Y_SHIFT':1000}):
            L=dump(p,env); r=[]
            for k in (1,3,5,10,60):
                r.append(sum(reach(to_kyuji(l.split('\t')[1]),l.split('\t')[2:],k) for l in L))
            print(n,env,len(L),'候補の上位1/3/5/10/全部で届く:',r,[f'{100*x/len(L):.1f}%' for x in r])
