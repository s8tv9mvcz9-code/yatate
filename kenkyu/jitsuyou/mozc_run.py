# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import subprocess,re,sys,os
os.environ['HOME']=W+'/mozc/u'
f=sys.argv[1]; qs=[l.rstrip('\n') for l in open(f)]
p=subprocess.Popen(['mozc_emacs_helper'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,bufsize=1)
p.stdout.readline(); eid=0
def cmd(s):
    global eid; eid+=1
    p.stdin.write(f'({eid} {s})\n'); p.stdin.flush(); return p.stdout.readline()
r=cmd('CreateSession'); sid=re.search(r'session-id \. (\d+)',r).group(1)
out=open(f.replace('/in/','/out_'),'w')
for q in qs:
    cmd(f'SendKey {sid} "{q}"'); r=cmd(f'SendKey {sid} space')
    m=re.search(r'\(preedit \. (.*?)\)\(status|\(preedit \. (.*)$',r)
    pre=r[r.find('(preedit'):]; end=pre.find('(candidates'); end2=pre.find('(status')
    pre=pre[:min(x for x in (end,end2,len(pre)) if x>0)]
    vals=re.findall(r'\(value \. "((?:[^"\\]|\\.)*)"\)',pre)
    out.write(''.join(vals)+'\n')
    for _ in range(4): cmd(f'SendKey {sid} escape')
out.close(); p.stdin.close()
