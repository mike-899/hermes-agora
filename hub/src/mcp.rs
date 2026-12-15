// Servidor MCP propio del Hub (PLAN §4.1.4), transporte Streamable HTTP sin estado: POST /mcp con JSON-RPC,
// respuesta application/json (sin SSE). Hermes lo usa como un servidor MCP remoto más:
//   mcp_servers:
//     hermes-ui:
//       url: http://127.0.0.1:7001/mcp
//       headers: { Authorization: "Bearer ${AGORA_HUB_TOKEN}" }   # token de `hub pair hermes-agent`
// Hermes no le pasa al servidor la sesión que llama, así que las herramientas reciben `project` explícito.
use crate::{files, ui, upstream::Upstream, views};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub struct Ctx<'a> {
    pub state: &'a Path,
    pub up: &'a Arc<Upstream>,
    pub events: &'a broadcast::Sender<String>,
    /// Dispositivo del token que llama ("" = sin identidad, p.ej. widgets vía mcp.call).
    pub device: &'a str,
}

/// Quién actúa en commons: el dispositivo del token. Solo el agente (`hermes-agent`) puede actuar en nombre de otra persona (`user`).
fn actor<'a>(ctx: &'a Ctx<'_>, a: &'a Value) -> Result<&'a str> {
    match ctx.device {
        "" => bail!("commons exige un dispositivo identificado"),
        "hermes-agent" => arg(a, "user"),
        d => Ok(d),
    }
}

const WINDOW: Duration = Duration::from_secs(300);
const PER_CHAT: usize = 6;
const TOTAL: usize = 20;
static SENDS: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());

/// Registra un envío si no supera los límites de la ventana; false = rechazado.
fn rate_ok(log: &mut VecDeque<(Instant, String)>, sid: &str, now: Instant) -> bool {
    while log.front().is_some_and(|(t, _)| now.duration_since(*t) > WINDOW) {
        log.pop_front();
    }
    if log.len() >= TOTAL || log.iter().filter(|(_, s)| s == sid).count() >= PER_CHAT {
        return false;
    }
    log.push_back((now, sid.to_string()));
    true
}

/// Pizarra de un chat Pizarra (`view`, su view id) o del proyecto.
fn board(a: &Value) -> Result<&str> {
    arg(a, "view").or_else(|_| arg(a, "project"))
}

const PROTOCOL: &str = "2025-06-18";

