// Configuración de la persona (menú Ajustes): escrituras con allowlist, dispositivos, proyectos, usuarios (solo anfitrión).
// Nada acá reenvía claves arbitrarias: cada escritura valida clave y valor antes de tocar disco o llamar a `hermes`/`agora`.
use crate::{bots::hermes_run, devices, ui::valid_id};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const SOUL_MAX: usize = 20_000;
enum Kind { Enum(&'static [&'static str]), Int(u32, u32), Text }
/// Claves de config.yaml del asistente que la UI puede escribir (con `hermes config set`). Todo lo demás se rechaza.
const EDITABLE: &[(&str, Kind)] = &[
    ("approvals.mode", Kind::Enum(&["manual", "smart", "off"])),
    ("agent.reasoning_effort", Kind::Enum(&["none", "minimal", "low", "medium", "high", "xhigh"])),
    ("agent.max_turns", Kind::Int(1, 500)),
    ("model.default", Kind::Text),
];

/// Valor ya validado como argumento de `hermes config set`.
fn check_value(key: &str, v: &Value) -> Result<String> {
    let kind = &EDITABLE.iter().find(|(k, _)| *k == key).with_context(|| format!("clave no editable: {key}"))?.1;
    let s = match v { Value::String(s) => s.trim().to_string(), Value::Number(n) => n.to_string(), _ => bail!("valor inválido para {key}") };
    match kind {
        Kind::Enum(ok) if ok.contains(&s.as_str()) => Ok(s),
        Kind::Int(a, b) if s.parse::<u32>().is_ok_and(|n| (*a..=*b).contains(&n)) => Ok(s),
        Kind::Text if !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:/@".contains(&b)) => Ok(s),
        _ => bail!("valor inválido para {key}"),
    }
}

/// Persona = nombre de usuario Unix: minúsculas, sin reservados. Se valida antes de llamar a `agora`.
pub fn valid_person(n: &str) -> bool {
    let b = n.as_bytes();
    !b.is_empty() && b.len() <= 32 && b[0].is_ascii_lowercase() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-' || *c == b'_')
        && !matches!(n, "root" | "commons" | "hermes-agent")
}

fn is_host() -> bool { std::env::var("HUB_HOST").is_ok_and(|v| v == "1") }
fn need_host() -> Result<()> { if is_host() { Ok(()) } else { bail!("solo el anfitrión puede administrar usuarios") } }
fn home() -> PathBuf { std::env::var_os("HERMES_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".hermes")) }

/// Valor de una clave anidada (`a.b`) en un YAML simple de mapas, sin dependencias.
fn yaml_get(text: &str, key: &str) -> Option<String> {
    let want: Vec<&str> = key.split('.').collect();
    let mut stack: Vec<(usize, &str)> = vec![];
    for l in text.lines() {
        let t = l.trim_start();
        let Some((k, v)) = t.split_once(':').filter(|_| !t.starts_with('#') && !t.starts_with('-')) else { continue };
        let ind = l.len() - t.len();
        while stack.last().is_some_and(|(i, _)| *i >= ind) { stack.pop(); }
        let mut path: Vec<&str> = stack.iter().map(|(_, k)| *k).collect();
        path.push(k.trim());
        if path == want { return Some(v.trim().trim_matches(|c| c == '"' || c == '\'').to_string()).filter(|s| !s.is_empty()); }
        if want.starts_with(&path) { stack.push((ind, k.trim())); }
    }
    None
}

fn name_file(state: &Path) -> PathBuf { state.join("assistant-name.txt") }

fn get(state: &Path, device: &str) -> Value {
    let cfg = std::fs::read_to_string(home().join("config.yaml")).unwrap_or_default();
    let values: serde_json::Map<String, Value> = EDITABLE.iter().map(|(k, _)| (k.to_string(), json!(yaml_get(&cfg, k)))).collect();
    json!({"person": std::env::var("USER").unwrap_or_default(), "home": std::env::var("HOME").unwrap_or_default(), "host": is_host(), "device": device, "version": env!("CARGO_PKG_VERSION"),
           "assistant": {"name": std::fs::read_to_string(name_file(state)).unwrap_or_default().trim(),
                         "soul": std::fs::read_to_string(home().join("SOUL.md")).unwrap_or_default()},
           "values": values})
}

async fn set(state: &Path, p: &Value) -> Result<Value> {
    let (key, v) = (p["key"].as_str().unwrap_or(""), &p["value"]);
    match key {
        "assistant.name" => {
            let n = v.as_str().unwrap_or("").trim();
            if n.chars().count() > 40 || n.chars().any(char::is_control) { bail!("nombre inválido (máx. 40 caracteres)"); }
            std::fs::create_dir_all(state)?;
            std::fs::write(name_file(state), n)?;
        }
        "assistant.soul" => {
            let t = v.as_str().context("falta el texto")?;
            if t.len() > SOUL_MAX { bail!("el alma es demasiado larga (máx. {SOUL_MAX} caracteres)"); }
            std::fs::create_dir_all(home())?;
            std::fs::write(home().join("SOUL.md"), t)?;
        }
        _ => { let val = check_value(key, v)?; hermes_run("default", &["config", "set", key, &val], "").await?; }
    }
    Ok(json!({"ok": true}))
}

fn device_ok(n: &str) -> Result<()> {
    if n.is_empty() || n.len() > 64 || n.chars().any(char::is_control) || n == "hermes-agent" { bail!("nombre de dispositivo inválido"); }
    Ok(())
}

async fn agora(args: &[&str], stdin: &str, sudo: bool) -> Result<String> {
    use tokio::io::AsyncWriteExt;
    let bin = std::env::var("AGORA_BIN").unwrap_or_else(|_| "/usr/local/bin/agora".into());
    let mut c = if sudo { let mut c = tokio::process::Command::new("sudo"); c.args(["-n", &bin]); c } else { tokio::process::Command::new(&bin) };
    let mut child = c.args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn()?;
    let mut si = child.stdin.take().context("sin stdin")?;
    let input = stdin.to_string();
    tokio::spawn(async move { let _ = si.write_all(input.as_bytes()).await; });
    let out = tokio::time::timeout(std::time::Duration::from_secs(900), child.wait_with_output()).await.map_err(|_| anyhow::anyhow!("`agora` tardó demasiado"))??;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() { bail!("{}", text.lines().last().unwrap_or("falló `agora`")); }
    Ok(text)
}

/// GET /health de Hindsight por TCP crudo (sin cliente HTTP): true si responde 200.
async fn health(url: &str) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let hp = url.trim_start_matches("http://").trim_end_matches('/');
    let go = async {
        let mut s = tokio::net::TcpStream::connect(hp).await.ok()?;
        s.write_all(format!("GET /health HTTP/1.0\r\nHost: {hp}\r\n\r\n").as_bytes()).await.ok()?;
        let mut b = [0u8; 16];
        s.read_exact(&mut b[..12]).await.ok()?;
        Some(b.starts_with(b"HTTP/1.") && &b[8..12] == b" 200")
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), go).await.ok().flatten().unwrap_or(false)
}

