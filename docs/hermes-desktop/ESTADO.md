# Estado de la implementación (2026-12-04)

Código nuevo desde cero (no reutiliza `spike/`).

## Hub (`hub/`, Rust)
- **Una conexión de larga vida al gateway** (`hermes gateway attach --json --start`), compartida por todos los clientes; reconexión con espera creciente (1→30 s). Hallazgo 5 del spike resuelto.
- Reparte eventos a todos los clientes; las respuestas vuelven solo al cliente que preguntó (el Hub reescribe los ids).
- **Lista de métodos permitidos** (`ALLOW_PREFIX`/`ALLOW_EXACT`/`DENY` en `src/main.rs`). Billing, perfiles, plugins, escritura de config: bloqueados.
- **Tokens por dispositivo**: `hub pair <nombre>` / `hub revoke <nombre>` / `hub devices`. En disco solo el sha256 (`$HUB_STATE/devices.json`, 600). Revocar no requiere reiniciar (las conexiones ya abiertas siguen hasta cerrarse).
- Métodos propios: `hub.theme.get/set` (tokens CSS por proyecto, validados).
- Entorno: `HUB_ADDR`, `HUB_STATE`, `HUB_WEB`, `HERMES_BIN`. Tests: `cargo test`.
- Pendiente: QR de emparejamiento, `hub@.service`, proxy MCP, tema en `<proyecto>/.hermes-ui/`.

## Web (`web/`, SvelteKit estático)
- `lib/hub.svelte.ts`: WebSocket + JSON-RPC tipado (`gateway-types.ts`, generado con `npm run types` desde el OpenRPC).
- `lib/chat.svelte.ts`: streaming, razonamiento, herramientas, aprobaciones (`approval.respond`), interrupción, resync tras reconexión con `session.resume` + `session.events.since` (deduplica por `seq`).
- `lib/markdown.ts`: render incremental (solo se re-renderiza la cola; tests en `markdown.test.ts`).
- `lib/projects.svelte.ts`: `projects.tree`, crear proyecto, crear chat con título único (hallazgo 1).
- Build: `npm run build` → `web/build`, servido por el Hub.

## Probado (local, contra el gateway de esta máquina)
- Turno con Haiku por el Hub: 1,8 s de punta a punta. Token inválido rechazado. Método fuera de la lista: error. Tema: ida y vuelta.
- UI: carga árbol de proyectos real y el historial de un chat existente.
- `session.events.since(last_seen=0)` justo después de un turno devolvió `count: 0` con `latest_seq: 12`: el buffer de replay parece liberarse al terminar el turno. El replay sirve para cortes a mitad de turno; tras el turno, el historial es la verdad. **Sin verificar** el replay real con corte a mitad de turno en esta implementación.

## Plugin `project-memory` (§16 del plan)
- Banco privado por persona: la plantilla admite `{person}` (= usuario Unix); `{profile}` sigue funcionando. Para la instalación con un usuario por persona usar `"bank_id_template": "person-{person}"`.
- Admin por persona: setting `admin_persons` (usuarios Unix); `admin_profiles` se mantiene por compatibilidad.
- La cola ya se crea con permisos 660 (grupo común); falta decidir qué usuario corre Hindsight (§12).
- `setup-profiles.sh` (entorno local de prueba, dos perfiles bajo un mismo usuario) **no se cambió**: ahí `{person}` juntaría los bancos de `gael` y `amigo`.
- Sin hacer: migrar los bancos `person-gael`/`person-amigo` existentes.

## Fase 2 + servidor MCP (2026-12-04)

### Servidor MCP del Hub (`hub/src/mcp.rs`)
- Streamable HTTP sin estado: `POST /mcp`, respuestas JSON (sin SSE). Auth: `Authorization: Bearer <token>` de un dispositivo (`hub pair hermes-agent`).
- Hermes no le pasa la sesión que llama al servidor MCP: las herramientas reciben `project` explícito (id de `projects.tree`, p. ej. `p_69be676e`).
- Herramientas: `project_get_theme`, `project_set_theme` (merge por defecto), `widget_list`, `widget_get`, `widget_save` (`global: true` para todos los proyectos), `widget_delete`, `chats_list`, `chats_read`, `chats_send`.
- Cambios de tema/widgets avisan a los clientes (`hub.theme.changed`, `hub.widget.changed`).
- Probado con el SDK oficial de Python (`mcp` 2.x): initialize, tools/list, `chats_list` (vía gateway), `widget_save`. **No probado todavía desde una sesión real de Hermes** (requiere agregarlo a `config.yaml`).
- Configuración en Hermes:
  ```bash
  hub pair hermes-agent          # copiar el token
  hermes mcp add hermes-ui --url http://127.0.0.1:7001/mcp --auth header
  ```
  (o en `config.yaml`: `mcp_servers.hermes-ui.url` + `headers.Authorization: "Bearer ${HERMES_HUB_TOKEN}"`).
- Pendiente: protección contra bucles en `chats_send`; contexto de chat automático.

