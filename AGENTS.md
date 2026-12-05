# Hermes Agora · guía para agentes

Instrucciones para agentes de código (Claude Code, Codex, etc.) y para quien contribuya. `CLAUDE.md` es un enlace simbólico a este archivo: editá solo `AGENTS.md`.

**Versión única: `v0.1.2`.** Hub (`hub/`), web (`web/`), escritorio y Android (`shell/`) comparten versión. La fuente de verdad es `shell/src-tauri/tauri.conf.json`.

## Mapa del repo

| Ruta | Qué hay |
|---|---|
| `hub/src/main.rs` | Métodos RPC permitidos, tokens por dispositivo, sirve la web y `/shell/` (updates heredados de 0.1.1; desde 0.1.2 salen de GitHub Releases) |
| `hub/src/` (resto) | `mcp.rs` (herramientas MCP), `bots.rs`, `views.rs` (setup y vistas), `commons.rs`, `ui.rs` (temas y widgets), `wb.rs` (pizarra), `upstream.rs` (gateway) |
| `web/src/lib/` | `hub.svelte.ts` (WS JSON-RPC), `chat.svelte.ts`, `widgets.ts`, `view/`, `wb/` (pizarra), `ui/` |
| `shell/src-tauri/` | App Tauri 2: `src/update.rs` (updater de escritorio), `gen/android/` (`Updater.kt`) |
| `project_memory/` | Plugin de memoria para Hermes; aislamiento usuario/proyecto (tests en `tests/`) |
| `scripts/` | `release.sh` y utilidades |
| `docs/` | `index.html` (landing de GitHub Pages), `img/`, `hermes-desktop/` (plan, estado, despliegue) |

## Regla de oro: cada cambio llega a todas las plataformas

Al terminar **cualquier** cambio:

1. **Hub y web**: `cd web && npm run check && npm test` y `cargo test --manifest-path hub/Cargo.toml`.
   - `npm run check` tiene 1 error previo conocido (`expr.test.ts` no encuentra `node:fs`); no cuenta como regresión.
2. **Escritorio**: si tocaste algo que el shell use (launcher, capabilities, `hermes.system.*`, updater), compilá con `cargo tauri build --no-bundle`. Un cambio solo de web ya llega al shell, pero verificá que no rompa `hermes.system.*`.
3. **Android**: si tocaste el shell, `gen/android` o permisos, compilá con `cargo tauri android build --apk` (`ANDROID_HOME=~/Android/Sdk`, `NDK_HOME=~/Android/Sdk/ndk/27.2.12479018`). Mantené paridad: lo que exista en escritorio debe existir en Android o degradar con gracia.
4. **Publicar**: `scripts/release.sh <X.Y.Z> "notas"` sube la versión en todas las plataformas, firma con `~/.tauri/hermes.key` y publica un GitHub Release (`gh`) con AppImage, APK, `latest.json` y `android.json`; las apps se actualizan desde ahí, no desde el Hub. Subí versión en cada cambio visible (patch por defecto, minor para funciones).
5. **Documentar**: actualizá `docs/hermes-desktop/ESTADO.md` (qué se hizo, qué quedó sin probar) y su sección «Pendientes y sin probar».

## Reglas duras

- Nunca versiones distintas por plataforma.
- Nunca subas `~/.tauri/hermes.key` ni keystores (están en `.gitignore`): sin la clave, los clientes instalados no pueden actualizarse.
- Nada personal en el repo: sin nombres reales, IPs, rutas absolutas ni datos de servidores. Usá placeholders (`/ruta/a/hermes-agora`, `100.x.y.z`).
- El MCP `hermes-ui` de Hermes debe apuntar al **mismo Hub** que crea los chats; con otro, las vistas y variantes no existen.
- Los tests que crean proyectos o sesiones usan el gateway real: limpiá lo que crees.

## Convenciones

- Documentación y mensajes en español rioplatense.
- Honestidad: lo no verificado se marca «sin probar» en `ESTADO.md`; no se dice «listo» sin tests en verde.
- Pruebas de turnos con modelo: solo `claude-haiku-5-5`.
- Cambio mínimo y completo: seguí los patrones existentes antes de agregar abstracciones o dependencias.
- Commits en imperativo y en español, un tema por commit. Detalle en [`CONTRIBUTING.md`](CONTRIBUTING.md).
