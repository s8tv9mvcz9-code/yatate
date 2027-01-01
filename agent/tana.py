"""原稿の棚 — 原稿を此の Mac の中のファイルに置く。外へは何も出さない。

    ~/.config/yatate-agent/genkou/<番號>.json        今の原稿（題・版面・段と印）
    ~/.config/yatate-agent/genkou/ato/<番號>/*.json  前の姿（十分より間の空いた書き換への前に一つ、新しい方から 50）
    ~/.config/yatate-agent/genkou/sute/<番號>.json   消した原稿（移すだけで、消し去らない）

場所は YATATE_GENKOU で替へられる。書くのは一時の名へ書いてから置き換へる（途中で止まつても壞れない）。
"""

from __future__ import annotations

import datetime as _dt
import json
import os
import re
import secrets
import shutil
import threading
import time
from pathlib import Path
from typing import Any, Dict, List, Optional

_ID = re.compile(r"^[0-9a-f]{16}$")
_ATO = re.compile(r"^\d{8}T\d{12}$")
ATO_AKI = 600  # 前の姿を殘す間（秒）
ATO_MAX = 50


class Kuichigai(Exception):
    """別の所で先に書き換へられてゐた（版が合はない）。"""

    def __init__(self, rev: int):
        super().__init__("別の端末で書き換へられてゐる")
        self.rev = rev


class Nai(Exception):
    pass


def _ima() -> str:
    return _dt.datetime.now().isoformat(timespec="seconds")


def _oku(p: Path, obj: Any) -> None:
    p.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    tmp = p.with_name(f".{p.name}.{secrets.token_hex(4)}")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, p)


def _jisuu(genkou: Dict[str, Any]) -> int:
    return sum(len(re.sub(r"\s", "", s["m"])) for s in genkou.get("dan") or [] if isinstance(s, dict) and isinstance(s.get("m"), str))


class Tana:
    def __init__(self, dir: Path):
        self.dir = dir
        self.lock = threading.Lock()

    def _michi(self, id: Any, *mae: str) -> Path:
        if not isinstance(id, str) or not _ID.match(id):
            raise Nai("其の原稿は無い")
        return self.dir.joinpath(*mae, id + ".json")

    @staticmethod
    def _yomu(p: Path) -> Dict[str, Any]:
        try:
            d = json.loads(p.read_text("utf-8"))
        except FileNotFoundError:
            raise Nai("其の原稿は無い") from None
        except (OSError, ValueError):
            raise ValueError(f"原稿のファイルが讀めない（{p.name}）") from None
        if not isinstance(d, dict) or not isinstance(d.get("genkou"), dict):
            raise ValueError(f"原稿のファイルの形が違ふ（{p.name}）")
        return d

    def _retsu(self, d: Path) -> List[Dict[str, Any]]:
        out = []
        for p in d.glob("*.json") if d.is_dir() else []:
            if not _ID.match(p.stem):
                continue
            try:
                x = self._yomu(p)
            except (Nai, ValueError):
                continue
            out.append({"id": p.stem, "dai": str(x["genkou"].get("dai") or "")[:200], "toki": str(x.get("toki", "")), "rev": x.get("rev", 0), "ji": _jisuu(x["genkou"])})
        return sorted(out, key=lambda x: x["toki"], reverse=True)

    def tana(self) -> Dict[str, Any]:
        return {"genkou": self._retsu(self.dir), "sute": self._retsu(self.dir / "sute")}

    def yomu(self, id: Any) -> Dict[str, Any]:
        d = self._yomu(self._michi(id))
        return {"id": id, "rev": d.get("rev", 0), "toki": d.get("toki", ""), "genkou": d["genkou"]}

    def nokosu(self, id: Optional[str], rev: Any, genkou: Any) -> Dict[str, Any]:
        """殘す。`id` が無ければ新しい原稿。`rev` が今の版と違へば Kuichigai（書き潰さない）。"""
        if not isinstance(genkou, dict) or not isinstance(genkou.get("dan"), list):
            raise ValueError("genkou は原稿の形（{dai, dan: […]}）")
        with self.lock:
            if id is None:
                id, ima = secrets.token_hex(8), 0
                p = self._michi(id)
            else:
                p = self._michi(id)
                mae = self._yomu(p)
                ima = int(mae.get("rev", 0))
                if ima != rev:
                    raise Kuichigai(ima)
                self._ato(id, p)
            toki = _ima()
            _oku(p, {"rev": ima + 1, "toki": toki, "genkou": genkou})
        return {"id": id, "rev": ima + 1, "toki": toki}

    def _ato(self, id: str, p: Path) -> None:
        d = self.dir / "ato" / id
        aru = sorted(d.glob("*.json")) if d.is_dir() else []
        if aru and time.time() - aru[-1].stat().st_mtime < ATO_AKI:
            return
        d.mkdir(parents=True, exist_ok=True, mode=0o700)
        to = d / (_dt.datetime.now().strftime("%Y%m%dT%H%M%S%f") + ".json")
        shutil.copyfile(p, to)
        os.chmod(to, 0o600)
        for q in aru[: max(0, len(aru) + 1 - ATO_MAX)]:
            q.unlink()

    def ato_retsu(self, id: Any) -> Dict[str, Any]:
        """前の姿の一覽（新しい順）。na は `ato_yomu` に渡す名、toki は其の姿を殘した時"""
        d = self._michi(id).parent / "ato" / id
        out = []
        for p in sorted(d.glob("*.json"), reverse=True) if d.is_dir() else []:
            if not _ATO.match(p.stem):
                continue
            try:
                x = self._yomu(p)
            except (Nai, ValueError):
                continue
            out.append({"na": p.stem, "toki": str(x.get("toki", "")), "ji": _jisuu(x["genkou"])})
        return {"ato": out}

    def ato_yomu(self, id: Any, na: Any) -> Dict[str, Any]:
        if not isinstance(na, str) or not _ATO.match(na):
            raise Nai("其の姿は無い")
        d = self._yomu(self._michi(id).parent / "ato" / id / (na + ".json"))
        return {"toki": d.get("toki", ""), "genkou": d["genkou"]}

    def _utsusu(self, id: Any, mae: List[str], ato: List[str]) -> None:
        with self.lock:
            p, q = self._michi(id, *mae), self._michi(id, *ato)
            if not p.exists():
                raise Nai("其の原稿は無い")
            q.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
            os.replace(p, q)

    def suteru(self, id: Any) -> None:
        self._utsusu(id, [], ["sute"])

    def hirou(self, id: Any) -> None:
        self._utsusu(id, ["sute"], [])
