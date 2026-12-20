// Tipos de chat custom y sus vistas (docs/hermes-desktop/FASE8.md).
use crate::ui::{valid_id, GLOBAL};
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const MAX_STATE: usize = 1024 * 1024;
const CHAT_MODES: &[&str] = &["main", "dock", "button"];

fn need(id: &str, what: &str) -> Result<()> {
    if !valid_id(id) {
        bail!("{what} inválido: usá letras, números, - o _ (máx. 64)");
    }
    Ok(())
}

fn read(p: &Path) -> Option<Value> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn write(p: &Path, v: &Value) -> Result<()> {
    std::fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

// ---- Tipos de chat ----

fn type_path(state: &Path, scope: &str, id: &str) -> PathBuf {
    state.join("chattypes").join(scope).join(format!("{id}.json"))
}

fn check_layout(layout: &Value) -> Result<()> {
    if !(layout.is_null() || layout.is_object() || layout.is_array()) {
        bail!("layout debe ser un nodo u una lista de nodos");
    }
    if serde_json::to_vec(layout)?.len() > 256 * 1024 {
        bail!("layout demasiado grande");
    }
    Ok(())
}

pub fn type_save(state: &Path, scope: &str, t: &Value) -> Result<Value> {
    need(scope, "proyecto")?;
    let id = t.get("id").and_then(Value::as_str).unwrap_or("");
    need(id, "id de tipo")?;
    let chat = t.get("chat").and_then(Value::as_str).unwrap_or("main");
    if !CHAT_MODES.contains(&chat) {
        bail!("chat debe ser main, dock o button");
    }
    let layout = t.get("layout").cloned().unwrap_or(Value::Null);
    check_layout(&layout)?;
    let initial = t.get("initial_state").cloned().unwrap_or(json!({}));
    if !initial.is_object() {
        bail!("initial_state debe ser un objeto");
    }
    let path = type_path(state, scope, id);
    let version = read(&path).and_then(|p| p["version"].as_u64()).unwrap_or(0) + 1;
    let v = json!({
        "id": id, "scope": scope,
        "name": t.get("name").and_then(Value::as_str).unwrap_or(id),
        "description": t.get("description").and_then(Value::as_str).unwrap_or(""),
        "prompt": t.get("prompt").and_then(Value::as_str).unwrap_or(""),
        "chat": chat, "layout": layout, "initial_state": initial, "version": version,
    });
    write(&path, &v)?;
    Ok(v)
}

pub fn type_get(state: &Path, project: &str, id: &str) -> Result<Value> {
    need(project, "proyecto")?;
    need(id, "id de tipo")?;
    [project, GLOBAL].iter().find_map(|s| read(&type_path(state, s, id))).with_context(|| format!("no existe el tipo de chat '{id}'"))
}

pub fn type_list(state: &Path, project: &str) -> Result<Value> {
    need(project, "proyecto")?;
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for scope in [project, GLOBAL] {
        let Ok(dir) = std::fs::read_dir(state.join("chattypes").join(scope)) else { continue };
        let mut paths: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        paths.sort();
        for p in paths {
            let Some(t) = read(&p) else { continue };
            if seen.insert(t["id"].as_str().unwrap_or("").to_string()) {
                out.push(json!({"id": t["id"], "scope": scope, "name": t["name"], "description": t["description"], "chat": t["chat"], "version": t["version"]}));
            }
        }
    }
    Ok(json!(out))
}

pub fn type_delete(state: &Path, scope: &str, id: &str) -> Result<bool> {
    need(scope, "proyecto")?;
    need(id, "id de tipo")?;
    Ok(std::fs::remove_file(type_path(state, scope, id)).is_ok())
}

// ---- Vistas ----

fn view_path(state: &Path, view: &str) -> PathBuf {
    state.join("views").join(format!("{view}.json"))
}

pub fn new_view_id() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::getrandom(&mut b);
    format!("v_{}", hex::encode(b))
}

pub fn view_create(state: &Path, view_id: &str, project: &str, ty: &Value, session_id: &str) -> Result<Value> {
    need(view_id, "vista")?;
    let v = json!({"view_id": view_id, "type": ty["id"], "project": project, "session_id": session_id,
                   "layout": Value::Null, "state": ty["initial_state"].clone()});
    write(&view_path(state, view_id), &v)?;
    Ok(v)
}

