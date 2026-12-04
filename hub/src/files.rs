// Archivos del Hub: subidas al `dump/<perfil>/` del proyecto, descargas acotadas y secretos temporales.
// "Perfil" = el dispositivo emparejado (una instancia del Hub por persona, ver PLAN §4.1).
// Auth: `Authorization: Bearer <token>` (el token nunca va en la URL).
use crate::{devices, mcp, App};
use anyhow::{bail, Context, Result};
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MAX_UPLOAD: usize = 100 * 1024 * 1024;
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024; // shortcut: se lee entero a memoria; pasar a streaming si hacen falta archivos mayores.
const SECRET_TTL_SECS: u64 = 600;

fn device(app: &App, h: &HeaderMap) -> Option<String> {
    let t = h.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?;
    devices::check(&app.state, t.trim())
}

fn fail(code: StatusCode, e: impl std::fmt::Display) -> Response {
    (code, Json(json!({"error": format!("{e}")}))).into_response()
}

/// Nombre seguro de archivo: sin rutas, sin puntos iniciales, solo [A-Za-z0-9._-].
pub fn safe_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = base.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
    let s = s.trim_start_matches('.');
    let s: String = s.chars().take(100).collect();
    if s.is_empty() { "archivo".into() } else { s }
}

/// Carpetas de los proyectos conocidas por el gateway (id → ruta real).
async fn project_paths(app: &App) -> Result<Vec<(String, PathBuf)>> {
    let tree = mcp::gw(&app.up, "projects.tree", json!({})).await?;
    Ok(tree["projects"].as_array().into_iter().flatten()
        .filter_map(|p| Some((p["id"].as_str()?.to_string(), PathBuf::from(p["path"].as_str()?).canonicalize().ok()?)))
        .collect())
}

fn scratch_root() -> Option<PathBuf> {
    let home = std::env::var_os("HERMES_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".hermes"));
    home.join("cache/scratch").canonicalize().ok()
}

/// POST /upload?project=<id>&name=<archivo>  (cuerpo = bytes) → guarda en <proyecto>/dump/<dispositivo>/.
pub async fn upload(State(app): State<App>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, body: Bytes) -> Response {
    let Some(dev) = device(&app, &headers) else { return StatusCode::UNAUTHORIZED.into_response() };
    let r: Result<Value> = async {
        if body.is_empty() {
            bail!("archivo vacío");
        }
        let id = q.get("project").context("falta project")?;
        let root = project_paths(&app).await?.into_iter().find(|(i, _)| i == id).map(|(_, p)| p)
            .with_context(|| format!("no existe el proyecto '{id}' o no tiene carpeta"))?;
        let dir = root.join("dump").join(safe_name(&dev));
        std::fs::create_dir_all(&dir)?;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
        let name = format!("{ts}-{}", safe_name(q.get("name").map(String::as_str).unwrap_or("")));
        let path = dir.join(&name);
        std::fs::write(&path, &body)?;
        Ok(json!({"path": path, "name": name, "bytes": body.len()}))
    }.await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(StatusCode::BAD_REQUEST, format!("{e:#}")),
    }
}

/// ¿Está `p` (ya canónica) dentro de alguna carpeta permitida y fuera del estado del Hub?
fn allowed_download(p: &Path, roots: &[PathBuf], state: &Path) -> bool {
    let state = state.canonicalize().unwrap_or_else(|_| state.to_path_buf());
    !p.starts_with(&state) && roots.iter().any(|r| p.starts_with(r))
}

/// GET /download?path=<ruta absoluta> — solo archivos dentro de los proyectos o del scratch de Hermes.
pub async fn download(State(app): State<App>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    if device(&app, &headers).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let r: Result<(String, Vec<u8>)> = async {
        let p = Path::new(q.get("path").context("falta path")?).canonicalize().context("no existe el archivo")?;
        let mut roots: Vec<PathBuf> = project_paths(&app).await.unwrap_or_default().into_iter().map(|(_, p)| p).collect();
        roots.extend(scratch_root());
        if !p.is_file() || !allowed_download(&p, &roots, &app.state) {
            bail!("solo se pueden descargar archivos de los proyectos");
        }
        if std::fs::metadata(&p)?.len() > MAX_DOWNLOAD {
            bail!("archivo demasiado grande (máx. 200 MB)");
        }
        Ok((safe_name(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), std::fs::read(&p)?))
    }.await;
    match r {
        Ok((name, bytes)) => (
            [(header::CONTENT_TYPE, "application/octet-stream".to_string()),
             (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))],
            bytes,
        ).into_response(),
        Err(e) => fail(StatusCode::BAD_REQUEST, format!("{e:#}")),
    }
}