fn project_arg(p: &Value) -> Result<&str> {
    let s = p["project"].as_str().unwrap_or("");
    if valid_id(s) { Ok(s) } else { bail!("proyecto inválido") }
}

/// WhatsApp: solo el anfitrión. La identidad es el usuario Unix de este Hub, nunca un parámetro del cliente.
pub async fn whatsapp(up: &std::sync::Arc<crate::upstream::Upstream>, m: &str, p: &Value) -> Result<Value> {
    if !is_host() { bail!("solo el anfitrión puede configurar WhatsApp"); }
    let dir = home().join("agora_whatsapp");
    match m {
        "whatsapp.list" => Ok(crate::whatsapp::list(&dir)),
        "whatsapp.assign" => crate::whatsapp::assign(up, &dir, &std::env::var("USER").unwrap_or_default(), p).await,
        "whatsapp.unassign" => crate::whatsapp::unassign(&dir, p).await,
        _ => bail!("método desconocido: {m}"),
    }
}

pub async fn dispatch(state: &Path, m: &str, p: &Value, device: &str) -> Result<Value> {
    match m {
        "settings.get" => Ok(get(state, device)),
        "settings.set" => set(state, p).await,
        "settings.devices" => Ok(json!({"devices": devices::load(state).iter().filter(|d| d.name != "hermes-agent").map(|d| json!({"name": d.name, "created": d.created})).collect::<Vec<_>>()})),
        "settings.pair" => {
            let n = p["name"].as_str().unwrap_or("").trim();
            device_ok(n)?;
            devices::revoke(state, n)?; // como `agora pair`: si ya existía, se reemplaza
            let token = devices::pair(state, n)?;
            let base = std::env::var("HUB_PUBLIC_URL").unwrap_or_else(|_| format!("http://{}", std::env::var("HUB_ADDR").unwrap_or_else(|_| "127.0.0.1:7001".into())));
            let url = format!("{}/#token={token}", base.trim_end_matches('/'));
            Ok(json!({"name": n, "token": token, "qr": devices::qr_svg(&url), "url": url}))
        }
        "settings.revoke" => {
            let n = p["name"].as_str().unwrap_or("");
            device_ok(n)?;
            Ok(json!({"ok": devices::revoke(state, n)?}))
        }
        "settings.memory" => {
            let url = std::env::var("HINDSIGHT_URL").unwrap_or_else(|_| "http://127.0.0.1:8888".into());
            // La cola de propuestas vive en el plugin y todavía no se expone por RPC: la UI lo muestra como pendiente.
            Ok(json!({"hindsight": health(&url).await, "proposals": null}))
        }
        "settings.projects" => {
            let out = agora(&["project", "list"], "", false).await?;
            let me = std::env::var("USER").unwrap_or_default();
            let projects: Vec<Value> = out.lines().filter_map(|l| {
                let (head, tail) = l.rsplit_once("  (")?;
                let (slug, dir) = head.split_once(char::is_whitespace)?;
                let admin = tail.strip_prefix("admin: ")?.trim_end_matches(')');
                Some(json!({"slug": slug, "dir": dir.trim(), "admin": admin, "isAdmin": admin == me}))
            }).collect();
            Ok(json!({"projects": projects}))
        }
        "settings.members" => {
            let out = agora(&["project", "members", project_arg(p)?], "", false).await?;
            let f = |k: &str| out.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
            Ok(json!({"admin": f("admin:"), "members": f("miembros:").split_whitespace().collect::<Vec<_>>()}))
        }
        "settings.member" => {
            let (who, op) = (p["person"].as_str().unwrap_or(""), p["op"].as_str().unwrap_or(""));
            if !valid_person(who) { bail!("persona inválida"); }
            let sub = match op { "add" => "add-member", "remove" => "remove-member", _ => bail!("operación inválida") };
            agora(&["project", sub, project_arg(p)?, who], "", false).await?; // `agora` exige que quien llama sea el admin
            Ok(json!({"ok": true}))
        }
        "settings.users" => {
            need_host()?;
            let g = std::fs::read_to_string("/etc/group").unwrap_or_default();
            let line = g.lines().find(|l| l.starts_with("hermes-mem:")).unwrap_or("");
            Ok(json!({"users": line.rsplit(':').next().unwrap_or("").split(',').filter(|u| valid_person(u) || *u == "commons").collect::<Vec<_>>()}))
        }
        "settings.user.add" => {
            need_host()?;
            let n = p["name"].as_str().unwrap_or("");
            if !valid_person(n) { bail!("nombre inválido: minúsculas, números, - o _ (máx. 32)"); }
            Ok(json!({"output": agora(&["user", "add", n], "", true).await?}))
        }
        "settings.user.remove" => {
            need_host()?;
            let n = p["name"].as_str().unwrap_or("");
            if !valid_person(n) || n == std::env::var("USER").unwrap_or_default() { bail!("nombre inválido"); }
            if p["confirm"].as_str() != Some(n) { bail!("escribí el nombre para confirmar"); }
            Ok(json!({"output": agora(&["user", "remove", n], &format!("{n}\n"), true).await?}))
        }
        "settings.reset" => {
            if p["confirm"].as_str() != Some("BORRAR") { bail!("escribí BORRAR para confirmar"); }
            let args: &[&str] = if p["backup"].as_bool() == Some(true) { &["reset", "--backup"] } else { &["reset"] };
            Ok(json!({"output": agora(args, "BORRAR\n", false).await?}))
        }
        _ => bail!("método del Hub desconocido: hub.{m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_allowlisted_keys_and_values() {
        assert_eq!(check_value("approvals.mode", &json!("smart")).unwrap(), "smart");
        assert!(check_value("approvals.mode", &json!("yolo")).is_err());
        assert!(check_value("terminal.backend", &json!("local")).is_err());
        assert!(check_value("agent.max_turns", &json!(0)).is_err());
        assert_eq!(check_value("agent.max_turns", &json!(90)).unwrap(), "90");
        assert!(check_value("model.default", &json!("x; rm -rf /")).is_err());
        assert!(check_value("model.default", &json!("claude-haiku-5-5")).is_ok());
    }

    #[test]
    fn person_names() {
        for ok in ["ana", "ana_2", "a-b"] { assert!(valid_person(ok), "{ok}"); }
        for bad in ["", "Ana", "root", "commons", "a b", "a;b", "-x", "../x", &"a".repeat(33)] { assert!(!valid_person(bad), "{bad}"); }
    }

    #[test]
    fn yaml_nested() {
        let y = "model:\n  default: claude-x\n  provider: p\napprovals:\n  mode: manual\nagent:\n  max_turns: 90\n";
        assert_eq!(yaml_get(y, "approvals.mode").as_deref(), Some("manual"));
        assert_eq!(yaml_get(y, "model.default").as_deref(), Some("claude-x"));
        assert_eq!(yaml_get(y, "agent.reasoning_effort"), None);
    }

    #[tokio::test]
    async fn non_host_cannot_manage_users() {
        let d = std::path::Path::new("/nonexistent");
        for (m, p) in [("settings.user.add", json!({"name": "ana"})), ("settings.user.remove", json!({"name": "ana", "confirm": "ana"})), ("settings.users", json!({}))] {
            assert!(dispatch(d, m, &p, "tel").await.unwrap_err().to_string().contains("anfitrión"), "{m}");
        }
    }

    #[tokio::test]
    async fn reset_needs_confirmation() {
        let e = dispatch(std::path::Path::new("/nonexistent"), "settings.reset", &json!({"backup": true}), "tel").await.unwrap_err();
        assert!(e.to_string().contains("BORRAR"));
    }

    #[test]
    fn device_names() {
        assert!(device_ok("hermes-agent").is_err());
        assert!(device_ok("").is_err());
        assert!(device_ok("mi celu").is_ok());
    }
}
