// «Instalar en este equipo» (Linux): el AppImage descargado funciona como instalador. Se copia a
// ~/.local/share/agora/Agora.AppImage, se crea su entrada en el menú de aplicaciones y se reabre desde ahí.
// El updater reemplaza el archivo que corre ($APPIMAGE), así que las actualizaciones siguen llegando a la copia instalada.
use std::path::PathBuf;
use tauri::AppHandle;

const ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

fn data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

fn target() -> Option<PathBuf> { data_dir().map(|d| d.join("agora/Agora.AppImage")) }

/// AppImage que corre ahora, si no es la copia instalada.
fn source() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") { return None; }
    let src = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let canon = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    (canon(&src) != canon(&target()?)).then_some(src)
}

#[tauri::command]
pub fn install_check() -> bool { source().is_some() }

#[tauri::command]
pub fn install_app(app: AppHandle) -> Result<(), String> {
    let (src, dst, data) = (source().ok_or("no corre desde un AppImage")?, target().ok_or("sin HOME")?, data_dir().ok_or("sin HOME")?);
    let e = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(dst.parent().unwrap()).map_err(e)?;
    // Copia a un temporal y rename: si la copia instalada está abierta, no se pisa el ejecutable en uso.
    let tmp = dst.with_extension("tmp");
    std::fs::copy(&src, &tmp).map_err(e)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(e)?;
    std::fs::rename(&tmp, &dst).map_err(e)?;
    let icons = data.join("icons/hicolor/256x256/apps");
    std::fs::create_dir_all(&icons).map_err(e)?;
    std::fs::write(icons.join("agora.png"), ICON).map_err(e)?;
    let apps = data.join("applications");
    std::fs::create_dir_all(&apps).map_err(e)?;
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Agora\nComment=Tu asistente, tus proyectos y tu memoria\nExec=\"{}\" %U\nIcon=agora\nTerminal=false\nCategories=Office;Network;\nStartupWMClass=agora\n",
        dst.display()
    );
    std::fs::write(apps.join("agora.desktop"), desktop).map_err(e)?;
    let _ = std::process::Command::new("update-desktop-database").arg(&apps).status();
    std::process::Command::new(&dst).spawn().map_err(e)?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn destino_en_xdg() {
        std::env::set_var("XDG_DATA_HOME", "/tmp/x");
        assert_eq!(super::target().unwrap(), std::path::PathBuf::from("/tmp/x/agora/Agora.AppImage"));
    }
}
