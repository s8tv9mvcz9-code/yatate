#!/usr/bin/env python3
"""讀む側を一度だけ測る。元の核と新しい核を同じ採點で囘し、**數だけ**を出す（文も行の番號も出さない・殘さない）。

    python3 yomu.py 元の probe 新しい probe

二度目は止まる（控へ $GRAPH_W/yomu_sumi.json）。始めに誤つて見た 43 文（README）を除いた數を並べて出し、そちらを主に讀む。
"""
import concurrent.futures as cf, hashlib, json, os, subprocess, sys, tempfile
import graph
SUMI = graph.W + '/yomu_sumi.json'
def maru(probe, L):
    def f(k):
        with tempfile.NamedTemporaryFile('w', suffix='.tsv') as t:
            t.write('\n'.join(L[k::graph.SORA]) + '\n'); t.flush()
            o = subprocess.run([probe, t.name], capture_output=True, text=True, check=True).stdout.splitlines()
        return [json.loads(x)['ok'] for x in o[:-1]]
    out = [None] * len(L)
    with cf.ThreadPoolExecutor(graph.SORA) as ex:
        for k, r in enumerate(ex.map(f, range(graph.SORA))): out[k::graph.SORA] = r
    return out

def main():
    if os.path.exists(SUMI): sys.exit('讀む側はもう測つた: ' + open(SUMI).read())
    p = graph.W + '/fuu_yomu.tsv'; os.chmod(p, 0o400)
    L = [l for l in open(p, encoding='utf8').read().splitlines() if l and l[0] != '#']
    mita = set(open(graph.W + '/yomu_mita43.txt', encoding='utf8').read().split('\n')) - {''}
    a, b = (maru(x, L) for x in sys.argv[1:3])
    nokori = [l.split('\t')[0] not in mita for l in L]
    d = {}
    for na, f in (('全部', [True] * len(L)), ('見た文を除く', nokori)):
        z = [(x, y) for x, y, k in zip(a, b, f) if k]
        d[na] = dict(文=len(z), 元=sum(x for x, _ in z), 新=sum(y for _, y in z), 得=sum(y and not x for x, y in z), 落=sum(x and not y for x, y in z))
    d['核'] = {n: hashlib.sha256(open(x, 'rb').read()).hexdigest()[:16] for n, x in zip(('元', '新'), sys.argv[1:3])}
    json.dump(d, open(SUMI, 'w'), ensure_ascii=False)
    print(json.dumps(d, ensure_ascii=False))
if __name__ == '__main__': main()
