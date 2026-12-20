// Hub de Hermes Desktop (docs/hermes-desktop/PLAN.md §4.1).
// Uso:  hub serve | hub pair <dispositivo> | hub revoke <dispositivo> | hub devices
// Entorno: HUB_ADDR (127.0.0.1:7001; en el servidor la IP de Tailscale), HUB_STATE (~/.local/state/agora-hub),
//          HUB_WEB (../web/build), HERMES_BIN (hermes).
mod bots;
mod commons;
mod devices;
mod files;
mod mcp;
mod settings;
mod spool;
mod views;
mod wb;
mod whatsapp;
mod workspaces;
mod ui;
mod upstream;

use anyhow::{bail, Context, Result};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    extract::DefaultBodyLimit,
    routing::{get, post},
    Json,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};
use upstream::{error, Upstream};

#[derive(Clone)]
struct App {
    state: PathBuf,
    up: Arc<Upstream>,
    /// Eventos propios del Hub (tema/widgets cambiados por el agente) para todos los clientes.
    events: broadcast::Sender<String>,
}

/// Métodos del gateway que un cliente puede llamar. Lo demás (billing, perfiles, config de escritura,
/// plugins, bot_relay…) no pasa: se agrega acá cuando una pantalla lo necesite.
const ALLOW_PREFIX: &[&str] = &["projects.", "session.", "prompt.", "approval.", "clarify.", "todo."];
const ALLOW_EXACT: &[&str] = &["runtime.describe", "model.list", "model.options", "config.get", "config.show", "plugins.list"];
/// Métodos permitidos solo con ciertas acciones (menús de la app: cron y plugins; instalar/borrar plugins o crear crons queda fuera).
const ALLOW_ACTIONS: &[(&str, &[&str])] = &[("cron.manage", &["list", "pause", "resume", "remove"]), ("plugins.manage", &["toggle"])];
const DENY: &[&str] = &["session.foreign.import", "session.workspace.move"];

fn allowed(m: &str) -> bool {
    !DENY.contains(&m) && (ALLOW_EXACT.contains(&m) || ALLOW_PREFIX.iter().any(|p| m.starts_with(p)))
}

fn allowed_call(m: &str, params: &Value) -> bool {
    allowed(m) || ALLOW_ACTIONS.iter().any(|(n, a)| *n == m && params["action"].as_str().is_some_and(|x| a.contains(&x)))
}

fn state_dir() -> PathBuf {
    std::env::var_os("HUB_STATE").map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
        home.join(".local/state/agora-hub")
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let state = state_dir();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["pair", name] => {
            let t = devices::pair(&state, name)?;
            println!("{}", devices::pair_banner(name, &t));
        }
        ["revoke", name] => println!("{}", if devices::revoke(&state, name)? { "revocado" } else { "no existe" }),
        ["devices"] => devices::load(&state).iter().for_each(|d| println!("{}\t{}", d.name, d.created)),
        [] | ["serve"] => serve(state).await?,
        _ => bail!("uso: hub [serve] | pair <nombre> | revoke <nombre> | devices"),
    }
    Ok(())
}