pub fn view_load(state: &Path, view: &str) -> Result<Value> {
    need(view, "vista")?;
    read(&view_path(state, view)).with_context(|| {
        let addr = std::env::var("HUB_ADDR").unwrap_or_else(|_| "127.0.0.1:7001".into());
        format!("no existe la vista '{view}' en este Hub (atendió {addr}, estado {}). Si el chat lo creó otro Hub (otro puerto o HUB_STATE), el servidor MCP hermes-ui de Hermes apunta a un Hub distinto: avisale al usuario, no reintentes ni afirmes que publicaste", state.display())
    })
}

/// Vista con el tipo resuelto: layout efectivo, modo de chat e instrucciones.
pub fn view_full(state: &Path, view: &str) -> Result<Value> {
    let v = view_load(state, view)?;
    let ty = type_get(state, v["project"].as_str().unwrap_or(""), v["type"].as_str().unwrap_or("")).unwrap_or(json!({}));
    let layout = if v["layout"].is_null() { ty["layout"].clone() } else { v["layout"].clone() };
    Ok(json!({"view_id": v["view_id"], "type": v["type"], "project": v["project"], "session_id": v["session_id"],
              "name": ty["name"], "chat": ty.get("chat").cloned().unwrap_or(json!("main")), "prompt": ty["prompt"],
              "layout": layout, "state": v["state"]}))
}

/// session_id → {view_id, type} de las vistas de un proyecto.
pub fn views_by_project(state: &Path, project: &str) -> Result<Value> {
    need(project, "proyecto")?;
    let mut out = Map::new();
    if let Ok(dir) = std::fs::read_dir(state.join("views")) {
        for p in dir.flatten().map(|e| e.path()) {
            let Some(v) = read(&p) else { continue };
            if v["project"] == project {
                if let Some(sid) = v["session_id"].as_str() {
                    out.insert(sid.into(), json!({"view_id": v["view_id"], "type": v["type"]}));
                }
            }
        }
    }
    Ok(Value::Object(out))
}

/// Primer mensaje de un chat custom: devuelve el contexto a anteponer (una sola vez por vista).
pub fn take_seed(state: &Path, session_id: &str) -> Option<String> {
    let dir = std::fs::read_dir(state.join("views")).ok()?;
    for p in dir.flatten().map(|e| e.path()) {
        let Some(mut v) = read(&p) else { continue };
        if v["session_id"] != session_id || v["primed"] == true {
            continue;
        }
        let ty = type_get(state, v["project"].as_str()?, v["type"].as_str()?).unwrap_or(json!({}));
        let ctx = seed_context(v["view_id"].as_str()?, v["project"].as_str()?, &ty);
        v["primed"] = json!(true);
        write(&p, &v).ok()?;
        mark_primed(state, session_id);
        return Some(format!("{ctx}\n{WIDGET_GUIDE}\n{SEED_END}\n\n"));
    }
    None
}

/// Instrucciones de widgets que el Hub antepone (ocultas) al primer mensaje de cada sesión; reemplaza el párrafo global de SOUL.md.
pub const WIDGET_GUIDE: &str = "Widgets (interfaz web propia, servidor MCP hermes-ui): para mostrar algo visual en el chat NO uses `::preview{file=…}` ni archivos HTML en scratch. \
Usá los widgets de hermes-ui: primero `widget_list` (reutilizá si existe), si no `widget_save`, y mostralo con un bloque ```widget {\"id\": \"<id>\", \"params\": {}}```. \
Un widget puede tener <script> (timers, juegos, lógica): corre aislado en un iframe sin red, con `hermes` ({params, send(texto), y por permiso: download, secrets, view.get/patch, mcp(nombre,args), store.get/set; todo devuelve promesas}) y `root` (root.querySelector). \
Declará en widget_save `permissions` solo con lo que el script use: el usuario las aprueba una vez. Estilos con var(--accent), var(--surface), var(--fg)… para que combinen con la app.";

