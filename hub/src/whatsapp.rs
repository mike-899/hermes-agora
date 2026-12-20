// WhatsApp (solo anfitrión): chats pendientes y asignación de cada chat a un Bot de persona o de proyecto.
// Estado compartido con la puerta del adaptador (`plugin_agora/whatsapp/agora_gate.py`) en `$HERMES_HOME/agora_whatsapp/`:
// `pending.json` lo escribe la puerta; `routes.json` lo escribe el Hub. El ruteo real a cada perfil lo hace Hermes con
// `gateway.profile_routes`, que el Hub regenera a partir de `routes.json` (las rutas «agora-wa-*» son suyas).
use crate::{bots, bots::hermes_run, ui::valid_id, upstream::Upstream};
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Arc;

fn valid_chat(id: &str) -> bool {
    let Some((local, host)) = id.split_once('@') else { return false };
    id.len() <= 80 && matches!(host, "s.whatsapp.net" | "g.us" | "lid")
        && !local.is_empty() && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

fn read(dir: &Path, name: &str) -> Map<String, Value> {
    std::fs::read(dir.join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write(dir: &Path, name: &str, m: &Map<String, Value>) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(m)?)?;
    std::fs::rename(tmp, dir.join(name))?;
    Ok(())
}

fn short(chat: &str) -> String {
    hex::encode(&Sha256::digest(chat.as_bytes())[..3])
}

/// Chats pendientes (más reciente primero) y chats ya asignados.
pub fn list(dir: &Path) -> Value {
    let routes = read(dir, "routes.json");
    let mut pending: Vec<Value> = read(dir, "pending.json").into_iter().filter(|(k, _)| !routes.contains_key(k))
        .map(|(k, mut v)| { v["chat_id"] = json!(k); v }).collect();
    pending.sort_by_key(|v| std::cmp::Reverse(v["last"].as_u64().unwrap_or(0)));
    let routes: Vec<Value> = routes.into_iter().map(|(k, mut v)| { v["chat_id"] = json!(k); v }).collect();
    json!({"pending": pending, "routes": routes})
}

/// `gateway.profile_routes` para las rutas que tienen perfil.
fn profile_routes(routes: &Map<String, Value>) -> Value {
    Value::Array(routes.iter().filter_map(|(chat, r)| {
        Some(json!({"name": format!("agora-wa-{}", short(chat)), "platform": "whatsapp", "chat_id": chat, "profile": r["profile"].as_str()?}))
    }).collect())
}

async fn apply(dir: &Path, routes: Map<String, Value>) -> Result<()> {
    let old = read(dir, "routes.json");
    write(dir, "routes.json", &routes)?;
    if let Err(e) = hermes_run("default", &["config", "set", "gateway.profile_routes", &profile_routes(&routes).to_string()], "").await {
        let _ = write(dir, "routes.json", &old); // sin config no hay ruteo: no dejar el chat admitido a medias
        return Err(e);
    }
    Ok(())
}

/// kind = person|project; target = persona (solo la del anfitrión) o slug del proyecto; bot = perfil existente (opcional).
pub async fn assign(up: &Arc<Upstream>, dir: &Path, host: &str, p: &Value) -> Result<Value> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").trim();
    let (chat, kind, target) = (s("chat_id"), s("kind"), s("target"));
    if !valid_chat(chat) { bail!("chat inválido"); }
    if !valid_id(target) { bail!("falta la persona o el proyecto"); }
    if !matches!(kind, "person" | "project") { bail!("kind debe ser 'person' o 'project'"); }
    if kind == "person" && target != host && !crate::settings::valid_person(target) { bail!("persona inválida"); }
    let pending = read(dir, "pending.json");
    let name = pending.get(chat).and_then(|e| e["name"].as_str()).unwrap_or(chat).to_string();
    let mut routes = read(dir, "routes.json");
    if kind == "person" && target != host {
        // Otra Persona: su bot vive en su usuario Unix. El adaptador deja el mensaje en el spool y el Hub de esa persona responde.
        routes.insert(chat.into(), json!({"kind": kind, "target": target, "forward": target, "name": name}));
        write(dir, "routes.json", &routes)?; // la puerta lo lee al instante: no hace falta reiniciar el gateway
        return Ok(json!({"forward": target, "restart_gateway": false}));
    }
    let profile = if s("bot").is_empty() {
        let bot = format!("wa-{}-{}", &target[..target.len().min(18)], short(chat)); // un Bot distinto por chat
        let scope = if kind == "project" { "project" } else { "personal" };
        // El nombre sale del chat: si lo quitaron y lo vuelven a asignar, el bot ya existe y se reutiliza.
        match bots::create(up, &json!({"name": bot, "scope": scope, "project": target, "title": format!("WhatsApp · {name}"),
                                       "description": format!("Atiende el chat de WhatsApp «{name}»")})).await {
            Err(e) if e.to_string().contains("already exists") => {}
            r => { r?; }
        }
        bot
    } else if valid_id(s("bot")) { s("bot").to_string() } else { bail!("bot inválido") };
    routes.insert(chat.into(), json!({"kind": kind, "target": target, "profile": profile, "name": name}));
    apply(dir, routes).await?;
    Ok(json!({"profile": profile, "restart_gateway": true})) // profile_routes se lee al arrancar el gateway
}

pub async fn unassign(dir: &Path, p: &Value) -> Result<Value> {
    let chat = p["chat_id"].as_str().unwrap_or("");
    if !valid_chat(chat) { bail!("chat inválido"); }
    let mut routes = read(dir, "routes.json");
    let gone = routes.remove(chat).context("ese chat no está asignado")?;
    let had_profile = gone["profile"].is_string();
    apply(dir, routes).await?;
    Ok(json!({"restart_gateway": had_profile}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_ids() {
        for ok in ["5491122334455@s.whatsapp.net", "120363000000000000@g.us", "123:4@lid"] { assert!(valid_chat(ok), "{ok}"); }
        for bad in ["", "@g.us", "x@evil.com", "a b@g.us", "../x@g.us", "x;y@g.us"] { assert!(!valid_chat(bad), "{bad}"); }
    }

    #[test]
    fn pending_hides_assigned_and_sorts() {
        let d = std::env::temp_dir().join(format!("wa-{}", std::process::id()));
        write(&d, "pending.json", json!({"a@g.us": {"last": 1}, "b@g.us": {"last": 5}, "c@g.us": {"last": 3}}).as_object().unwrap()).unwrap();
        write(&d, "routes.json", json!({"c@g.us": {"kind": "project", "target": "p", "profile": "wa-p"}}).as_object().unwrap()).unwrap();
        let l = list(&d);
        let ids: Vec<&str> = l["pending"].as_array().unwrap().iter().map(|v| v["chat_id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["b@g.us", "a@g.us"]);
        assert_eq!(l["routes"][0]["chat_id"], "c@g.us");
        let r = profile_routes(&read(&d, "routes.json"));
        assert_eq!(r[0]["profile"], "wa-p");
        assert_eq!(r[0]["platform"], "whatsapp");
        let _ = std::fs::remove_dir_all(d);
    }
}
