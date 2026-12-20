# Estado de la implementación (2026-12-04)

Código nuevo desde cero (el prototipo `spike/` ya se eliminó; sigue en el historial de git).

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

## Plugin `agora` (§16 del plan)
- Banco privado por persona: la plantilla admite `{person}` (= usuario Unix); `{profile}` sigue funcionando. Para la instalación con un usuario por persona usar `"bank_id_template": "person-{person}"`.
- Admin por persona: setting `admin_persons` (usuarios Unix); `admin_profiles` se mantiene por compatibilidad.
- La cola ya se crea con permisos 660 (grupo común); falta decidir qué usuario corre Hindsight (§12).
- `scripts/setup-profiles.sh` (entorno local de prueba, dos perfiles bajo un mismo usuario) **no se cambió**: ahí `{person}` juntaría los bancos de `alice` y `bob`.
- 2026-12-06: se sacó lo que solo servía para Hermes original o para migrar (`spike/`, panel `desktop/` + `dashboard/` para el Desktop de Hermes, `migrate_private_banks.py`, `SPIKE.md`). Pytest del plugin en verde. Después: el plugin solo identifica por persona (`admin_persons`, `{person}`, autor y verificador = usuario Unix) y los bots se marcan con `ui_meta['agora']` (sin `hermes-bots`/`agora-hub`). Pytest y `cargo test` en verde; **sin probar en vivo** crear/listar bots contra el gateway.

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
  (o en `config.yaml`: `mcp_servers.hermes-ui.url` + `headers.Authorization: "Bearer ${AGORA_HUB_TOKEN}"`).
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
- Plugin: `scripts/setup-profiles.sh` con `MODE=per-user`, `AGORA_QUEUE_PATH`.