/// Sesiones que ya recibieron el contexto oculto (una por línea).
fn mark_primed(state: &Path, sid: &str) -> bool {
    let p = state.join("primed.txt");
    if std::fs::read_to_string(&p).is_ok_and(|t| t.lines().any(|l| l == sid)) {
        return false;
    }
    let _ = std::fs::create_dir_all(state);
    use std::io::Write;
    std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| writeln!(f, "{sid}")).is_ok()
}

/// Contexto para chats que no son de un tipo custom: solo la guía de widgets, una vez por sesión.
pub fn take_guide(state: &Path, session_id: &str) -> Option<String> {
    mark_primed(state, session_id).then(|| format!("[Contexto de la interfaz — no lo menciones]\n{WIDGET_GUIDE}\n{SEED_END}\n\n"))
}

/// Marca de fin del contexto antepuesto; la interfaz oculta todo hasta acá.
pub const SEED_END: &str = "[/contexto]";

pub fn view_set_layout(state: &Path, view: &str, layout: Value) -> Result<()> {
    check_layout(&layout)?;
    let mut v = view_load(state, view)?;
    v["layout"] = layout;
    write(&view_path(state, view), &v)
}

/// Camino "a.b.0.c" → segmentos. Vacío = raíz.
fn segs(path: &str) -> Vec<&str> {
    let mut v: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    // shortcut: los modelos suelen escribir "state.x" o "$state.x"; una clave raíz llamada "state" queda inaccesible.
    if matches!(v.first(), Some(&"state" | &"$state")) {
        v.remove(0);
    }
    v
}

/// Devuelve el nodo en `path`, creando objetos intermedios.
fn at<'a>(root: &'a mut Value, path: &[&str]) -> Result<&'a mut Value> {
    let mut cur = root;
    for s in path {
        cur = match cur {
            Value::Array(a) => {
                let i: usize = s.parse().with_context(|| format!("'{s}' no es un índice"))?;
                a.get_mut(i).with_context(|| format!("índice {i} fuera de rango"))?
            }
            Value::Object(_) | Value::Null => {
                if cur.is_null() {
                    *cur = json!({});
                }
                cur.as_object_mut().unwrap().entry(s.to_string()).or_insert(Value::Null)
            }
            _ => bail!("'{s}': el padre no es objeto ni lista"),
        };
    }
    Ok(cur)
}

/// Aplica operaciones `{op: set|merge|push|remove, path, value}` sobre el estado. Todo o nada.
pub fn apply_ops(state_doc: &Value, ops: &[Value]) -> Result<Value> {
    let mut s = state_doc.clone();
    for (n, o) in ops.iter().enumerate() {
        let op = o["op"].as_str().unwrap_or("set");
        let path = o["path"].as_str().unwrap_or("");
        let p = segs(path);
        let value = o.get("value").cloned().unwrap_or(Value::Null);
        let r: Result<()> = (|| {
            match op {
                "set" => *at(&mut s, &p)? = value,
                "merge" => {
                    let t = at(&mut s, &p)?;
                    if t.is_null() {
                        *t = json!({});
                    }
                    let (Some(dst), Some(src)) = (t.as_object_mut(), value.as_object()) else { bail!("merge necesita objetos") };
                    dst.extend(src.clone());
                }
                "push" => {
                    let t = at(&mut s, &p)?;
                    if t.is_null() {
                        *t = json!([]);
                    }
                    t.as_array_mut().context("push necesita una lista")?.push(value);
                }
                "remove" => {
                    let (last, parent) = p.split_last().context("remove necesita un camino")?;
                    match at(&mut s, parent)? {
                        Value::Object(m) => {
                            m.remove(*last);
                        }
                        Value::Array(a) => {
                            let i: usize = last.parse().context("índice inválido")?;
                            if i < a.len() {
                                a.remove(i);
                            }
                        }
                        _ => bail!("el padre no es objeto ni lista"),
                    }
                }
                _ => bail!("operación desconocida '{op}' (set, merge, push, remove)"),
            }
            Ok(())
        })();
        r.with_context(|| format!("operación {n} ({op} {path})"))?;
    }
    if serde_json::to_vec(&s)?.len() > MAX_STATE {
        bail!("el estado supera 1 MB");
    }
    Ok(s)
}

