# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import sys,os,subprocess,concurrent.futures as cf
from score import *
SETS={}
for f in ['gendai_cases','bungo_cases','heldout_bungo','heldout_gendai']: SETS[f]=load(f)
for f in ['dev','anthy1','anthy3']: SETS[f]=[l.rstrip('\n').split('\t') for l in open(W+f'/{f}.tsv')]
def run(env,f,ex='zz_out'):
    e=dict(os.environ); e.update({k:str(v) for k,v in env.items()})
    o=subprocess.run([W+'/target/release/examples/'+ex],input='\n'.join(r[0] for r in SETS[f])+'\n',capture_output=True,text=True,env=e).stdout.split('\n')
    ok=d=n=0
    for r,x in zip(SETS[f],o):
        dd,w=min((dist(to_kyuji(x),to_kyuji(w)),w) for w in r[1].split('|')); ok+=dd==0; d+=dd;n+=len(w)
    return ok,round(100*(1-d/n),2)
def go(cfgs,sets):
    with cf.ProcessPoolExecutor(4) as p:
        fs={(i,f):p.submit(run,c,f) for i,c in enumerate(cfgs) for f in sets}
        for i,c in enumerate(cfgs): print(c or 'いま',' | '.join(f'{f}:{fs[i,f].result()[0]} {fs[i,f].result()[1]}' for f in sets),flush=True)
