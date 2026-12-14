// Dispositivos emparejados: un token por dispositivo, revocable. En disco solo el sha256 del token.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
pub struct Device {
    pub name: String,
    pub hash: String,
    pub created: u64,
}

pub fn path(state: &Path) -> PathBuf {
    state.join("devices.json")
}

pub fn load(state: &Path) -> Vec<Device> {
    std::fs::read(path(state)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(state: &Path, list: &[Device]) -> Result<()> {
    std::fs::create_dir_all(state)?;
    let p = path(state);
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(list)?)?;
    set_private(&tmp)?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

#[cfg(unix)]
fn set_private(p: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_private(_: &Path) -> Result<()> {
    Ok(())
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Crea un dispositivo y devuelve su token (se muestra una sola vez).
pub fn pair(state: &Path, name: &str) -> Result<String> {
    if name.is_empty() || name.len() > 64 {
        bail!("nombre inválido");
    }
    let mut list = load(state);
    if list.iter().any(|d| d.name == name) {
        bail!("ya existe un dispositivo '{name}' (revocalo primero)");
    }
    let mut raw = [0u8; 32];
    getrandom::getrandom(&mut raw).context("sin aleatoriedad del sistema")?;
    let token = hex::encode(raw);
    let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    list.push(Device { name: name.into(), hash: hash(&token), created });
    save(state, &list)?;
    Ok(token)
}

pub fn revoke(state: &Path, name: &str) -> Result<bool> {
    let mut list = load(state);
    let n = list.len();
    list.retain(|d| d.name != name);
    save(state, &list)?;
    Ok(list.len() != n)
}

/// Nombre del dispositivo dueño del token. Se lee el archivo en cada conexión: revocar no requiere reiniciar.
pub fn check(state: &Path, token: &str) -> Option<String> {
    let h = hash(token);
    load(state).into_iter().find(|d| ct_eq(&d.hash, &h)).map(|d| d.name)
}

/// Hecho en `hub pair`: texto con el token y un QR (terminal) de la URL de emparejamiento.
/// La URL usa HUB_PUBLIC_URL o, si no está, http://HUB_ADDR; el token va en el fragmento (`#token=`), que el navegador no envía al servidor.
pub fn pair_banner(name: &str, token: &str) -> String {
    let base = std::env::var("HUB_PUBLIC_URL").unwrap_or_else(|_| format!("http://{}", std::env::var("HUB_ADDR").unwrap_or_else(|_| "127.0.0.1:7001".into())));
    let url = format!("{}/#token={token}", base.trim_end_matches('/'));
    let qr = qrcode::QrCode::new(url.as_bytes())
        .map(|c| c.render::<qrcode::render::unicode::Dense1x2>().quiet_zone(true).build())
        .unwrap_or_default();
    format!("Dispositivo '{name}' emparejado. Token (se muestra una sola vez):\n{token}\n\nEscaneá con el celular (o abrí):\n{url}\n\n{qr}")
}

/// Se completa cuando el dispositivo `name` deja de existir (o se re-empareja con otro token): sirve para cerrar sus conexiones abiertas.
pub async fn wait_revoked(state: PathBuf, name: String) {
    poll_revoked(state, name, std::time::Duration::from_secs(3)).await
}

async fn poll_revoked(state: PathBuf, name: String, every: std::time::Duration) {
    let hash_of = |s: &Path| load(s).into_iter().find(|d| d.name == name).map(|d| d.hash);
    let Some(h) = hash_of(&state) else { return };
    while hash_of(&state).as_deref() == Some(h.as_str()) {
        tokio::time::sleep(every).await;
    }
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn pair_check_revoke() {
        let dir = std::env::temp_dir().join(format!("hub-dev-{}", std::process::id()));
        let t = super::pair(&dir, "phone").unwrap();
        assert_eq!(super::check(&dir, &t).as_deref(), Some("phone"));
        assert!(super::check(&dir, "nope").is_none());
        assert!(super::pair(&dir, "phone").is_err());
        assert!(super::revoke(&dir, "phone").unwrap());
        assert!(super::check(&dir, &t).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn revoke_wakes_watcher() {
        let dir = std::env::temp_dir().join(format!("hub-rev-{}", std::process::id()));
        super::pair(&dir, "tab").unwrap();
        let w = tokio::spawn(super::poll_revoked(dir.clone(), "tab".into(), std::time::Duration::from_millis(20)));
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        assert!(!w.is_finished());
        super::revoke(&dir, "tab").unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), w).await.unwrap().unwrap();
        assert!(super::pair_banner("tab", "abc").contains("#token=abc"));
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// QR del enlace de emparejamiento como SVG (para la web), sin features extra del crate.
pub fn qr_svg(url: &str) -> String {
    let Ok(c) = qrcode::QrCode::new(url.as_bytes()) else { return String::new() };
    let w = c.width();
    let mut d = String::new();
    for (i, col) in c.to_colors().iter().enumerate() {
        if *col == qrcode::Color::Dark { d += &format!("M{} {}h1v1h-1z", i % w + 2, i / w + 2); }
    }
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {s} {s}\" shape-rendering=\"crispEdges\"><rect width=\"{s}\" height=\"{s}\" fill=\"#fff\"/><path d=\"{d}\" fill=\"#000\"/></svg>", s = w + 4)
}

#[cfg(test)]
mod qr_tests {
    #[test]
    fn svg_has_modules() {
        let s = super::qr_svg("https://x/#token=abc");
        assert!(s.starts_with("<svg") && s.contains("h1v1"));
    }
}
