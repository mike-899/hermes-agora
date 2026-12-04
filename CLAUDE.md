# Hermes Agora — guía para agentes

Versión única: **v0.1.0**. Hub (`hub/`), web (`web/`), shell escritorio y Android (`shell/`) comparten versión; la fuente es `shell/src-tauri/tauri.conf.json`.

## Regla de oro: cada cambio llega a todas las plataformas
Al terminar CUALQUIER cambio:
1. **Web/Hub**: `cd web && npm run check && npm test`, `cargo test --manifest-path hub/Cargo.toml`.
2. **Escritorio nativo** (`shell/`): si tocaste algo que el shell use (launcher, capabilities, `hermes.system.*`, updater), compilá con `cargo tauri build --no-bundle`. Un cambio solo de web ya llega al shell porque abre la web que sirve el Hub, pero verificá que no rompa `hermes.system.*`.
3. **Android**: mismo código Tauri; compilá con `cargo tauri android build --apk` (env `ANDROID_HOME=~/Android/Sdk`, `NDK_HOME=~/Android/Sdk/ndk/27.2.12479018`) si tocaste shell, `gen/android` o permisos. Mantené paridad: lo que exista en escritorio debe existir (o degradar con gracia) en Android.
4. **Publicar la actualización**: `HUB_PUBLIC_URL=<url> scripts/release.sh <X.Y.Z> "notas"` (sube versión en hub, web, shell y Android a la vez, firma con `~/.tauri/hermes.key`, escribe `latest.json` y `android.json` en `$HUB_SHELL`). Subí versión en cada cambio visible para el usuario (patch por defecto; minor para funciones).
5. Actualizá `docs/hermes-desktop/ESTADO.md` (qué se hizo y qué quedó sin probar) y `ToDo.md`.

Nunca versiones distintas por plataforma. Nunca subas `~/.tauri/hermes.key` ni keystores (están en `.gitignore`); sin la clave los clientes instalados no pueden actualizarse.

## Mapa
- `hub/src/main.rs`: lista de métodos permitidos, tokens por dispositivo, sirve `/shell/` (updates). Otros módulos: `mcp.rs`, `bots.rs`, `views.rs`, `commons.rs`, `upstream.rs`.
- `web/src/lib/`: `hub.svelte.ts` (WS JSON-RPC), `chat.svelte.ts`, `widgets.ts`, `view/`, `wb/` (pizarra).
- `shell/src-tauri/src/update.rs` (updater escritorio), `gen/android/.../Updater.kt` (updater Android).
- `project_memory/`: plugin Hermes; aislamiento usuario/proyecto (tests e2e en `tests/`).

## Convenciones
- Documentación y mensajes en español rioplatense; honestidad: marcá "sin probar" lo no verificado.
- Modelo para pruebas de turnos: solo `claude-haiku-5-5`.
- Antes de decir "listo": tests pasan y lo verificado vs. no verificado queda escrito en ESTADO.md.