### Widgets paramétricos (`hub/src/ui.rs`, `web/src/lib/widgets.ts`, `widgetHost.ts`)
- Definición: `{id, title, description, template, schema, defaults, version}` en `$HUB_STATE/widgets/<proyecto|_global>/<id>.json`; el del proyecto tapa al global.
- Plantilla: `{{param}}` (escapado), `{{a.b}}`, `{{#each lista}}…{{.}}/{{campo}}/{{@index}}…{{/each}}`.
- En el chat: bloque ```` ```widget {"id": "...", "params": {...}} ```` → placeholder → Shadow DOM con los tokens del proyecto.
- Seguridad: sin JS. Se quitan `<script>`, `iframe/object/embed/form/link/meta/base`, atributos `on*`, URLs `javascript:` y `data:` no-imagen. Interactividad: `data-prompt="texto"` manda el texto al chat.
- Riesgo aceptado: CSS dentro del widget puede cargar imágenes externas (`url()`), lo que permite saber que se abrió el chat.

## Actualización (Fase 1, restos)
- Hub: al conectarse al gateway anuncia `client.capabilities {server_requests: true}` (sin eso el gateway falla de entrada aprobaciones/clarify/secret). Revocar cierra las conexiones del dispositivo en ≤3 s. `hub pair` imprime un QR con `<HUB_PUBLIC_URL|http://HUB_ADDR>/#token=…`; la web lee `#token=`, inicia sesión y limpia el fragmento.
- Despliegue: `deploy/hub@.service` + `deploy/README.md`.
- Web: setup guiado de proyecto (modal), tarjetas clarify/secret (respuesta con frame JSON-RPC del mismo id), barra de estado (modo, tokens, contexto), tokens `--dark-*` para paleta oscura por proyecto, composer que crece en Firefox. El costo por chat no viene en `session.usage` del gateway; se muestra el del proyecto.
- Plugin: `scripts/migrate_private_banks.py` (simulacro por defecto), `setup-profiles.sh` con `MODE=per-user`, `PROJECT_MEMORY_QUEUE_PATH`.

### MCP conectado al Hermes local (2026-12-04)
- Estado del Hub en `~/.local/state/hermes-hub` (antes en un directorio temporal). Dispositivos: `browser-test`, `mcp-test`, `hermes-agent`.
- `~/.hermes/.env`: `HERMES_HUB_TOKEN`; `config.yaml`: `mcp_servers.hermes-ui` (url + `Authorization: Bearer ${HERMES_HUB_TOKEN}`). Respaldo: `~/.hermes/config.yaml.bak-hub`.
- `hermes mcp test hermes-ui`: conecta y descubre 9 herramientas.
- Turno real con Haiku (5,4 s): el agente llamó `widget_list`, encontró `kpi` y respondió con el bloque ```widget; la app lo dibujó.
- Sin verificar: qué hace Hermes en un turno si el Hub está apagado.

## Archivos, secretos y widgets incluidos
- **Adjuntos**: pegar/soltar/📎 en el composer sube a `<proyecto>/dump/<dispositivo>/` (`POST /upload`); el texto lleva `[img 1]` y el mensaje termina con `img1: /ruta` (`web/src/lib/files.ts`).
- **Descarga**: `GET /download?path=` (solo dentro de carpetas de proyectos o scratch; nunca el estado del Hub).
- **Widgets incluidos** (`hub/builtin/`, reemplazables guardando uno con el mismo id): `descargar`, `secrets` (archivo temporal 0600 en `$HUB_STATE/secrets`, TTL 10 min, MCP `secrets_delete`), `graficador` (bar/pie/candle/line/function 2D y 3D), `diagramador` (SVG + sliders/checkboxes). Fórmulas con parser propio (`builtin/expr.js`, sin eval).

## Bots (2026-12-04)
- **Qué es**: un bot = perfil de Hermes con `ui_meta['hermes-bots']` (lo lee el Desktop original) y alcance propio en `ui_meta['hermes-hub']` (`personal` o `project`+id). Código: `hub/src/bots.rs`; web: `lib/bots.svelte.ts`, `ui/BotForm.svelte`.
- **Un gateway por perfil** (`profile_mismatch` si no): el Hub se conecta al gateway del bot bajo demanda (`Upstream::ensure_link`), enruta sus sesiones por `session_id` y suelta la conexión a los 15 min sin uso (no apaga el gateway). Métodos `hub.bot.list|create|chat`; Bot Chat = `session.create(title="Bot Chat")` (idempotente); `/new`/`/reset` → `session.compress`.
- **Memoria**: al crear, `provision` copia el plugin `project-memory` (de `<raíz>/plugins/` o `PROJECT_MEMORY_DIR`), escribe `hindsight/config.json` con banco propio `bot-<usuario>-<bot>` y configura `projects` = `[slug]` (bot de proyecto, slug leído de `<raíz>/projects.db`) o `[]` (personal). El plugin resuelve el proyecto de un bot con el `projects.db` de la persona (`core.native_project`).
- **Probado**: turno con Haiku por el gateway del bot; `hindsight_retain` del bot cae solo en su banco (no en `person-*` ni `project-*`). **Sin probar**: bot de proyecto leyendo `project-<slug>` y cwd del proyecto (no hay proyectos en este gateway); la UI en navegador.
- Límite: un bot de proyecto no guarda sus turnos en su banco propio (el plugin no retiene turnos dentro de un proyecto); lo propio se guarda con `hindsight_retain`.

## Fase 7: shell Tauri (2026-12-04)
- `shell/`: Tauri 2 (lib.rs + `mobile_entry_point`, listo para móvil). Abre la web **que sirve el Hub** (no copia la UI): `shell/launcher/index.html` pide la dirección del Hub (o el enlace de `hub pair`) una vez y navega; menú Hermes → "Cambiar de Hub…" vuelve a pedirla. Sin permisos de Tauri (capabilities vacías): la página remota no toca el sistema.
- Linux: fija `WEBKIT_DISABLE_DMABUF_RENDERER=1` al arrancar (WebKitGTK + NVIDIA, PLAN §11).
- `cd shell && cargo tauri build --no-bundle` compila (1 min) y el binario arranca sin errores (8 s vivo). **No verificado a la vista**: carga del Hub dentro de la ventana, el menú, el pegado del token.
- Móvil (Android) **sin hacer**: faltan NDK, `cmdline-tools` y los targets de Rust (`rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`); luego `cargo tauri android init` y `cargo tauri android dev`. iOS requiere macOS.

### Móvil (Android)
- `cargo tauri android build --debug --apk --target aarch64` genera `shell/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` (env: `ANDROID_HOME=~/Android/Sdk`, `NDK_HOME=~/Android/Sdk/ndk/27.2.12479018`).
- El menú "Cambiar de Hub…" es solo de escritorio (`#[cfg(desktop)]`); en móvil se cambia borrando los datos de la app.
- Sin verificar: instalación y ejecución en dispositivo/emulador.

