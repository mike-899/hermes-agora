// Autoactualización de escritorio: al cargar el Hub (una vez por arranque) pide `latest.json` del último release de GitHub
// (independiente del Hub y de cualquier PC). La firma se verifica con la clave pública de tauri.conf.json; sin ella no se instala nada.
// shortcut: solo comprueba al arrancar y siempre pregunta; sin comprobación periódica ni modo silencioso.
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{webview::PageLoadEvent, Manager, Webview};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::UpdaterExt;

/// Último release público; `scripts/release.sh` sube ahí latest.json, el AppImage y su firma.
const ENDPOINT: &str = "https://github.com/mike-899/hermes-agora/releases/latest/download/latest.json";
static DONE: AtomicBool = AtomicBool::new(false);

pub fn on_page_load(w: &Webview, p: &tauri::webview::PageLoadPayload<'_>) {
    let url = p.url();
    // Solo la web remota del Hub: no el launcher local (tauri://localhost o http://tauri.localhost en Windows).
    if p.event() != PageLoadEvent::Finished || !matches!(url.scheme(), "http" | "https") || url.host_str() == Some("tauri.localhost") {
        return;
    }
    if DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = w.app_handle().clone();
    let endpoint = ENDPOINT.to_string();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = run(app, endpoint).await {
            eprintln!("actualización: {e}");
        }
    });
}

async fn run(app: tauri::AppHandle, endpoint: String) -> Result<(), Box<dyn std::error::Error>> {
    let Some(up) = app.updater_builder().endpoints(vec![endpoint.parse()?])?.build()?.check().await? else { return Ok(()) };
    let a = app.clone();
    let msg = format!("Hay una versión nueva de Hermes ({}). ¿Actualizar ahora? La app se reiniciará.", up.version);
    let ok = tauri::async_runtime::spawn_blocking(move || {
        a.dialog().message(msg).title("Hermes: actualización").buttons(MessageDialogButtons::OkCancelCustom("Actualizar".into(), "Luego".into())).blocking_show()
    })
    .await?;
    if ok {
        up.download_and_install(|_, _| {}, || {}).await?;
        app.restart();
    }
    Ok(())
}
