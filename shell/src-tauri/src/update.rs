// Autoactualización de escritorio desde `latest.json` del último release de GitHub (independiente del Hub). La firma se
// verifica con la clave pública de tauri.conf.json; sin ella no se instala nada. La UI es de la web (aviso arriba del perfil):
// `update_check` devuelve la versión nueva, `update_install` descarga e instala avisando el progreso con
// `window.agoraUpdate({progress})` y `update_restart` reinicia.
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Último release público; `scripts/release.sh` sube ahí latest.json, el AppImage y su firma.
const ENDPOINT: &str = "https://github.com/mike-899/hermes-agora/releases/latest/download/latest.json";
static PENDING: Mutex<Option<Update>> = Mutex::new(None);

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<String>, String> {
    let up = app.updater_builder().endpoints(vec![ENDPOINT.parse().map_err(|e| format!("{e}"))?]).map_err(|e| e.to_string())?.build().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let v = up.as_ref().map(|u| u.version.clone());
    *PENDING.lock().unwrap() = up;
    Ok(v)
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let up = PENDING.lock().unwrap().take().ok_or("no hay actualización pendiente")?;
    let w = app.get_webview_window("main").ok_or("sin ventana")?;
    let (mut got, mut last) = (0u64, -1i64);
    up.download_and_install(
        |n, total| {
            got += n as u64;
            let p = total.map(|t| (got * 100 / t.max(1)) as i64).unwrap_or(-1);
            if p != last {
                last = p;
                let _ = w.eval(&format!("window.agoraUpdate&&window.agoraUpdate({{progress:{p}}})"));
            }
        },
        || {},
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_restart(app: AppHandle) {
    app.restart();
}