## Fase 4 (2026-12-04)
- Dashboard = tipo de chat integrado `dashboard` (`views::dashboard_type`, `chat: dock`), no código aparte; el agente usa `view_set_layout`/`view_patch`.
- Menús: `web/src/lib/ui/Menus.svelte` (botón de engranaje en la barra superior). El Hub permite `config.show`, `plugins.list`, `cron.manage` (list/pause/resume/remove) y `plugins.manage` (toggle) vía `allowed_call` en `main.rs`. Instalar/borrar plugins y crear crons siguen bloqueados.
- Sin probar en pantalla; sin verificar que `cron.manage` tome el id del job en `name`.

## Fase 5 (2026-12-04)
- Binario `agent-workspace-linux` 0.6.6 (release oficial, sha256 verificado) en `~/.local/bin`; variable `WORKSPACE_BIN` si no está en el PATH del Hub.
- `hub/src/workspaces.rs`: un proceso hijo `agent-workspace-linux mcp` por Hub, sus herramientas `workspace_*` se suman al `/mcp` del Hub (menos los visores locales). `workspace_start`/`open_profile` fallan con 2 workspaces corriendo y fuerzan `open_viewer=false`.
- `workspace_screenshot` devuelve la **ruta** de un PNG (no la imagen): el Hub la lee (≤ 8 MB, solo bajo `/agent-workspace-linux/`), la agrega como bloque `image` al resultado y emite `hub.workspace.image` a todos los clientes; la web la muestra en el panel derecho (`lib/workspace.svelte.ts`). Hermes no pasa la sesión, así que la captura no se asocia a un chat.
- Probado: start → screenshot (imagen de 6 KB en el resultado) → stop vía `/mcp`. Falta: el tope de 2, la web en pantalla y un agente real (reiniciar el gateway de Hermes).

## Agora v0.1 (2026-12-04)
- **Nombre y repo**: el proyecto se llama Hermes Agora y vive en `Hermes-Agora/` (antes `Hermes-Proyects/`), con git y repo público. README con capturas en la raíz.
- **Versión compartida**: Hub, web, shell de escritorio y Android en `0.1.0` (fuente: `tauri.conf.json`; Android deriva `versionName`/`versionCode`).
- **Sistema de actualizaciones**: el Hub sirve `$HUB_SHELL` en `/shell/`. Escritorio: `update.rs` consulta `latest.json` al cargar el Hub (AppImage firmado, pregunta antes de instalar). Android: `Updater.kt` consulta `android.json` (APK + sha256; el usuario confirma la instalación). Todo se publica con `scripts/release.sh` (**el script no se ha ejecutado de punta a punta todavía**).
- **Documentación agéntica**: `CLAUDE.md` exige que cada cambio se refleje en escritorio y Android y se publique como actualización.
- Capturas del README: solo pantalla vacía y diálogo de proyecto nuevo; faltan chat, pizarra y widgets (requieren una sesión real).
