# Shell Tauri 2 de Hermes (Fase 7)

Una ventana que abre la interfaz que sirve el Hub; no duplica la web (así se actualiza sola con el Hub).
`launcher/index.html` pide la dirección del Hub una vez (o el enlace de `hub pair`) y la recuerda. Menú Hermes → "Cambiar de Hub…" vuelve a pedirla.

```bash
cd shell && cargo tauri dev            # escritorio, con ventana
cargo tauri build --no-bundle          # binario en src-tauri/target/release/hermes-shell
cargo tauri icon icon-source.png       # regenera iconos (ya generados)
```
Móvil: ver más abajo / ESTADO.md.

## Actualizaciones automáticas

El Hub sirve `$HUB_SHELL` (por defecto `$HUB_STATE/shell`) en `/shell/`. El shell lo consulta al cargar el Hub.
Clave de firma del updater: `~/.tauri/hermes.key` (sin contraseña; **guardala**, sin ella los clientes instalados no pueden actualizarse). Subí `version` en `tauri.conf.json` en cada release.

**Escritorio** (Linux: solo AppImage se autoactualiza):
```bash
export TAURI_SIGNING_PRIVATE_KEY_PATH=~/.tauri/hermes.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=
cargo tauri build --bundles appimage     # genera .AppImage y .AppImage.sig en target/release/bundle/appimage/
```
Copiá el AppImage a `$HUB_SHELL/` y creá `$HUB_SHELL/latest.json`:
```json
{ "version": "0.2.0", "notes": "…", "pub_date": "2026-12-05T00:00:00Z",
  "platforms": { "linux-x86_64": { "signature": "<contenido del .sig>", "url": "https://TU-HUB/shell/Hermes_0.2.0_amd64.AppImage" } } }
```
(`url` debe ser absoluta; añadí `windows-x86_64` / `darwin-aarch64` igual.)

**Android** (APK propio, siempre con la misma keystore):
```bash
cargo tauri android build --apk
sha256sum app-universal-release.apk
```
Copiá el APK a `$HUB_SHELL/` y creá `$HUB_SHELL/android.json`:
`{ "versionCode": 2000, "version": "0.2.0", "apk": "hermes-0.2.0.apk", "sha256": "<hash>" }`
(`versionCode` = major·1 000 000 + minor·1 000 + patch con el `version` de tauri.conf.json, p. ej. 0.2.0 → 2000.)
Primera vez en el móvil: Android pide permitir "instalar apps desconocidas" a Hermes; la instalación siempre la confirma el usuario.
