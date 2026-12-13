// Bots de agora: un perfil de Hermes marcado con `ui_meta['agora']` (título, color, alcance personal o de proyecto).
use crate::{mcp::{gw, gw_on}, ui::valid_id, upstream::Upstream};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const BOT_CHAT_TITLE: &str = "Bot Chat"; // el servidor reconoce el Bot Chat por este título exacto

fn s<'a>(p: &'a Value, k: &str) -> &'a str {
    p.get(k).and_then(Value::as_str).unwrap_or("").trim()
}

/// Bots visibles en un proyecto: los personales y los de ese proyecto.
pub async fn list(up: &Arc<Upstream>, project: &str) -> Result<Value> {
    let r = gw(up, "profiles.list", json!({"include_sessions": false})).await?;
    let bots: Vec<Value> = r["profiles"].as_array().into_iter().flatten().filter_map(|p| {
        let hub = &p["ui_meta"]["agora"];
        let meta = hub.as_object()?;
        let scope = hub["scope"].as_str().unwrap_or("personal");
        if scope == "project" && hub["project"] != project {
            return None;
        }
        Some(json!({"name": p["name"], "title": meta.get("title").unwrap_or(&p["name"]), "description": p["description"],
                    "color": meta.get("color"), "model": p["model"], "provider": p["provider"],
                    "scope": scope, "project": hub["project"]}))
    }).collect();
    Ok(json!({"bots": bots}))
}

pub async fn create(up: &Arc<Upstream>, p: &Value) -> Result<Value> {
    let name = s(p, "name");
    if !valid_id(name) || name.len() > 32 || name.starts_with('-') {
        bail!("nombre de bot inválido: letras, números, - o _ (máx. 32)");
    }
    let (scope, project) = (s(p, "scope"), s(p, "project"));
    if !matches!(scope, "personal" | "project") || (scope == "project" && !valid_id(project)) {
        bail!("scope debe ser 'personal' o 'project' (con project)");
    }
    let title = if s(p, "title").is_empty() { name } else { s(p, "title") };
    let mut params = json!({"name": name, "description": s(p, "description"), "no_alias": true});
    for k in ["soul", "model", "provider"] {
        if !s(p, k).is_empty() {
            params[k] = json!(s(p, k));
        }
    }
    gw(up, "profiles.create", params).await?;
    let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
    let cfg = gw(up, "profiles.configure", json!({"name": name, "ui_meta": {
        "agora": {"title": title, "description": s(p, "description"), "color": s(p, "color"), "created": created,
                  "scope": scope, "project": if scope == "project" { json!(project) } else { Value::Null }}}})).await?;
    if cfg["applied"]["ui_meta"] != json!(true) {
        bail!("el perfil '{name}' se creó pero no se pudo marcar como bot: {cfg}");
    }
    // Memoria: banco propio del bot (privado) + el del proyecto si es de proyecto. Un fallo acá no deshace el bot.
    let memory = match provision(up, name, scope, project).await {
        Ok(note) => note,
        Err(e) => format!("sin memoria: {e:#}"),
    };
    Ok(json!({"name": name, "scope": scope, "memory": memory}))
}

// ---- Memoria (plugin agora + Hindsight) ----
// El bot guarda lo suyo en su banco `bot-<usuario>-<bot>` (el proveedor Hindsight del perfil) y, si es de proyecto, lee el
// banco del proyecto con agora. `projects` queda vacío (falla cerrado) para un bot personal.

pub async fn hermes_run(profile: &str, args: &[&str], stdin: &str) -> Result<String> {
    use tokio::io::AsyncWriteExt;
    let bin = std::env::var("HERMES_BIN").unwrap_or_else(|_| "hermes".into());
    let mut child = tokio::process::Command::new(bin).args(["-p", profile]).args(args)
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn()?;
    let mut si = child.stdin.take().context("sin stdin")?;
    let input = stdin.to_string();
    tokio::spawn(async move { let _ = si.write_all(input.as_bytes()).await; }); // al soltarse cierra el stdin
    let out = tokio::time::timeout(std::time::Duration::from_secs(180), child.wait_with_output()).await
        .map_err(|_| anyhow::anyhow!("`hermes {}` tardó demasiado", args.join(" ")))??;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() {
        bail!("`hermes {}` falló: {}", args.join(" "), text.lines().last().unwrap_or(""));
    }
    Ok(text)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (name, dst) = (e.file_name(), to.join(e.file_name()));
        if matches!(name.to_str(), Some("tests" | "scripts" | "__pycache__")) {
            continue;
        }
        if e.file_type()?.is_dir() { copy_dir(&e.path(), &dst)? } else { std::fs::copy(e.path(), dst)?; }
    }
    Ok(())
}

