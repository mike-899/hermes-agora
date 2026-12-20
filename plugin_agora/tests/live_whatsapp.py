"""Prueba en vivo del adaptador de WhatsApp parchado, con un puente falso (sin WhatsApp, sin modelo).

Usa el adaptador REAL de Hermes + `apply.sh` + `adapter.patch` sobre una copia en una carpeta temporal; nada se instala en ~/.hermes.
Correr con el Python del venv de Hermes:  <venv>/bin/python plugin_agora/tests/live_whatsapp.py [carpeta del adaptador de Hermes]
"""
import asyncio, importlib.util, json, os, shutil, subprocess, sys, tempfile, types
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
HERMES = Path(os.environ.get("HERMES_TREE", Path.home() / ".hermes/hermes-agent"))
SRC = Path(sys.argv[1]) if len(sys.argv) > 1 else HERMES / "plugins/platforms/whatsapp"
T = Path(tempfile.mkdtemp(prefix="wa-live-"))
os.environ.update(HERMES_HOME=str(T / "hh"), AGORA_WA_SPOOL=str(T / "spool"))
sys.path.insert(0, str(HERMES))

# 1) copia del adaptador original + apply.sh real
D = T / "waov"
shutil.copytree(SRC, D, ignore=shutil.ignore_patterns("__pycache__"))
subprocess.run(["sh", str(REPO / "plugin_agora/whatsapp/apply.sh"), str(D)], check=True, capture_output=True)
spec = importlib.util.spec_from_file_location("waov", D / "__init__.py", submodule_search_locations=[str(D)])
pkg = importlib.util.module_from_spec(spec); sys.modules["waov"] = pkg; spec.loader.exec_module(pkg)
from waov import adapter as A  # noqa: E402
from waov import agora_gate as G  # noqa: E402
from aiohttp import web  # noqa: E402
from gateway.config import PlatformConfig  # noqa: E402

sent: list = []
PASS = FAIL = 0


def check(name, ok, extra=""):
    global PASS, FAIL
    PASS += ok; FAIL += not ok
    print(("  ok  " if ok else "  FALLA ") + name + (f"  {extra}" if extra and not ok else ""))


async def fake_bridge(port):
    async def send(r):
        b = await r.json(); sent.append(b)
        return web.json_response({"success": True, "messageId": f"out{len(sent)}"})
    ok = lambda r: web.json_response({"success": True})
    app = web.Application()
    app.add_routes([web.post("/send", send), web.post("/typing", ok), web.post("/read", ok)])
    run = web.AppRunner(app); await run.setup()
    await web.TCPSite(run, "127.0.0.1", port).start()
    return run


def msg(chat, text, mid, group=False, sender="5491100000001@s.whatsapp.net", mentions=False):
    return {"chatId": chat, "chatName": "Grupo Reglamento" if group else "Ana", "isGroup": group, "senderId": sender,
            "senderName": sender.split("@")[0][-4:], "body": text, "messageId": mid, "mentionedIds": ["BOT@s.whatsapp.net"] if mentions else [],
            "botIds": ["BOT@s.whatsapp.net"], "fromMe": False, "timestamp": 1}


