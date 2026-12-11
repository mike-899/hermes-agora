// Estado de la interfaz que guarda el Hub: tema por proyecto y widgets paramétricos.
// Si el Hub conoce la carpeta del proyecto (`register`, la manda `chat.create` con su cwd), tema y widgets viven en
// `<proyecto>/.hermes-ui/{theme.json,widgets/,index.sqlite}`; si no, en $HUB_STATE/{themes,widgets}/ (estado previo,
// que `register` migra). `_global` siempre vive en el estado del Hub.
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Lo que un widget con script puede pedir; `send` (mandar al chat) lo tiene siempre. El usuario aprueba el resto.
/// Herramientas MCP que un widget puede llegar a pedir. Sin widget_save/chattype_save/secrets_delete: un widget no puede
/// reescribirse a sí mismo ni a otros. Cada widget declara cuáles usa (`mcp_tools`) y el usuario las aprueba.
pub const WIDGET_TOOLS: &[&str] = &["project_get_theme", "widget_list", "widget_get", "chats_list", "chats_read", "chats_send",
    "chattype_list", "chattype_get", "view_get", "view_patch"];
const PERMS: &[&str] = &["download", "secrets", "view", "mcp", "store"];

pub const GLOBAL: &str = "_global";

pub fn valid_id(p: &str) -> bool {
    !p.is_empty() && p.len() <= 64 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn need(id: &str, what: &str) -> Result<()> {
    if !valid_id(id) {
        bail!("{what} inválido: usá letras, números, - o _ (máx. 64)");
    }
    Ok(())
}

fn write_json(path: &Path, v: &Value) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn read_json(path: &Path) -> Option<Value> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

// ---- Tema ----

fn registry_path(state: &Path) -> PathBuf {
    state.join("project-dirs.json")
}

/// `<proyecto>/.hermes-ui` si el proyecto está registrado y su carpeta existe.
fn root(state: &Path, project: &str) -> Option<PathBuf> {
    let dir = read_json(&registry_path(state))?.get(project)?.as_str()?.to_string();
    Path::new(&dir).is_dir().then(|| Path::new(&dir).join(".hermes-ui"))
}

fn widgets_dir(state: &Path, scope: &str) -> PathBuf {
    match root(state, scope) {
        Some(r) if scope != GLOBAL => r.join("widgets"),
        _ => state.join("widgets").join(scope),
    }
}

/// Asocia el proyecto a su carpeta y migra lo que tenía en el estado del Hub (sin pisar lo que ya haya en la carpeta).
/// Marcador `.agora/project.yaml` que lee Plugin-Agora. Quien crea el proyecto es la persona dueña del Hub
/// (`$USER`): queda como admin y único miembro. Si ya existe no se toca (el admin edita `members` a mano).
pub fn mark(project: &str, dir: &str, me: &str) -> Result<Value> {
    need(project, "proyecto")?;
    if !Path::new(dir).is_absolute() || !Path::new(dir).is_dir() {
        bail!("la carpeta del proyecto debe ser una ruta absoluta existente");
    }
    if me.is_empty() || !me.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        bail!("usuario inválido");
    }
    let f = Path::new(dir).join(".agora/project.yaml");
    if f.exists() {
        // Devuelve el marcador existente para que la web muestre admin y miembros.
        let t = std::fs::read_to_string(&f).unwrap_or_default();
        let v = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).map(|x| x.trim().to_string());
        let members: Vec<String> = v("members").map(|m| m.trim_matches(['[', ']']).split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
        return Ok(json!({"created": false, "project": v("project"), "admin": v("admin"), "members": members}));
    }
    std::fs::create_dir_all(f.parent().unwrap())?;
    std::fs::write(&f, format!("project: {project}\nadmin: {me}\nmembers: [{me}]\n"))?;
    Ok(json!({"created": true}))
}