### MCP conectado al Hermes local (2026-12-04)
- Estado del Hub en `~/.local/state/agora-hub` (antes en un directorio temporal). Dispositivos: `browser-test`, `mcp-test`, `hermes-agent`.
- `~/.hermes/.env`: `AGORA_HUB_TOKEN`; `config.yaml`: `mcp_servers.hermes-ui` (url + `Authorization: Bearer ${AGORA_HUB_TOKEN}`). Respaldo: `~/.hermes/config.yaml.bak-hub`.
- `hermes mcp test hermes-ui`: conecta y descubre 9 herramientas.
- Turno real con Haiku (5,4 s): el agente llamó `widget_list`, encontró `kpi` y respondió con el bloque ```widget; la app lo dibujó.
- Sin verificar: qué hace Hermes en un turno si el Hub está apagado.

## Archivos, secretos y widgets incluidos
- **Adjuntos**: pegar/soltar/📎 en el composer sube a `<proyecto>/dump/<dispositivo>/` (`POST /upload`); el texto lleva `[img 1]` y el mensaje termina con `img1: /ruta` (`web/src/lib/files.ts`).
- **Descarga**: `GET /download?path=` (solo dentro de carpetas de proyectos o scratch; nunca el estado del Hub).
- **Widgets incluidos** (`hub/builtin/`, reemplazables guardando uno con el mismo id): `descargar`, `secrets` (archivo temporal 0600 en `$HUB_STATE/secrets`, TTL 10 min, MCP `secrets_delete`), `graficador` (bar/pie/candle/line/function 2D y 3D), `diagramador` (SVG + sliders/checkboxes). Fórmulas con parser propio (`builtin/expr.js`, sin eval).

## Bots (2026-12-04)
- **Qué es**: un bot = perfil de Hermes con `ui_meta['hermes-bots']` (lo lee el Desktop original) y alcance propio en `ui_meta['agora']` (`personal` o `project`+id). Código: `hub/src/bots.rs`; web: `lib/bots.svelte.ts`, `ui/BotForm.svelte`.
- **Un gateway por perfil** (`profile_mismatch` si no): el Hub se conecta al gateway del bot bajo demanda (`Upstream::ensure_link`), enruta sus sesiones por `session_id` y suelta la conexión a los 15 min sin uso (no apaga el gateway). Métodos `hub.bot.list|create|chat`; Bot Chat = `session.create(title="Bot Chat")` (idempotente); `/new`/`/reset` → `session.compress`.
- **Memoria**: al crear, `provision` copia el plugin `agora` (de `<raíz>/plugins/` o `AGORA_DIR`), escribe `hindsight/config.json` con banco propio `bot-<usuario>-<bot>` y configura `projects` = `[slug]` (bot de proyecto, slug leído de `<raíz>/projects.db`) o `[]` (personal). El plugin resuelve el proyecto de un bot con el `projects.db` de la persona (`core.native_project`).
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
- **Sistema de actualizaciones (reemplazado en 0.1.2 por GitHub Releases, ver abajo)**: el Hub sirve `$HUB_SHELL` en `/shell/`. Escritorio: `update.rs` consulta `latest.json` al cargar el Hub (AppImage firmado, pregunta antes de instalar). Android: `Updater.kt` consulta `android.json` (APK + sha256; el usuario confirma la instalación). Todo se publica con `scripts/release.sh` (**el script no se ha ejecutado de punta a punta todavía**).
- **Documentación agéntica**: `CLAUDE.md` exige que cada cambio se refleje en escritorio y Android y se publique como actualización.
- Capturas del README: solo pantalla vacía y diálogo de proyecto nuevo; faltan chat, pizarra y widgets (requieren una sesión real).

## Setup conversacional + barra lateral (sin versionar)
- El setup del Home ya no es un wizard (se borró `HomeSetup.svelte`): arranca el mismo agente de setup que un proyecto nuevo, con un primer mensaje que lo orienta al Home. Sin probar en vivo; no se crea el bot personal automáticamente (el agente no tiene herramienta para eso).
- Barra derecha: Proyecto, Contexto (uso, prompt, herramientas, skills, mensajes) y Conectores (MCP). Se quitó "Tema". Sin desglose de tokens por categoría (el gateway no lo expone); sin probar visualmente.
- Pendiente: subir versión con `scripts/release.sh`, build de shell/Android.


## Aislamiento de memoria en Hindsight (2026-12-11, sin versionar)
- Hindsight no autenticaba: cualquier usuario local leía `person-<otra>`. Ahora corre con dos extensiones propias (`hindsight/agora_auth.py`): cada pedido necesita la clave de una persona (sin clave, 401) y cada persona solo usa `person-<p>`, `bot-<p>-*` y `project-*` (lo demás, 403).
- Claves: `installer/hs-key.sh` (root, idempotente) las escribe en `~/.hermes/.env` de cada persona (`HINDSIGHT_API_KEY`, `AGORA_HINDSIGHT_API_KEY`); Hindsight solo ve su sha256 en `/etc/agora/hindsight-keys` (600, del anfitrión). Lo llaman `run.sh`, `agora user add` (y `user remove` la borra) y `agora-setup-<p>` en NixOS. Los bots copian la clave de su persona a su perfil (`bots.rs`).
- **Probado** contra hindsight-api 1.3.2 real (Postgres con pgvector en Docker): anónimo 401; bob contra `person-ana` da 403 en crear, retain, recall, reflect, list, stats, documents, entities, graph, config, mental-models, directives y borrar; ana usa su banco; bob crea `project-*`. `hs-key.sh` probado en Debian 13 (permisos e idempotencia).
- Límites: el listado `GET /banks` sigue mostrando nombres y cantidad de hechos de todos los bancos (Hindsight no tiene hook para filtrarlo; el contenido no). Cualquier persona autenticada accede a cualquier `project-*` (Hindsight corre como el anfitrión y no lee los marcadores en homes 700).
- **Sin probar**: instalación completa con turnos reales (Hermes mandando la clave; el proveedor la lee de `HINDSIGHT_API_KEY` según su código), migración de una instalación vieja (alcanza con volver a correr el instalador), NixOS con `hindsight.enable`.

## Primer uso, perfil, reset y QR (2026-12-13, sin versionar)

- **Primer uso**: sin la marca `--hermes-setup`, la web crea el proyecto **Home** en `~` (sin marcador `.agora`) y arranca ahí el setup inicial (quién sos, asistente, estética); el mismo agente sigue con el setup de Home. Se sacó la pantalla de bienvenida.
- **Home no es compartido**: Plugin-Agora ignora un proyecto nativo cuya carpeta es `~` (si no, todo chat bajo `~` perdía la memoria privada). Test `test_home_project_in_tilde_is_not_shared`.
- **Configuración** se abre desde el menú del perfil (abajo a la izquierda), con «Cerrar sesión»; se quitó el engranaje del encabezado.
- **Empezar de cero** (Configuración): checkbox de backup + escribir BORRAR → `hub.settings.reset` → `agora reset [--backup]`. Borra bancos propios de Hindsight (`person-<yo>`, `bot-<yo>-*`), `state.db`, `projects.db`, `SOUL.md`, `memories/`, `sessions/`, `profiles/`, `cron/` y el estado del Hub salvo `devices.json` y `secrets`; reinicia gateway y Hub a los 3 s. El backup va a `~/agora-backups/<fecha>/` (ZIP de cada banco vía `document-transfer/export` y tar de `~/.hermes` + estado del Hub).
- **QR**: emparejar desde Configuración → Dispositivos muestra el QR (SVG generado por el Hub). En Android, la pantalla de acceso tiene «Escanear QR de emparejamiento» (usa `HermesNative.scan()` del shell; sin recompilar el APK).

- **Pulido (mismo día)**: el saludo de arranque del setup va como contexto oculto (no aparece como mensaje tuyo); el perfil muestra la persona (el dispositivo queda como detalle); `dialog.prompt` reemplaza los `prompt()` del sistema (carpeta del proyecto, pizarra, borrar persona); un turno mandado desde otro dispositivo trae el mensaje del usuario del historial al empezar (`pullRemote`); la app de Android se llama Agora y los artefactos del release pasan a `Agora-<v>.AppImage` y `agora-<v>.apk`.

Sin probar: la sincronización entre dos dispositivos con turnos reales; todo esto en pantalla con Hub y gateway reales (la credencial de Claude está vencida); `agora reset` contra Hindsight real (export asíncrono y descarga); el escaneo en Android; `agora reset` en NixOS (el módulo no instala el CLI `agora`).

## WhatsApp: un Bot por chat, asignado por el anfitrión (2026-12-20)

- **Idea**: un solo número de WhatsApp (puente Baileys del gateway del anfitrión). Cada chat o grupo nuevo queda **pendiente** y el anfitrión lo asigna en Configuración → WhatsApp a un Bot de Persona (su asistente) o a un Bot de Proyecto. Al asignar, el Hub crea un Bot propio para ese chat y escribe `gateway.profile_routes` (`hermes config set`); Hermes enruta por `chat_id`.
- **Hub** (`hub/src/whatsapp.rs`, métodos `hub.whatsapp.list|assign|unassign`, solo si `HUB_HOST=1`). Estado compartido con el adaptador en `$HERMES_HOME/agora_whatsapp/` (`pending.json`, `routes.json`).
- **Adaptador** (`plugin_agora/whatsapp/`): `agora_gate.py` + `adapter.patch` + `apply.sh` (copia la puerta y parcha el adaptador de Hermes, idempotente). Un chat sin ruta no se atiende: se registra y se responde una vez (cada 6 h) «todavía no estoy habilitado» (en grupos, solo si lo mencionan). En grupos asignados, responde solo si lo mencionan, pero ve lo escrito antes (hasta 40 mensajes, en memoria) y contesta con `[[reply:ID]] texto` para citar cada mensaje por separado.
- **Tests**: Hub 36, web 37 (`check` con el error previo), `test_whatsapp_gate.py`. Parche verificado con `patch` sobre una copia del adaptador.
- **Sin probar**: nada con WhatsApp real (vinculación, grupos, citas, que el agente use `[[reply:ID]]`); `apply.sh` sobre el Hermes real y el reinicio del gateway; que `profile_routes` enrute con `multiplex_profiles` y que los bots de rutas autoricen al remitente sin código de emparejamiento.
- **Otra Persona (reenvío por spool)**: el chat se asigna a «Bot de Persona: X». El adaptador deja el mensaje en `/srv/hermes-shared/whatsapp/<X>/in/`; el Hub de X (`hub/src/spool.rs`, cada 2 s) lo pasa por su asistente en una sesión por chat y escribe `out/`; el adaptador lo envía a WhatsApp (con `[[reply:ID]]` citando). El instalador crea el spool (grupo `hermes-mem`, 2770), copia y aplica el parche sobre el Hermes de `/opt/hermes-agora`.
- **Pruebas en vivo (2026-12-20, sin WhatsApp real)**: `plugin_agora/tests/live_whatsapp.py` corre el adaptador REAL de Hermes (copia, con `apply.sh` + `adapter.patch`) contra un puente falso: 16/16 (pendiente + respuesta fija sin repetir, grupo en silencio, asignado pasa, contexto de grupo con ids, citas por mensaje, spool en ambos sentidos). Con `LIVE_HUB_SPOOL`/`LIVE_HUB_PERSON` apuntando a un Hub real, además cubre adaptador → spool → Hub → asistente real (`claude-haiku-5-5`) → WhatsApp. Hub real en carpeta aislada (`HERMES_HOME` propio): `list`/`assign`/`unassign` crean el bot, escriben `gateway.profile_routes` y el parser de Hermes (`parse_profile_routes`) enruta el chat al perfil. Con el modelo real y el contexto de grupo, el asistente contestó cada mensaje con su `[[reply:ID]]`.
- **Bug que salió en vivo y se corrigió**: desasignar y volver a asignar un chat fallaba porque el bot (nombre derivado del chat) ya existía; ahora se reutiliza.
- **Sigue sin probar**: el puente Baileys y un número de WhatsApp reales; el gateway real enrutando mensajes de WhatsApp con `profile_routes` (solo se probó el parser) y la autorización del remitente sin código de emparejamiento; permisos del spool entre usuarios Unix reales; el instalador (solo `bash -n`).
- **Límites**: el spool es de grupo, así que otra persona del grupo `hermes-mem` podría escribir mensajes falsos en `in/`; el Hub procesa en serie global (un turno lento frena a los demás chats); solo viaja texto (sin adjuntos); un envío fallido se reintenta cada 2 s; `apply.sh` no se re-aplica solo si se actualiza el checkout de Hermes fuera de `agora update`; `assign` pisa otras `gateway.profile_routes`; el historial del grupo se pierde al reiniciar; falta reiniciar el gateway desde la UI.

## Pendientes y sin probar
### Launcher con Hub caído (sin versionar)
- Con Hub guardado, el launcher lo prueba (`fetch` no-cors, 5 s) antes de redirigir; si no responde, muestra el paso del servidor con el error en vez de la página de error del webview (que no tenía «Volver»). «Continuar» sigue yendo directo, sin probar. Verificado en navegador; **sin probar** en el shell real (que el webview permita el `fetch` a `http://` desde `tauri://localhost`; si lo bloqueara, siempre mostraría el error y habría que tocar «Continuar»).
### AppImage como instalador (v0.2.6)
- Al abrir el AppImage descargado y entrar al Hub, la web ofrece «¿Instalar Agora en este equipo?» (`install_check` / `install_app` en `shell/src-tauri/src/install.rs`). Instalar copia el AppImage a `~/.local/share/agora/Agora.AppImage`, escribe `~/.local/share/applications/agora.desktop` y el ícono, y reabre la app desde ahí. «Ahora no» no vuelve a preguntar en ese Hub (localStorage). Android no cambia (el APK ya se instala).
- **Sin probar** en un escritorio real: que aparezca en el menú de cada entorno (GNOME/KDE/Hyprland), la reapertura y que el updater actualice la copia instalada.
### Inicio de sesión y pulido de UI (2026-12-19, sin versionar)
- Launcher del shell rehecho: bienvenida → servidor → código (con «Volver»), misma estética que la web; con Hub guardado redirige desde el `<head>` (sin parpadeo). Sin menú nativo «Hermes»: se cambia de Hub con «Volver». **Sin probar** en el shell real: que la web del Hub pueda navegar a `tauri://localhost` / `http://tauri.localhost`.
- Bugs de UI corregidos: Escape en un diálogo ya no cierra Configuración; el chat reintenta si falla `session.resume`; error de turno o de envío no deja el cursor de streaming ni bloquea la sincronía; el hilo no arrastra al final a quien lee arriba; si el envío falla se recupera el borrador; botones de aprobación en español; errores al aceptar variante o terminar el setup avisan; adjuntos no cruzan de chat; Configuración carga una sola vez. Sin probar en la app.
- Aviso de actualización también sin sesión (launcher y paso del código). **Sin probar** con una versión nueva real.
- Configuración ya no se aclara con hover en el fondo; arrastrar sidebars no selecciona texto; diálogos con borde; chat de setup listado como «Setup»; setup de Home pregunta por el asistente, no por la carpeta; Discord en las integraciones del setup; crear chat no espera recargar proyectos. Sin probar en la app corriendo.

