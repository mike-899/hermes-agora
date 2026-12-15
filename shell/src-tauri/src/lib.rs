// Shell de Hermes: una ventana que abre la interfaz del Hub (la misma web que en el navegador). Único comando: `system`
// (hermes.system.* de widgets), que pide confirmación nativa en cada llamada; sin capabilities de plugins. La dirección del Hub la recuerda `launcher/index.html`.
// El menú "Cambiar de Hub…" es solo de escritorio; en móvil se cambia borrando los datos de la app.
#[cfg(desktop)]
mod system;
#[cfg(desktop)]
mod update;
#[cfg(desktop)]
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    Manager,
};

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
        .invoke_handler(tauri::generate_handler![system::system, update::update_check, update::update_install, update::update_restart])
        .setup(|app| {
            let change = MenuItemBuilder::with_id("change-hub", "Cambiar de Hub…").build(app)?;
            let menu = MenuBuilder::new(app).items(&[&SubmenuBuilder::new(app, "Hermes").item(&change).quit().build()?]).build()?;
            app.set_menu(menu)?;
            Ok(())
        })
        .on_menu_event(|app, ev| {
            if ev.id().as_ref() == "change-hub" {
                if let Some(w) = app.get_webview_window("main") {
                    // Vuelve a la pantalla local de dirección (el Hub no tiene forma de llegar a ella).
                    let base = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
                    if let Ok(u) = format!("{base}/index.html?cambiar").parse() {
                        let _ = w.navigate(u);
                    }
                }
            }
        });
    builder.run(tauri::generate_context!()).expect("error al iniciar Hermes");
}