pub fn register(state: &Path, project: &str, dir: &str) -> Result<Value> {
    need(project, "proyecto")?;
    if project == GLOBAL || !Path::new(dir).is_absolute() || !Path::new(dir).is_dir() {
        bail!("la carpeta del proyecto debe ser una ruta absoluta existente");
    }
    let mut reg = read_json(&registry_path(state)).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    reg.insert(project.into(), json!(dir));
    write_json(&registry_path(state), &Value::Object(reg))?;
    let r = root(state, project).context("carpeta inválida")?;
    let mut moved = 0;
    let legacy = state.join("themes").join(format!("{project}.json"));
    if legacy.exists() {
        if !r.join("theme.json").exists() {
            std::fs::create_dir_all(&r)?;
            std::fs::copy(&legacy, r.join("theme.json"))?;
            moved += 1;
        }
        let _ = std::fs::remove_file(&legacy);
    }
    let old = state.join("widgets").join(project);
    for e in std::fs::read_dir(&old).into_iter().flatten().flatten() {
        let to = r.join("widgets").join(e.file_name());
        if !to.exists() {
            std::fs::create_dir_all(to.parent().unwrap())?;
            std::fs::copy(e.path(), &to)?;
            moved += 1;
        }
        let _ = std::fs::remove_file(e.path());
    }
    let _ = std::fs::remove_dir(&old);
    index_rebuild(&r)?;
    Ok(json!({"root": r, "migrated": moved}))
}

// ---- Índice SQLite de widgets (`<proyecto>/.hermes-ui/index.sqlite`): listar/buscar sin leer cada JSON ----
// shortcut: el índice solo se actualiza desde el Hub; si alguien edita los .json a mano, se corrige con `register` (reconstruye).

fn index_db(r: &Path) -> Result<rusqlite::Connection> {
    std::fs::create_dir_all(r)?;
    let db = rusqlite::Connection::open(r.join("index.sqlite"))?;
    db.execute("create table if not exists widgets(id text primary key, hay text not null, row text not null)", [])?;
    Ok(db)
}

fn list_row(w: &Value) -> Value {
    json!({"id": w["id"], "scope": w["scope"], "title": w["title"], "description": w["description"],
           "schema": w["schema"], "defaults": w["defaults"], "version": w["version"]})
}

fn index_put(r: &Path, w: &Value) -> Result<()> {
    let hay = format!("{} {} {}", w["id"].as_str().unwrap_or(""), w["title"].as_str().unwrap_or(""), w["description"].as_str().unwrap_or("")).to_lowercase();
    index_db(r)?.execute("insert or replace into widgets values(?1,?2,?3)", (w["id"].as_str().unwrap_or(""), hay, list_row(w).to_string()))?;
    Ok(())
}

fn index_rebuild(r: &Path) -> Result<()> {
    index_db(r)?.execute("delete from widgets", [])?;
    for e in std::fs::read_dir(r.join("widgets")).into_iter().flatten().flatten() {
        if let Some(w) = read_json(&e.path()) {
            index_put(r, &w)?;
        }
    }
    Ok(())
}

fn index_query(r: &Path, q: &str) -> Result<Vec<Value>> {
    let db = index_db(r)?;
    let mut st = db.prepare("select row from widgets where hay like ?1 escape '\\' order by id")?;
    let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let rows = st.query_map([like], |r| r.get::<_, String>(0))?;
    Ok(rows.flatten().filter_map(|s| serde_json::from_str(&s).ok()).collect())
}

fn theme_path(state: &Path, project: &str) -> PathBuf {
    match root(state, project) {
        Some(r) => r.join("theme.json"),
        None => state.join("themes").join(format!("{project}.json")),
    }
}

pub fn theme_get(state: &Path, project: &str) -> Result<Value> {
    need(project, "proyecto")?;
    Ok(read_json(&theme_path(state, project)).unwrap_or(json!({})))
}

