"""Backend del panel de Desktop: /api/plugins/project-memory/*.

Corre dentro del gateway, fuera de register(ctx). Carga el paquete del plugin desde la carpeta de al lado
(Hermes importa este archivo por ruta) y usa el mismo Service que el comando /project.
Los handlers son `def` (no async): Hermes los corre en un hilo y no bloquean el event loop del gateway.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

from fastapi import APIRouter, HTTPException
from pydantic import BaseModel

_PKG_DIR = Path(__file__).resolve().parent.parent
_PKG_NAME = "hermes_project_memory_backend"


def _package():
    if _PKG_NAME not in sys.modules:
        spec = importlib.util.spec_from_file_location(
            _PKG_NAME, _PKG_DIR / "__init__.py", submodule_search_locations=[str(_PKG_DIR)])
        mod = importlib.util.module_from_spec(spec)
        sys.modules[_PKG_NAME] = mod
        spec.loader.exec_module(mod)
    return sys.modules[_PKG_NAME]


def _service():
    """Service del perfil de esta petición (ctx.rest de Desktop ya viene con el perfil resuelto)."""
    from hermes_cli.config import load_config
    from hermes_constants import get_hermes_home

    pkg = _package()
    home = get_hermes_home()
    entry = ((load_config() or {}).get("plugins", {}).get("entries", {}).get(pkg.PLUGIN_ID) or {})
    settings = entry.get("settings") or {}
    return pkg.Service(lambda k, d: settings.get(k, d), pkg.core.profile_from_home(home), home)


router = APIRouter()


class UseBody(BaseModel):
    session_id: str
    project: str | None = None


class ReviewBody(BaseModel):
    id: int
    decision: str  # "verify" | "reject"


class RecallBody(BaseModel):
    session_id: str = ""
    cwd: str = ""
    query: str


@router.get("/state")
def state(session_id: str = "", cwd: str = ""):
    return _service().snapshot(session_id, cwd)


@router.post("/use")
def use(body: UseBody):
    svc = _service()
    try:
        return {"message": svc.bind(svc.cfg(), body.session_id, body.project or None)}
    except ValueError as exc:
        raise HTTPException(400, str(exc)) from exc


@router.post("/review")
def review(body: ReviewBody):
    # Desktop es una superficie local (como CLI/TUI); los chats de mensajería no llegan a esta API.
    if body.decision not in ("verify", "reject"):
        raise HTTPException(400, "decision debe ser 'verify' o 'reject'")
    svc = _service()
    try:
        return {"message": svc.review(svc.cfg(), body.id, body.decision)}
    except PermissionError as exc:
        raise HTTPException(403, str(exc)) from exc
    except LookupError as exc:
        raise HTTPException(409, str(exc)) from exc
    except RuntimeError as exc:
        raise HTTPException(502, str(exc)) from exc


@router.post("/recall")
def recall(body: RecallBody):
    svc = _service()
    c = svc.cfg()
    project = svc.active(c, body.session_id, body.cwd)
    if not project:
        raise HTTPException(400, svc.no_project_error(c, body.session_id, body.cwd))
    if not body.query.strip():
        raise HTTPException(400, "Falta la búsqueda.")
    try:
        results = svc.recall(c, project, body.query)
    except Exception as exc:
        raise HTTPException(502, f"Hindsight no respondió: {exc}") from exc
    return {"project": project, "results": [
        {"text": r.text, **{k: (r.metadata or {}).get(k, "") for k in ("kind", "author", "verified_by")}}
        for r in results]}
