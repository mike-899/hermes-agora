// Shell de Hermes: una ventana que abre la interfaz del Hub (la misma web que en el navegador). Único comando: `system`
// (hermes.system.* de widgets), que pide confirmación nativa en cada llamada; sin capabilities de plugins. La dirección del Hub la recuerda `launcher/index.html`.
// Sin menú nativo (era una barra extra en ventanas sin decoraciones): se cambia de Hub con «Volver» en la pantalla del código.
#[cfg(desktop)]
mod install;
#[cfg(desktop)]
mod system;
#[cfg(desktop)]
mod update;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // WebKitGTK con NVIDIA: el renderizador DMABUF deja la ventana en blanco (PLAN §11).
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![system::system, update::update_check, update::update_install, update::update_restart, install::install_check, install::install_app]);
    builder.run(tauri::generate_context!()).expect("error al iniciar Hermes");
}
