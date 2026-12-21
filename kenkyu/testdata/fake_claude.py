#!/usr/bin/env python3
import json, os, subprocess, sys, uuid
args=sys.argv[1:]
print(json.dumps({"type":"system","subtype":"init","session_id":"s-"+os.path.basename(os.getcwd()),"apiKeySource":"none","model":"claude-haiku-5-5"}),flush=True)
# pick a wrong train sentence and add its first ruby pair
rows=[json.loads(l) for l in open("data/base_results.jsonl")]
tr=[l.rstrip("\n").split("\t") for l in open("data/train.tsv")]
lines=[]
for r,t in zip(rows,tr):
    if not r["ok"] and len(t)>3 and t[3]:
        for pair in t[3].split(","):
            k,_,y=pair.partition(":")
            lines.append(f"{y}\t{k}\t50\t自")
shares=open("TASK.md").read()
import re
m=re.search(r"読みの頭が (\S+) 行",shares)
if m:
    sys.path.insert(0,os.environ["KENKYU_LABDIR"]); import lab
    me=re.search(r"あなたは個体 (\w)",shares).group(1)
    lines=[l for l in lines if lab.share_of(l.split("\t")[0])==me]
open("edits.tsv","w").write("\n".join(lines[:5])+"\n")
tool="tools/submit.py" if "submit.py" in shares and "experiment.py" not in shares.split("## 道具")[1].split("##")[0] else "tools/experiment.py"
out=subprocess.run(["python3",tool],capture_output=True,text=True)
sys.stderr.write(out.stdout[:300]+out.stderr[:500])
print(json.dumps({"type":"assistant","message":{"id":str(uuid.uuid4()),"model":"claude-haiku-5-5","usage":{"input_tokens":1000,"output_tokens":100},"content":[{"type":"tool_use","input":{"command":"python3 "+tool}}]}}),flush=True)
print(json.dumps({"type":"result","subtype":"success"}),flush=True)
