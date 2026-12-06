// Pizarra por proyecto ($HUB_STATE/wb-<proyecto>.json, formato Excalidraw v2 como web/src/lib/wb/wb.ts). Tools MCP `wb_*` y métodos `hub.wb.*`.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const KINDS: &[&str] = &["rectangle", "ellipse", "line", "arrow", "freedraw"];
const MAX_ELS: usize = 5000;

fn file(state: &Path, project: &str) -> Result<PathBuf> {
    crate::ui::valid_id(project).then_some(()).context("proyecto inválido")?;
    Ok(state.join(format!("wb-{project}.json")))
}

pub fn get(state: &Path, project: &str) -> Result<Value> {
    let p = file(state, project)?;
    Ok(std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({"type": "excalidraw", "version": 2, "elements": []})))
}

pub fn set(state: &Path, project: &str, doc: &Value) -> Result<Value> {
    if doc["elements"].as_array().is_none_or(|a| a.len() > MAX_ELS) {
        bail!("pizarra inválida (elements ausente o más de {MAX_ELS})");
    }
    let p = file(state, project)?;
    std::fs::create_dir_all(state)?;
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(doc)?)?;
    std::fs::rename(tmp, p)?;
    Ok(json!({"ok": true}))
}

fn push(state: &Path, project: &str, mut el: Value) -> Result<Value> {
    let mut d = get(state, project)?;
    let els = d["elements"].as_array_mut().context("pizarra corrupta")?;
    if els.len() >= MAX_ELS {
        bail!("la pizarra está llena ({MAX_ELS} elementos)");
    }
    let id = format!("e{:x}{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos(), els.len());
    el["id"] = json!(id);
    els.push(el);
    set(state, project, &d)?;
    Ok(json!({"id": id}))
}

fn num(a: &Value, k: &str) -> f64 {
    a[k].as_f64().unwrap_or(0.0)
}

fn style(a: &Value) -> Value {
    json!({"strokeColor": a["color"].as_str().unwrap_or("#1e1e1e"), "backgroundColor": a["fill"].as_str().unwrap_or("transparent"), "strokeWidth": 2})
}

/// wb.add_shape: x,y,width,height; line/arrow aceptan `points` relativos.
pub fn add_shape(state: &Path, project: &str, a: &Value) -> Result<Value> {
    let t = a["type"].as_str().unwrap_or("");
    if !KINDS.contains(&t) {
        bail!("type debe ser uno de {KINDS:?}");
    }
    let mut el = style(a);
    el["type"] = json!(t);
    for k in ["x", "y", "width", "height"] {
        el[k] = json!(num(a, k));
    }
    if matches!(t, "line" | "arrow" | "freedraw") {
        el["points"] = a.get("points").cloned().unwrap_or_else(|| json!([[0, 0], [num(a, "width"), num(a, "height")]]));
    }
    push(state, project, el)
}

pub fn add_text(state: &Path, project: &str, a: &Value) -> Result<Value> {
    let t = a["text"].as_str().filter(|t| !t.is_empty() && t.len() <= 2000).context("text vacío o demasiado largo")?;
    let mut el = style(a);
    el["type"] = json!("text");
    el["text"] = json!(t);
    el["x"] = json!(num(a, "x"));
    el["y"] = json!(num(a, "y"));
    el["width"] = json!(t.chars().count() as f64 * 10.0);
    el["height"] = json!(20);
    push(state, project, el)
}

/// wb.update: pisa campos de un elemento por id (id y type no se tocan).
pub fn update(state: &Path, project: &str, id: &str, patch: &Value) -> Result<Value> {
    let mut d = get(state, project)?;
    let el = d["elements"].as_array_mut().context("pizarra corrupta")?.iter_mut().find(|e| e["id"] == id).with_context(|| format!("no existe el elemento '{id}'"))?;
    for (k, v) in patch.as_object().context("patch debe ser un objeto")? {
        if !matches!(k.as_str(), "id" | "type") {
            el[k] = v.clone();
        }
    }
    set(state, project, &d)
}

/// wb.delete: borra elementos por id.
pub fn delete(state: &Path, project: &str, ids: &[&str]) -> Result<Value> {
    let mut d = get(state, project)?;
    let els = d["elements"].as_array_mut().context("pizarra corrupta")?;
    let n = els.len();
    els.retain(|e| !e["id"].as_str().is_some_and(|i| ids.contains(&i)));
    let removed = n - els.len();
    set(state, project, &d)?;
    Ok(json!({"deleted": removed}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_get_clear() {
        let d = std::env::temp_dir().join(format!("hub-wb-{}", std::process::id()));
        add_shape(&d, "p", &json!({"type": "rectangle", "x": 1, "y": 2, "width": 3, "height": 4})).unwrap();
        add_text(&d, "p", &json!({"text": "hola", "x": 0, "y": 0})).unwrap();
        assert!(add_shape(&d, "p", &json!({"type": "mal"})).is_err());
        assert!(add_shape(&d, "../x", &json!({"type": "line"})).is_err());
        assert_eq!(get(&d, "p").unwrap()["elements"].as_array().unwrap().len(), 2);
        let id = add_text(&d, "p", &json!({"text": "x", "x": 0, "y": 0})).unwrap()["id"].as_str().unwrap().to_string();
        update(&d, "p", &id, &json!({"x": 9, "type": "rectangle"})).unwrap();
        let e = get(&d, "p").unwrap()["elements"][2].clone();
        assert_eq!((e["x"].as_i64(), e["type"].as_str()), (Some(9), Some("text")));
        assert!(update(&d, "p", "nada", &json!({})).is_err());
        assert_eq!(delete(&d, "p", &[&id]).unwrap()["deleted"], 1);
        set(&d, "p", &json!({"type": "excalidraw", "version": 2, "elements": []})).unwrap();
        assert_eq!(get(&d, "p").unwrap()["elements"].as_array().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(d);
    }
}