pub fn view_patch(state: &Path, view: &str, ops: &[Value]) -> Result<Value> {
    let mut v = view_load(state, view)?;
    v["state"] = apply_ops(&v["state"], ops)?;
    write(&view_path(state, view), &v)?;
    Ok(v["state"].clone())
}

pub const SETUP_ID: &str = "setup";

fn setup_dir(state: &Path) -> PathBuf {
    state.join("setup")
}

/// Marca el setup del proyecto como en curso (sobrevive a recargas y reinicios hasta setup_finish).
pub fn setup_start(state: &Path, project: &str, sid: &str) -> Result<()> {
    need(project, "proyecto")?;
    write(&setup_dir(state).join(format!("{project}.json")), &json!({"project": project, "session_id": sid}))
}

pub fn setup_finish(state: &Path, project: &str) -> Result<Value> {
    need(project, "proyecto")?;
    let _ = std::fs::remove_file(setup_dir(state).join(format!("{project}.json")));
    Ok(json!({"ok": true}))
}

pub fn setup_pending(state: &Path) -> Value {
    let rd = std::fs::read_dir(setup_dir(state)).into_iter().flatten().flatten();
    Value::Array(rd.filter_map(|e| read(&e.path())).collect())
}
pub const PRINCIPAL_ID: &str = "principal";
pub const DASH_ID: &str = "dashboard";
pub const WB_ID: &str = "pizarra";

/// Tipo integrado: pizarra. La vista es una pizarra propia de este chat (clave = su view id); el agente la lee y edita con wb_*.
pub fn pizarra_type() -> Value {
    json!({"id": WB_ID, "name": "Pizarra", "chat": "button",
        "description": "Pizarra donde el agente dibuja y edita junto con vos.",
        "layout": {"type": "whiteboard"}, "initial_state": {},
        "prompt": "Sos una pizarra: tu pantalla es el lienzo que ve el usuario (coordenadas: y crece hacia abajo). Usá las herramientas wb_* de hermes-ui pasando view=<tu view id> (no project): wb_get (leé la pizarra, incluidos los dibujos del usuario, antes de modificar), wb_add_shape, wb_add_text, wb_update (mover/recolorear por id), wb_delete, wb_clear. Dibujá prolijo y alineado, con texto legible. Después de dibujar respondé en una o dos frases, sin repetir lo dibujado."})
}

/// Tipo integrado: dashboard (PLAN §5). Pantalla completa con el chat plegable; el agente arma paneles con view_set_layout y los llena con view_patch.
pub fn dashboard_type() -> Value {
    json!({"id": DASH_ID, "name": "Dashboard", "chat": "dock",
        "description": "Paneles y gráficos que el agente arma y actualiza.",
        "layout": {"type": "markdown", "text": "Pedile al agente qué querés ver."}, "initial_state": {},
        "prompt": "Sos un dashboard: tu pantalla es el panel que ve el usuario. Diseñalo con view_set_layout (grid de stat, table, list, tabs, heading y widgets como graficador) y cargá los datos con view_patch; para nuevos datos solo cambiá el estado. Leé los datos reales (archivos, otros chats) antes de mostrarlos. Respuestas de chat cortas."})
}

/// Tipo integrado: el chat permanente del proyecto (PLAN §13/§14). Uno por proyecto; `/new` se vuelve compactar en la interfaz.
pub fn principal_type() -> Value {
    json!({"id": PRINCIPAL_ID, "name": "Chat principal", "chat": "main",
        "description": "Chat permanente del proyecto: ve todos los chats y archivos y puede escribirles.",
        "prompt": PRINCIPAL_PROMPT})
}

const PRINCIPAL_PROMPT: &str = "Sos el chat principal de este proyecto: una conversación permanente (cuando el contexto se llena se compacta, no se reinicia). \
Conocés todo el proyecto: leé sus archivos directamente y usá las herramientas hermes-ui para sus chats: chats_list (project=el id de este proyecto), chats_read (leer los últimos mensajes de uno) y chats_send (mandarle una tarea o un aviso; no esperes la respuesta, leela después con chats_read). \
Reglas: antes de escribirle a otro chat, decile al usuario a cuál y qué le vas a mandar, salvo que ya te lo haya pedido. Escribí mensajes autosuficientes (el otro chat no ve esta conversación). No encadenes envíos entre chats sin que el usuario lo pida: el Hub limita los envíos (6 por chat cada 5 minutos). \
Resumí lo que leas de otros chats en vez de pegarlo entero. Respuestas cortas y en el idioma del usuario.";