async fn serve(state: PathBuf) -> Result<()> {
    let addr = std::env::var("HUB_ADDR").unwrap_or_else(|_| "127.0.0.1:7001".into());
    let web = std::env::var("HUB_WEB").unwrap_or_else(|_| "../web/build".into());
    let hermes = std::env::var("HERMES_BIN").unwrap_or_else(|_| "hermes".into());
    if devices::load(&state).is_empty() {
        eprintln!("aviso: no hay dispositivos emparejados; corré `hub pair <nombre>`");
    }
    files::secrets_sweep(&state);
    let up = Arc::new(Upstream::default());

    let files = ServeDir::new(&web).not_found_service(ServeFile::new(format!("{web}/index.html")));
    // Actualizaciones del shell (latest.json de escritorio, android.json + APK): archivos estáticos, públicos y firmados.
    let shell = std::env::var_os("HUB_SHELL").map(PathBuf::from).unwrap_or_else(|| state.join("shell"));
    let (events, _) = broadcast::channel(64);
    let router = Router::new()
        .route("/ws", get(ws))
        .route("/upload", post(files::upload).layer(DefaultBodyLimit::max(files::MAX_UPLOAD)))
        .route("/download", get(files::download))
        .route("/mcp", post(mcp_http).get(|| async { StatusCode::METHOD_NOT_ALLOWED }).delete(|| async { StatusCode::METHOD_NOT_ALLOWED }))
        .nest_service("/shell", ServeDir::new(shell))
        .fallback_service(files)
        .with_state(App { state, up: up.clone(), events });
    let listener = tokio::net::TcpListener::bind(&addr).await.with_context(|| format!("no se pudo escuchar en {addr}"))?;
    // Recién con el puerto abierto se lanza el gateway: al arrancar intenta conectar el MCP hermes-ui (este mismo Hub)
    // y, si no responde, lo deja aparcado y el agente de setup se queda sin view_patch ni widgets.
    tokio::spawn(up.clone().run(hermes, String::new()));
    if let Some(d) = spool::dir() {
        tokio::spawn(spool::run(up.clone(), d));
    }
    eprintln!("hub escuchando en http://{addr}");
    axum::serve(listener, router).await?;
    Ok(())
}

// El token viaja como subprotocolo ("hub-token.<t>"), nunca en la URL (no queda en logs ni historial).
async fn ws(State(app): State<App>, headers: HeaderMap, up: WebSocketUpgrade) -> impl IntoResponse {
    let offered = headers.get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).unwrap_or("");
    let device = offered.split(',').filter_map(|p| p.trim().strip_prefix("hub-token.")).find_map(|t| devices::check(&app.state, t));
    let Some(device) = device else { return StatusCode::UNAUTHORIZED.into_response() };
    up.protocols(["hub-v1"]).on_upgrade(move |s| client(s, app, device))
}