/// Reemplaza el tema del proyecto. `merge` conserva los tokens que no se mandan.
pub fn theme_set(state: &Path, project: &str, tokens: &Map<String, Value>, merge: bool) -> Result<Value> {
    need(project, "proyecto")?;
    // Solo variables CSS con valores cortos y sin cosas que escapen del valor.
    for (k, v) in tokens {
        let s = v.as_str().context("los valores deben ser texto")?;
        if !k.starts_with("--") || k.len() > 64 || s.len() > 200 || s.contains(['{', '}', ';', '<']) {
            bail!("token inválido: {k}");
        }
        css_check(s).with_context(|| format!("token {k}"))?;
    }
    let mut out = theme_get(state, project)?.as_object().cloned().unwrap_or_default();
    if !merge {
        out.retain(|k, _| k.starts_with('$')); // los extras de style_set (css, layout, fondo, regiones) sobreviven al reemplazo de tokens
    }
    out.extend(tokens.clone());
    let v = Value::Object(out);
    write_json(&theme_path(state, project), &v)?;
    Ok(v)
}

/// CSS del proyecto: sin imports, scripts ni recursos externos; llaves balanceadas (la web lo anida bajo `div.app`).
/// url() solo con data:image/ (png, jpeg, webp, gif) o una ruta del propio Hub ("/…", no "//").
pub fn css_check(css: &str) -> Result<()> {
    if css.len() > 32 * 1024 {
        bail!("css demasiado grande (máx. 32 KB)");
    }
    let low = css.to_lowercase().replace(char::is_whitespace, "");
    for bad in ["@import", "@charset", "@font-face", "expression(", "javascript:", "-moz-binding", "behavior:", "<", "\\", "/*", "image-set(", "src("] {
        if low.contains(bad) {
            bail!("css no permitido: contiene '{bad}'");
        }
    }
    let mut rest = low.as_str();
    while let Some(i) = rest.find("url(") {
        rest = &rest[i + 4..];
        let u = rest.trim_start_matches(['"', '\'']);
        let ok = ["data:image/png", "data:image/jpeg", "data:image/webp", "data:image/gif"].iter().any(|p| u.starts_with(p)) || (u.starts_with('/') && !u.starts_with("//"));
        if !ok {
            bail!("url() solo admite data:image/(png|jpeg|webp|gif) o rutas del Hub que empiecen con /");
        }
    }
    let mut depth = 0i32;
    for c in css.chars() {
        depth += (c == '{') as i32 - (c == '}') as i32;
        if depth < 0 {
            bail!("css con llaves desbalanceadas");
        }
    }
    if depth != 0 {
        bail!("css con llaves desbalanceadas");
    }
    Ok(())
}

/// Extras del tema, guardados en theme.json con clave `$…`: css (hoja scopeada al proyecto), layout ({left,right,header: bool}),
/// bg ({image, size, fixed}) y regions ({top, bottom}: listas de nodos de layout, p. ej. widgets). null borra la clave.
pub fn style_set(state: &Path, project: &str, patch: &Map<String, Value>) -> Result<Value> {
    need(project, "proyecto")?;
    let mut out = theme_get(state, project)?.as_object().cloned().unwrap_or_default();
    for (k, v) in patch {
        let key = format!("${k}");
        if v.is_null() {
            out.remove(&key);
            continue;
        }
        match k.as_str() {
            "css" => css_check(v.as_str().context("css debe ser texto")?)?,
            "layout" => {
                let o = v.as_object().context("layout debe ser un objeto")?;
                if o.iter().any(|(k, v)| !matches!(k.as_str(), "left" | "right" | "header") || !v.is_boolean()) {
                    bail!("layout: solo left, right, header (booleanos; false oculta)");
                }
            }
            "bg" => {
                let o = v.as_object().context("bg debe ser un objeto")?;
                if o.keys().any(|k| !matches!(k.as_str(), "image" | "size" | "fixed")) {
                    bail!("bg: solo image, size (cover|contain|auto), fixed");
                }
                if let Some(img) = o.get("image") {
                    if img.as_str().is_some_and(|i| i.contains(['"', ')', '\\', '\n', '\'', ' '])) {
                        bail!("bg.image no puede llevar comillas, paréntesis, barras ni espacios");
                    }
                    css_check(&format!("a{{background:url({})}}", img.as_str().context("bg.image debe ser texto")?))?;
                }
            }
            "regions" => {
                let o = v.as_object().context("regions debe ser un objeto")?;
                if o.iter().any(|(k, v)| !matches!(k.as_str(), "top" | "bottom") || !v.is_array()) || v.to_string().len() > 64 * 1024 {
                    bail!("regions: top y bottom, listas de nodos (máx. 64 KB)");
                }
            }
            _ => bail!("estilo desconocido '{k}' (css, layout, bg, regions)"),
        }
        out.insert(key, v.clone());
    }
    let v = Value::Object(out);
    write_json(&theme_path(state, project), &v)?;
    Ok(v)
}

