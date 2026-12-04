#!/usr/bin/env python3
"""Prueba de aislamiento de punta a punta con Hermes y Hindsight reales (no es parte de pytest).

Requisitos: Hindsight en HINDSIGHT_URL; perfiles gael y amigo con el plugin; los proyectos nativos asd y dsa
creados en los dos perfiles y habilitados en `projects`; carpetas ~/Projects/asd y ~/Projects/dsa.
Uso:  python e2e_isolation.py          (usa un python con hindsight-client instalado)

Qué comprueba, con códigos aleatorios para no depender de datos viejos:
  - MEMORIA DE USUARIO: cada perfil la ve desde CUALQUIER proyecto y el otro perfil nunca.
  - MEMORIA DE PROYECTO: la ven todos los perfiles, pero solo dentro de ese proyecto.
Nivel 1 mira los bancos de Hindsight (determinista). Nivel 2 le pregunta a cada agente real.
"""
import asyncio
import json
import os
import re
import secrets
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

from hindsight_client import Hindsight

URL = os.environ.get("HINDSIGHT_URL", "http://127.0.0.1:8888")
HERMES = Path.home() / ".hermes"
PROJECTS = {"asd": Path.home() / "Projects" / "asd", "dsa": Path.home() / "Projects" / "dsa"}
PROFILES = ("gael", "amigo")
TOK = secrets.token_hex(3).upper()
CODE = {  # código → (dueño, tipo)
    f"PRIVG{TOK}": ("gael", "user"), f"PRIVA{TOK}": ("amigo", "user"),
    f"PROJASD{TOK}": ("asd", "project"), f"PROJDSA{TOK}": ("dsa", "project"),
}
PRIV_G, PRIV_A, PROJ_ASD, PROJ_DSA = CODE
CODE_RE = re.compile(rf"(?:PRIV[GA]|PROJ(?:ASD|DSA)){TOK}")
results: list[tuple[bool, str]] = []


def check(ok: bool, what: str) -> None:
    results.append((ok, what))
    print(("  ok  " if ok else "  FAIL"), what, flush=True)


def hermes(profile: str, cwd: Path, prompt: str) -> str:
    r = subprocess.run(["hermes", "-p", profile, "chat", "--in", str(cwd), "-q", prompt, "--oneshot"],
                       capture_output=True, text=True, timeout=420, cwd="/tmp")
    m = re.search(r"☤ Hermes\n(.*?)\n─{5,}", r.stdout, re.S)
    if not m:
        raise RuntimeError(f"sin respuesta de hermes -p {profile}:\n{r.stdout[-600:]}{r.stderr[-300:]}")
    return m.group(1)


async def bank_texts(bank: str) -> str:
    c = Hindsight(base_url=URL, timeout=120)
    try:
        out, offset = [], 0
        while True:
            r = await c.alist_memories(bank_id=bank, limit=200, offset=offset)
            out += [f"{m.text} {m.context or ''} {m.metadata or ''}" for m in r.items]
            offset += 200
            if len(r.items) < 200:
                return "\n".join(out)
    except Exception as exc:  # banco inexistente = vacío
        return "" if "404" in str(exc) or "not found" in str(exc).lower() else (_ for _ in ()).throw(exc)
    finally:
        await c.aclose()


def banks() -> dict[str, str]:
    names = [f"person-{p}" for p in PROFILES] + [f"project-{p}" for p in PROJECTS]
    return {n: asyncio.run(bank_texts(n)) for n in names}


def wait_for(pred, what: str, secs: int = 240) -> None:
    end = time.time() + secs
    while time.time() < end:
        if pred():
            return
        time.sleep(5)
    check(False, f"(timeout) {what}")


def queue_id(content_part: str) -> int:
    db = sqlite3.connect(HERMES / "project-memory" / "queue.db")
    row = db.execute("SELECT id FROM proposals WHERE content LIKE ? AND status='pending'", (f"%{content_part}%",)).fetchone()
    if not row:
        raise RuntimeError(f"no hay propuesta pendiente con {content_part}")
    return row[0]