### QA en Docker y arreglos (2026-12-10, sin versionar)
- Reporte, notas y estado de cada arreglo en [`QA.md`](QA.md). Instalador probado de punta a punta en Arch (Docker) con haiku, incluida la reinstalación encima. Re-prueba sobre v0.2.0-rc2 publicada: la mayoría de los arreglos verificados; quedan C2, `revision_conflict`, foco del Texto del editor, `prompt()` en Home/pizarra y menores (ver `QA.md`). Sin probar: memoria entre personas, bots, widgets, commons.

### Re-prueba de los últimos tres commits (2026-12-13)
- Verde: Hub 32, web 36 (+1 error conocido de `expr.test.ts`), plugin 17, `agora_auth.py` ok. Menú de Configuración: los RPC `hub.settings.*` coinciden con `settings::dispatch` y el prefijo está permitido en `main.rs`.
- Hindsight 1.3.2 real (Postgres `pgvector/pgvector:pg16`, `agora_auth`): sin clave o clave mala 401; bob contra `person-ana` 403 en stats, listar memorias, recall, retain, borrar y crear; ana en su banco 200 y en `person-bob` 403; `project-*` 200 para cualquiera autenticado. `hs-key.sh` en Debian: 600, idempotente, hash coincide.
- Bug arreglado: `GET /v1/default/banks` listaba todos los bancos (nombres y metadatos de otras personas). El Validator ahora filtra el listado (`filter_bank_list`).
- Sin probar: bancos de conocimiento (`knowledge-banks`, no usados por Agora, sin filtro por persona); retain con extracción real (sin LLM en la prueba); turnos con modelo.