// MCP para el agente: mismo registro de dispositivos, token como `Authorization: Bearer <t>`.
async fn mcp_http(State(app): State<App>, headers: HeaderMap, Json(body): Json<Value>) -> axum::response::Response {
    let token = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    let Some(device) = devices::check(&app.state, token.trim()) else { return StatusCode::UNAUTHORIZED.into_response() };
    let ctx = mcp::Ctx { state: &app.state, up: &app.up, events: &app.events, device: &device };
    match mcp::handle(&ctx, body).await {
        Some(r) => Json(r).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn client(sock: WebSocket, app: App, device: String) {
    let (mut tx, mut rx) = sock.split();
    let (out, mut outrx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let cid = app.up.add_client(out.clone());
    let _ = out.send(upstream::event("hub.hello", json!({"device": device})));
    let mut hub_events = app.events.subscribe();
    let fwd = out.clone();
    let relay = tokio::spawn(async move {
        while let Ok(e) = hub_events.recv().await {
            if fwd.send(e).is_err() {
                break;
            }
        }
    });
    // Revocar el dispositivo corta sus conexiones abiertas (en ≤ 3 s).
    let revoked = devices::wait_revoked(app.state.clone(), device.clone());
    tokio::pin!(revoked);
    let writer = tokio::spawn(async move {
        while let Some(f) = outrx.recv().await {
            if tx.send(Message::text(f)).await.is_err() {
                break;
            }
        }
    });
    loop {
        let m = tokio::select! {
            m = rx.next() => m,
            _ = &mut revoked => break,
        };
        let Some(Ok(m)) = m else { break };
        let Message::Text(t) = m else {
            if matches!(m, Message::Close(_)) { break }
            continue;
        };
        if let Some(reply) = handle(&app, cid, &device, t.as_str()) {
            let _ = out.send(reply);
        }
    }
    app.up.remove_client(cid);
    relay.abort();
    writer.abort();
}

/// Procesa un frame del cliente; devuelve una respuesta inmediata si corresponde.
fn handle(app: &App, cid: u64, device: &str, text: &str) -> Option<String> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Some(error(&Value::Null, -32700, "JSON inválido")) };
    let id = v.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = v.get("method").and_then(Value::as_str) else {
        // Respuesta a una petición del gateway (aprobación/clarify).
        return (!app.up.forward_raw(text.to_string())).then(|| error(&id, -32000, "gateway desconectado"));
    };
    if let Some(m) = method.strip_prefix("hub.") {
        let reply = move |r: Result<Value>| match r {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string(),
            Err(e) => error(&id, -32602, &format!("{e:#}")),
        };
        if m == "view.patch" {
            let p = v.get("params").unwrap_or(&Value::Null);
            let vid = p["view_id"].as_str().unwrap_or("");
            let r = views::view_patch(&app.state, vid, p["ops"].as_array().map_or(&[][..], |a| a)).map(|_| json!({"ok": true}));
            if r.is_ok() {
                let _ = app.events.send(upstream::event("hub.view.changed", json!({"view_id": vid})));
            }
            return Some(reply(r));
        }
        if matches!(m, "chat.create" | "main.ensure" | "mcp.call" | "bot.list" | "bot.create" | "bot.chat" | "session.delete" | "whatsapp.list" | "whatsapp.assign" | "whatsapp.unassign") || m.starts_with("settings.") {
            // Necesitan al gateway: se responden aparte para no frenar el resto de los frames.
            let device = device.to_string();
            let (app, p, kind) = (app.clone(), v.get("params").cloned().unwrap_or(Value::Null), m.to_string());
            let out = app.up.client_tx(cid);
            tokio::spawn(async move {
                let r = match kind.as_str() {
                    "main.ensure" => main_ensure(&app, &p).await,
                    "mcp.call" => widget_mcp(&app, &p).await,
                    "bot.list" => bots::list(&app.up, p["project"].as_str().unwrap_or("")).await,
                    "bot.create" => bots::create(&app.up, &p).await,
                    "bot.chat" => bots::chat(&app.up, &p).await,
                    "session.delete" => session_delete(&p).await,
                    k if k.starts_with("whatsapp.") => settings::whatsapp(&app.up, k, &p).await,
                    k if k.starts_with("settings.") => settings::dispatch(&app.state, k, &p, &device).await,
                    _ => chat_create(&app, &p).await,
                };
                if let Some(out) = out {
                    let _ = out.send(reply(r));
                }
            });
            return None;
        }
        // Identidad de commons = dispositivo emparejado (token), nunca un parámetro del cliente.
        let mut params = v.get("params").cloned().unwrap_or(Value::Null);
        if m.starts_with("commons.") {
            params["user"] = json!(device);
        }
        let r = hub_method(&app.state, m, &params);
        if r.is_ok() && matches!(m, "wb.set" | "commons.ask" | "commons.ask.resolve" | "commons.ask.answer" | "commons.member.set") {
            let _ = app.events.send(upstream::event("hub.commons.changed", json!({"kind": m})));
        }
        return Some(reply(r));
    }
    if !allowed_call(method, v.get("params").unwrap_or(&Value::Null)) {
        return Some(error(&id, -32601, &format!("método no permitido por el Hub: {method}")));
    }
    let submit = method == "prompt.submit";
    let mut v = v;
    if submit {
        // Chat custom: el contexto de la vista viaja oculto en el primer mensaje (session.create no acepta semillas por este socket).
        if let (Some(sid), Some(t)) = (v["params"]["session_id"].as_str(), v["params"]["text"].as_str()) {
            if let Some(ctx) = views::take_seed(&app.state, sid).or_else(|| views::take_guide(&app.state, sid)) {
                v["params"]["text"] = json!(format!("{ctx}{t}"));
            }
        }
    }
    (!app.up.forward(cid, v)).then(|| error(&id, -32000, "gateway desconectado"))
}

/// El gateway no expone session.delete: se borra con el CLI (solo sesiones cerradas).
async fn session_delete(p: &Value) -> Result<Value> {
    let sid = p["session_id"].as_str().unwrap_or("");
    if sid.is_empty() || sid.len() > 128 || !sid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        bail!("session_id inválido");
    }
    let bin = std::env::var("HERMES_BIN").unwrap_or_else(|_| "hermes".into());
    let out = tokio::process::Command::new(bin).args(["sessions", "delete", "--yes", sid]).output().await?;
    if !out.status.success() {
        bail!("`hermes sessions delete` falló: {}", String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).lines().last().unwrap_or(""));
    }
    Ok(json!({"ok": true}))
}

