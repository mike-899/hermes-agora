// Proxy MCP delante de `agent-workspace-linux mcp` (PLAN §6) + gestor con tope de workspaces vivos.
// Un solo proceso hijo por Hub (un Hub por persona). Las capturas se entregan al agente (bloque image) y se publican a los clientes.
use anyhow::{bail, Context, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{broadcast, Mutex},
};

const MAX_LIVE: usize = 2;
const TIMEOUT: Duration = Duration::from_secs(90);
const MAX_IMAGE: u64 = 8 * 1024 * 1024;
/// Visores de escritorio local y control del servidor: no se exponen (el Hub es el visor).
const HIDDEN: &[&str] = &["workspace_open_viewer", "workspace_close_viewer", "workspace_list_viewers"];

struct Conn {
    _child: Child,
    tx: ChildStdin,
    rx: tokio::io::Lines<BufReader<ChildStdout>>,
    next: u64,
}

static CONN: Mutex<Option<Conn>> = Mutex::const_new(None);

fn bin() -> String {
    std::env::var("WORKSPACE_BIN").unwrap_or_else(|_| "agent-workspace-linux".into())
}

async fn spawn() -> Result<Conn> {
    let mut child = Command::new(bin()).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .kill_on_drop(true).spawn().context("no se pudo iniciar agent-workspace-linux (¿instalado y en el PATH?)")?;
    let tx = child.stdin.take().context("sin stdin")?;
    let rx = BufReader::new(child.stdout.take().context("sin stdout")?).lines();
    let mut c = Conn { _child: child, tx, rx, next: 1 };
    rpc(&mut c, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "hermes-hub", "version": "0"}})).await?;
    c.tx.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n").await?;
    Ok(c)
}

async fn rpc(c: &mut Conn, method: &str, params: Value) -> Result<Value> {
    let id = c.next;
    c.next += 1;
    c.tx.write_all(format!("{}\n", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).as_bytes()).await?;
    let wait = async {
        while let Some(l) = c.rx.next_line().await? {
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            if v["id"] == json!(id) {
                if let Some(e) = v.get("error") {
                    bail!("{}", e["message"].as_str().unwrap_or("error del workspace"));
                }
                return Ok(v["result"].clone());
            }
        }
        bail!("agent-workspace-linux se cerró")
    };
    tokio::time::timeout(TIMEOUT, wait).await.context("agent-workspace-linux no respondió")?
}

/// Llama al hijo; si murió o falló la E/S lo reinicia una vez.
async fn request(method: &str, params: Value) -> Result<Value> {
    let mut g = CONN.lock().await;
    for attempt in 0..2 {
        if g.is_none() {
            *g = Some(spawn().await?);
        }
        match rpc(g.as_mut().unwrap(), method, params.clone()).await {
            Ok(v) => return Ok(v),
            Err(e) if attempt == 1 || e.downcast_ref::<std::io::Error>().is_none() && !e.to_string().contains("se cerró") => {
                *g = None; // timeout o protocolo roto: próxima llamada arranca limpio
                return Err(e);
            }
            Err(_) => *g = None,
        }
    }
    unreachable!()
}

pub fn is_tool(name: &str) -> bool {
    name.starts_with("workspace_") && !HIDDEN.contains(&name)
}

/// Herramientas del hijo (vacío si no está instalado: el Hub sigue funcionando sin Fase 5).
pub async fn tools() -> Vec<Value> {
    match request("tools/list", json!({})).await {
        Ok(v) => v["tools"].as_array().cloned().unwrap_or_default().into_iter()
            .filter(|t| t["name"].as_str().is_some_and(is_tool)).collect(),
        Err(_) => vec![],
    }
}

fn live(list: &Value) -> usize {
    list["structuredContent"]["workspaces"].as_array().map_or(0, |w| w.iter().filter(|x| x["running"] == true).count())
}

/// Rutas .png dentro de un resultado (workspace_screenshot devuelve la ruta, no los bytes).
fn pngs(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if s.ends_with(".png") && s.starts_with('/') => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| pngs(x, out)),
        Value::Object(o) => o.values().for_each(|x| pngs(x, out)),
        _ => {}
    }
}

pub async fn call(events: &broadcast::Sender<String>, name: &str, args: &Value) -> Result<Value> {
    if !is_tool(name) {
        bail!("herramienta no disponible: {name}");
    }
    let mut args = args.clone();
    if matches!(name, "workspace_start" | "workspace_open_profile") {
        let n = live(&request("tools/call", json!({"name": "workspace_list", "arguments": {}})).await?);
        if n >= MAX_LIVE && args["dry_run"] != true {
            bail!("ya hay {n} workspaces activos (tope {MAX_LIVE}); cerrá uno con workspace_stop antes de abrir otro");
        }
        if let Some(o) = args.as_object_mut() {
            o.entry("open_viewer").or_insert(json!(false)); // el visor local no sirve en un servidor; el Hub muestra las capturas
        }
    }
    let mut res = request("tools/call", json!({"name": name, "arguments": args})).await?;
    let mut paths = vec![];
    pngs(&res["structuredContent"], &mut paths);
    if let Some(p) = paths.first() {
        // shortcut: solo la primera captura; solo bajo el directorio de runtime de agent-workspace-linux.
        if p.contains("/agent-workspace-linux/") && std::fs::metadata(p).is_ok_and(|m| m.len() <= MAX_IMAGE) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(std::fs::read(p)?);
            if let Some(c) = res["content"].as_array_mut() {
                c.push(json!({"type": "image", "data": b64, "mimeType": "image/png"}));
            }
            let _ = events.send(crate::upstream::event("hub.workspace.image", json!({"tool": name, "mime": "image/png", "data": b64})));
        }
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_filter_and_helpers() {
        assert!(is_tool("workspace_screenshot") && !is_tool("workspace_open_viewer") && !is_tool("mcp_control_update") && !is_tool("profile_delete"));
        let l = json!({"structuredContent": {"workspaces": [{"running": true}, {"running": false}, {"running": true}]}});
        assert_eq!(live(&l), 2);
        let mut out = vec![];
        pngs(&json!({"a": {"path": "/run/x/a.png"}, "b": ["rel.png", "/y.txt"]}), &mut out);
        assert_eq!(out, ["/run/x/a.png"]);
    }
}