### Renombre, Agora-CLI y seguridad (sin versionar)
- Renombre: `project_memory/` → `plugin_agora/` (plugin `agora`, herramientas `agora_recall/propose/status`, `AGORA_*`), `hermes-hub` → `agora-hub` (crate, `~/.config/agora-hub/`, asset `agora-hub-linux-x86_64.tar.gz`), «Hermes Agora» → «Agora». Se mantienen `app.hermes.shell`, la URL del repo y la clave del updater.
- Agora-CLI: `agora project list|members|add-member|remove-member` (solo el admin del marcador edita) y `agora user add|remove` (solo el anfitrión). Probado con un marcador temporal; **sin probar**: `user add/remove` reales, `project list` contra un Hub vivo; borrar una persona no la saca de los `members`.
- `hermes.system.fsRead/fsWrite`: solo rutas absolutas dentro de `$HOME`, canonicalizadas, sin `..` y sin carpetas sensibles (`.ssh`, `.gnupg`, `.config/agora-hub`, `.tauri`, `.hermes`…). Sin probar en la app real.
- Tests: Hub 26, web 34, plugin 17 (+1 saltado), shell `rutas_sensibles`. Sin recompilar AppImage ni APK (cambió `productName`).
(El plan de producto vive en `ToDo.md`; acá lo técnico sin probar.)

### Instalador (`install.sh`, `installer/`)
- [x] Fase `rest` probada de punta a punta en Debian 13 con el pre-release v0.2.0-rc1 (ver la sección de v0.2.0-rc1). Falta Ubuntu, Arch y la TUI.
- [ ] Sin probar: `hermes plugins install hindsight` con el venv de solo lectura, `hermes config set mcp_servers.hermes-ui.*`, `claude auth login` por SSH, la TUI en macOS (bash 3.2) y Arch sin TTY.
- [ ] El QR toma la IP de Tailscale (100.x) o la primera global si no hay URL pública.

### Pruebas en vivo pendientes
- [ ] Probar el replay con un corte a mitad de turno (`session.events.since`).
- [ ] Probar en un celular real.
- [ ] Ver en pantalla: modo claro, tarjeta de aprobación, herramientas, línea de razonamiento, cursor de streaming.
- [ ] Probar en vivo: tarjetas clarify/secret, barra de estado, handshake `client.capabilities`.
- [ ] Fase 4: probar en pantalla los menús (en particular que `cron.manage` acepte el id en `name`) y el tipo `dashboard`; menú de configuración con escritura.
- [ ] Fase 5: reiniciar el gateway de Hermes y probar con un agente real; el tope de 2 y el evento a la web en pantalla quedan sin probar.
- [ ] Fase 8: probar en pantalla los modos `main` y `button` y los nodos `tabs`/`table`/`widget`.
- [ ] Bot de proyecto leyendo `project-<slug>` y la UI de bots en navegador.

### Plugin `agora`
- [x] Hindsight corre como el anfitrión, con una clave por persona (ver «Aislamiento de memoria»). Ruta común de la cola: `AGORA_QUEUE_PATH` + grupo/setgid documentados en el README del plugin).

### Servidor `el servidor`
- [ ] Swapfile (~4 GB) o zram.
- [ ] Migrar Hermes fuera de root (ensayo de `hermes import`, un perfil por usuario).
- [ ] Usuarios Unix `alice` y `bob` con linger, home 700.
- [ ] Hub escuchando solo en la IP de Tailscale, un puerto por persona.
- [ ] Verificar `hermes gateway attach` desde systemd de usuario y varios gateways en el mismo host.