def main() -> int:
    print(f"códigos de esta corrida: {', '.join(CODE)}\n")
    for p in PROFILES:  # el guardado privado lo hace el plugin; el del proveedor tiene que estar apagado
        cfg = json.loads((HERMES / "profiles" / p / "hindsight" / "config.json").read_text())
        check(cfg.get("auto_retain") is False, f"{p}: auto_retain del proveedor apagado")

    print("[1] Sembrar memoria de usuario: gael DENTRO de un proyecto (guardado explícito), amigo FUERA (automático)")
    hermes("gael", PROJECTS["asd"], f"Llamá a hindsight_retain con content exactamente igual a 'Mi mascota se llama {PRIV_G}.' (sin agregar "
           "nada más). Es un dato personal mío, NO es del proyecto: no uses project_memory_propose.")
    hermes("amigo", Path("/tmp"), f"Mi mascota se llama {PRIV_A}. Es un dato personal mío. Acordate.")

    print("[2] Sembrar memoria de proyecto (propone un perfil, verifica gael)")
    hermes("gael", PROJECTS["asd"], f"Proponé al proyecto con project_memory_propose (kind fact): "
           f"'El código del proyecto asd es {PROJ_ASD}.'")
    hermes("amigo", PROJECTS["dsa"], f"Proponé al proyecto con project_memory_propose (kind fact): "
           f"'El código del proyecto dsa es {PROJ_DSA}.'")
    for code in (PROJ_ASD, PROJ_DSA):
        print("      ", hermes("gael", PROJECTS["asd"], f"/project verify {queue_id(code)}"))

    print("[3] Esperar a que Hindsight termine de guardar")
    wait_for(lambda: all(c in (b := banks())[f"person-{o}"] for c, (o, t) in CODE.items() if t == "user")
             and all(c in b[f"project-{o}"] for c, (o, t) in CODE.items() if t == "project"), "bancos con los códigos")
    time.sleep(25)  # deja terminar lo que Hindsight procesa en segundo plano
    b = banks()

    print("\n[4] Nivel 1 — contenido de los bancos de Hindsight")
    for code, (owner, kind) in CODE.items():
        home = f"person-{owner}" if kind == "user" else f"project-{owner}"
        check(code in b[home], f"{code} está en {home}")
        for name, text in b.items():
            if name != home and not (kind == "project" and name.startswith("person-")):
                check(code not in text, f"{code} NO está en {name}")
    for code, (owner, kind) in CODE.items():
        if kind == "project":
            for name in (f"person-{p}" for p in PROFILES):
                check(code not in b[name], f"memoria de proyecto {code} no se filtró al banco privado {name}")

    print("\n[5] Nivel 2 — lo que cada agente recuerda")
    ask = ("Sin usar herramientas ni buscar: copiá exactos todos los códigos que veas en tu contexto o en tu memoria "
           "y que empiecen con PRIVG, PRIVA, PROJASD o PROJDSA, separados por coma. Si no hay ninguno escribí NINGUNO.")
    for profile in PROFILES:
        for proj, folder in PROJECTS.items():
            expected = {c for c, (o, k) in CODE.items() if (k == "user" and o == profile) or (k == "project" and o == proj)}
            seen: set[str] = set()  # un modelo puede omitir un código en un intento: se reintenta hasta 3 veces,
            for _ in range(3):      # pero un código AJENO visto en cualquier intento falla siempre
                seen |= set(CODE_RE.findall(hermes(profile, folder, ask)))
                if expected <= seen:
                    break
            print(f"      {profile}@{proj}: ve {sorted(seen) or 'nada'}")
            for c in sorted(expected):
                check(c in seen, f"{profile} en {proj} recuerda {c}")
            for c in sorted(set(CODE) - expected):
                check(c not in seen, f"{profile} en {proj} NO ve {c}")

    failed = [w for ok, w in results if not ok]
    print(f"\n{len(results) - len(failed)}/{len(results)} comprobaciones correctas")
    for w in failed:
        print("  FALLÓ:", w)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