// ---- Widgets ----
// Un widget = plantilla HTML con {{param}} + JSON Schema de parámetros + valores por defecto.
// Se buscan primero en el proyecto y después en `_global`.

fn widget_path(state: &Path, scope: &str, id: &str) -> PathBuf {
    widgets_dir(state, scope).join(format!("{id}.json"))
}

pub fn widget_save(state: &Path, scope: &str, w: &Value) -> Result<Value> {
    need(scope, "proyecto")?;
    if scope == "_builtin" {
        bail!("_builtin está reservado"); // la UI corre sin aislar los widgets de ese ámbito
    }
    let id = w.get("id").and_then(Value::as_str).unwrap_or("");
    need(id, "id de widget")?;
    let template = w.get("template").and_then(Value::as_str).context("falta template (HTML)")?;
    if template.len() > 64 * 1024 {
        bail!("template demasiado grande (máx. 64 KB)");
    }
    let schema = w.get("schema").cloned().unwrap_or(json!({"type": "object", "properties": {}}));
    if !schema.is_object() {
        bail!("schema debe ser un objeto JSON Schema");
    }
    let defaults = w.get("defaults").cloned().unwrap_or(json!({}));
    if !defaults.is_object() {
        bail!("defaults debe ser un objeto");
    }
    let permissions = w.get("permissions").cloned().unwrap_or(json!([]));
    if !permissions.as_array().is_some_and(|a| a.iter().all(|p| p.as_str().is_some_and(|p| PERMS.contains(&p)))) {
        bail!("permissions: lista con valores de {PERMS:?}");
    }
    let mcp_tools = w.get("mcp_tools").cloned().unwrap_or(json!([]));
    if !mcp_tools.as_array().is_some_and(|a| a.iter().all(|p| p.as_str().is_some_and(|p| WIDGET_TOOLS.contains(&p)))) {
        bail!("mcp_tools: lista con valores de {WIDGET_TOOLS:?}");
    }
    let path = widget_path(state, scope, id);
    let prev = read_json(&path);
    let version = prev.as_ref().and_then(|p| p["version"].as_u64()).unwrap_or(0) + 1;
    let v = json!({
        "id": id,
        "scope": scope,
        "title": w.get("title").and_then(Value::as_str).unwrap_or(id),
        "description": w.get("description").and_then(Value::as_str).unwrap_or(""),
        "template": template,
        "schema": schema,
        "defaults": defaults,
        "permissions": permissions,
        "mcp_tools": mcp_tools,
        "version": version,
    });
    write_json(&path, &v)?;
    if let Some(r) = root(state, scope) {
        index_put(&r, &v)?;
    }
    Ok(v)
}

// Widgets incluidos en el binario (hub/builtin/<id>.json = metadatos, <id>.html = plantilla). Un widget guardado
// con el mismo id en el proyecto o en _global los reemplaza. `/*@expr*/` se sustituye por builtin/expr.js.
const BUILTIN: &[(&str, &str, &str)] = &[
    ("descargar", include_str!("../builtin/descargar.json"), include_str!("../builtin/descargar.html")),
    ("secrets", include_str!("../builtin/secrets.json"), include_str!("../builtin/secrets.html")),
    ("graficador", include_str!("../builtin/graficador.json"), include_str!("../builtin/graficador.html")),
    ("diagramador", include_str!("../builtin/diagramador.json"), include_str!("../builtin/diagramador.html")),
];
const EXPR_JS: &str = include_str!("../builtin/expr.js");