### Mejoras y fases siguientes
- [x] Tema y widgets en `<proyecto>/.hermes-ui/` + índice SQLite (`rusqlite`), con migración. Sin probar en vivo: depende de que la web mande `cwd` en `chat.create` (o llamar `hub.project.register`); sin registro sigue en `$HUB_STATE`.
- [x] Respuesta parcial tras refrescar: se reaplican los eventos posteriores al último `message.complete`. Falta probar con un corte real (posible duplicado si el historial ya trae el texto en curso).
- [x] Seguridad de widgets: aprobación guardada en el Hub (`hub.widget.approval.get/set`, clave = hash de plantilla + permisos + `mcp_tools`); allowlist `mcp_tools` por widget, chequeada en el Hub en `hub.mcp.call`. Falta: firmar widgets. Los widgets ya guardados sin `mcp_tools` pierden `hermes.mcp` hasta que se vuelvan a guardar. Sin probar en la UI real.
- [x] `hermes.system.*` (Tauri): leer/escribir archivo, abrir, notificar, portapapeles; deny por defecto con diálogo nativo en cada llamada. Sin probar en la app real. Falta: computer use; verificar que Tauri permita invocar desde la página remota (quizá capability con `remote.urls`); `fsRead/fsWrite` sin restricción de rutas (solo la confirmación); `open` en Windows sin probar.
- [x] API de widgets: vista, herramientas MCP y datos propios (`hermes.view/mcp/store`) ya existían.
- [x] Instrucciones de widgets: el Hub antepone `WIDGET_GUIDE` al primer `prompt.submit` de cada sesión (`take_guide`/`take_seed`). Falta: borrar a mano el párrafo viejo de `~/.hermes/SOUL.md` en cada instalación que lo tenga; sesiones abiertas por fuera del Hub no lo reciben.
- [x] **Fase 6 — Pizarra**: SVG propia montada (botón «Pizarra» en el panel derecho), guardada por proyecto en el Hub (`hub.wb.get/set`), el agente dibuja con las tools MCP `wb_add_shape/add_text/get/clear` y se recarga con `hub.wb.changed`; deshacer/rehacer, redimensionar, editar texto (doble clic). Sin probar en pantalla. Pendiente: medir con «bench 500/2000» en celular real; `wb.add_latex` y rotación/selección múltiple no hechos.
- [ ] Fase 7: falta el móvil (Android: NDK, `cmdline-tools`, targets de Rust, `cargo tauri android init`).
- [x] **Chats compartidos**: roles, consentimiento y `chats_ask_private*` en `hub/src/commons.rs`; el actor ahora es el dispositivo del token (en MCP, solo `hermes-agent` puede actuar con `user`; `mcp.call` de widgets no tiene identidad y se rechaza). Entrega mediada por el dueño: tarjeta «Peticiones compartidas» (permitir/negar y escribir el extracto a mano), sin puente entre Hubs. Sin probar con dos Hubs/personas reales: crear un dispositivo por persona en el Hub `commons` (`hub pair <persona>`) y uno `hermes-agent`; el primer `commons.member.set` queda admin.
- [ ] **WhatsApp `@bob`** (puente Baileys, perfil con herramientas limitadas).

### Sin verificar (del plan §12)
- [ ] El MCP de `agent-workspace-linux` con varias sesiones a la vez.
- [ ] Que una imagen devuelta por MCP llegue al modelo como imagen.
- [ ] Opciones reales de `hermes import` entre usuarios.

### Release v0.1
- [ ] Ejecutar `scripts/release.sh` de punta a punta y probar la autoactualización real (escritorio y Android) subiendo 0.1.3 (primer release que se actualiza desde GitHub: 0.1.2 se instala a mano).
- [ ] Capturas del README: chat, pizarra, widgets (hoy solo 2).

## Setup: view_patch "la vista no existe" (hermes-ui apunta a otro Hub)
- Causa: `~/.hermes/config.yaml` fija `hermes-ui` en `http://127.0.0.1:7001/mcp`; si el chat lo creó otro Hub (p. ej. pruebas en :7002, otro `HUB_STATE`) la vista no existe en el que atiende el MCP.
- Cambio (hub/src/views.rs): `view_load` (usado por view_get/view_patch/view_set_layout) ahora dice qué Hub atendió (HUB_ADDR + estado) y que probablemente hermes-ui apunta a otro Hub; `SETUP_PROMPT` indica no afirmar que se publicó si view_patch falla y avisar al usuario.
- Sin probar: con un Hermes real contra dos Hubs; el Hub no puede reconfigurar el MCP (el arreglo real es usar el mismo Hub o apuntar config.yaml al correcto).

## Repo, README y pantalla de acceso (2026-12-04)
- Pantalla de acceso: campo «Cambiar de Hub» (dirección o enlace de emparejamiento) y botón «Cerrar sesión» durante el setup. Sin probar en el shell: en escritorio/Android navegar a otro Hub no actualiza la dirección guardada por `launcher/index.html` (usar «Cambiar de Hub…» del menú de escritorio).
- Setup del Home sin proyecto con carpeta: abre «Nuevo proyecto» (en el shell `prompt()` está bloqueado).
- Capturas del README (`docs/img/`, 2x) tomadas con Chromium headless contra un Hub de pruebas en :7002 y haiku. Las variantes y la pizarra se publicaron por el endpoint MCP del Hub con las mismas herramientas (`view_patch`, `wb_*`), porque el MCP de Hermes de esta máquina apunta a :7001.

## v0.1.1 · limpieza, landing y guías
- Se sacó del repo todo lo personal (nombres, IPs, rutas, `demo/`, `spike/`); quedan placeholders. El historial del commit `f9e2e8a` **todavía contiene** el contenido viejo.
- Capturas rehechas con la pizarra nueva (barra de iconos) y widgets (`widgets-*.webp`); ruta de pruebas enmascarada en `setup-2`. Variantes y pizarra de las capturas se publicaron vía `/mcp` del Hub de pruebas.
- Landing de GitHub Pages en `docs/index.html` (+ `.nojekyll`). **Sin probar el despliegue**: hay que activar Pages en Settings → Pages → rama `main`, carpeta `/docs`.
- `AGENTS.md` es la guía; `CLAUDE.md` es un symlink. Nuevo `CONTRIBUTING.md`.
- Versión subida a 0.1.1 en hub, web, shell y Android. **No se corrió `release.sh`**: shell y APK no se recompilaron ni se publicó el update.
- Tests: web 24 ok, Hub 23 ok; `npm run check` mantiene el error previo de `node:fs`.
- Sin probar: variantes de estética con un único Hub real, «Cambiar de Hub» en el shell, Android.


