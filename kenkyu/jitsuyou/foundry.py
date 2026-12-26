#!/usr/bin/env python3
"""Foundry の Claude Haiku（いま在る口だけ）を、費用の止めつきで使ふ。Mac で回す。

    python3 foundry.py --env ~/bungo-rag/.env --shigoto erabu 候補.jsonl --jougen 5
    python3 foundry.py --env ~/bungo-rag/.env --shigoto wakeru 外れ.jsonl --jougen 5
    python3 foundry.py --chou                       # 帳面の合計だけ見る（呼ばない）
    python3 foundry.py --shigoto erabu 候補.jsonl --karani  # 呼ばずに最悪の費用だけ見積もる

止め（破れないやうに三重）:
 1. 帳面 `~/.yatate-foundry-chou.jsonl` に一回ごとの費用を書く。合計は回をまたいで数へる。
 2. 呼ぶ前に、その一回の**最悪の費用**（入力は字数の 2 倍の語数、出力は max_tokens 一杯）を足して上限を越えるなら呼ばない。
    帳面には呼ぶ前に最悪の額で書き、返つたら実の額へ直す（途中で落ちても少なく数へない）。
 3. 上限は --jougen（この回）と、この調べ全体の 15 USD（ZENTAI、引数では変へられない）の小さい方。
仕事:
 erabu  — 候補から文に合ふものを番号で選ぶ（大きなモデルの上限を測る）。{"id","kana","cands":[[…],…]}（候補は新字新かな）
 wakeru — 矢立の外れを A〜E に分ける（目で分けた数の二人目）。{"id","got","want"}
"""
import argparse, json, os, re, sys, time
ZENTAI = 15.0
CHOU = os.path.expanduser('~/.yatate-foundry-chou.jsonl')
IN, OUT = 1.0 / 1e6, 5.0 / 1e6  # Haiku 4.5 の値段（USD / 語）
SYS = {
    'erabu': '日本語の仮名漢字変換の候補選び。文節ごとに候補が番号つきで並ぶ。文として最も自然な候補の番号を文節の順に選び、'
             '一文ごとに「id: 0 2 1」の形の一行だけを返す。説明は書かない。',
    'wakeru': '仮名漢字変換の外れを分ける。got が出た形、want が正しい形。一件ごとに「id: 記号」の一行だけを返す。\n'
              'A=同じ語の書き方の違ひ（漢字か仮名か・送り仮名・字体） B=助詞や活用の仮名が漢字に化けた・文節の切れ目違ひ '
              'C=同音の別の語で、隣の一、二語を見れば決まる D=同音の別の語で、離れた語や文全体の意味が要る E=この文だけでは決まらない',
}

def rows():
    if not os.path.exists(CHOU): return []
    return [json.loads(l) for l in open(CHOU, encoding='utf8') if l.strip()]
def total():
    last = {}
    for r in rows(): last[r['k']] = r['usd']   # 同じ鍵は後の行（実の額）が正
    return sum(last.values())
def write(k, usd, note):
    with open(CHOU, 'a', encoding='utf8') as f:
        f.write(json.dumps({'k': k, 'usd': round(usd, 6), 'note': note, 't': time.strftime('%F %T')}, ensure_ascii=False) + '\n'); f.flush(); os.fsync(f.fileno())
def env(path):
    e = {}
    for l in open(os.path.expanduser(path), encoding='utf8'):
        m = re.match(r'\s*(?:export\s+)?(CHAT_\w+)\s*=\s*(.*)', l)
        if m: e[m[1]] = m[2].strip().strip('"\'')
    return e
def show(job, r):
    if job == 'wakeru': return f'{r["id"]}: got={r["got"]} want={r["want"]}'
    return f'{r["id"]}: ' + ' / '.join(' '.join(f'{i}={c}' for i, c in enumerate(cs)) for cs in r['cands'])

def main():
    A = argparse.ArgumentParser(); A.add_argument('jsonl', nargs='?'); A.add_argument('--env', default='~/bungo-rag/.env')
    A.add_argument('--shigoto', choices=list(SYS)); A.add_argument('--jougen', type=float, default=3.0); A.add_argument('--taba', type=int, default=20)
    A.add_argument('--chou', action='store_true'); A.add_argument('--karani', action='store_true'); A.add_argument('--out'); x = A.parse_args()
    if x.chou or not x.shigoto: print(f'帳面の合計 {total():.4f} USD / 全体の上限 {ZENTAI} USD'); return
    data = [json.loads(l) for l in open(x.jsonl, encoding='utf8') if l.strip()]
    out = x.out or x.jsonl + '.kotae'; done = set()
    if os.path.exists(out): done = {l.split(':', 1)[0] for l in open(out, encoding='utf8')}
    data = [r for r in data if str(r['id']) not in done]
    tabas = [data[i:i + x.taba] for i in range(0, len(data), x.taba)]
    def worst(t):
        body = '\n'.join(show(x.shigoto, r) for r in t)
        mx = min(4000, 60 + sum(12 + (4 * len(r['cands']) if x.shigoto == 'erabu' else 4) for r in t))
        return body, mx, 2 * (len(SYS[x.shigoto]) + len(body) + 50) * IN + mx * OUT
    est = sum(worst(t)[2] for t in tabas)
    start = total(); cap = min(ZENTAI, start + x.jougen)
    print(f'{len(data)} 件・{len(tabas)} 回・最悪 {est:.3f} USD。帳面 {start:.4f}、止め {cap:.2f} USD')
    if x.karani: return
    e = env(x.env); assert 'anthropic' in e.get('CHAT_ENDPOINT', ''), 'Claude の口ではない'
    assert 'haiku-4-5' in e.get('CHAT_DEPLOYMENT', ''), '値段を決めてあるのは Haiku 4.5 だけ'
    from anthropic import Anthropic
    cl = Anthropic(base_url=e['CHAT_ENDPOINT'], api_key=e['CHAT_API_KEY'], max_retries=0)
    run = time.strftime('%Y%m%d%H%M%S'); fails = 0
    for i, t in enumerate(tabas):
        body, mx, w = worst(t)
        if total() + w > cap: print(f'止め: 次の一回（最悪 {w:.4f}）で上限を越える。{i}/{len(tabas)} 回で終はり'); break
        k = f'{run}-{i}'; write(k, w, '最悪で仮置き ' + x.shigoto)
        try:
            r = cl.messages.create(model=e['CHAT_DEPLOYMENT'], max_tokens=mx, system=SYS[x.shigoto], messages=[{'role': 'user', 'content': body}])
        except Exception as ex:
            fails += 1; print('外れ:', type(ex).__name__)  # 口の番地や鍵が混じり得るので中身は出さない
            if fails >= 3: print('三度続けて外れたので止める'); break
            time.sleep(5 * fails); continue
        fails = 0; write(k, r.usage.input_tokens * IN + r.usage.output_tokens * OUT, x.shigoto)
        ids = {str(q['id']) for q in t}; txt = ''.join(b.text for b in r.content if b.type == 'text')
        with open(out, 'a', encoding='utf8') as f:
            for l in txt.splitlines():
                m = re.match(r'\s*(\S+?)\s*:\s*(.+)', l)
                if m and m[1] in ids: f.write(f'{m[1]}: {m[2].strip()}\n')
    print(f'この回 {total() - start:.4f} USD・合計 {total():.4f} USD')

if __name__ == '__main__': main()