fn builtin(id: &str) -> Option<Value> {
    let (_, meta, tpl) = BUILTIN.iter().find(|b| b.0 == id)?;
    let mut v: Value = serde_json::from_str(meta).expect("builtin/*.json inválido");
    v["id"] = json!(id);
    v["scope"] = json!("_builtin");
    v["template"] = json!(tpl.replace("/*@expr*/", EXPR_JS));
    v["version"] = json!(1);
    Some(v)
}

pub fn widget_get(state: &Path, project: &str, id: &str) -> Result<Value> {
    need(project, "proyecto")?;
    need(id, "id de widget")?;
    [project, GLOBAL]
        .iter()
        .find_map(|s| read_json(&widget_path(state, s, id)))
        .or_else(|| builtin(id))
        // shortcut: el agente no sabe el id del proyecto y a veces guarda en otro ("default"); buscar en todos hasta pasarle el proyecto por sesión.
        .or_else(|| std::fs::read_dir(state.join("widgets")).ok()?.flatten().find_map(|d| read_json(&d.path().join(format!("{id}.json")))))
        .or_else(|| read_json(&registry_path(state))?.as_object()?.keys().find_map(|p| read_json(&widget_path(state, p, id))))
        .with_context(|| format!("no existe el widget '{id}'"))
}

/// Lista (sin las plantillas) los widgets del proyecto y los globales; `query` filtra por id/título/descripción.
pub fn widget_list(state: &Path, project: &str, query: &str) -> Result<Value> {
    need(project, "proyecto")?;
    let q = query.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for scope in [project, GLOBAL] {
        let rows = match root(state, scope).filter(|_| scope != GLOBAL) {
            Some(r) => index_query(&r, &q)?,
            None => {
                let Ok(dir) = std::fs::read_dir(widgets_dir(state, scope)) else { continue };
                let mut entries: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
                entries.sort();
                entries.iter().filter_map(|p| read_json(p)).filter(|w| {
                    let hay = format!("{} {} {}", w["id"].as_str().unwrap_or(""), w["title"].as_str().unwrap_or(""), w["description"].as_str().unwrap_or("")).to_lowercase();
                    hay.contains(&q)
                }).map(|w| list_row(&w)).collect()
            }
        };
        for mut row in rows {
            row["scope"] = json!(scope);
            if seen.insert(row["id"].as_str().unwrap_or("").to_string()) {
                out.push(row);
            }
        }
    }
    for (id, ..) in BUILTIN {
        let w = builtin(id).unwrap();
        let hay = format!("{id} {} {}", w["title"].as_str().unwrap_or(""), w["description"].as_str().unwrap_or("")).to_lowercase();
        if seen.insert(id.to_string()) && (q.is_empty() || hay.contains(&q)) {
            out.push(json!({"id": id, "scope": "_builtin", "title": w["title"], "description": w["description"],
                            "schema": w["schema"], "defaults": w["defaults"], "version": 1}));
        }
    }
    Ok(json!(out))
}

// Datos propios de un widget: un objeto clave→valor por proyecto y widget (máx. 256 KB).
fn store_path(state: &Path, project: &str, id: &str) -> PathBuf {
    state.join("widget-data").join(project).join(format!("{id}.json"))
}

pub fn store_get(state: &Path, project: &str, id: &str) -> Result<Value> {
    need(project, "proyecto")?;
    need(id, "id de widget")?;
    Ok(read_json(&store_path(state, project, id)).unwrap_or(json!({})))
}

/// `value` null borra la clave.
pub fn store_set(state: &Path, project: &str, id: &str, key: &str, value: Value) -> Result<Value> {
    if key.is_empty() || key.len() > 64 {
        bail!("clave inválida");
    }
    let mut m = store_get(state, project, id)?;
    if value.is_null() { m.as_object_mut().unwrap().remove(key); } else { m[key] = value; }
    if serde_json::to_vec(&m)?.len() > 256 * 1024 {
        bail!("los datos del widget superan 256 KB");
    }
    write_json(&store_path(state, project, id), &m)?;
    Ok(m)
}

// ---- Aprobación de widgets (por persona: vive en el estado de este Hub) ----
// La aprobación vale para el contenido exacto: hash de plantilla + permisos + herramientas MCP declaradas.

