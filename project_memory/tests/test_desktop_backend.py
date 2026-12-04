"""Backend REST del panel de Desktop (dashboard/plugin_api.py), con Hermes y Hindsight falsos."""

import importlib.util
from pathlib import Path

import pytest

pytest.importorskip("fastapi")
from fastapi import FastAPI  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402

from project_memory.tests.test_project_memory import env, turn  # noqa: E402,F401  (fixture)

API = Path(__file__).resolve().parent.parent / "dashboard" / "plugin_api.py"


@pytest.fixture
def api(env, monkeypatch):
    spec = importlib.util.spec_from_file_location("pm_plugin_api_test", API)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    # El backend carga su propia copia del paquete: que use el mismo Hindsight falso.
    pkg = mod._package()
    monkeypatch.setattr(pkg, "_hindsight", lambda cfg, op: __import__("asyncio").run(op(env.hs)))
    app = FastAPI()
    app.include_router(mod.router, prefix="/api/plugins/project-memory")
    return TestClient(app)


def as_profile(env, name):
    env.hermes.use_profile(name, env.settings[name])


def test_panel_flow(env, api):
    base = "/api/plugins/project-memory"

    as_profile(env, "amigo")
    st = api.get(f"{base}/state", params={"session_id": "a1", "cwd": ""}).json()
    assert st["profile"] == "amigo" and st["project"] is None and not st["is_admin"]
    assert api.post(f"{base}/use", json={"session_id": "a1", "project": "secundaria"}).status_code == 400
    assert api.post(f"{base}/use", json={"session_id": "a1", "project": "inari"}).status_code == 200
    st = api.get(f"{base}/state", params={"session_id": "a1"}).json()
    assert st["project"] == "inari" and st["source"] == "session"

    # La vinculación hecha desde Desktop es la que ve el hook del turno (mismo perfil, misma sesión).
    env.amigo.tools["project_memory_propose"](
        {"content": "Inari usa Postgres 17 como base de datos principal.", "kind": "decision"}, session_id="a1")
    assert ("project-memory", "queue.changed", {"id": 1, "project": "inari", "status": "pending"}) in env.hermes.events
    st = api.get(f"{base}/state", params={"session_id": "a1"}).json()
    assert [r["id"] for r in st["pending"]] == [1]  # el amigo ve la cola de sus proyectos
    assert api.post(f"{base}/review", json={"id": 1, "decision": "verify"}).status_code == 403

    as_profile(env, "gael")
    st = api.get(f"{base}/state", params={"session_id": "g1"}).json()
    assert st["is_admin"] and len(st["pending"]) == 1
    r = api.post(f"{base}/review", json={"id": 1, "decision": "verify"})
    assert r.status_code == 200 and "verificada" in r.json()["message"]
    assert api.post(f"{base}/review", json={"id": 1, "decision": "verify"}).status_code == 409

    as_profile(env, "amigo")
    found = api.post(f"{base}/recall", json={"session_id": "a1", "query": "base de datos"}).json()
    assert found["results"][0]["verified_by"] == "gael"
    assert "Postgres 17" in turn(env.amigo, "a1")["context"]


def test_recall_without_project_is_400(env, api):
    as_profile(env, "gael")
    r = api.post("/api/plugins/project-memory/recall", json={"session_id": "zz", "query": "x"})
    assert r.status_code == 400
