"""Puerta de Agora para el adaptador de WhatsApp (se copia junto a `adapter.py`; ver `apply.sh`).

Estado compartido con el Hub del anfitrión, en `$HERMES_HOME/agora_whatsapp/`:
  routes.json   chat_id -> {"kind": "person"|"project", "target": ..., "profile": ...}  (lo escribe el Hub)
  pending.json  chat_id -> {"name", "group", "first", "last", "n", "text"}              (lo escribe esta puerta)
Un chat sin ruta no se atiende: queda pendiente hasta que el anfitrión lo asigne desde el menú.
"""
import json
import os
import re
import time
from collections import deque
from pathlib import Path

_HIST_MAX = 40  # mensajes de contexto por grupo; shortcut: solo en memoria, se pierde al reiniciar el gateway
_REPLY_EVERY = 6 * 3600  # la respuesta fija a un chat pendiente se manda como mucho cada 6 h
_history: dict = {}
_cache = {"mtime": None, "routes": {}}

NOTICE = "Todavía no estoy habilitado para este chat. Le avisé al anfitrión; cuando lo asigne te respondo."


def _dir() -> Path:
    return Path(os.environ.get("HERMES_HOME") or Path.home() / ".hermes") / "agora_whatsapp"


def _num(chat_id: str) -> str:
    return re.sub(r"[:@].*$", "", str(chat_id or ""))  # 54911...@s.whatsapp.net / ...:12@lid -> parte local


def routes() -> dict:
    p = _dir() / "routes.json"
    try:
        m = p.stat().st_mtime
    except OSError:
        return {}
    if m != _cache["mtime"]:
        try:
            _cache.update(mtime=m, routes=json.loads(p.read_text()))
        except (OSError, ValueError):
            return _cache["routes"]
    return _cache["routes"]


def route(chat_id: str):
    r = routes()
    if chat_id in r:
        return r[chat_id]
    n = _num(chat_id)
    return next((v for k, v in r.items() if "@g.us" not in k and "@g.us" not in str(chat_id) and _num(k) == n), None)


def forward(chat_id: str):
    """Persona a la que se reenvía el chat (su bot vive en otro usuario Unix), o None."""
    r = route(chat_id)
    return str(r["forward"]) if r and r.get("forward") and not r.get("profile") else None


_SAFE = re.compile(r"[^A-Za-z0-9_.\-]")
_MAX_OUT = 64 * 1024


def _spool() -> Path:
    return Path(os.environ.get("AGORA_WA_SPOOL") or "/srv/hermes-shared/whatsapp")


def spool_in(person: str, data: dict, text: str) -> Path:
    """Deja el mensaje en `<spool>/<persona>/in/<messageId>.json` (atómico) para el Hub de esa persona."""
    d = _spool() / _SAFE.sub("_", person) / "in"
    d.mkdir(parents=True, exist_ok=True)
    mid = str(data.get("messageId") or "") or str(time.time_ns())
    name = (_SAFE.sub("_", mid).lstrip(".") or str(time.time_ns())) + ".json"
    rec = {"chat_id": str(data.get("chatId") or ""), "message_id": mid, "sender": str(data.get("senderName") or _num(data.get("senderId"))),
           "text": text, "group": bool(data.get("isGroup")), "ts": int(time.time())}
    tmp = d / (name + ".tmp")
    tmp.write_text(json.dumps(rec, ensure_ascii=False))
    tmp.replace(d / name)
    return d / name


def spool_out_pending() -> list:
    """[(archivo, {"chat_id","reply_to","text"})] de las salidas de todas las personas; las inválidas se borran."""
    res = []
    for f in sorted(_spool().glob("*/out/*.json")):
        try:
            if f.is_symlink() or not f.is_file() or _SAFE.search(f.name):
                raise ValueError("nombre o tipo inválido")
            if f.stat().st_size >= _MAX_OUT:
                raise ValueError("muy grande")
            o = json.loads(f.read_text())
            if not (isinstance(o, dict) and isinstance(o.get("chat_id"), str) and o["chat_id"] and isinstance(o.get("text"), str)
                    and (o.get("reply_to") is None or isinstance(o["reply_to"], str))):
                raise ValueError("formato inválido")
            res.append((f, o))
        except (OSError, ValueError):
            try:
                f.unlink(missing_ok=True)
            except OSError:  # p. ej. un directorio con nombre .json: se ignora
                pass
    return res


def _write(name: str, obj: dict) -> None:
    d = _dir()
    d.mkdir(parents=True, exist_ok=True)
    tmp = d / (name + ".tmp")
    tmp.write_text(json.dumps(obj, ensure_ascii=False))
    tmp.replace(d / name)


def note_pending(data: dict) -> bool:
    """Registra un chat sin ruta. True si hay que mandarle la respuesta fija ahora."""
    chat = str(data.get("chatId") or "")
    if not chat or chat.endswith(("@broadcast", "@newsletter")) or data.get("fromMe"):
        return False
    try:
        pend = json.loads((_dir() / "pending.json").read_text())
    except (OSError, ValueError):
        pend = {}
    now = int(time.time())
    e = pend.get(chat) or {"first": now, "n": 0, "replied": 0}
    e.update(name=str(data.get("chatName") or data.get("senderName") or chat)[:80], group=bool(data.get("isGroup")),
             last=now, n=e["n"] + 1, text=str(data.get("body") or "")[:200])
    answer = now - e.get("replied", 0) > _REPLY_EVERY
    if answer:
        e["replied"] = now
    pend[chat] = e
    _write("pending.json", dict(list(pend.items())[-200:]))
    return answer


def remember(data: dict) -> None:
    """Guarda un mensaje de grupo que no mencionó al bot, para dárselo como contexto cuando lo mencionen."""
    chat = str(data.get("chatId") or "")
    body = str(data.get("body") or "").strip()
    if body and data.get("messageId"):
        _history.setdefault(chat, deque(maxlen=_HIST_MAX)).append(
            (str(data["messageId"]), str(data.get("senderName") or _num(data.get("senderId"))), body[:500]))


def take_context(chat: str, current_id: str) -> str:
    """Lo dicho en el grupo desde la última vez que el bot respondió, con el id de cada mensaje para poder citarlo."""
    msgs = [m for m in _history.pop(chat, ()) if m[0] != current_id]
    if not msgs:
        return ""
    lines = "\n".join(f"[{i}] {who}: {t}" for i, who, t in msgs)
    return ("[Conversación del grupo hasta ahora. Podés contestar a cada mensaje relevante por separado: "
            "empezá cada respuesta con [[reply:ID]] (el ID entre corchetes del mensaje) y dejá una línea en blanco entre respuestas.]\n"
            f"{lines}\n[Mensaje que te mencionó, id {current_id}]\n")


_DIRECTIVE = re.compile(r"\[\[reply:([A-Za-z0-9_.\-]{4,64})\]\]")


def split_replies(content: str):
    """'[[reply:A]] uno\\n\\n[[reply:B]] dos' -> [(A, 'uno'), (B, 'dos')]; sin directivas -> [(None, content)]."""
    parts = _DIRECTIVE.split(content)
    if len(parts) == 1:
        return [(None, content)]
    out = [(None, parts[0].strip())] if parts[0].strip() else []
    out += [(parts[i], parts[i + 1].strip()) for i in range(1, len(parts), 2) if parts[i + 1].strip()]
    return out