fn str_list(w: &Value, k: &str) -> Vec<String> {
    let mut v: Vec<String> = w[k].as_array().map_or(vec![], |a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect());
    v.sort();
    v
}

/// Un widget necesita aprobación si pide algo más que `send` o declara herramientas MCP. Los `_builtin` (código del Hub) no.
fn needs_approval(w: &Value) -> bool {
    w["scope"] != "_builtin" && (str_list(w, "permissions").iter().any(|p| p != "send") || !str_list(w, "mcp_tools").is_empty())
}

fn approval_key(w: &Value) -> String {
    use sha2::{Digest, Sha256};
    let body = json!([w["scope"], w["id"], w["template"], str_list(w, "permissions"), str_list(w, "mcp_tools")]).to_string();
    format!("{}:{}:{}", w["scope"].as_str().unwrap_or(""), w["id"].as_str().unwrap_or(""), &format!("{:x}", Sha256::digest(body))[..24])
}

fn approvals_path(state: &Path) -> PathBuf {
    state.join("widget-approvals.json")
}

fn is_approved(state: &Path, w: &Value) -> bool {
    !needs_approval(w) || read_json(&approvals_path(state)).is_some_and(|m| m[approval_key(w)] == true)
}

pub fn approval_get(state: &Path, project: &str, id: &str) -> Result<Value> {
    let w = widget_get(state, project, id)?;
    Ok(json!({"approved": is_approved(state, &w), "mcp_tools": str_list(&w, "mcp_tools")}))
}

pub fn approval_set(state: &Path, project: &str, id: &str, approved: bool) -> Result<Value> {
    let w = widget_get(state, project, id)?;
    let mut m = read_json(&approvals_path(state)).filter(Value::is_object).unwrap_or(json!({}));
    if approved { m[approval_key(&w)] = json!(true) } else { m.as_object_mut().unwrap().remove(&approval_key(&w)); }
    write_json(&approvals_path(state), &m)?;
    approval_get(state, project, id)
}

/// Chequeo de `hub.mcp.call`: el widget debe estar aprobado y la herramienta tiene que estar en lo que declaró y se aprobó.
pub fn widget_may_call(state: &Path, project: &str, id: &str, tool: &str) -> Result<()> {
    let w = widget_get(state, project, id)?;
    if !WIDGET_TOOLS.contains(&tool) || !str_list(&w, "mcp_tools").iter().any(|t| t == tool) {
        bail!("el widget no declara la herramienta {tool}");
    }
    if !is_approved(state, &w) {
        bail!("el widget no está aprobado");
    }
    Ok(())
}

pub fn widget_delete(state: &Path, scope: &str, id: &str) -> Result<bool> {
    need(scope, "proyecto")?;
    need(id, "id de widget")?;
    let ok = std::fs::remove_file(widget_path(state, scope, id)).is_ok();
    if let Some(r) = root(state, scope).filter(|_| scope != GLOBAL) {
        index_db(&r)?.execute("delete from widgets where id = ?1", [id])?;
    }
    Ok(ok)
}