fn tools() -> Value {
    let project = json!({"type": "string", "description": "id del proyecto (de chats_list / la info de la sesión), o _global"});
    let s = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "project_get_theme", "description": "Devuelve los tokens CSS del tema del proyecto.",
         "inputSchema": s(json!({"project": project}), &["project"])},
        {"name": "project_set_theme",
         "description": "Cambia la estética del proyecto con variables CSS (--bg --surface --surface-2 --fg --muted --line --accent --accent-fg --accent-soft --user-bg --code-bg --danger --ok --warn --font-sans --font-display --font-mono --text-size --radius --radius-sm --radius-lg --shadow --border-w --cut). Forma: --radius* (0px cuadrado, 4px suave, 14px+ redondeado), --border-w (1px fino, 3-4px grueso), --cut (chaflán: 8-14px con radios 0 y --shadow:none). Fuentes: valores de font-family con pilas del sistema (serif: Georgia, 'Iowan Old Style', serif; mono; humanista: Optima, Candara, 'Segoe UI'; geométrica: 'Century Gothic', Avenir, system-ui). Por defecto conserva los tokens que no mandás (merge).",
         "inputSchema": s(json!({"project": project, "tokens": {"type": "object", "additionalProperties": {"type": "string"}}, "merge": {"type": "boolean", "default": true}}), &["project", "tokens"])},
        {"name": "project_set_style",
         "description": "Personaliza la página del proyecto más allá de los tokens (complementa project_set_theme). css: hoja CSS que vale solo en este proyecto (se anida bajo la app: escribí selectores como `.msg.user { … }`, `header { … }`; sin @import/@font-face/<; url() solo con data:image/(png|jpeg|webp|gif) o rutas del Hub /…). layout: {left, right, header} booleanos (false oculta la barra izquierda, la derecha o la cabecera). bg: {image: \"url(...) válido sin el url()\", size: cover|contain|auto, fixed: bool} fondo de la página. regions: {top: [nodos], bottom: [nodos]} regiones con nodos de layout (widget, markdown, stack…) sobre y bajo la conversación. Cada clave se reemplaza entera; null la borra.",
         "inputSchema": s(json!({"project": project, "css": {"type": ["string", "null"]}, "layout": {"type": ["object", "null"]}, "bg": {"type": ["object", "null"]}, "regions": {"type": ["object", "null"]}}), &["project"])},
        {"name": "widget_list",
         "description": "Lista los widgets guardados del proyecto y los globales (sin la plantilla). Buscá acá ANTES de crear uno nuevo: los widgets se reutilizan cambiando parámetros.",
         "inputSchema": s(json!({"project": project, "query": {"type": "string"}}), &["project"])},
        {"name": "widget_get", "description": "Devuelve un widget completo (plantilla, schema, defaults).",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}}), &["project", "id"])},
        {"name": "widget_save",
         "description": "Guarda (o actualiza) un widget paramétrico. template: HTML con {{param}} (se escapa) y estilos en <style>; puede traer <script> (corre dentro del widget, en un Shadow DOM, con dos variables: `root` = el shadow root, usá root.querySelector en vez de document; `hermes` = {params, send(texto) → manda un mensaje al chat, cleanup(fn), y según `permissions` (el usuario las aprueba una vez): download(ruta), secrets(vars), view.get()/view.patch(ops) = estado de la vista del chat, mcp(nombre, args) = herramientas del Hub (chats_*, widget_get/list, view_*, chattype_get/list, project_get_theme), store.get(clave?)/store.set(clave, valor) = datos propios del widget; todas devuelven promesas). El script corre aislado en un iframe sandbox sin red: no hay fetch ni recursos externos. Sin atributos on*: usá addEventListener. Atajo sin JS: un elemento con data-prompt=\"texto {{param}}\" manda ese texto al chat al hacer clic. Usá variables CSS del proyecto (var(--accent), var(--surface), var(--fg)…) para que combine con la estética. schema: JSON Schema de los parámetros. Para mostrarlo en el chat escribí un bloque:\n```widget\n{\"id\": \"<id>\", \"params\": {…}}\n```",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}, "title": {"type": "string"}, "description": {"type": "string"},
                                 "template": {"type": "string"}, "schema": {"type": "object"}, "defaults": {"type": "object"},
                                 "permissions": {"type": "array", "items": {"type": "string", "enum": ["download", "secrets", "view", "mcp", "store"]}},
                                 "mcp_tools": {"type": "array", "items": {"type": "string"}, "description": "Herramientas que hermes.mcp puede llamar (obligatorio declararlas; el usuario las aprueba). Por defecto ninguna."},
                                 "global": {"type": "boolean", "description": "true = disponible en todos los proyectos"}}),
                         &["project", "id", "template"])},
        {"name": "widget_delete", "description": "Borra un widget del proyecto (o global con project=_global).",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}}), &["project", "id"])},
        {"name": "wb_add_shape", "description": "Dibuja una forma en la pizarra del proyecto. type: rectangle|ellipse|line|arrow|freedraw; x,y,width,height en unidades de la pizarra (y crece hacia abajo); line/arrow/freedraw aceptan points [[dx,dy],…] relativos a x,y. color/fill: CSS.",
         "inputSchema": s(json!({"view": {"type": "string", "description": "tu view id (chat Pizarra); alternativa a project"}, "project": project, "type": {"type": "string", "enum": ["rectangle", "ellipse", "line", "arrow", "freedraw"]}, "x": {"type": "number"}, "y": {"type": "number"}, "width": {"type": "number"}, "height": {"type": "number"}, "points": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}}, "color": {"type": "string"}, "fill": {"type": "string"}}), &["type", "x", "y"])},
        {"name": "wb_add_text", "description": "Escribe texto en la pizarra del proyecto, con su esquina superior izquierda en x,y.",
         "inputSchema": s(json!({"view": {"type": "string", "description": "tu view id (chat Pizarra); alternativa a project"}, "project": project, "text": {"type": "string"}, "x": {"type": "number"}, "y": {"type": "number"}, "color": {"type": "string"}}), &["text", "x", "y"])},
        {"name": "wb_get", "description": "Devuelve la pizarra del proyecto (JSON Excalidraw simplificado).",
         "inputSchema": s(json!({"view": {"type": "string", "description": "tu view id (chat Pizarra); alternativa a project"}, "project": project}), &[])},
        {"name": "wb_update", "description": "Modifica un elemento de la pizarra por id (x, y, width, height, points, text, strokeColor, backgroundColor…). Pasá view (tu vista) o project. Leé los ids con wb_get.",
         "inputSchema": s(json!({"view": {"type": "string", "description": "tu view id (chat Pizarra); alternativa a project"}, "project": project, "id": {"type": "string"}, "patch": {"type": "object"}}), &["id", "patch"])},
        {"name": "wb_delete", "description": "Borra elementos de la pizarra por id. Pasá view (tu vista) o project.",
         "inputSchema": s(json!({"view": {"type": "string"}, "project": project, "ids": {"type": "array", "items": {"type": "string"}}}), &["ids"])},
        {"name": "wb_clear", "description": "Borra todo de la pizarra del proyecto.",
         "inputSchema": s(json!({"view": {"type": "string", "description": "tu view id (chat Pizarra); alternativa a project"}, "project": project}), &[])},
        {"name": "qr_svg", "description": "Convierte un texto (p. ej. el código de vinculación de WhatsApp u otra integración) en un QR SVG listo para pegar en la plantilla de un widget. Escaneable desde el teléfono.",
         "inputSchema": s(json!({"text": {"type": "string"}}), &["text"])},
        {"name": "secrets_delete", "description": "Borra un archivo temporal de secretos (el que te pasó el widget `secrets`). Hacelo apenas lo uses; si no, se borra solo a los 10 minutos.",
         "inputSchema": s(json!({"file": {"type": "string"}}), &["file"])},
        {"name": "chats_list", "description": "Lista los chats del proyecto (id, título, último uso).",
         "inputSchema": s(json!({"project": project}), &["project"])},
        {"name": "chats_read", "description": "Lee los últimos mensajes de un chat.",
         "inputSchema": s(json!({"session_id": {"type": "string"}, "limit": {"type": "integer", "default": 20, "maximum": 100}}), &["session_id"])},
        {"name": "chats_send", "description": "Manda un mensaje a otro chat (lo recibe como un prompt). No esperes la respuesta: leela después con chats_read.",
         "inputSchema": s(json!({"session_id": {"type": "string"}, "text": {"type": "string"}}), &["session_id", "text"])},
        {"name": "chats_ask_private",
         "description": "Solo instancia común. Pide un extracto de un chat privado de otro miembro (owner). La petición queda pendiente hasta que esa persona dé su consentimiento; el crudo nunca llega acá, solo el extracto. Devuelve un request_id: consultá el resultado con chats_ask_private_result. Requiere rol colaborador o admin.",
         "inputSchema": s(json!({"user": {"type": "string", "description": "quien pregunta"}, "owner": {"type": "string"}, "chat_id": {"type": "string"}, "question": {"type": "string"}}), &["user", "owner", "question"])},
        {"name": "chats_ask_private_result", "description": "Estado (pending/granted/denied/answered) y extracto de una petición de chats_ask_private.",
         "inputSchema": s(json!({"user": {"type": "string"}, "request_id": {"type": "string"}}), &["user", "request_id"])},
        {"name": "setup_finish", "description": "Termina el setup guiado del proyecto y libera la interfaz. Llamala solo cuando el usuario confirme que terminó.",
         "inputSchema": s(json!({"project": project}), &["project"])},
        {"name": "chattype_list", "description": "Lista los tipos de chat custom (del proyecto y globales). Un tipo describe una vista (layout de nodos + estado inicial) y las instrucciones del agente; el usuario crea chats de ese tipo desde la interfaz.",
         "inputSchema": s(json!({"project": project}), &["project"])},
        {"name": "chattype_get", "description": "Devuelve un tipo de chat completo.",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}}), &["project", "id"])},
        {"name": "chattype_save",
         "description": "Crea o actualiza un tipo de chat custom. chat: \"main\" (chat normal con la vista arriba), \"dock\" (la vista ocupa todo y el chat va plegado: dashboards) o \"button\" (el chat detrás de un botón: pizarra). layout: nodo o lista de nodos: {type:\"stack\", children, direction:\"row\"|\"column\", gap}, {type:\"grid\", children, columns: número o \"240px\"}, {type:\"tabs\", tabs:[{label, children}]}, {type:\"widget\", widget:\"<id>\", params}, {type:\"each\", items:\"$state.lista\", node:{… \"$item.campo\" …}}, {type:\"markdown\", text}, {type:\"heading\", text, level}, {type:\"stat\", label, value, hint}, {type:\"list\", items, text?}, {type:\"table\", rows, columns?}. Cualquier texto \"$state.camino\" se reemplaza por el estado. prompt: instrucciones para el agente de cada chat de este tipo.",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"},
                                 "prompt": {"type": "string"}, "chat": {"type": "string", "enum": ["main", "dock", "button"]},
                                 "layout": {}, "initial_state": {"type": "object"},
                                 "global": {"type": "boolean", "description": "true = disponible en todos los proyectos"}}),
                         &["project", "id", "layout"])},
        {"name": "chattype_delete", "description": "Borra un tipo de chat (los chats ya creados conservan su vista).",
         "inputSchema": s(json!({"project": project, "id": {"type": "string"}}), &["project", "id"])},
        {"name": "view_get", "description": "Devuelve tu vista: estado, layout efectivo e instrucciones del tipo. El view id está en el contexto inicial del chat.",
         "inputSchema": s(json!({"view": {"type": "string"}}), &["view"])},
        {"name": "view_patch",
         "description": "Cambia el estado de la vista; el usuario lo ve al instante. ops: lista de {op:\"set\"|\"merge\"|\"push\"|\"remove\", path:\"a.b.0\", value}. Todo o nada.",
         "inputSchema": s(json!({"view": {"type": "string"}, "ops": {"type": "array", "items": {"type": "object"}}}), &["view", "ops"])},
        {"name": "view_set_layout", "description": "Reemplaza el layout de esta vista (solo esta instancia; null vuelve al del tipo). Mismos nodos que chattype_save.",
         "inputSchema": s(json!({"view": {"type": "string"}, "layout": {}}), &["view", "layout"])},
    ])
}