async def main():
    port = 39871
    run = await fake_bridge(port)
    import aiohttp
    cfg = PlatformConfig(enabled=True, extra={"bridge_port": port, "dm_policy": "pairing", "group_policy": "allowlist",
                                              "require_mention": True, "session_path": str(T / "sess")})
    a = A.WhatsAppAdapter(cfg)
    a._http_session = aiohttp.ClientSession()
    async def avail(): return None
    a._bridge_unavailable = avail
    routes = T / "hh/agora_whatsapp/routes.json"

    print("1. chat directo sin asignar -> pendiente + respuesta fija")
    ev = await a._build_message_event(msg("5491100000001@s.whatsapp.net", "hola", "m1"))
    await asyncio.sleep(0.3)
    check("no llega al agente", ev is None)
    check("responde la respuesta fija", len(sent) == 1 and G.NOTICE in sent[0]["message"], sent)
    pend = json.loads((T / "hh/agora_whatsapp/pending.json").read_text())
    check("queda pendiente", "5491100000001@s.whatsapp.net" in pend)
    await a._build_message_event(msg("5491100000001@s.whatsapp.net", "hola?", "m2")); await asyncio.sleep(0.2)
    check("no repite la respuesta fija", len(sent) == 1)

    print("2. grupo sin asignar: silencio salvo mención")
    n = len(sent)
    await a._build_message_event(msg("120363@g.us", "charla", "g1", group=True)); await asyncio.sleep(0.2)
    check("sin mención: silencio", len(sent) == n)
    check("el grupo queda pendiente", "120363@g.us" in json.loads((T / "hh/agora_whatsapp/pending.json").read_text()))

    print("3. el anfitrión asigna el chat directo (profile)")
    routes.write_text(json.dumps({"5491100000001@s.whatsapp.net": {"kind": "person", "target": "yo", "profile": "wa-yo-x"}}))
    ev = await a._build_message_event(msg("5491100000001@s.whatsapp.net", "¿qué hora es?", "m3"))
    check("ahora llega al agente", ev is not None and ev.text == "¿qué hora es?", ev)

    print("4. grupo asignado a un proyecto: lee todo, responde si lo mencionan")
    routes.write_text(json.dumps({"5491100000001@s.whatsapp.net": {"profile": "wa-yo-x"}, "120363@g.us": {"kind": "project", "target": "reglamento", "profile": "wa-reglamento-x"}}))
    G._cache["mtime"] = None
    e1 = await a._build_message_event(msg("120363@g.us", "¿Cómo era lo del reglamento?", "3EB0U1", group=True, sender="111@s.whatsapp.net"))
    e2 = await a._build_message_event(msg("120363@g.us", "¿Y cuál era esa idea?", "3EB0U2", group=True, sender="222@s.whatsapp.net"))
    check("sin mención no se dispara", e1 is None and e2 is None)
    e3 = await a._build_message_event(msg("120363@g.us", "@bot ¿podés ayudarnos?", "3EB0U3", group=True, sender="333@s.whatsapp.net", mentions=True))
    check("con mención se dispara", e3 is not None, e3)
    if e3:
        check("trae el contexto con ids", "[3EB0U1]" in e3.text and "[3EB0U2]" in e3.text and "ayudarnos" in e3.text, e3.text)

    print("5. respuestas citadas por mensaje")
    sent.clear()
    r = await a.send("120363@g.us", "[[reply:3EB0U1]] Era así…\n\n[[reply:3EB0U2]] Esta es la idea…\n\n[[reply:3EB0U3]] Listo, ¿algo más?")
    check("3 mensajes, cada uno cita el suyo", [s.get("replyTo") for s in sent] == ["3EB0U1", "3EB0U2", "3EB0U3"], sent)

    print("6. reenvío a otra Persona (spool)")
    routes.write_text(json.dumps({"5491100000009@s.whatsapp.net": {"kind": "person", "target": "ana", "forward": "ana"}}))
    G._cache["mtime"] = None
    ev = await a._build_message_event(msg("5491100000009@s.whatsapp.net", "hola ana-bot", "f1", sender="5491100000009@s.whatsapp.net"))
    check("no se procesa localmente", ev is None)
    files = list((T / "spool/ana/in").glob("*.json"))
    check("queda en el spool de ana", len(files) == 1 and json.loads(files[0].read_text())["text"].endswith("hola ana-bot"), files)
    sent.clear()
    (T / "spool/ana/out").mkdir(parents=True, exist_ok=True)
    (T / "spool/ana/out/f1.json").write_text(json.dumps({"chat_id": "5491100000009@s.whatsapp.net", "reply_to": "f1", "text": "Hola, soy el bot de Ana"}))
    task = asyncio.create_task(a._agora_spool_loop())
    for _ in range(40):
        if sent: break
        await asyncio.sleep(0.1)
    task.cancel()
    check("la respuesta de ana sale por WhatsApp", sent and sent[0]["message"].startswith("Hola, soy el bot") and sent[0].get("replyTo") == "f1", sent)
    check("el out se borra", not (T / "spool/ana/out/f1.json").exists())

    live = os.environ.get("LIVE_HUB_SPOOL")  # carpeta del spool de un Hub real en marcha (su persona = LIVE_HUB_PERSON)
    if live:
        print("7. de punta a punta: adaptador -> spool -> Hub -> asistente real (haiku) -> WhatsApp")
        person = os.environ["LIVE_HUB_PERSON"]
        os.environ["AGORA_WA_SPOOL"] = live
        routes.write_text(json.dumps({"5491100000007@s.whatsapp.net": {"kind": "person", "target": person, "forward": person}}))
        G._cache["mtime"] = None; sent.clear()
        await a._build_message_event(msg("5491100000007@s.whatsapp.net", "¿Cuánto es 6 por 7? Respondé solo el número.", "3EB0LIVE7", sender="5491100000007@s.whatsapp.net"))
        task = asyncio.create_task(a._agora_spool_loop())
        for _ in range(900):
            if sent: break
            await asyncio.sleep(0.2)
        task.cancel()
        check("el asistente contesta por WhatsApp", bool(sent) and "42" in sent[0]["message"], sent)

    await a._http_session.close(); await run.cleanup()


asyncio.run(main())
print(f"\n{PASS} ok, {FAIL} fallas"); shutil.rmtree(T, ignore_errors=True)
sys.exit(1 if FAIL else 0)