/// Slug del proyecto en el `projects.db` de la persona (el que usa el plugin para elegir el banco `project-<slug>`).
async fn project_slug(root: &Path, folder: &str) -> Option<String> {
    let py = "import sqlite3,sys\nd=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True)\n\
r=d.execute('select p.slug from project_folders f join projects p on p.id=f.project_id where f.path=? and p.archived=0',(sys.argv[2],)).fetchone()\n\
print(r[0] if r else '')";
    let out = tokio::process::Command::new("python3").args(["-I", "-c", py]).arg(root.join("projects.db")).arg(folder.trim_end_matches('/')).output().await.ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && crate::ui::valid_id(&s)).then_some(s)
}

/// El bot usa la clave de Hindsight de su persona (sin ella Hindsight rechaza sus pedidos): se copia del
/// `.env` de la persona al del perfil, si falta.
fn copy_hindsight_key(root: &Path, home: &Path) -> Result<()> {
    let src = std::fs::read_to_string(root.join(".env")).unwrap_or_default();
    let dst_path = home.join(".env");
    let dst = std::fs::read_to_string(&dst_path).unwrap_or_default();
    let add: String = src.lines()
        .filter(|l| l.starts_with("HINDSIGHT_API_KEY=") || l.starts_with("AGORA_HINDSIGHT_API_KEY="))
        .filter(|l| !dst.lines().any(|d| d.split('=').next() == l.split('=').next()))
        .map(|l| format!("{l}\n")).collect();
    if add.is_empty() { return Ok(()); }
    let sep = if dst.is_empty() || dst.ends_with('\n') { "" } else { "\n" };
    std::fs::write(&dst_path, format!("{dst}{sep}{add}"))?;
    #[cfg(unix)]
    std::fs::set_permissions(&dst_path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

#[cfg(test)]
mod key_tests {
    #[test]
    fn copia_la_clave_una_vez() {
        let d = std::env::temp_dir().join(format!("agora-key-{}", std::process::id()));
        let (root, home) = (d.join("r"), d.join("h"));
        std::fs::create_dir_all(&root).unwrap(); std::fs::create_dir_all(&home).unwrap();
        std::fs::write(root.join(".env"), "X=1\nHINDSIGHT_API_KEY=k\nAGORA_HINDSIGHT_API_KEY=k\n").unwrap();
        std::fs::write(home.join(".env"), "Y=2").unwrap();
        super::copy_hindsight_key(&root, &home).unwrap();
        super::copy_hindsight_key(&root, &home).unwrap();
        assert_eq!(std::fs::read_to_string(home.join(".env")).unwrap(), "Y=2\nHINDSIGHT_API_KEY=k\nAGORA_HINDSIGHT_API_KEY=k\n");
        std::fs::remove_dir_all(d).ok();
    }
}

async fn provision(up: &Arc<Upstream>, name: &str, scope: &str, project: &str) -> Result<String> {
    let list = gw(up, "profiles.list", json!({"include_sessions": false})).await?;
    let home = PathBuf::from(list["profiles"].as_array().into_iter().flatten().find(|x| x["name"] == name)
        .and_then(|x| x["path"].as_str()).context("el perfil no aparece en profiles.list")?);
    let root = home.parent().and_then(Path::parent).context("ruta de perfil inesperada")?.to_path_buf();
    let src = [root.join("plugins/agora"), std::env::var_os("AGORA_DIR").map(PathBuf::from).unwrap_or_default()]
        .into_iter().find(|p| p.join("plugin.yaml").is_file())
        .context("el plugin agora no está instalado (ni AGORA_DIR apunta a él)")?;
    let mut projects = vec![];
    let mut note = String::new();
    if scope == "project" {
        let tree = gw(up, "projects.tree", json!({})).await?;
        let folder = tree["projects"].as_array().into_iter().flatten().find(|x| x["id"] == project).and_then(|x| x["path"].as_str()).unwrap_or("");
        match project_slug(&root, folder).await {
            Some(slug) => projects.push(slug),
            None => note = " (no se encontró el proyecto en projects.db: sin acceso a su memoria)".into(),
        }
    }
    copy_dir(&src, &home.join("plugins/agora"))?;
    let url = std::env::var("HINDSIGHT_URL").unwrap_or_else(|_| "http://127.0.0.1:8888".into());
    let user = std::env::var("USER").unwrap_or_else(|_| "persona".into());
    let bank = format!("bot-{user}-{name}");
    copy_hindsight_key(&root, &home)?;
    std::fs::create_dir_all(home.join("hindsight"))?;
    std::fs::write(home.join("hindsight/config.json"), serde_json::to_vec_pretty(&json!({
        "mode": "local_external", "api_url": url, "bank_id": bank, "recall_sync": true, "auto_retain": false}))?)?;
    if !hermes_run(name, &["plugins", "list"], "").await?.contains("hindsight") {
        hermes_run(name, &["plugins", "install", "hindsight"], "y\ny\ny\n").await?;
    }
    hermes_run(name, &["plugins", "enable", "hindsight", "--no-allow-tool-override"], "y\ny\ny\ny\ny\n").await?;
    hermes_run(name, &["config", "set", "memory.provider", "hindsight"], "").await?;
    hermes_run(name, &["plugins", "enable", "agora"], "y\ny\n").await?;
    hermes_run(name, &["config", "set", "plugins.entries.agora.settings.hindsight_url", &url], "").await?;
    hermes_run(name, &["config", "set", "plugins.entries.agora.settings.projects", &serde_json::to_string(&projects)?], "").await?;
    Ok(format!("banco propio {bank}{}{note}", projects.first().map(|p| format!(" + banco del proyecto project-{p}")).unwrap_or_default()))
}

/// Bot Chat permanente del bot. `session.create` con el mismo título devuelve la sesión existente.
/// Un bot de proyecto abre con la carpeta del proyecto como cwd.
pub async fn chat(up: &Arc<Upstream>, p: &Value) -> Result<Value> {
    let name = s(p, "name");
    let r = gw(up, "profiles.list", json!({"include_sessions": false})).await?;
    let prof = r["profiles"].as_array().into_iter().flatten().find(|x| x["name"] == name && x["ui_meta"]["agora"].is_object())
        .with_context(|| format!("no existe el bot '{name}'"))?;
    let mut params = json!({"title": BOT_CHAT_TITLE, "source": "gui"});
    let hub = &prof["ui_meta"]["agora"];
    if hub["scope"] == "project" {
        let tree = gw(up, "projects.tree", json!({})).await?;
        let path = tree["projects"].as_array().into_iter().flatten().find(|x| x["id"] == hub["project"])
            .and_then(|x| x["path"].as_str()).context("no se encontró la carpeta del proyecto del bot")?.to_string();
        params["cwd"] = json!(path);
        params["cwd_explicit"] = json!(true);
    }
    // El gateway del bot sirve solo a su perfil: se conecta bajo demanda y la sesión queda enrutada a él.
    up.ensure_link(name).await?;
    let r = gw_on(up, Some(name), "session.create", params).await?;
    let sid = r["session_id"].as_str().context("session.create sin session_id")?;
    up.route(sid, name);
    Ok(json!({"session_id": sid, "profile": name}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn slug_from_projects_db() {
        let d = std::env::temp_dir().join(format!("hub-slug-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let sql = "import sqlite3,sys;d=sqlite3.connect(sys.argv[1]);d.execute('create table projects(id text,slug text,archived int)');\
d.execute('create table project_folders(project_id text,path text)');d.execute(\"insert into projects values('p1','inari-2',0)\");\
d.execute(\"insert into project_folders values('p1','/work/inari')\");d.commit()";
        assert!(std::process::Command::new("python3").args(["-I", "-c", sql]).arg(d.join("projects.db")).status().unwrap().success());
        assert_eq!(project_slug(&d, "/work/inari/").await.as_deref(), Some("inari-2"));
        assert_eq!(project_slug(&d, "/work/otro").await, None);
        let _ = std::fs::remove_dir_all(d);
    }
}