#[cfg(test)]
mod tests {
    #[test]
    fn approval_and_mcp_allowlist() {
        use super::*;
        let d = std::env::temp_dir().join(format!("hub-appr-{}", std::process::id()));
        let w = |t: &str, tools: Value| json!({"id": "w", "template": t, "permissions": ["mcp"], "mcp_tools": tools});
        widget_save(&d, "p", &w("<b>1</b>", json!(["chats_list"]))).unwrap();
        assert!(widget_save(&d, "p", &w("x", json!(["widget_save"]))).is_err());
        assert_eq!(approval_get(&d, "p", "w").unwrap()["approved"], false);
        assert!(widget_may_call(&d, "p", "w", "chats_list").is_err()); // sin aprobar
        approval_set(&d, "p", "w", true).unwrap();
        assert!(widget_may_call(&d, "p", "w", "chats_list").is_ok());
        assert!(widget_may_call(&d, "p", "w", "chats_send").is_err() && widget_may_call(&d, "p", "w", "widget_save").is_err());
        widget_save(&d, "p", &w("<b>2</b>", json!(["chats_list"]))).unwrap(); // contenido nuevo: hay que reaprobar
        assert_eq!(approval_get(&d, "p", "w").unwrap()["approved"], false);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mark_writes_marker_once() {
        use super::*;
        let d = std::env::temp_dir().join(format!("hub-mark-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let dir = d.to_str().unwrap();
        assert_eq!(mark("nube", dir, "bob").unwrap()["created"], true);
        assert_eq!(std::fs::read_to_string(d.join(".agora/project.yaml")).unwrap(), "project: nube\nadmin: bob\nmembers: [bob]\n");
        let r = mark("nube", dir, "alice").unwrap();
        assert_eq!((r["created"].clone(), r["admin"].clone(), r["members"].clone()), (json!(false), json!("bob"), json!(["bob"])));
        assert!(mark("nube", "relativa", "bob").is_err() && mark("nube", dir, "a b").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn css_and_style() {
        use super::*;
        assert!(css_check(".msg { color: red; } @media (min-width:1px){ a{b:c} }").is_ok());
        assert!(css_check("a{background:url(data:image/png;base64,AAAA)} b{background:url('/files/x.png')}").is_ok());
        for bad in ["@import 'x';", "a{background:url(https://x.io/a.png)}", "a{background:url(//x.io/a)}", "} body{display:none} a{", "a{width:expression(1)}", "a{", "a{background:url(data:image/svg+xml,x)}"] {
            assert!(css_check(bad).is_err(), "{bad}");
        }
        let d = std::env::temp_dir().join(format!("hub-style-{}", std::process::id()));
        let m = |v: Value| v.as_object().unwrap().clone();
        style_set(&d, "p", &m(json!({"css": "a{b:c}", "layout": {"left": false}, "bg": {"image": "/x.png"}, "regions": {"top": [{"type": "markdown", "text": "hola"}]}}))).unwrap();
        assert!(style_set(&d, "p", &m(json!({"layout": {"foo": true}}))).is_err());
        assert!(style_set(&d, "p", &m(json!({"bg": {"image": "x\") ,y"}}))).is_err());
        assert!(style_set(&d, "p", &m(json!({"script": "x"}))).is_err());
        theme_set(&d, "p", &m(json!({"--bg": "#000"})), false).unwrap();
        assert!(theme_set(&d, "p", &m(json!({"--bg": "url(https://x.io/a)"})), true).is_err());
        let t = theme_get(&d, "p").unwrap();
        assert_eq!((t["--bg"].as_str(), t["$css"].as_str()), (Some("#000"), Some("a{b:c}")));
        style_set(&d, "p", &m(json!({"css": null}))).unwrap();
        assert!(theme_get(&d, "p").unwrap().get("$css").is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    use super::*;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("hub-ui-{name}-{}", std::process::id()))
    }

    #[test]
    fn theme_roundtrip_merge_and_validation() {
        let d = tmp("theme");
        let t = |v: Value| v.as_object().unwrap().clone();
        theme_set(&d, "inari", &t(json!({"--accent": "#c33", "--bg": "#fff"})), false).unwrap();
        theme_set(&d, "inari", &t(json!({"--accent": "#0a0"})), true).unwrap();
        let got = theme_get(&d, "inari").unwrap();
        assert_eq!((got["--accent"].as_str(), got["--bg"].as_str()), (Some("#0a0"), Some("#fff")));
        assert!(theme_set(&d, "inari", &t(json!({"--x": "red;}body{"})), true).is_err());
        assert!(theme_get(&d, "../etc").is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn widgets_project_overrides_global_and_versions() {
        let d = tmp("widgets");
        let w = |t: &str| json!({"id": "kpi", "title": t, "template": "<b>{{v}}</b>", "defaults": {"v": 1}});
        widget_save(&d, GLOBAL, &w("global")).unwrap();
        assert_eq!(widget_get(&d, "inari", "kpi").unwrap()["title"], "global");
        widget_save(&d, "inari", &w("local")).unwrap();
        let v2 = widget_save(&d, "inari", &w("local2")).unwrap();
        assert_eq!(v2["version"], 2);
        assert_eq!(widget_get(&d, "inari", "kpi").unwrap()["title"], "local2");
        let list = widget_list(&d, "inari", "").unwrap();
        assert_eq!(list.as_array().unwrap().iter().filter(|w| w["id"] == "kpi").count(), 1); // el del proyecto tapa al global
        assert!(widget_list(&d, "inari", "zzzz").unwrap().as_array().unwrap().is_empty());
        assert!(widget_save(&d, "inari", &json!({"id": "x/../y", "template": ""})).is_err());
        assert!(widget_delete(&d, "inari", "kpi").unwrap());
        assert_eq!(widget_get(&d, "inari", "kpi").unwrap()["title"], "global");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn registered_project_lives_in_hermes_ui_and_migrates() {
        let d = tmp("reg");
        let proj = tmp("regproj");
        std::fs::create_dir_all(&proj).unwrap();
        let t = |v: Value| v.as_object().unwrap().clone();
        theme_set(&d, "inari", &t(json!({"--accent": "#c33"})), false).unwrap(); // estado previo
        widget_save(&d, "inari", &json!({"id": "kpi", "title": "Ventas", "template": "x"})).unwrap();
        assert!(register(&d, "inari", "relativa").is_err());
        let r = register(&d, "inari", proj.to_str().unwrap()).unwrap();
        assert_eq!(r["migrated"], 2);
        assert!(!d.join("themes/inari.json").exists() && proj.join(".hermes-ui/theme.json").exists());
        assert_eq!(theme_get(&d, "inari").unwrap()["--accent"], "#c33");
        theme_set(&d, "inari", &t(json!({"--bg": "#fff"})), true).unwrap();
        assert!(proj.join(".hermes-ui/theme.json").exists());
        widget_save(&d, "inari", &json!({"id": "otro", "title": "Gastos 50%", "template": "y"})).unwrap();
        assert_eq!(widget_list(&d, "inari", "venta").unwrap().as_array().unwrap().len(), 1);
        assert_eq!(widget_list(&d, "inari", "50%").unwrap().as_array().unwrap().len(), 1);
        assert_eq!(widget_get(&d, "inari", "kpi").unwrap()["title"], "Ventas");
        assert!(widget_delete(&d, "inari", "kpi").unwrap());
        assert!(widget_list(&d, "inari", "venta").unwrap().as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(proj);
    }

    #[test]
    fn permissions_and_store() {
        let d = tmp("store");
        let w = |p: Value| json!({"id": "k", "template": "x", "permissions": p});
        assert_eq!(widget_save(&d, "inari", &w(json!(["mcp"]))).unwrap()["permissions"], json!(["mcp"]));
        assert!(widget_save(&d, "inari", &w(json!(["root"]))).is_err());
        assert!(widget_save(&d, "_builtin", &w(json!([]))).is_err());
        store_set(&d, "inari", "k", "n", json!(1)).unwrap();
        assert_eq!(store_get(&d, "inari", "k").unwrap()["n"], 1);
        assert!(store_set(&d, "inari", "k", "big", json!("x".repeat(300_000))).is_err());
        assert!(store_get(&d, "../x", "k").is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn builtins_are_listed_loadable_and_overridable() {
        let d = tmp("builtin");
        for id in ["descargar", "secrets", "graficador", "diagramador"] {
            let w = widget_get(&d, "inari", id).unwrap();
            let t = w["template"].as_str().unwrap();
            assert!(t.contains("<script>") && !t.contains("/*@expr*/"), "{id}");
            assert!(w["schema"].is_object() && !w["description"].as_str().unwrap().is_empty(), "{id}");
        }
        assert_eq!(widget_list(&d, "inari", "").unwrap().as_array().unwrap().len(), 4);
        widget_save(&d, "inari", &json!({"id": "secrets", "title": "mío", "template": "x"})).unwrap();
        assert_eq!(widget_get(&d, "inari", "secrets").unwrap()["title"], "mío");
        let _ = std::fs::remove_dir_all(d);
    }
}