// ---- Secretos ----
// El usuario completa un formulario (widget `secrets`); los valores no pasan por el chat: el Hub los escribe en un
// archivo temporal 0600 (NOMBRE='valor', apto para `set -a; . archivo`) y le da al agente solo la ruta.
// Se borra solo a los 10 min; el agente lo borra apenas lo usa (`secrets_delete`).

fn secrets_dir(state: &Path) -> PathBuf {
    state.join("secrets")
}

fn quote(v: &str) -> String {
    format!("'{}'", v.replace('\'', "'\\''"))
}

pub fn secrets_write(state: &Path, vars: &Map<String, Value>) -> Result<Value> {
    if vars.is_empty() || vars.len() > 32 {
        bail!("entre 1 y 32 variables");
    }
    let mut out = String::new();
    for (k, v) in vars {
        let valid = k.len() <= 64 && k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let v = v.as_str().context("los valores deben ser texto")?;
        if !valid || v.len() > 8192 {
            bail!("variable inválida: {k}");
        }
        out.push_str(&format!("{k}={}\n", quote(v)));
    }
    let dir = secrets_dir(state);
    std::fs::create_dir_all(&dir)?;
    set_mode(&dir, 0o700)?;
    let mut raw = [0u8; 8];
    getrandom::getrandom(&mut raw)?;
    let path = dir.join(format!("{}.env", hex::encode(raw)));
    std::fs::write(&path, out)?;
    set_mode(&path, 0o600)?;
    let p = path.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(SECRET_TTL_SECS)).await;
        let _ = std::fs::remove_file(p);
    });
    Ok(json!({"file": path, "names": vars.keys().collect::<Vec<_>>(), "expires_in": SECRET_TTL_SECS}))
}

/// Borra un archivo de secretos (solo dentro de la carpeta de secretos del Hub).
pub fn secrets_delete(state: &Path, file: &str) -> Result<Value> {
    let dir = secrets_dir(state).canonicalize().context("no hay secretos")?;
    let p = Path::new(file).canonicalize();
    let ok = p.as_ref().is_ok_and(|p| p.parent() == Some(dir.as_path()) && std::fs::remove_file(p).is_ok());
    Ok(json!({"deleted": ok}))
}

/// Al arrancar: ningún secreto sobrevive a un reinicio.
pub fn secrets_sweep(state: &Path) {
    let _ = std::fs::remove_dir_all(secrets_dir(state));
}

#[cfg(unix)]
fn set_mode(p: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        std::env::temp_dir().join(format!("hub-files-{n}-{}", std::process::id()))
    }

    #[test]
    fn names_are_safe() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name(".bashrc"), "bashrc");
        assert_eq!(safe_name("mi captura (1).png"), "mi_captura__1_.png");
        assert_eq!(safe_name(""), "archivo");
    }

    #[test]
    fn download_roots() {
        let d = tmp("dl");
        let (proj, state) = (d.join("proj"), d.join("state"));
        std::fs::create_dir_all(proj.join("dump")).unwrap();
        std::fs::create_dir_all(state.join("secrets")).unwrap();
        let (proj, state) = (proj.canonicalize().unwrap(), state.canonicalize().unwrap());
        assert!(allowed_download(&proj.join("dump/a.png"), &[proj.clone()], &state));
        assert!(!allowed_download(Path::new("/etc/passwd"), &[proj.clone()], &state));
        assert!(!allowed_download(&state.join("devices.json"), &[state.clone()], &state)); // el estado nunca sale
        let _ = std::fs::remove_dir_all(d);
    }

    #[tokio::test]
    async fn secrets_roundtrip_quote_and_delete() {
        let d = tmp("sec");
        let vars = json!({"EMAIL": "a@b.c", "PASS": "it's \"x\"\n$HOME"});
        let r = secrets_write(&d, vars.as_object().unwrap()).unwrap();
        let f = r["file"].as_str().unwrap().to_string();
        let body = std::fs::read_to_string(&f).unwrap();
        assert!(body.contains("EMAIL='a@b.c'") && body.contains("PASS='it'\\''s \"x\"\n$HOME'"), "{body}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(secrets_write(&d, json!({"1BAD": "x"}).as_object().unwrap()).is_err());
        assert!(secrets_write(&d, json!({"A": 1}).as_object().unwrap()).is_err());
        assert_eq!(secrets_delete(&d, "/etc/passwd").unwrap()["deleted"], false);
        assert_eq!(secrets_delete(&d, &f).unwrap()["deleted"], true);
        assert!(!Path::new(&f).exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
