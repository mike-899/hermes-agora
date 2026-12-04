import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("mig", Path(__file__).parents[1] / "scripts" / "migrate_private_banks.py")
mig = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mig)


def test_dry_run_writes_nothing_and_skips_existing(monkeypatch, capsys):
    posts = []
    docs = {"d1": {"id": "d1", "original_text": "hola", "document_metadata": {"n": 1}, "retain_params": {"event_date": "2026-01-01T00:00:00Z"}},
            "d2": {"id": "d2", "original_text": "chau"}}

    def fake(url, path, body=None):
        if body is not None:
            posts.append(path)
            return {}
        if path == "/banks":
            return {"banks": [{"bank_id": "person-a"}, {"bank_id": "person-b"}]}
        if path.startswith("/banks/person-a/documents?"):
            return {"items": [{"id": "d1"}, {"id": "d2"}], "total": 2}
        if path.startswith("/banks/person-b/documents?"):
            return {"items": [{"id": "d2"}], "total": 1}
        return docs[path.rsplit("/", 1)[1]]

    monkeypatch.setattr(mig, "call", fake)
    mig.migrate("u", "person-a", "person-b", apply=False)
    assert posts == [] and "1 por copiar, 1 ya estaban" in capsys.readouterr().out
    assert mig.to_item(docs["d1"])["metadata"] == {"n": "1"}
    mig.migrate("u", "person-a", "person-b", apply=True)
    assert posts == ["/banks/person-b/memories"]