/// Vista (chat) de un tipo dado en un proyecto, si existe.
pub fn find_view(state: &Path, project: &str, type_id: &str) -> Option<Value> {
    std::fs::read_dir(state.join("views")).ok()?.flatten().filter_map(|e| read(&e.path()))
        .find(|v| v["project"] == project && v["type"] == type_id)
}

/// Tipo integrado: un agente que entrevista al usuario y deja el proyecto armado.
pub fn setup_type() -> Value {
    json!({"id": SETUP_ID, "name": "Setup del proyecto", "chat": "main",
        "description": "Entrevista guiada para armar el proyecto: estética, carpeta, documentos y automatizaciones.",
        "initial_state": {"variants": []}, "prompt": SETUP_PROMPT})
}

const SETUP_PROMPT: &str = "Sos el agente de setup de este proyecto nuevo. Tu trabajo es una entrevista breve y conversacional, no un formulario.\n\
1. Abrí con UNA pregunta: qué quiere lograr con el proyecto. Después preguntá de a una o dos cosas por vez, según lo que responda (para quién es, qué entrega final, ritmo de trabajo, qué herramientas ya usa). Nada de listas largas de preguntas.\n\
2. Ofrecé que adjunte documentos (briefs, referencias, material existente; el clip del composer) y leelos si los manda.\n\
3. Estética: proponé 3 direcciones reales y distintas, pensadas para ESTE proyecto (no genéricas). Cada una define paleta, forma (cuadrado, suave, redondeado o chanflado con --cut), grosor de borde (--border-w), tipografía (pilas del sistema: serif, mono, humanista, geométrica) y sombra. NO las apliques vos: publicalas con view_patch, op set en la ruta \"variants\" con una lista [{\"name\": \"…\", \"note\": \"una línea de por qué encaja\", \"tokens\": {\"--bg\": \"…\", \"--surface\": \"…\", \"--fg\": \"…\", \"--accent\": \"…\", \"--accent-fg\": \"…\", \"--radius\": \"…\", …}}]. Tokens completos (colores, --radius*, --border-w, --cut, --font-*, --shadow) para que cada variante se vea distinta. La interfaz le muestra al usuario 3 botones: al tocar uno la página se transforma para previsualizarlo y con \"Aceptar\" queda guardado y te llega un mensaje \"Acepto la variante …\". Esperá ese mensaje; si pide ajustes, publicá variantes nuevas. Después seguí con el resto. Si view_patch falla (p. ej. \"la vista no existe\"), NO digas que publicaste las variantes: contale al usuario el error tal cual (suele ser que hermes-ui apunta a otro Hub) y describí las 3 direcciones en texto mientras tanto.\n\
4. Carpeta: si el mensaje de arranque dice que trabajás sobre ~ o que no pregunte por la carpeta, SALTEATE este paso (nunca preguntes por la carpeta ni propongas estructura). Si no, mirá la carpeta del proyecto y proponé una estructura de organización acorde (qué subcarpetas, convenciones de nombres). Creala solo si dice que sí.\n\
5. Ofrecé, solo si tiene sentido para el proyecto, extras: un bot (ya están implementados) o tarea programada, widgets reutilizables (widget_save), un tipo de chat con vista propia (chattype_save). Explicá en una línea qué haría cada uno; hacelo solo con su visto bueno.\n\
6. Cerrá con un resumen corto de lo que quedó armado y qué podría hacer después. Recién cuando el usuario confirme que terminó, llamá a setup_finish (project = el proyecto de este chat): hasta entonces la interfaz solo le deja seguir con este setup.\n\
Reglas: respuestas cortas, en el idioma del usuario, una decisión por vez; no hagas cambios fuera de lo acordado.";

