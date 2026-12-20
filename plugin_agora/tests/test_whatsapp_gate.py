"""Puerta de WhatsApp: chats sin ruta quedan pendientes, los asignados pasan, y las respuestas se parten por [[reply:ID]]."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "whatsapp"))
import agora_gate as g  # noqa: E402


def test_pending_then_route(tmp_path, monkeypatch):
    monkeypatch.setenv("HERMES_HOME", str(tmp_path))
    g._cache.update(mtime=None, routes={})
    d = {"chatId": "1203@g.us", "chatName": "Grupo", "isGroup": True, "body": "hola"}
    assert g.route("1203@g.us") is None
    assert g.note_pending(d) is True    # primera vez: respuesta fija
    assert g.note_pending(d) is False   # no repetirla
    assert json.loads((tmp_path / "agora_whatsapp/pending.json").read_text())["1203@g.us"]["n"] == 2
    (tmp_path / "agora_whatsapp/routes.json").write_text(json.dumps({"1203@g.us": {"profile": "wa-x"}, "549111@s.whatsapp.net": {"profile": "wa-y"}}))
    assert g.route("1203@g.us")["profile"] == "wa-x"
    assert g.route("549111:7@lid")["profile"] == "wa-y"  # mismo número, otro sufijo
    assert g.route("549222@s.whatsapp.net") is None


def test_group_context_and_split():
    g._history.clear()
    for i, t in (("m1", "¿Cómo era lo del reglamento?"), ("m2", "¿Y cuál era esa idea?")):
        g.remember({"chatId": "c@g.us", "messageId": i, "senderName": "U", "body": t})
    ctx = g.take_context("c@g.us", "m3")
    assert "[m1] U:" in ctx and "[m2] U:" in ctx and "id m3" in ctx
    assert g.take_context("c@g.us", "m4") == ""  # se consume
    assert g.split_replies("[[reply:m1xx]] uno\n\n[[reply:m2xx]] dos") == [("m1xx", "uno"), ("m2xx", "dos")]
    assert g.split_replies("sin citas") == [(None, "sin citas")]


def test_forward_and_spool(tmp_path, monkeypatch):
    monkeypatch.setenv("HERMES_HOME", str(tmp_path))
    monkeypatch.setenv("AGORA_WA_SPOOL", str(tmp_path / "sp"))
    g._cache.update(mtime=None, routes={})
    (tmp_path / "agora_whatsapp").mkdir()
    (tmp_path / "agora_whatsapp/routes.json").write_text(json.dumps(
        {"549333@s.whatsapp.net": {"forward": "ana"}, "549111@s.whatsapp.net": {"profile": "wa-y", "forward": "x"}}))
    assert g.forward("549333:5@lid") == "ana"
    assert g.forward("549111@s.whatsapp.net") is None and g.forward("otro@s.whatsapp.net") is None
    f = g.spool_in("ana", {"chatId": "549333@s.whatsapp.net", "messageId": "../A1/b", "senderName": "Ana", "isGroup": False}, "hola")
    assert f.parent == tmp_path / "sp/ana/in" and f.name == "_A1_b.json"
    rec = json.loads(f.read_text())
    assert (rec["chat_id"], rec["message_id"], rec["sender"], rec["text"], rec["group"]) == ("549333@s.whatsapp.net", "../A1/b", "Ana", "hola", False)
    assert not list(f.parent.glob("*.tmp"))
    out = tmp_path / "sp/ana/out"
    out.mkdir()
    (out / "ok.json").write_text(json.dumps({"chat_id": "c", "reply_to": None, "text": "r"}))
    (out / "malo.json").write_text("{no")
    (out / "tipo.json").write_text(json.dumps({"chat_id": 1, "text": "r"}))
    (out / "grande.json").write_text(json.dumps({"chat_id": "c", "text": "x" * 70000}))
    (out / "dir.json").mkdir()
    pend = g.spool_out_pending()
    assert [(p.name, o["text"]) for p, o in pend] == [("ok.json", "r")]
    assert sorted(p.name for p in out.iterdir()) == ["dir.json", "ok.json"]  # inválidos descartados (el directorio se ignora)
