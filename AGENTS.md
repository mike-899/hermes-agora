# Agora · guía para agentes

Instrucciones para agentes de código (Claude Code, Codex, etc.) y para quien contribuya. `CLAUDE.md` es un enlace simbólico a este archivo: editá solo `AGENTS.md`.

**Versión única: `v0.2.0-rc1`.** Hub (`hub/`), web (`web/`), escritorio y Android (`shell/`) comparten versión. La fuente de verdad es `shell/src-tauri/tauri.conf.json`.

## Vocabulario y paradigma

**hermes-agora** es una experiencia propia que usa Hermes **solo como base**. No busca compatibilidad con Hermes original: se puede destripar y modificar lo que haga falta.

| Nombre | Qué es | Dónde está hoy |
|---|---|---|
| **hermes-agora** | El proyecto entero: Hermes personalizado para trabajar cómodo en muchas cosas | este repo |
| **Hermes** | Hermes de fábrica (`NousResearch/hermes-agent`) | upstream, no vive acá |
| **Plugin-Agora** | El plugin de Hermes (proyectos, memoria, personas) | `plugin_agora/` |
| **Agora-Desktop** | La app: web + shell de escritorio y Android | `web/`, `shell/` |
| **Agora-Hub** | El servidor entre las apps y Hermes | `hub/` |
| **Agora-CLI** | `agora --help`: el CLI para administrar todo | `installer/agora` (mínimo: `status`, `pair`, `devices`, `revoke`) |
| **extra** | Cosas que hicimos pero que no son parte de hermes-agora | ver `ToDo.md` |

Renombres hechos: `project-memory` → `agora` (plugin), `hermes-hub` → `agora-hub`, «Hermes Agora» → «Agora». Siguen con nombre viejo por compatibilidad de las apps instaladas: el identificador `app.hermes.shell`, la URL del repo y la clave del updater.

### Conceptos

| Término | Qué es | Implementación |
|---|---|---|
| **Usuario** = **Persona** | Un humano (sinónimos; «usuario» para acciones como «crear usuario»). Unidad de aislamiento: claves, archivos y memoria privada son suyos. | Un usuario Unix con su `~/.hermes`, gateway y Agora-Hub |
| **Anfitrión** | La persona dueña de la instalación: crea y borra usuarios, instala y actualiza. Distinto del admin de un proyecto | Usuario Unix con sudo que corre el instalador |
| **Commons** | Una persona más, de todos: dueña de lo compartido | Usuario Unix `commons` |
| **Asistente** | El agente principal de una persona | Perfil `default` de Hermes |
| **Bot** | Agente adicional de una persona (o de commons), con nombre, alma, modelo y alcance | Perfil de Hermes con `ui_meta['agora']` |
| **Perfil** | Solo el mecanismo de Hermes; en el producto se dice asistente o bot | `profiles/<nombre>` |
| **Proyecto** | Un trabajo con carpeta, chats, tema y memoria compartida; se identifica por **slug** | Marcador `.agora/project.yaml` + proyecto nativo con el mismo slug |
| **Miembro** / **Admin** | Persona con acceso a un proyecto / la que lo creó (verifica su memoria) | `members` y `admin` en `.agora/project.yaml` (lo escribe el Hub al crear el proyecto) |
| **Memoria privada** | Lo que recuerda una persona; la comparten su asistente y sus bots personales | Banco `person-<persona>` |
| **Memoria de bot** | Lo propio de un bot | Banco `bot-<persona>-<bot>` |
| **Memoria de proyecto** | Hechos verificados: se **proponen** y el admin los **verifica** | Banco `project-<slug>` + cola |
| **Chat** / **Tipo de chat** | Una conversación / normal, pizarra, dashboard o custom | Sesión de Hermes / `views.rs` |
| **Dispositivo** | Aparato emparejado al Hub de una persona; da acceso, no es identidad | Token en `devices.json` |

**Ámbito**: bots, memoria, chats y tipos de chat pertenecen a una persona, a un proyecto o a commons.

**Invitación**: el admin de un proyecto suma a otra persona como miembro (entre Hubs distintos). **Salida**: una persona deja un proyecto o se borra un usuario; qué pasa con su memoria y sus chats está por definir (ver `ToDo.md`).

Reglas: una persona = un usuario Unix, siempre; ningún texto del producto dice «perfil»; un proyecto es su slug; quien actúa es la persona dueña del Hub, nunca el dispositivo.

## Mapa del repo

| Ruta | Qué hay |
|---|---|
| `hub/src/main.rs` | Métodos RPC permitidos, tokens por dispositivo, sirve la web y `/shell/` (updates heredados de 0.1.1; desde 0.1.2 salen de GitHub Releases) |
| `hub/src/` (resto) | `mcp.rs` (herramientas MCP), `bots.rs`, `views.rs` (setup y vistas), `commons.rs`, `ui.rs` (temas y widgets), `wb.rs` (pizarra), `upstream.rs` (gateway) |
| `web/src/lib/` | `hub.svelte.ts` (WS JSON-RPC), `chat.svelte.ts`, `widgets.ts`, `view/`, `wb/` (pizarra), `ui/` |
| `shell/src-tauri/` | App Tauri 2: `src/update.rs` (updater de escritorio), `gen/android/` (`Updater.kt`) |
| `plugin_agora/` | Plugin-Agora: proyectos, memoria y personas (tests en `tests/`) |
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