// ---- Métodos propios del Hub (estado de la interfaz) ----

fn hub_method(state: &Path, m: &str, p: &Value) -> Result<Value> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("");
    match m {
        "project.register" => ui::register(state, s("project"), s("path")),
        "project.mark" => ui::mark(s("project"), s("path"), &std::env::var("USER").unwrap_or_default()),
        "wb.get" => wb::get(state, s("project")),
        "wb.set" => wb::set(state, s("project"), p.get("doc").unwrap_or(&Value::Null)),
        "commons.members" => Ok(commons::members(state)),
        "commons.member.set" => commons::member_set(state, s("user"), s("target"), s("role")),
        "commons.ask" => commons::ask_request(state, s("user"), s("owner"), s("chat_id"), s("question")),
        "commons.ask.list" => Ok(commons::ask_list(state, s("user"))),
        "commons.ask.resolve" => commons::ask_resolve(state, s("user"), s("id"), p["allow"].as_bool().unwrap_or(false)),
        "commons.ask.answer" => commons::ask_answer(state, s("user"), s("id"), s("extract")),
        "commons.ask.result" => commons::ask_result(state, s("user"), s("id")),
        "theme.get" => ui::theme_get(state, s("project")),
        "theme.set" => {
            let tokens = p.get("tokens").and_then(Value::as_object).context("faltan tokens")?;
            ui::theme_set(state, s("project"), tokens, p.get("merge").and_then(Value::as_bool).unwrap_or(false))
        }
        "widget.get" => ui::widget_get(state, s("project"), s("id")),
        "widget.list" => ui::widget_list(state, s("project"), s("query")),
        "secrets.submit" => files::secrets_write(state, p.get("vars").and_then(Value::as_object).context("faltan vars")?),
        "widget.approval.get" => ui::approval_get(state, s("project"), s("id")),
        "widget.approval.set" => ui::approval_set(state, s("project"), s("id"), p["approved"].as_bool().unwrap_or(false)),
        "widget.store.get" => ui::store_get(state, s("project"), s("id")),
        "widget.store.set" => ui::store_set(state, s("project"), s("id"), s("key"), p.get("value").cloned().unwrap_or(Value::Null)),
        "preview.get" => preview_get(s("file")),
        "chattype.list" => {
            for (id, ty) in [(views::DASH_ID, views::dashboard_type()), (views::WB_ID, views::pizarra_type())] {
                if views::type_get(state, "", id).is_err() {
                    views::type_save(state, ui::GLOBAL, &ty)?; // visible desde el primer uso
                }
            }
            views::type_list(state, s("project"))
        }
        "setup.finish" => views::setup_finish(state, s("project")),
        "setup.pending" => Ok(views::setup_pending(state)),
        "view.get" => views::view_full(state, s("view_id")),
        "view.by_project" => views::views_by_project(state, s("project")),
        _ => bail!("método del Hub desconocido: hub.{m}"),
    }
}

async fn widget_mcp(app: &App, p: &Value) -> Result<Value> {
    let name = p["name"].as_str().unwrap_or("");
    ui::widget_may_call(&app.state, p["project"].as_str().unwrap_or(""), p["id"].as_str().unwrap_or(""), name)?;
    mcp::call(&mcp::Ctx { state: &app.state, up: &app.up, events: &app.events, device: "" }, name, &p["args"]).await
}

