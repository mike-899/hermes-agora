// Puente WhatsApp por spool de archivos: el gateway del anfitrión deja `in/<id>.json` para esta persona; acá corremos un turno
// con su asistente y dejamos la respuesta en `out/<id>.json` (atómico: tmp + rename). Una sesión de Hermes por chat_id.
use crate::{mcp::gw, upstream::Upstream};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const MAX_IN: u64 = 64 * 1024;
const TURN_TIMEOUT: Duration = Duration::from_secs(180);

/// Carpeta `<spool>/<USER>`; solo si existe su `in/` (si no, esta persona no usa el puente).
pub fn dir() -> Option<PathBuf> {
    let root = std::env::var_os("AGORA_WA_SPOOL").map(PathBuf::from).unwrap_or_else(|| "/srv/hermes-shared/whatsapp".into());
    let d = root.join(std::env::var_os("USER")?);
    d.join("in").is_dir().then_some(d)
}

pub fn name_ok(n: &str) -> bool {
    n.ends_with(".json") && n.len() > 5 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)) && !n.starts_with('.')
}

pub struct Msg {
    pub chat_id: String,
    pub sender: String,
    pub text: String,
}

pub fn parse_in(raw: &[u8]) -> Result<Msg> {
    let v: Value = serde_json::from_slice(raw)?;
    let f = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    Ok(Msg { chat_id: f("chat_id").context("falta chat_id")?, sender: f("sender").unwrap_or_default(), text: f("text").context("falta text")? })
}

pub fn prompt(m: &Msg) -> String {
    format!("[Mensaje de WhatsApp de {}]\n{}", m.sender, m.text)
}

pub fn out_json(chat_id: &str, text: &str) -> String {
    json!({"chat_id": chat_id, "reply_to": null, "text": text}).to_string()
}

pub async fn run(up: Arc<Upstream>, dir: PathBuf) {
    let mut sessions: HashMap<String, String> = HashMap::new(); // shortcut: se pierde al reiniciar (session.create por título lo recupera)
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let Ok(rd) = std::fs::read_dir(dir.join("in")) else { continue };
        let mut names: Vec<_> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort(); // shortcut: en serie global (no solo por chat); un turno lento frena a los demás chats
        for n in names {
            let p = dir.join("in").join(&n);
            let ok = name_ok(&n) && std::fs::symlink_metadata(&p).map(|m| m.is_file() && m.len() < MAX_IN).unwrap_or(false);
            let msg = if ok { std::fs::read(&p).ok().and_then(|b| parse_in(&b).ok()) } else { None };
            let Some(msg) = msg else {
                let _ = std::fs::remove_file(&p);
                continue;
            };
            let reply = turn(&up, &mut sessions, &msg).await.unwrap_or_else(|e| format!("⚠ No pude responder ahora ({e})"));
            let (tmp, out) = (dir.join("out").join(format!("{n}.tmp")), dir.join("out").join(&n));
            if std::fs::write(&tmp, out_json(&msg.chat_id, &reply)).and_then(|_| std::fs::rename(&tmp, &out)).is_ok() {
                let _ = std::fs::remove_file(&p);
            } else {
                eprintln!("spool: no se pudo escribir {}", out.display());
            }
        }
    }
}

async fn turn(up: &Arc<Upstream>, sessions: &mut HashMap<String, String>, m: &Msg) -> Result<String> {
    let sid = match sessions.get(&m.chat_id) {
        Some(s) => s.clone(),
        None => {
            let r = gw(up, "session.create", json!({"title": format!("WhatsApp {}", m.chat_id), "source": "gui"})).await?;
            let s = r["session_id"].as_str().context("session.create sin session_id")?.to_string();
            sessions.insert(m.chat_id.clone(), s.clone());
            s
        }
    };
    // Cliente propio para ver los eventos; se registra antes de enviar para no perder el completado.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cid = up.add_client(tx);
    let res = async {
        let sub = json!({"session_id": sid, "text": prompt(m), "submission_id": format!("wa-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos())});
        if let Err(e) = gw(up, "prompt.submit", sub).await {
            sessions.remove(&m.chat_id); // la sesión pudo haber muerto: la próxima crea otra
            return Err(e);
        }
        loop {
            let f = rx.recv().await.context("gateway desconectado")?;
            let Ok(v) = serde_json::from_str::<Value>(&f) else { continue };
            if v["method"] != "event" || v["params"]["session_id"] != json!(sid) {
                continue;
            }
            match v["params"]["type"].as_str() {
                Some("message.complete") => return Ok(v["params"]["payload"]["text"].as_str().unwrap_or("").trim().to_string()),
                Some("turn.error") => bail!("{}", v["params"]["payload"]["message"].as_str().unwrap_or("error en el turno")),
                _ => {}
            }
        }
    };
    let out = tokio::time::timeout(TURN_TIMEOUT, res).await.unwrap_or_else(|_| Err(anyhow::anyhow!("tardó más de 180 s")));
    up.remove_client(cid);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres() {
        assert!(name_ok("a1_b-2.json"));
        assert!(!name_ok("../x.json") && !name_ok("a b.json") && !name_ok("a.txt") && !name_ok(".json") && !name_ok(".h.json"));
    }

    #[test]
    fn parseo_y_armado() {
        let m = parse_in(br#"{"chat_id":"1@g.us","message_id":"m","sender":"Ana","text":"hola","group":true,"ts":1}"#).unwrap();
        assert_eq!(prompt(&m), "[Mensaje de WhatsApp de Ana]\nhola");
        assert!(parse_in(b"no json").is_err() && parse_in(br#"{"chat_id":"x"}"#).is_err());
        let o: Value = serde_json::from_str(&out_json("c", "ok")).unwrap();
        assert_eq!((o["chat_id"].as_str(), o["reply_to"].is_null(), o["text"].as_str()), (Some("c"), true, Some("ok")));
    }
}