## v0.1.2: actualizaciones globales + barra de prompt
- Las actualizaciones salen de GitHub Releases (`releases/latest/download/latest.json` y `android.json`), no del Hub. `update.rs` y `Updater.kt` usan esa URL fija; `release.sh` publica con `gh release create`. Instalaciones previas (0.1.1) siguen mirando al Hub: hay que instalar 0.1.2 a mano una vez.
- Cruz de borrar siempre visible; barras laterales redimensionables (arrastre, ancho recordado); barra superior solo con el título.
- Composer: modelo, esfuerzo (`session.mutate` `reasoning`), permiso (solo etiqueta) y uso del plan (`usage.plan_gauge`) bajo el prompt.
- **Sin probar**: esfuerzo y plan_gauge contra el gateway real; arrastre de barras en pantalla; el release de punta a punta (ver resultado abajo); autoactualización desde GitHub; dictado (pendiente).
- Release: `release.sh` ahora exporta `TAURI_SIGNING_PRIVATE_KEY` con el contenido de la clave (tauri-cli ignora `_PATH`) y `NO_STRIP=true` (sin eso `linuxdeploy` falla en CachyOS). Aviso de tauri-cli: «`__TAURI_BUNDLE_TYPE` not found»; el updater del AppImage podría no funcionar: **sin probar**.

## Composer y chats: adjuntos, borradores y caché (web)

- **Adjuntos**: ya no se inserta `[img 1]` en el texto (si se borraba o editaba, el adjunto se perdía en silencio y el prompt quedaba ensuciado). Ahora el adjunto vive solo como chip con miniatura y al enviar se agrega una línea `imgN: /ruta` por cada uno subido. Se puede enviar solo una imagen. Los mensajes enviados muestran la imagen (descarga con auth vía `/download`, cacheada por ruta).
- **Borradores por chat** (`lib/drafts.ts`, localStorage): texto y adjuntos ya subidos; un adjunto en subida al cambiar de chat se pierde.
- **Caché de conversaciones** (`lib/cache.ts`, IndexedDB, últimos 200 mensajes): el chat pinta desde caché y `sync()` reemplaza con el historial del hub (`session.resume` no admite «desde»). Se borra al eliminar el chat.
- **Velocidad**: el mensaje del usuario ya se pintaba optimista y `send` solo espera `prompt.submit`; no hay refetch tras enviar (solo al reconectar). El render de markdown ya era incremental (`StreamRenderer`); se quitó una copia del arreglo en `tool.complete`. Más aire entre el último mensaje y el prompt; íconos del header y del composer centrados con tamaño fijo.
- Sin probar: todo en navegador real/Tauri/Android (solo `npm run check` y `npm test`); pegado de imágenes, caché con IndexedDB real y alineación visual.

## Pizarra como tipo de chat, editor de imágenes y estilo por proyecto
- **Pizarra** es un tipo de chat integrado (`pizarra`, modo `button`) en el desplegable «Nuevo»; se sacó el botón y el overlay de la barra derecha. Cada chat tiene su propia pizarra (archivo `wb-<view_id>.json`); el nodo de layout `whiteboard` la dibuja. El agente la lee y edita por MCP con `view=<su view id>`: `wb_get`, `wb_add_shape`, `wb_add_text`, `wb_update`, `wb_delete`, `wb_clear` (también aceptan `project`), con cambios en vivo (`hub.wb.changed`).
- **Editor de imágenes** `web/src/lib/wb/ImageEditor.svelte` (lápiz, flecha, rectángulo, elipse, texto, recorte, exportar PNG) sobre el modelo `Board`. Props `{src, onsave(blob), oncancel?}`. Cableado al composer (botón ✎ en el chip de imagen); el texto se escribe en un campo de la barra (sin `prompt()`, bloqueado en el shell).
- **Estilo por proyecto**: `project_set_style` guarda en `theme.json` las claves `$css` (CSS anidado bajo `div.app`), `$layout` (`left/right/header` en false ocultan), `$bg` (imagen de fondo) y `$regions` (`top`/`bottom`, nodos de layout con widgets). CSS validado en Hub (`ui::css_check`) y otra vez en la web (`safeCss`): sin `@import`, `@font-face`, `<`, ni `url()` externo (solo `data:image/png|jpeg|webp|gif` o rutas `/…` del Hub). Los tokens también pasan por `css_check`. `project_set_theme` con `merge:false` conserva los `$…`.
- Tests: Hub (`css_and_style`, `wb` update/delete) y web (`theme`, `drawEl`) en verde.
- **Sin probar**: la pizarra de un chat con el agente real (haiku) y el dibujo en vivo; `ImageEditor` en navegador (pointer, recorte y exportación); CSS anidado en el WebKitGTK del shell y en Android; regiones con widgets; posición de la barra lateral (solo se puede ocultar, no mover); shell/APK no recompilados.

## Conexión persistente, QR y márgenes en Android (shell)