/// HTML de `::preview{file}`. Solo archivos .html dentro de la carpeta scratch de Hermes (la UI lo aísla en un iframe).
fn preview_get(file: &str) -> Result<Value> {
    let home = std::env::var_os("HERMES_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".hermes"));
    let root = home.join("cache/scratch").canonicalize().context("no hay carpeta scratch")?;
    let p = Path::new(file).canonicalize().context("no existe el archivo")?;
    if !p.starts_with(&root) || p.extension().is_none_or(|e| e != "html") {
        bail!("solo se pueden mostrar .html de {}", root.display());
    }
    if std::fs::metadata(&p)?.len() > 2 * 1024 * 1024 {
        bail!("archivo demasiado grande");
    }
    Ok(json!({"html": std::fs::read_to_string(&p)?}))
}

/// Chat de un tipo custom: crea la vista y la sesión con el contexto oculto (FASE8.md).
async fn chat_create(app: &App, p: &Value) -> Result<Value> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("");
    let project = s("project");
    for (id, ty) in [(views::SETUP_ID, views::setup_type()), (views::DASH_ID, views::dashboard_type()), (views::WB_ID, views::pizarra_type()), (views::PRINCIPAL_ID, views::principal_type())] {
        // Tipo integrado: el prompt vive en el binario, así que se reescribe si falta o cambió (si no, un Hub actualizado sigue con el viejo).
        if s("type") == id && views::type_get(&app.state, ui::GLOBAL, id).map_or(true, |t| t["prompt"] != ty["prompt"] || t["layout"] != ty["layout"]) {
            views::type_save(&app.state, ui::GLOBAL, &ty)?;
        }
    }
    if !s("cwd").is_empty() && ui::valid_id(project) {
        let _ = ui::register(&app.state, project, s("cwd")); // el tema y los widgets pasan a `<proyecto>/.hermes-ui/`
    }
    let ty = views::type_get(&app.state, project, s("type"))?;
    let view_id = views::new_view_id();
    let mut params = json!({
        "source": "gui",
        "title": if s("type") == views::PRINCIPAL_ID { "Chat principal".to_string() } else { format!("{} · {}", ty["name"].as_str().unwrap_or("Chat"), &view_id[2..8]) },
    });
    for k in ["cwd", "model", "provider", "reasoning"] {
        if !s(k).is_empty() {
            params[k] = json!(s(k));
        }
    }
    if !s("cwd").is_empty() {
        params["cwd_explicit"] = json!(true);
    }
    let r = mcp::gw(&app.up, "session.create", params).await?;
    let sid = r["session_id"].as_str().context("session.create sin session_id")?;
    views::view_create(&app.state, &view_id, project, &ty, sid)?;
    if s("type") == views::SETUP_ID {
        views::setup_start(&app.state, project, sid)?;
    }
    Ok(json!({"session_id": sid, "view_id": view_id}))
}

/// Chat principal del proyecto: el existente, o uno nuevo (permanente; nunca se crea un segundo).
async fn main_ensure(app: &App, p: &Value) -> Result<Value> {
    let project = p.get("project").and_then(Value::as_str).unwrap_or("");
    if let Some(v) = views::find_view(&app.state, project, views::PRINCIPAL_ID) {
        return Ok(json!({"session_id": v["session_id"], "view_id": v["view_id"]}));
    }
    let mut p = p.clone();
    p["type"] = json!(views::PRINCIPAL_ID);
    chat_create(app, &p).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_only_scratch_html() {
        assert!(preview_get("/etc/passwd").is_err());
        assert!(preview_get("/nope/../etc/hosts").is_err());
    }

    #[test]
    fn widgets_cannot_edit_widgets() {
        assert!(!ui::WIDGET_TOOLS.iter().any(|t| t.ends_with("_save") || t.ends_with("_delete")));
    }

    #[test]
    fn allowlist() {
        assert!(allowed("prompt.submit") && allowed("session.events.since") && allowed("runtime.describe"));
        assert!(!allowed("billing.charge") && allowed("projects.delete") && !allowed("config.set"));
        assert!(allowed("config.show") && allowed("plugins.list") && !allowed("cron.manage"));
        assert!(allowed_call("cron.manage", &json!({"action": "pause"})) && !allowed_call("cron.manage", &json!({"action": "add"})));
        assert!(!allowed_call("plugins.manage", &json!({"action": "install"})) && !allowed_call("cron.manage", &Value::Null));
    }

}
