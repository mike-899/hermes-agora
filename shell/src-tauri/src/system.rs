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
        "fsRead" => std::fs::read_to_string(arg(&args, "path")?).map(Value::from).map_err(|e| e.to_string()),
        "fsWrite" => std::fs::write(arg(&args, "path")?, arg(&args, "text")?).map(|_| Value::Null).map_err(|e| e.to_string()),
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