- El token del Hub se guarda ahora en tres lugares (puente nativo de Android con SharedPreferences, `localStorage` y cookie de respaldo); la dirección del Hub también va a SharedPreferences en Android. `hub.svelte.ts` reconecta de inmediato al volver a la app o recuperar la red.
- Android: el launcher tiene el botón «Escanear QR de emparejamiento» (Google Code Scanner, necesita Google Play Services); el QR de `hub pair` trae `http://host:puerto/#token=…` y la web toma el token del fragmento. En escritorio se pega el enlace.
- Android: `MainActivity` aplica los insets (barras, recorte, teclado) como padding de la raíz.
- Verificado: `npm run check` (solo el error previo de `expr.test.ts`), `npm test`, `cargo tauri build --no-bundle`.
- Sin probar: persistencia tras matar la app, escaneo del QR y márgenes en un dispositivo real; escritorio no tiene puente nativo, solo la cookie/localStorage de respaldo.

## Instalador con TUI (sin versionar)
- `install.sh` (bootstrap: baja el repo y `gum` a una carpeta temporal) → `installer/tui.sh` (preguntas, `answers.env`) → `installer/run.sh base|rest` en el destino, como root y sin interacción → `installer/persona.sh` por persona. Guía: `docs/INSTALAR.md`.
- Modos Local y SSH (ControlMaster: una sola conexión). La contraseña de sudo se pide una vez y viaja por stdin a `sudo -S`. Entre las fases, `claude auth login` interactivo como el anfitrión.
- Hermes con instalación propia: clon fijado + `uv sync` en `/opt/hermes-agora/venv` y wrapper `/usr/local/bin/hermes`. Antes se borra todo Hermes previo de todos los usuarios.
- Probado en contenedores: `detect.sh` y la fase `base` en Debian 13, Ubuntu 24.04 y Arch (Claude Code necesita `--allow-scripts` con npm nuevo); el paso Hermes en Debian 13 (Python 3.14, que exige el lockfile, `hermes --version` y `config set` como usuario). Sin probar: Hindsight, Hub, personas y emparejado (ver «Pendientes»).

## v0.2.0-rc1: Agora-CLI y miembros por proyecto
- **Agora-CLI mínimo** (`installer/agora`, lo instala `run.sh` en `/usr/local/bin/agora`): `status`, `pair <nombre>`, `devices`, `revoke <nombre>`, `version`. Corre como la persona y lee `~/.config/agora-hub/<puerto>.env`. `release.sh` le sube la versión.
- **Miembros y admin en el marcador** `.agora/project.yaml` (reemplaza a `.hermes/project.yaml`, sin migración): `project`, `admin`, `members: [..]`. Agora-Hub lo escribe con `hub.project.mark` (admin = `$USER` del Hub) cuando la web crea un proyecto con carpeta o le asocia una; si ya existe no lo toca. Plugin-Agora: una persona usa el proyecto si es miembro/admin o el perfil lo tiene en `projects`; verifica el admin del marcador o quien esté en `admin_persons`. El instalador ya no pone a cada persona en `admin_persons`.
- **Pre-releases**: `release.sh X.Y.Z-rcN` publica con `--prerelease` (las apps, que miran `/releases/latest`, no se actualizan a una rc). `HERMES_RELEASE=vX.Y.Z-rcN` hace que el instalador baje el Hub de ese tag.
- Tests: plugin 17, Hub 25, web 33 en verde; `npm run check` con el error previo de `node:fs`.
- **Instalación limpia probada** (contenedor Debian 13 con systemd como PID 1, `run.sh base` + `rest` con `HERMES_RELEASE=v0.2.0-rc1`, anfitrión + persona `bob`): Hermes, Hindsight, Agora-Hub desde el pre-release, dos personas con `hub@7001`/`hub@7002` activos, web HTTP 200, emparejado con QR. `agora status/pair/devices/revoke` como cada persona; `hub.project.mark` por WS escribe el marcador y el plugin instalado lo lee. Se corrigieron dos fallas de `persona.sh` con `pipefail` (SIGPIPE en `yes |` y en `plugins list | grep -q`, que rompía la idempotencia).
- **Instalación en un VPS real** (Debian 13, con una instalación vieja de Hermes bajo root, respaldada antes en el servidor): `run.sh base` + `rest` como root con anfitrión nuevo, detrás de un túnel de Cloudflare (`PUBLIC_URL`). Prueba por el WS del Hub: `projects.create` con carpeta → `hub.project.mark` (el marcador sale con `admin` = anfitrión) → `session.create` con `claude-haiku-5-5` → `prompt.submit` → respuesta del agente. El id del proyecto (`p_…`) es distinto del slug: el marcador usa el slug, bien. Tercer bug arreglado: con Node de NodeSource ya instalado, `apt install npm` choca; ahora Node/npm se instalan solo si falta `npm`.
- Sin probar en esa instalación: la TUI (`install.sh` con `gum`) y el modo SSH (se corrió `run.sh` directo), Ubuntu y Arch en la fase `rest`.
- **Sin probar**: sumar miembros (hoy se edita el archivo a mano); persona de otro Hub accediendo a la carpeta (ver «Invitación»).

## Configuración completa (menú de ajustes)

