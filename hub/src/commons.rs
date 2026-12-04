// Instancia común (`commons`, PLAN §"chats compartidos"): miembros con rol y consentimiento para `chats.ask_private`.
// Estado en $HUB_STATE/commons.json (el Hub de la instancia `commons` tiene su propio HUB_STATE).
// Identidad: el actor es el nombre del dispositivo emparejado (main.rs lo impone en `commons.*`; mcp.rs en las tools).
// Entrega: la mediación es del dueño. Un evento `hub.commons.changed` le avisa; en la UI concede o niega y, si concede,
// escribe él mismo el extracto (`answer`). Así el crudo nunca sale de su Hub y no hace falta un puente entre Hubs.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const ROLES: &[&str] = &["lector", "colaborador", "admin"];

fn path(state: &Path) -> PathBuf {
    state.join("commons.json")
}

fn load(state: &Path) -> Value {
    std::fs::read(path(state)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({"members": {}, "asks": []}))
}

fn save(state: &Path, v: &Value) -> Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = path(state).with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    std::fs::rename(tmp, path(state))?;
    Ok(())
}

fn rank(role: &str) -> usize {
    ROLES.iter().position(|r| *r == role).map_or(0, |i| i + 1) // 0 = no es miembro
}

fn need_user(u: &str) -> Result<()> {
    crate::ui::valid_id(u).then_some(()).context("usuario inválido")
}

pub fn members(state: &Path) -> Value {
    load(state)["members"].clone()
}

/// Solo un admin cambia roles. Si todavía no hay miembros, quien llama queda como admin (arranque).
pub fn member_set(state: &Path, actor: &str, user: &str, role: &str) -> Result<Value> {
    need_user(actor)?;
    need_user(user)?;
    if !ROLES.contains(&role) {
        bail!("rol inválido: {ROLES:?}");
    }
    let mut v = load(state);
    let m = v["members"].as_object_mut().unwrap();
    if m.is_empty() {
        m.insert(actor.into(), json!("admin"));
    } else if m.get(actor).and_then(Value::as_str) != Some("admin") {
        bail!("solo un admin cambia roles");
    }
    if m.get(user).and_then(Value::as_str) == Some("admin") && role != "admin" && m.values().filter(|r| *r == "admin").count() == 1 {
        bail!("tiene que quedar al menos un admin");
    }
    m.insert(user.into(), json!(role));
    save(state, &v)?;
    Ok(v["members"].clone())
}

/// `chats.ask_private`: `asker` (colaborador o admin) pide un extracto al asistente privado de `owner`. Queda pendiente
/// hasta que `owner` dé su consentimiento.
pub fn ask_request(state: &Path, asker: &str, owner: &str, chat_id: &str, question: &str) -> Result<Value> {
    let mut v = load(state);
    let role = |u: &str| rank(v["members"][u].as_str().unwrap_or(""));
    if role(asker) < 2 {
        bail!("hace falta rol colaborador o admin");
    }
    if role(owner) == 0 || owner == asker {
        bail!("el dueño tiene que ser otro miembro");
    }
    if question.trim().is_empty() || question.len() > 2000 || chat_id.len() > 128 {
        bail!("pregunta o chat_id inválidos");
    }
    let id = format!("a-{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
    let ask = json!({"id": id, "asker": asker, "owner": owner, "chat_id": chat_id, "question": question, "status": "pending", "answer": null});
    v["asks"].as_array_mut().unwrap().push(ask.clone());
    save(state, &v)?;
    Ok(ask)
}

/// Pedidos que ve `user`: los que le hicieron (para decidir) y los que hizo. Quien pregunta no ve el chat, solo el extracto.
pub fn ask_list(state: &Path, user: &str) -> Value {
    let v = load(state);
    json!(v["asks"].as_array().unwrap().iter().filter(|a| a["owner"] == user || a["asker"] == user).collect::<Vec<_>>())
}

fn with_ask<T>(state: &Path, id: &str, f: impl FnOnce(&mut Value) -> Result<T>) -> Result<T> {
    let mut v = load(state);
    let a = v["asks"].as_array_mut().unwrap().iter_mut().find(|a| a["id"] == id).with_context(|| format!("no existe la petición {id}"))?;
    let r = f(a)?;
    save(state, &v)?;
    Ok(r)
}

/// Solo el dueño concede o niega, y solo una vez.
pub fn ask_resolve(state: &Path, owner: &str, id: &str, allow: bool) -> Result<Value> {
    with_ask(state, id, |a| {
        if a["owner"] != owner || a["status"] != "pending" {
            bail!("solo el dueño resuelve una petición pendiente");
        }
        a["status"] = json!(if allow { "granted" } else { "denied" });
        Ok(a.clone())
    })
}

/// El Hub privado del dueño devuelve el extracto (nunca el crudo). Solo con consentimiento y una vez.
pub fn ask_answer(state: &Path, owner: &str, id: &str, extract: &str) -> Result<Value> {
    with_ask(state, id, |a| {
        if a["owner"] != owner || a["status"] != "granted" {
            bail!("la petición no está concedida por ese dueño");
        }
        if extract.len() > 4000 {
            bail!("el extracto supera 4000 caracteres");
        }
        a["status"] = json!("answered");
        a["answer"] = json!(extract);
        Ok(a.clone())
    })
}

/// Resultado para quien preguntó (la respuesta solo la ve él y el dueño).
pub fn ask_result(state: &Path, asker: &str, id: &str) -> Result<Value> {
    with_ask(state, id, |a| {
        if a["asker"] != asker {
            bail!("esa petición no es tuya");
        }
        Ok(json!({"id": a["id"], "status": a["status"], "answer": a["answer"]}))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_and_consent_flow() {
        let d = std::env::temp_dir().join(format!("hub-commons-{}", std::process::id()));
        member_set(&d, "gael", "gael", "admin").unwrap(); // arranque
        assert!(member_set(&d, "amigo", "amigo", "admin").is_err());
        member_set(&d, "gael", "amigo", "colaborador").unwrap();
        member_set(&d, "gael", "ana", "lector").unwrap();
        assert!(member_set(&d, "gael", "gael", "lector").is_err()); // último admin
        assert!(ask_request(&d, "ana", "gael", "c1", "¿qué dijo?").is_err()); // lector no pregunta
        assert!(ask_request(&d, "amigo", "nadie", "c1", "x").is_err());
        let a = ask_request(&d, "amigo", "gael", "c1", "¿qué dijo?").unwrap();
        let id = a["id"].as_str().unwrap();
        assert!(ask_answer(&d, "gael", id, "x").is_err()); // sin consentimiento
        assert!(ask_resolve(&d, "amigo", id, true).is_err()); // solo el dueño
        ask_resolve(&d, "gael", id, true).unwrap();
        assert!(ask_resolve(&d, "gael", id, false).is_err());
        ask_answer(&d, "gael", id, "resumen").unwrap();
        assert_eq!(ask_result(&d, "amigo", id).unwrap()["answer"], "resumen");
        assert!(ask_result(&d, "ana", id).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}
