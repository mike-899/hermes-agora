"""Integración contra un Hindsight real. Se salta sin HINDSIGHT_TEST_URL.
   HINDSIGHT_TEST_URL=http://127.0.0.1:8888 python -m pytest project_memory/tests -q"""

import json
import os
import uuid

import pytest

import project_memory as pm
from project_memory.tests.test_project_memory import FakeCtx, FakeHermes, turn

URL = os.environ.get("HINDSIGHT_TEST_URL")
pytestmark = pytest.mark.skipif(not URL, reason="sin HINDSIGHT_TEST_URL")


def test_propose_verify_recall_against_real_server(tmp_path, monkeypatch):
    project = f"test{uuid.uuid4().hex[:8]}"  # banco nuevo por corrida
    hermes = FakeHermes(tmp_path, monkeypatch)
    common = {"hindsight_url": URL, "admin_persons": ["alice"], "queue_path": str(tmp_path / "q.db"), "timeout": 180}
    ctxs = {}
    for name, projects in (("alice", [project]), ("bob", [project]), ("otro", ["secundaria"])):
        settings = {**common, "projects": projects}
        hermes.use_profile(name, settings)
        ctxs[name] = FakeCtx(name, settings)
        monkeypatch.setattr(pm.core, "person_name", lambda n=name: n)
        pm.register(ctxs[name])
    alice, bob, otro = ctxs["alice"], ctxs["bob"], ctxs["otro"]

    bob.commands["project"](f"use {project}", source=None, session_id="a1")
    res = json.loads(bob.tools["project_memory_propose"](
        {"content": "El equipo decidió desplegar Inari en Hetzner con Docker Compose.", "kind": "decision"},
        session_id="a1"))
    assert turn(bob, "a1", "¿dónde se despliega Inari?") is None  # todavía pendiente

    assert "verificada" in alice.commands["project"](f"verify {res['id']}", source=None, session_id="g1")
    ctx = turn(bob, "a1", "¿dónde se despliega Inari?")
    assert ctx and "Hetzner" in ctx["context"] and "verificado por: alice" in ctx["context"]

    otro.commands["project"](f"use {project}", source=None, session_id="o1")  # no permitido
    assert turn(otro, "o1", "¿dónde se despliega Inari?") is None

    # Hecho escueto: en modo "concise" Hindsight lo descartaba entero (caso "as=d" reportado).
    alice.commands["project"](f"use {project}", source=None, session_id="g1")
    short = json.loads(alice.tools["project_memory_propose"]({"content": "as=d", "kind": "fact"}, session_id="g1"))
    assert "verificada" in alice.commands["project"](f"verify {short['id']}", source=None, session_id="g1")
    found = json.loads(bob.tools["project_memory_recall"]({"query": "¿cuánto vale as?"}, session_id="a1"))
    assert "as=d" in found["memories"], found

    async def texts(client):
        r = await client.arecall(bank_id=f"project-{project}", query="proyecto", types=["observation"], budget="low")
        return [x.text for x in r.results]
    assert pm._hindsight({"hindsight_url": URL, "api_key_env": "X", "timeout": 60}, texts) == []  # sin observaciones

    async def cleanup(client):
        await client.adelete_bank(f"project-{project}")
    pm._hindsight({"hindsight_url": URL, "api_key_env": "X", "timeout": 30}, cleanup)