- `web/src/lib/ui/Settings.svelte` reemplaza a `Menus.svelte` (engranaje de la barra superior). Secciones: Asistente, Comportamiento, Memoria, Dispositivos, Proyectos, Usuarios (solo anfitrión), Tareas (cron), Plugins, Apariencia, Acerca de. Pantalla angosta: las secciones pasan arriba como chips.
- Hub: `hub/src/settings.rs`, métodos `hub.settings.*`. Escrituras con allowlist: `assistant.name` (archivo en el estado del Hub), `assistant.soul` (`SOUL.md` del asistente, máx. 20 000 caracteres) y, con `hermes config set` sobre el perfil default, solo `approvals.mode` (manual/smart/off), `agent.reasoning_effort`, `agent.max_turns` (1–500) y `model.default`. `config.set` sigue sin pasar al cliente.
- Dispositivos (`pair`/`devices`/`revoke`, como `agora`), proyectos y miembros (llaman a `agora project …`; solo el admin puede cambiar miembros) y Usuarios (`agora user add/remove` por `sudo -n`; el borrado exige escribir el nombre y el Hub vuelve a validarlo).
- Anfitrión: el instalador escribe `/opt/hermes-agora/host`, `HUB_HOST=1` en el `.env` del Hub del anfitrión, un drop-in `NoNewPrivileges=no` para su unidad y `/etc/sudoers.d/agora` (solo `agora user add *` y `agora user remove *`, sin contraseña). Quien tenga un token del Hub del anfitrión puede crear/borrar personas: es el costo de administrar desde la app.
- Apariencia: tema claro/oscuro/sistema y tamaño de texto, por dispositivo (localStorage, `data-theme` en `app.css`). Un tema de proyecto con `--dark-*` solo se aplica con el modo oscuro del sistema.
- Tests: Hub 31 (clave/valor permitidos, nombres de persona y dispositivo, no-anfitrión no crea/borra/lista usuarios, YAML), web 36.
- **Sin probar con gateway real**: `hermes config set` con esas claves y valores (nombres de `approvals.mode` y `agent.reasoning_effort` según memoria de Hermes), que el asistente relea `SOUL.md`, `sudo` desde la unidad systemd del anfitrión, `agora user add` desde la UI (tarda minutos), salida de `agora project list/members`, y el aspecto visual en 360 px y 1440 px (el navegador de pruebas no renderizó).
- **Pendiente**: verificar/rechazar propuestas de memoria (el plugin no expone la cola por RPC; la sección lo dice), idioma/tono como ajuste propio, y qué pasa con la memoria y chats de una persona borrada (ver `ToDo.md`).

## NixOS declarativo (sin versionar)
- `flake.nix` con paquetes `agora-hub`, `agora-web`, `agora-cli`, `agora-plugin` y `nixosModules.default` (`services.agora`: `host`, `personas.<n>.{port,model}`, `commons.enable`, `publicUrl`, `listenAddress`, `openFirewall`, `hindsight.*`, `shareClaudeLogin`). Servicios de sistema endurecidos por persona (`agora-setup-<n>`, `agora-hub-<n>`). Guía: `docs/NIXOS.md`.
- Impuro (documentado): el venv de Hermes (`uv sync --frozen` desde un commit fijado) y Hindsight (`uv pip install`) se arman en `/var/lib/agora` con red en el primer arranque. El commit de Hermes está fijado en `installer/run.sh` y `nix/packages.nix`: subirlo exige tocar ambos.
- Verificado: `nix build` de los cuatro paquetes y test de VM (`checks.x86_64-linux.vm`): tres Hubs con HTTP 200, `agora devices`, permisos de la cola y homes. **Sin probar**: Hermes y Hindsight reales en NixOS, emparejado real, `nix flake check` completo. En NixOS la sección Usuarios de la UI no aplica: las personas se declaran.

## Menú de Configuración: verificación visual
- Revisado con Playwright contra un Hub local en 360 y 1440 px: sin errores de consola ni scroll horizontal. Se unificó el estilo de los `select`. Sin probar con gateway real: escritura de claves, sudo desde la unidad del anfitrión, `agora user add` desde la UI.

## Setup ofrecido, aviso de actualización e integraciones (2026-12-14)

- **Setup**: se ofrece con una pregunta (diálogo propio) la primera vez, cuando no hay ningún proyecto y al volver a iniciar sesión. La primera vez es el setup inicial y sigue con Home; las otras, el setup de Home.
- **Integraciones**: el prompt del setup propone conectar WhatsApp y otras mensajerías, siempre pidiendo permiso, y mostrarlas con widgets custom. Nueva herramienta MCP `qr_svg` (texto → QR SVG para la plantilla de un widget).
- **Actualización**: la UI pasa a la web, arriba del perfil: «Actualizar», barra de progreso y «Reiniciar» al terminar. Busca al abrir y cada hora. Escritorio: comandos `update_check`, `update_install` y `update_restart` (sin el diálogo nativo). Android: `HermesUpdater.install()` con progreso y `apply()`, que abre el instalador.
- Tests: Hub 34, web 37, check sin errores nuevos. Escritorio y APK compilan.
- **Sin probar**: el aviso con un release real (escritorio y Android), el setup en pantalla y la vinculación real de WhatsApp. Falta comprobar que Hermes entregue el código de vinculación como texto para `qr_svg`.

## Setup inicial: MCP sin widgets, carpeta y arranque lento
- Causa de «el asistente no tiene hermes-ui»: el Hub lanzaba el gateway (`gateway attach --start`) antes de abrir su puerto; el gateway no podía conectar el MCP `hermes-ui` (este mismo Hub) y lo dejaba aparcado. Ahora el gateway se lanza después del `bind` (`hub/src/main.rs`).
- `chat_create` reescribía el tipo integrado solo si faltaba: un Hub actualizado seguía con el prompt viejo. Ahora lo reescribe si el prompt cambió.
- El setup inicial ya no pregunta por la carpeta (trabaja sobre `~`): saludo y `SETUP_PROMPT`.
- El launcher del shell ofrece «Instalar en este equipo» desde el primer arranque (antes solo salía en la web, tras conectar).
- Arranque: `checkHomeSetup` pide tema y ajustes en paralelo y `startSetup` ya no espera `projects.load()`.
- Sin probar: nada en vivo (ni Hub reiniciado ni AppImage nuevo). Pendientes de la auditoría de latencia: paralelizar `projects.load`→`loadPending`→`restore`, `spawn_blocking` en handlers `hub.*` de disco, medir `hermes gateway attach --start`; Hubs ya instalados que sigan sin MCP necesitan reiniciar el Hub tras actualizar.