/// Atiende un cuerpo JSON-RPC (objeto o lote). None = solo notificaciones (HTTP 202).
pub async fn handle(ctx: &Ctx<'_>, body: Value) -> Option<Value> {
    if let Value::Array(batch) = body {
        let mut out = vec![];
        for m in batch {
            if let Some(r) = one(ctx, m).await {
                out.push(r);
            }
        }
        return (!out.is_empty()).then(|| Value::Array(out));
    }
    one(ctx, body).await
}

async fn one(ctx: &Ctx<'_>, m: Value) -> Option<Value> {
    let id = m.get("id").cloned()?; // notificación: sin respuesta
    let method = m.get("method").and_then(Value::as_str).unwrap_or("");
    let params = m.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "agora-hub", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Herramientas de la interfaz de Hermes: tema por proyecto, widgets paramétricos reutilizables y acceso a los otros chats del proyecto. Widgets ya incluidos (widget_list): descargar (ofrece un archivo para bajar), secrets (pide variables/API keys al usuario sin que pasen por el chat), graficador (barras, torta, velas, líneas y funciones 2D/3D con sliders) y diagramador (diagramas SVG con sliders y checkboxes). Los archivos que el usuario sube o pega llegan como líneas `img1: /ruta` al final del mensaje, referidas en el texto como [img 1]; léelos desde esa ruta."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let mut t = tools();
            t.as_array_mut().unwrap().extend(crate::workspaces::tools().await);
            Ok(json!({"tools": t}))
        }
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            if crate::workspaces::is_tool(name) {
                return Some(json!({"jsonrpc": "2.0", "id": id, "result": match crate::workspaces::call(ctx.events, name, &args).await {
                    Ok(r) => r,
                    Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
                }}));
            }
            // Los errores de la herramienta van al modelo como resultado (isError), no como error de protocolo.
            Ok(match call(ctx, name, &args).await {
                Ok(v) => json!({"content": [{"type": "text", "text": text(&v)}], "structuredContent": wrap(v), "isError": false}),
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            })
        }
        _ => Err((-32601, format!("método desconocido: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((code, msg)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}),
    })
}

