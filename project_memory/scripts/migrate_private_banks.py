#!/usr/bin/env python3
"""Copia los documentos de bancos privados `person-<perfil>` a `person-<usuario Unix>` (PLAN §16).

Uso (solo stdlib; por defecto NO escribe nada):
  python migrate_private_banks.py --map person-alice=person-<usuario>            # simulacro
  python migrate_private_banks.py --map person-alice=person-<usuario> --apply    # escribe en el destino

Qué hace: lista los documentos del banco origen (GET /documents), lee el texto original de cada uno y lo
vuelve a guardar en el destino (POST /memories) con el MISMO document_id, fecha, metadata y tags. Hindsight
vuelve a extraer los hechos (usa el LLM del servidor); un documento ya presente en el destino se saltea, así
que se puede repetir sin duplicar. NUNCA borra ni modifica el banco origen.
"""
import argparse
import json
import os
import sys
import urllib.error
import urllib.request


def call(url, path, body=None):
    headers = {"Content-Type": "application/json"}
    if key := os.environ.get("PROJECT_MEMORY_HINDSIGHT_API_KEY"):
        headers["Authorization"] = f"Bearer {key}"
    req = urllib.request.Request(url.rstrip("/") + "/v1/default" + path, headers=headers,
                                 data=None if body is None else json.dumps(body).encode(), method="GET" if body is None else "POST")
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)


def document_ids(url, bank):
    ids, offset = [], 0
    while True:
        page = call(url, f"/banks/{bank}/documents?limit=100&offset={offset}")
        ids += [d["id"] for d in page["items"]]
        offset += 100
        if offset >= page.get("total", 0) or not page["items"]:
            return ids


def to_item(doc):
    """Ítem de retain que reproduce un documento (mismo id, fecha, metadata y tags)."""
    params = doc.get("retain_params") or {}
    item = {"content": doc["original_text"], "document_id": doc["id"],
            "metadata": {k: str(v) for k, v in (doc.get("document_metadata") or {}).items()}}
    if params.get("event_date"):
        item["timestamp"] = params["event_date"]
    if doc.get("tags"):
        item["tags"] = doc["tags"]
    return item


def migrate(url, src, dst, apply):
    have = set(document_ids(url, dst)) if dst in {b["bank_id"] for b in call(url, "/banks")["banks"]} else set()
    todo = skipped = 0
    for did in document_ids(url, src):
        if did in have:
            skipped += 1
            continue
        item = to_item(call(url, f"/banks/{src}/documents/{did}"))
        todo += 1
        print(f"  {'copiar' if apply else 'copiaría'} {did} ({len(item['content'])} caracteres, {item.get('timestamp', 'sin fecha')})")
        if apply:
            call(url, f"/banks/{dst}/memories", {"items": [item], "async": False})
    print(f"{src} -> {dst}: {todo} {'copiados' if apply else 'por copiar'}, {skipped} ya estaban")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", default=os.environ.get("HINDSIGHT_URL", "http://127.0.0.1:8888"))
    ap.add_argument("--map", action="append", required=True, metavar="ORIGEN=DESTINO", help="p. ej. person-alice=person-<usuario>")
    ap.add_argument("--apply", action="store_true", help="escribir en el destino (sin esto es un simulacro)")
    a = ap.parse_args(argv)
    print("MODO:", "APLICAR" if a.apply else "simulacro (no se escribe nada)")
    for m in a.map:
        src, _, dst = m.partition("=")
        if not dst or src == dst:
            sys.exit(f"mapeo inválido (origen y destino deben diferir): {m}")
        migrate(a.url, src, dst, a.apply)


if __name__ == "__main__":
    main()