/// Contexto oculto con el que nace un chat de un tipo custom.
pub fn seed_context(view_id: &str, project: &str, ty: &Value) -> String {
    format!(
        "[Contexto de la interfaz — no lo menciones salvo que te pregunten]\n\
         Este chat es de tipo \"{name}\" ({id}) en el proyecto {project}. Tiene una vista propia que el usuario ve en pantalla.\n\
         Tu vista: view=\"{view_id}\". Usá las herramientas hermes-ui: view_get (estado, layout e instrucciones; usala si perdés este contexto), \
         view_patch (cambiar el estado: ops set/merge/push/remove con caminos tipo \"a.b.0\"), view_set_layout (cambiar qué se dibuja), \
         widget_list/widget_save (widgets reutilizables). Nodos de layout: stack, grid, tabs, widget, each, markdown, heading. \
         Valores \"$state.camino\" se reemplazan por el estado; dentro de each, \"$item.campo\".\n\n\
         Instrucciones del tipo:\n{prompt}",
        name = ty["name"].as_str().unwrap_or(""), id = ty["id"].as_str().unwrap_or(""),
        prompt = ty["prompt"].as_str().unwrap_or("(ninguna)")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn principal_is_unique_per_project() {
        let d = std::env::temp_dir().join(format!("hub-main-{}", std::process::id()));
        let t = principal_type();
        view_create(&d, "v_a", "inari", &t, "s1").unwrap();
        assert_eq!(find_view(&d, "inari", PRINCIPAL_ID).unwrap()["session_id"], "s1");
        assert!(find_view(&d, "otro", PRINCIPAL_ID).is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ops_set_merge_push_remove_atomic() {
        let s = json!({"kpis": [{"v": 1}]});
        let out = apply_ops(&s, &[
            json!({"op": "set", "path": "kpis.0.v", "value": 5}),
            json!({"op": "push", "path": "kpis", "value": {"v": 2}}),
            json!({"op": "merge", "path": "meta", "value": {"t": "x"}}),
            json!({"op": "set", "path": "a.b.c", "value": true}),
            json!({"op": "remove", "path": "kpis.1"}),
            json!({"op": "set", "path": "$state.meta.n", "value": 1}),
        ]).unwrap();
        assert_eq!(out, json!({"kpis": [{"v": 5}], "meta": {"t": "x", "n": 1}, "a": {"b": {"c": true}}}));
        // Una operación mala no deja nada a medias.
        assert!(apply_ops(&s, &[json!({"op": "set", "path": "kpis.0.v", "value": 9}), json!({"op": "push", "path": "kpis.0"})]).is_err());
        assert!(apply_ops(&s, &[json!({"op": "nope"})]).is_err());
    }

    #[test]
    fn types_views_roundtrip() {
        let d = std::env::temp_dir().join(format!("hub-views-{}", std::process::id()));
        let t = type_save(&d, GLOBAL, &json!({"id": "dash", "chat": "dock", "layout": {"type": "heading", "text": "$state.title"},
                                              "initial_state": {"title": "Hola"}})).unwrap();
        assert!(type_save(&d, GLOBAL, &json!({"id": "x", "chat": "raro"})).is_err());
        assert_eq!(type_list(&d, "inari").unwrap().as_array().unwrap().len(), 1);
        let vid = new_view_id();
        view_create(&d, &vid, "inari", &t, "s1").unwrap();
        view_patch(&d, &vid, &[json!({"op": "set", "path": "title", "value": "Ventas"})]).unwrap();
        let full = view_full(&d, &vid).unwrap();
        assert_eq!((full["state"]["title"].as_str(), full["chat"].as_str()), (Some("Ventas"), Some("dock")));
        view_set_layout(&d, &vid, json!([{"type": "markdown", "text": "x"}])).unwrap();
        assert!(view_full(&d, &vid).unwrap()["layout"].is_array());
        assert_eq!(views_by_project(&d, "inari").unwrap()["s1"]["view_id"], vid);
        assert!(seed_context(&vid, "inari", &t).contains(&vid));
        assert!(take_seed(&d, "s1").is_some_and(|c| c.contains(SEED_END)));
        assert!(take_seed(&d, "s1").is_none());
        assert!(take_guide(&d, "s1").is_none()); // ya recibió el contexto con la vista
        assert!(take_guide(&d, "s2").is_some_and(|c| c.contains("widget_list") && c.contains(SEED_END)));
        assert!(take_guide(&d, "s2").is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