fn text(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| serde_json::to_string_pretty(v).unwrap_or_default())
}

// structuredContent tiene que ser un objeto.
fn wrap(v: Value) -> Value {
    if v.is_object() { v } else { json!({"result": v}) }
}

fn arg<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a.get(k).and_then(Value::as_str).with_context(|| format!("falta '{k}'"))
}

pub async fn call(ctx: &Ctx<'_>, name: &str, a: &Value) -> Result<Value> {
    let st = ctx.state;
    let notify = |kind: &str, payload: Value| {
        let _ = ctx.events.send(crate::upstream::event(kind, payload));
    };
    match name {
        "project_get_theme" => ui::theme_get(st, arg(a, "project")?),
        "project_set_theme" => {
            let p = arg(a, "project")?;
            let tokens = a.get("tokens").and_then(Value::as_object).context("faltan tokens")?;
            let v = ui::theme_set(st, p, tokens, a.get("merge").and_then(Value::as_bool).unwrap_or(true))?;
            notify("hub.theme.changed", json!({"project": p}));
            Ok(v)
        }
        "project_set_style" => {
            let p = arg(a, "project")?;
            let patch: serde_json::Map<String, Value> = a.as_object().into_iter().flatten().filter(|(k, _)| k.as_str() != "project").map(|(k, v)| (k.clone(), v.clone())).collect();
            let v = ui::style_set(st, p, &patch)?;
            notify("hub.theme.changed", json!({"project": p}));
            Ok(v)
        }
        "widget_list" => ui::widget_list(st, arg(a, "project")?, a.get("query").and_then(Value::as_str).unwrap_or("")),
        "widget_get" => ui::widget_get(st, arg(a, "project")?, arg(a, "id")?),
        "widget_save" => {
            let scope = if a.get("global").and_then(Value::as_bool) == Some(true) { ui::GLOBAL } else { arg(a, "project")? };
            let w = ui::widget_save(st, scope, a)?;
            notify("hub.widget.changed", json!({"scope": scope, "id": w["id"]}));
            Ok(json!({"saved": w["id"], "scope": scope, "version": w["version"],
                      "usage": format!("```widget\n{{\"id\": \"{}\", \"params\": {{}}}}\n```", w["id"].as_str().unwrap_or(""))}))
        }
        "widget_delete" => {
            let (p, id) = (arg(a, "project")?, arg(a, "id")?);
            let ok = ui::widget_delete(st, p, id)?;
            notify("hub.widget.changed", json!({"scope": p, "id": id}));
            Ok(json!({"deleted": ok}))
        }
        "chats_ask_private" => crate::commons::ask_request(st, actor(ctx, a)?, arg(a, "owner")?, a["chat_id"].as_str().unwrap_or(""), arg(a, "question")?),
        "chats_ask_private_result" => crate::commons::ask_result(st, actor(ctx, a)?, arg(a, "request_id")?),
        "wb_add_shape" | "wb_add_text" | "wb_clear" | "wb_update" | "wb_delete" => {
            let p = board(a)?;
            let r = match name {
                "wb_update" => crate::wb::update(st, p, arg(a, "id")?, a.get("patch").unwrap_or(&Value::Null))?,
                "wb_delete" => crate::wb::delete(st, p, &a["ids"].as_array().context("faltan ids")?.iter().filter_map(Value::as_str).collect::<Vec<_>>())?,
                "wb_add_shape" => crate::wb::add_shape(st, p, a)?,
                "wb_add_text" => crate::wb::add_text(st, p, a)?,
                _ => crate::wb::set(st, p, &json!({"type": "excalidraw", "version": 2, "elements": []}))?,
            };
            notify("hub.wb.changed", json!({"project": p}));
            Ok(r)
        }
        "wb_get" => crate::wb::get(st, board(a)?),
        "secrets_delete" => files::secrets_delete(st, arg(a, "file")?),
        "qr_svg" => Ok(json!({"svg": crate::devices::qr_svg(arg(a, "text")?)})),
        "chats_list" => {
            let p = arg(a, "project")?;
            let tree = gw(ctx.up, "projects.tree", json!({})).await?;
            let proj = tree["projects"].as_array().into_iter().flatten().find(|x| x["id"] == p || x["label"] == p)
                .with_context(|| format!("no existe el proyecto '{p}'"))?;
            let mut chats = vec![];
            let mut push = |s: &Value| {
                if s["archived"] != json!(true) && !chats.iter().any(|c: &Value| c["id"] == s["id"]) {
                    chats.push(json!({"id": s["id"], "title": s["title"], "preview": s["preview"], "last_active": s["last_active"]}));
                }
            };
            proj["previewSessions"].as_array().into_iter().flatten().for_each(&mut push);
            for r in proj["repos"].as_array().into_iter().flatten() {
                for g in r["groups"].as_array().into_iter().flatten() {
                    g["sessions"].as_array().into_iter().flatten().for_each(&mut push);
                }
            }
            Ok(json!({"project": proj["id"], "label": proj["label"], "path": proj["path"], "chats": chats}))
        }
        "chats_read" => {
            let sid = arg(a, "session_id")?;
            let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(20).min(100) as usize;
            let h = gw(ctx.up, "session.history", json!({"session_id": sid})).await?;
            let msgs: Vec<Value> = h["messages"].as_array().into_iter().flatten()
                .filter(|m| m["role"] == "user" || m["role"] == "assistant")
                .map(|m| json!({"role": m["role"], "text": content_text(&m["content"])}))
                .collect();
            let start = msgs.len().saturating_sub(limit);
            Ok(json!({"session_id": sid, "total": msgs.len(), "messages": msgs[start..]}))
        }
        "chats_send" => {
            let sid = arg(a, "session_id")?;
            let t = arg(a, "text")?;
            if t.trim().is_empty() || t.len() > 20_000 {
                bail!("texto vacío o demasiado largo");
            }
            // shortcut: tope por ventana en memoria en vez de contar saltos como bot_loop_guard de Hermes.
            if !rate_ok(&mut SENDS.lock().unwrap(), sid, Instant::now()) {
                bail!("demasiados mensajes a chats en los últimos 5 minutos (máx. {PER_CHAT} por chat, {TOTAL} en total); esperá o pedile al usuario");
            }
            let text = format!("[Mensaje de otro chat del proyecto]\n{t}");
            gw(ctx.up, "prompt.submit", json!({"session_id": sid, "text": text, "submission_id": nonce()})).await?;
            Ok(json!({"sent": true, "session_id": sid}))
        }
        "setup_finish" => {
            let p = arg(a, "project")?;
            notify("hub.setup.changed", json!({"project": p}));
            views::setup_finish(st, p)
        }
        "chattype_list" => views::type_list(st, arg(a, "project")?),
        "chattype_get" => views::type_get(st, arg(a, "project")?, arg(a, "id")?),
        "chattype_save" => {
            let scope = if a.get("global").and_then(Value::as_bool) == Some(true) { ui::GLOBAL } else { arg(a, "project")? };
            let t = views::type_save(st, scope, a)?;
            notify("hub.chattype.changed", json!({"scope": scope, "id": t["id"]}));
            Ok(json!({"saved": t["id"], "scope": scope, "version": t["version"]}))
        }
        "chattype_delete" => {
            let (p, id) = (arg(a, "project")?, arg(a, "id")?);
            let ok = views::type_delete(st, p, id)?;
            notify("hub.chattype.changed", json!({"scope": p, "id": id}));
            Ok(json!({"deleted": ok}))
        }
        "view_get" => views::view_full(st, arg(a, "view")?),
        "view_patch" => {
            let v = arg(a, "view")?;
            let ops = a.get("ops").and_then(Value::as_array).context("faltan ops")?;
            views::view_patch(st, v, ops)?;
            notify("hub.view.changed", json!({"view_id": v}));
            Ok(json!({"ok": true}))
        }
        "view_set_layout" => {
            let v = arg(a, "view")?;
            views::view_set_layout(st, v, a.get("layout").cloned().unwrap_or(Value::Null))?;
            notify("hub.view.changed", json!({"view_id": v}));
            Ok(json!({"ok": true}))
        }
        _ => bail!("herramienta desconocida: {name}"),
    }
}

