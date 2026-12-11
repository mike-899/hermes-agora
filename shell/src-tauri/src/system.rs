// API `hermes.system.*` para widgets (solo escritorio). Deny por defecto: el JS de la página no decide nada; cada llamada
// pide confirmación en un diálogo NATIVO (la página no puede pulsarlo) que dice qué widget quiere hacer qué.
// No hay permisos persistentes ni capabilities de plugins: los plugins se usan solo desde Rust.
// Pendiente: computer use (capturas, ratón/teclado) — no es trivial, requiere su propio modelo de permisos.
use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_notification::NotificationExt;

fn arg<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k).and_then(Value::as_str).ok_or_else(|| format!("falta el argumento \"{k}\""))
}

/// Ruta absoluta canónica de un archivo (existente o por crear) que cae dentro de $HOME, sin `..` y fuera de las zonas sensibles.
/// Se canonicaliza antes de chequear, así los symlinks no escapan. Cubre también la carpeta del proyecto (vive bajo $HOME).
fn safe_path(raw: &str) -> Result<std::path::PathBuf, String> {
    use std::path::{Component, Path};
    let p = Path::new(raw);
    if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
        return Err("ruta inválida: tiene que ser absoluta y sin «..»".into());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from).ok_or("sin HOME")?;
    let home = home.canonicalize().map_err(|e| e.to_string())?;
    // Si el archivo no existe todavía se canonicaliza la carpeta que lo contiene.
    let real = match p.canonicalize() {
        Ok(r) => r,
        Err(_) => p.parent().ok_or("ruta inválida")?.canonicalize().map_err(|e| e.to_string())?.join(p.file_name().ok_or("ruta inválida")?),
    };
    check_allowed(&real, &home)?;
    Ok(real)
}

fn check_allowed(real: &std::path::Path, home: &std::path::Path) -> Result<(), String> {
    const DENY: &[&str] = &[".ssh", ".gnupg", ".config/agora-hub", ".tauri", ".aws", ".kube", ".hermes", ".local/share/keyrings", ".password-store"];
    if !real.starts_with(home) {
        return Err("solo se permiten rutas dentro de la carpeta personal".into());
    }
    let rel = real.strip_prefix(home).unwrap();
    if DENY.iter().any(|d| rel.starts_with(d)) || real.starts_with("/etc") {
        return Err("ruta sensible: no permitida para widgets".into());
    }
    Ok(())
}

fn resumen(action: &str, a: &Value) -> Result<String, String> {
    Ok(match action {
        "fsRead" => format!("leer el archivo {}", arg(a, "path")?),
        "fsWrite" => format!("escribir {} bytes en {}", arg(a, "text")?.len(), arg(a, "path")?),
        "open" => format!("abrir {}", arg(a, "target")?),
        "notify" => format!("mostrar la notificación «{}»", arg(a, "title")?),
        "clipboardRead" => "leer el portapapeles".into(),
        "clipboardWrite" => "copiar texto al portapapeles".into(),
        _ => return Err(format!("acción desconocida: {action}")),
    })
}

#[tauri::command]
pub async fn system(app: AppHandle, widget: String, action: String, args: Value) -> Result<Value, String> {
    let what = resumen(&action, &args)?;
    if matches!(action.as_str(), "fsRead" | "fsWrite") {
        safe_path(arg(&args, "path")?)?; // se rechaza antes de molestar al usuario con el diálogo
    }
    let ok = app
        .dialog()
        .message(format!("El widget «{widget}» quiere {what}.\n\n¿Permitirlo solo esta vez?"))
        .title("Hermes: permiso de widget")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Permitir".into(), "Denegar".into()))
        .blocking_show();
    if !ok {
        return Err("denegado por el usuario".into());
    }
    match action.as_str() {
        "fsRead" => std::fs::read_to_string(safe_path(arg(&args, "path")?)?).map(Value::from).map_err(|e| e.to_string()),
        "fsWrite" => std::fs::write(safe_path(arg(&args, "path")?)?, arg(&args, "text")?).map(|_| Value::Null).map_err(|e| e.to_string()),
        "open" => open(arg(&args, "target")?).map(|_| Value::Null),
        "notify" => app.notification().builder().title(arg(&args, "title")?).body(args.get("body").and_then(Value::as_str).unwrap_or("")).show().map(|_| Value::Null).map_err(|e| e.to_string()),
        "clipboardRead" => app.clipboard().read_text().map(Value::from).map_err(|e| e.to_string()),
        "clipboardWrite" => app.clipboard().write_text(arg(&args, "text")?).map(|_| json!(null)).map_err(|e| e.to_string()),
        _ => unreachable!(),
    }
}

/// Abre un archivo, carpeta o URL con la app por defecto. Sin shell: el destino va como argumento, no se interpreta.
fn open(target: &str) -> Result<(), String> {
    if target.starts_with('-') {
        return Err("destino inválido".into());
    }
    let (cmd, pre): (&str, &[&str]) = if cfg!(target_os = "macos") { ("open", &[]) } else if cfg!(windows) { ("explorer", &[]) } else { ("xdg-open", &[]) };
    std::process::Command::new(cmd).args(pre).arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rutas_sensibles() {
        let h = std::path::Path::new("/home/u");
        assert!(check_allowed(std::path::Path::new("/home/u/proy/a.txt"), h).is_ok());
        for r in ["/etc/passwd", "/home/u/.ssh/id_rsa", "/home/u/.config/agora-hub/token", "/home/u/.tauri/hermes.key", "/otro/x"] {
            assert!(check_allowed(std::path::Path::new(r), h).is_err(), "{r}");
        }
        assert!(safe_path("/home/u/../etc/passwd").is_err() && safe_path("rel/a").is_err());
    }
}
