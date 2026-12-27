"""書記（agent/）が /ime/ に出す鍵盤を、LAN の番地（https でない）で配つて試す。

    ./build.sh && python3 lan.py node test_page.mjs http://localhost:4455

番地を YATATE_URL に入れて、渡された命令を走らせる。Foundry も yatate-mcp も要らない。
"""
import ipaddress
import os
import socket
import subprocess
import sys
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "agent"))
import yatate_agent as ya  # noqa: E402

with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
    s.connect(("192.0.2.1", 9))     # 何も送らない。自分の LAN の番地を知るだけ
    ip = s.getsockname()[0]
srv = ThreadingHTTPServer((ip, 0), ya.make_handler(lambda: None, "", [ipaddress.ip_network(ip)]))
threading.Thread(target=srv.serve_forever, daemon=True).start()
url = f"http://{ip}:{srv.server_address[1]}/ime/"
print(f"[*] {url}", flush=True)
sys.exit(subprocess.call(sys.argv[1:], env={**os.environ, "YATATE_URL": url}))