fn content_text(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(""),
        _ => String::new(),
    }
}

fn nonce() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::getrandom(&mut b);
    hex::encode(b)
}

/// Llamada al gateway desde el propio Hub: se registra como un cliente efímero y espera su respuesta.
pub async fn gw(up: &Arc<Upstream>, method: &str, params: Value) -> Result<Value> {
    gw_on(up, None, method, params).await
}

/// Igual que `gw`, pero contra el gateway de un bot (si `profile` es Some); si no, enruta por session_id.
pub async fn gw_on(up: &Arc<Upstream>, profile: Option<&str>, method: &str, params: Value) -> Result<Value> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cid = up.add_client(tx);
    let id = format!("mcp-{}", nonce());
    let req = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    let sent = match profile {
        Some(p) => up.forward_to(cid, p, req),
        None => up.forward(cid, req),
    };
    let res = async {
        if !sent {
            bail!("gateway desconectado");
        }
        loop {
            let f = rx.recv().await.context("gateway desconectado")?;
            let Ok(v) = serde_json::from_str::<Value>(&f) else { continue };
            if v["id"] != json!(id) || v.get("method").is_some() {
                continue; // eventos repartidos a todos los clientes
            }
            if let Some(e) = v.get("error") {
                bail!("{}", e["message"].as_str().unwrap_or("error del gateway"));
            }
            return Ok(v["result"].clone());
        }
    };
    let out = tokio::time::timeout(Duration::from_secs(30), res).await.unwrap_or_else(|_| Err(anyhow::anyhow!("el gateway no respondió en 30 s")));
    up.remove_client(cid);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn initialize_list_and_widget_tools() {
        let dir = std::env::temp_dir().join(format!("hub-mcp-{}", std::process::id()));
        let up = Arc::new(Upstream::default());
        let (events, mut erx) = broadcast::channel(8);
        let ctx = Ctx { state: &dir, up: &up, events: &events, device: "" };
        let r = handle(&ctx, json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}})).await.unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert!(handle(&ctx, json!({"jsonrpc":"2.0","method":"notifications/initialized"})).await.is_none());
        let r = handle(&ctx, json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).await.unwrap();
        assert!(r["result"]["tools"].as_array().unwrap().len() >= 9);
        let save = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"widget_save","arguments":
            {"project":"inari","id":"kpi","template":"<b>{{v}}</b>","defaults":{"v":1}}}});
        let r = handle(&ctx, save).await.unwrap();
        assert_eq!(r["result"]["isError"], false, "{r}");
        assert!(erx.try_recv().unwrap().contains("hub.widget.changed"));
        let get = json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"widget_get","arguments":{"project":"inari","id":"kpi"}}});
        assert_eq!(handle(&ctx, get).await.unwrap()["result"]["structuredContent"]["template"], "<b>{{v}}</b>");
        // Sin gateway: error de herramienta, no de protocolo.
        let send = json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"chats_send","arguments":{"session_id":"x","text":"hola"}}});
        assert_eq!(handle(&ctx, send).await.unwrap()["result"]["isError"], true);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn send_rate_limit() {
        let (mut log, t0) = (VecDeque::new(), Instant::now());
        assert!((0..PER_CHAT).all(|_| rate_ok(&mut log, "a", t0)));
        assert!(!rate_ok(&mut log, "a", t0)); // 7º al mismo chat
        assert!(rate_ok(&mut log, "b", t0)); // otro chat sigue libre
        assert!(rate_ok(&mut log, "a", t0 + WINDOW + Duration::from_secs(1))); // la ventana se vació
    }
}
