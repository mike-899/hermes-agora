# Hermes Desktop propio — plan de diseño (solo documentación)

Estado: **investigación y plan. No hay código ni cambios en `el servidor`.** Fecha: 2026-12-04.

## 1. Objetivo

Reemplazar el Desktop por defecto de Hermes (Electron, ~470k líneas TS, limitante en estética y estructura) por uno propio, **Server First**: todo corre en un servidor headless (`el servidor`) y se usa desde navegador, escritorio y celular.

Ideas base del usuario:

1. Proyectos como unidad central; cada proyecto con su estética, que el agente puede cambiar.
2. Al crear un proyecto, un setup guiado (idea, nombre, estética).
3. Widgets HTML dentro del chat, integrados a su estética y **paramétricos** (se guardan y se reutilizan, no se rehacen).
4. Mensajes enviados y recibidos en markdown, renderizado en vivo.
5. Por proyecto, un **chat principal** con acceso a todos los chats y archivos del proyecto, que puede escribirles.
6. Layout de tres columnas (ver §7).
7. Tipos de chat: normal, pizarra, dashboard, custom (el agente puede crear tipos nuevos y se guardan).

## 2. Decisiones tomadas

| Tema | Decisión |
|---|---|
| Pizarra | Propia, sin licencia. SVG en Svelte. Formato de elementos compatible con un subconjunto de Excalidraw (los modelos ya lo conocen). Opcionales MIT: `rough.js`, `perfect-freehand`, KaTeX. tldraw descartado (desde 4.0 exige clave de licencia en producción). Plan B si el SVG no rinde: Konva (MIT). |
| UI | Svelte 5 + SvelteKit estático (`adapter-static`, sin SSR). |
| Móvil | Tauri 2 (Android/iOS) con la misma UI responsive. |
| Servidor | Server First. El celular y el escritorio son clientes remotos. |
| Escritorio en el servidor | **Ninguno.** No hace falta. |
| Workspaces de agentes | `agent-workspace-linux`, backend **x11** (Xvfb + Openbox). |
| Imágenes de los workspaces | Cada captura que el agente pide se le entrega al agente **y también se muestra al usuario**. |
| Migración de Hermes fuera de root | Se documenta ahora; **no se ejecuta todavía**. |
| Usuarios del servidor | **Un usuario Unix por perfil/persona** (`alice` y `bob` son personas distintas), cada uno con su gateway, Hub y workspaces. |
| Hermes local original | Puede seguir instalado en paralelo (el gateway es el mismo). |

## 3. Cómo funciona Hermes (hechos verificados en el código)

Código en `~/.hermes/hermes-agent` (máquina local).

- El Desktop es un **cliente**: el agente, sesiones, herramientas y memoria viven en el **gateway** (Python). El gateway no depende de la vida de la app: sigue corriendo sin clientes.
- Protocolo: **JSON-RPC por WebSocket** (`/api/ws`, `hermes-gateway-v1`). 262 métodos tipados; contrato en `apps/shared/src/gateway-contract.openrpc.json` (generado desde Pydantic en `tui_gateway/contracts/`).
- Conexión local: `hermes gateway attach --json [--start]` devuelve la URL del WebSocket y un **ticket de un solo uso** (vence a los 30 s).
- Métodos útiles: `projects.create/list/tree/set_active/project_sessions`, `session.create/list/resume/history/branch`, `prompt.submit`, `session.steer`, `session.interrupt`, `session.events.since` (replay tras reconexión).
- Eventos: `message.delta` (con `turn_id`, `segment`, `offset`), `message.complete`, `tool.start/progress/complete`, `reasoning.delta`, `todo.updated`, `session.title`, `projects.changed`, entre otros.
- Peticiones servidor→cliente: aprobaciones, `clarify`, secretos.
- Acceso remoto que Hermes ya documenta (no es la base de este diseño): túnel SSH (`attach` + `tickets --serve`) y `hermes serve --host` con usuario/contraseña u OAuth (la propia doc dice que la contraseña es solo para red de confianza o VPN).
- MCP: Hermes soporta servidores MCP stdio y HTTP remotos desde `config.yaml`.

## 4. Arquitectura

```
Servidor (el servidor, Debian 13)
 ├─ Gateway de Hermes (Python, existente)
 ├─ Hub (Rust, nuestro) ──── loopback ───► gateway (attach)
 │    ├─ proxy MCP ───────────────────────► agent-workspace-linux (stdio)
 │    └─ sirve la app web (Svelte estático)
 └─ Workspaces de agentes: Xvfb + Openbox, uno por agente
        ▲
        │  Tailscale (solo red privada)
 Clientes: navegador · Tauri escritorio · Tauri móvil
```

Los clientes hablan **solo con el Hub**, nunca directo con el gateway.

### 4.1 Qué hace el Hub

1. **Puerta de entrada:** emparejamiento de dispositivos (QR), token revocable por dispositivo. Escucha solo en la IP de Tailscale.
2. **Intermediario del gateway:** una conexión al gateway, reparte eventos a todos los clientes, replay con `session.events.since`. Reenvía JSON-RPC con lista de métodos permitidos y agrega métodos propios (`ui.*`). Tipos generados desde el OpenRPC del gateway.
3. **Estado de la interfaz:** tema por proyecto, widgets, pizarras, dashboards, tipos de chat custom. En archivos dentro de la carpeta del proyecto (`.hermes-ui/`) más un índice SQLite.
4. **Servidor MCP propio:** herramientas del agente (`widget.save/list`, `wb.*`, `dash.*`, `project.set_theme`, `chats.list/read/send`).
5. **Sirve la app web.**
6. **Archivos:** listar, abrir y subir.
7. **Gestor de workspaces:** arranca/para workspaces, mapea chat → workspace, límite de simultáneos, y muestra las capturas al usuario (§6).

El Hub no ejecuta el agente ni llama a modelos.

### 4.2 Stack

| Pieza | Tecnología |
|---|---|
| Hub | Rust: `tokio`, `axum`, `tokio-tungstenite`, `serde`, `rusqlite`. Un binario estático, servicio systemd de usuario. |
| UI | Svelte 5 + SvelteKit estático. Markdown incremental (`markdown-it` o `micromark`), KaTeX, Shiki. |
| Shells | Tauri 2 (escritorio y móvil), después de que la web funcione. |
| Contrato | Tipos Rust y TS generados desde el OpenRPC del gateway. |

## 5. Chats, widgets y proyectos

- **Un tipo de chat = una sesión del gateway + un modo** que decide qué vista se dibuja.
  - **Normal:** markdown, archivos, widgets.
  - **Pizarra:** prompt abajo al centro; el agente dibuja con herramientas MCP (`wb.add_shape`, `wb.add_text`, `wb.add_latex`…). La conversación completa queda detrás de un botón. Al terminar el turno, el agente manda un texto corto que se muestra sobre el prompt.
  - **Dashboard:** el agente crea paneles y gráficos (`dash.*`); chat plegable en la esquina inferior izquierda. Los menús de la app (configuración, cron, plugins) son dashboards alimentados por métodos del gateway.
  - **Custom:** definición guardada (esquema de vista + herramientas + prompt) creada por el agente con `chattype.save`. Va al final.
- **Widgets:** plantilla HTML + JSON Schema de parámetros + valores por defecto. Se guardan en `widgets/` por proyecto (con respaldo global). El agente busca (`widget.list`) antes de crear. Se insertan con un bloque ` ```widget {"id":..,"params":{..}}``` ` y se renderizan **inline en el DOM** (no iframe) dentro de Shadow DOM, heredando los tokens CSS del proyecto. Puente limitado: `sendPrompt` y lectura de archivos.
- **Tema por proyecto:** `theme.json` (tokens CSS). El agente lo cambia con `project.set_theme`.
- **Setup de proyecto:** chat guiado en la app que termina llamando a `projects.create` y escribiendo el tema.
- **Chat principal:** sesión fijada al proyecto con `chats.list/read/send`.

## 6. Workspaces de agentes (`agent-workspace-linux`)

Hechos leídos de su README y docs (no instalado aún):

- MIT, v0.6.6, **pre-1.0** ("interfaces and tool schemas can change"). Binarios x86_64/aarch64; probado en Debian 13.
- Cada agente tiene un **escritorio privado completo** (no una ventana dentro de uno compartido): display, clipboard, navegador propio. MCP por stdio (`agent-workspace-linux mcp`), 82 herramientas (screenshot, click, type, key, launch app, browser…).
- Backend x11 = Xvfb + Openbox, sin escritorio ni GPU. Paquetes: `xvfb openbox xdotool xauth x11-utils imagemagick xclip dbus-daemon`.
- Un workspace vacío se apaga solo a los 30 min (`AGENT_WORKSPACE_EMPTY_TIMEOUT_SECONDS`).
- **No es un sandbox:** lo que lanza el agente corre con el usuario del sistema, con sus archivos y red. Solo hay una lista de apps permitidas.
- El visor oficial es una ventana local; **no documenta visión remota.**

### Mostrar al usuario cada imagen que el agente pide

Diseño: el Hub es un **proxy MCP** delante de `agent-workspace-linux`. Hermes se configura contra el MCP del Hub; el Hub reenvía cada llamada al binario y, cuando el resultado trae una imagen (p. ej. `workspace_screenshot`), la **entrega al agente y además la publica a los clientes** del chat correspondiente. Ventajas: no depende de interpretar eventos del gateway, y de paso el Hub sabe qué chat usa qué workspace.
Alternativa si el proxy falla: leer la imagen de los eventos `tool.complete` del gateway (no verificado que el payload la incluya).

## 7. Layout

Tomado de la captura del usuario (tres columnas):

- **Barra superior:** título del chat con desplegable, pestañas a la derecha, compartir.
- **Izquierda:** proyectos expandibles con sus chats; fijados arriba; usuario y avisos abajo. El **chat principal** del proyecto va arriba de su lista.
- **Centro:** el hilo. Abajo, el cuadro de entrada con una barra de estado encima (modo, costo, tests, accesos).
- **Derecha, colapsable:** contexto del proyecto (archivos, widgets, tema, memoria, uso de contexto, workspaces).
- **Móvil:** izquierda = cajón lateral; derecha = hoja inferior.

## 8. Servidor `el servidor` — mediciones (solo lectura, 2026-12-04)

| Dato | Valor |
|---|---|
| SO | Debian 13 (trixie), glibc 2.41 (el binario pide ≥ 2.39: ok) |
| CPU / RAM | 4 vCPU AMD EPYC (KVM) · 7,8 GB total · ~7,2 GB disponibles |
| **Swap** | **Ninguno** |
| Disco | 99 GB, 88 GB libres |
| GPU | No (`/dev/dri` no existe) → descarta backends KWin/Hyprland |
| Red | Tailscale instalado y activo; puertos públicos: solo SSH |
| Hermes | Instalado en `/root` (`/root/.hermes`, 3,4 GB); un proceso Python ~355 MB RSS, 4 días activo |
| Usuarios | `root` y `debian` (uid 1000) |
| Node | 22.23 (el Desktop original pide ≥ 26; irrelevante si no se usa) |
| Instalado | Ni Xvfb, Chromium, Openbox ni xdotool |
| apt | Todos los paquetes del backend x11 están disponibles; instalar `xvfb openbox xdotool chromium imagemagick x11-utils xclip bubblewrap` arrastra **191 paquetes** (simulado, no instalado) |

Medición de Chromium (en la máquina local, no en el VPS, como aproximación): Chromium bajo Xvfb, 25 s tras cargar la página, memoria PSS sumada de todos sus procesos:

| Página | Procesos | PSS total |
|---|---|---|
| `about:blank` | 11 | 389 MB |
| Wikipedia (artículo largo) | 11 | 478 MB |
| YouTube (portada) | 12 | 703 MB |

Lectura: un workspace con navegador cuesta entre ~0,4 y ~0,7 GB. Con ~7,2 GB libres, Hermes (~0,4 GB), el Hub y el sistema, caben **4 workspaces con navegador a la vez** con margen; **tope recomendado: 4**. Como el uso real de Chrome será ocasional, alcanza. **Sin swap un pico mata procesos (OOM):** conviene un swapfile (≈4 GB) o zram antes de usarlo. Pendiente de medir en el propio VPS tras instalar.

## 9. Usuarios y permisos

Problema: hoy todo corre como root. Un agente con shell y navegador como root, o con acceso a las claves de otros perfiles, es el principal riesgo del plan.

- **Decisión (2026-12-04): un usuario Unix por perfil, desde el inicio.** Cada perfil (`alice`, `bob`) es una persona distinta, y dos perfiles bajo el mismo usuario no están aislados (un agente con shell lee las claves y archivos del otro). Ningún usuario es root; cada uno tiene `loginctl enable-linger`, home `700`, secretos `600`.
- **Qué corre por usuario:** su propio gateway de Hermes (`HERMES_HOME` propio), su propia instancia del Hub, su `agent-workspace-linux` y sus perfiles de navegador. El control socket de agent-workspace-linux es del mismo uid y "sin protección entre usuarios por diseño": con un usuario por persona eso pasa a ser una ventaja.
- **Instancia del Hub configurable** (puerto, directorio de estado, `HERMES_HOME`, ruta del MCP) con una plantilla `hub@.service`: agregar una persona = crear usuario + activar una instancia.
- **Red:** un solo nodo Tailscale; cada Hub en su propio puerto sobre la IP de Tailscale (p. ej. 7001 y 7002). Cada persona empareja sus dispositivos con **su** Hub; los tokens no sirven en el otro. Tailscale no distingue usuarios Unix, así que la barrera es el token.
- **Memoria:** hay un Hindsight compartido (`127.0.0.1:8888`) que usa el plugin `project-memory`. Los bancos privados `person-<perfil>` deben seguir aislados, y los de proyecto se comparten dentro del proyecto. Con usuarios separados hay que decidir qué usuario corre Hindsight y cómo se comparten las carpetas de proyecto (grupo común con setgid solo en las carpetas compartidas). Queda pendiente (§12).
- **RAM:** dos gateways (~355 MB cada uno) más dos Hubs. El tope de 4 workspaces con navegador se reparte en **2 por usuario**, porque dos Hubs separados no se coordinan entre sí.
- Workspaces: perfil de navegador propio por workspace; lista de apps permitidas (`--permissions`) como único límite duro de `agent-workspace-linux`.
- Red: el Hub escucha solo en la IP de Tailscale; nada expuesto a internet en la versión 1.

### Migración fuera de root (documentada, NO ejecutada)

1. `hermes backup -o /ruta/segura/backup.zip` como root (el zip contiene claves y logins: permisos `600`, borrarlo al terminar).
2. Crear un usuario por persona (p. ej. `alice`, `bob`), activar linger en cada uno.
3. Instalar Hermes en cada usuario (instalador oficial).
4. Importar el perfil que corresponde a cada usuario (el backup trae todos los perfiles: restaurar solo el suyo en cada uno, sin copiar los del otro); revisar las opciones de `import` en un ensayo antes (la doc solo muestra `--keep-host`, pensado para agentes cloud).
5. Verificar sesiones, perfiles, memoria (plugin `project-memory`, Hindsight), cron y bots de mensajería. Los tokens de bots solo pueden usarse en un Hermes a la vez: parar el de root antes de arrancar el nuevo.
6. Recién con todo verificado y con confirmación explícita, retirar `/root/.hermes`.

## 10. Fases

0. **Spike (1 semana):** Hub mínimo con `attach` al gateway y reenvío por WebSocket; cliente web Svelte con chat y markdown en streaming abierto desde el celular; medir latencia y reconexión con replay. En el VPS, tras la migración: instalar `agent-workspace-linux`, `doctor`, dos workspaces x11, capturas por el proxy MCP y mostrarlas en el cliente.
1. Hub: emparejamiento, proyectos, tema por proyecto, setup de proyecto, aprobaciones.
2. Widgets paramétricos.
3. Chat principal del proyecto.
4. Dashboard y menús de la app.
5. Pantalla de workspace por chat (capturas en vivo) y gestor de workspaces.
6. Pizarra.
7. Envoltorios Tauri (escritorio, luego móvil).
8. Chats custom.

## 11. Riesgos

- Gateway de Hermes cambia rápido: fijar versión y generar tipos desde su OpenRPC.
- `agent-workspace-linux` es pre-1.0: fijar versión y aislarlo detrás del gestor del Hub.
- Seguridad: es acceso remoto a un agente que ejecuta comandos; solo red privada, token por dispositivo, usuario sin privilegios.
- RAM sin swap en `el servidor`.
- Notificaciones push con la app cerrada en móvil: fuera de la versión 1.
- WebKitGTK con NVIDIA en el escritorio local (solo afecta al shell Tauri; la web no).

## 12. Sin verificar

- Que el MCP de `agent-workspace-linux` sirva a varias sesiones de Hermes a la vez y cómo se elige el workspace por id.
- Que el resultado de una herramienta MCP con imagen llegue al modelo como imagen en Hermes.
- Cómo pasa el Hub el contexto del chat a sus herramientas MCP (propuesta: parámetro `chat_id`).
- Que `hermes gateway attach` funcione desde un servicio systemd de usuario sin sesión gráfica.
- Rendimiento del SVG de la pizarra en celular.
- Opciones reales de `hermes import` para una migración entre usuarios, y si permite restaurar un solo perfil del zip.
- Cómo queda `project-memory`/Hindsight con un usuario por persona: qué usuario corre Hindsight y cómo se comparten las carpetas de proyecto sin abrir los privados.
- Comportamiento de `hermes gateway` cuando hay varios usuarios en el mismo host (puertos, lock files, `gateway.sock` por `HERMES_HOME`).
- Que el asistente privado de una persona pueda recibir una petición del Hub (`chats.ask_private`) y devolver solo el extracto, sin que el crudo pase por la sesión compartida.
- Cómo renombrar los bancos `person-<perfil>` a `person-<usuario>` en `project-memory` sin perder datos.

## 13. Chats compartidos entre usuarios (propuesta, sin implementar)

Pedido: los chats de un proyecto pueden ser compartidos por varias personas; el **chat principal** de cada proyecto y los que una persona habilite deben ser accesibles por otros.

### Lo que Hermes ya trae y lo que no

- Hermes es **de un solo operador por diseño**: `SECURITY.md` define el "trust envelope" como todo lo que alcanza la cuenta de usuario del operador. No hay concepto de varias personas dentro de una misma sesión.
- Las **salas de grupo** de Bot Mode (`groups.*`) son de 2 a 6 *bots* y **una sola persona humana** ("You"; el actor lo fija el servidor). No sirven para varias personas.
- Los **proyectos** de Hermes son por perfil (`projects.db` de cada perfil). Lo que sí comparte un proyecto entre perfiles es el marcador en la carpeta que ya usa tu plugin `project-memory`. Ese marcador es la base natural de la identidad de un proyecto compartido.
- Conclusión: la capa de varias personas **la construye el Hub**; no hay una función de Hermes que reutilizar.

### Diseño

1. **Dónde viven los chats compartidos:** en una instancia propia, la **instancia común** (`commons`): un usuario Unix más, con su gateway y su Hub. Corre con *sus* claves y *su* HOME, nunca con los de una persona, así un chat compartido no puede leer los datos privados de nadie. La carpeta del proyecto compartido queda con un grupo común (setgid) al que pertenecen `commons` y los miembros.
2. **Dos conexiones, una interfaz:** el cliente se conecta al Hub de la persona (chats privados) y al Hub común (chats compartidos), y los muestra en un mismo árbol de proyectos. Cada persona tiene una identidad en el Hub común (usuarios y roles; tokens por dispositivo).
3. **Visibilidad por chat:** `privado` (solo su dueño) o `proyecto` (miembros del proyecto). El chat principal de cada proyecto nace en `proyecto`; cualquier miembro con rol `colaborador` o superior puede habilitar otros.
4. **Roles por proyecto:** `lector` (solo ve), `colaborador` (escribe), `admin` (aprueba acciones, cambia visibilidad, invita).
5. **Varias personas en un mismo hilo:**
   - El Hub antepone el nombre del autor a cada mensaje que entra al agente (`[Ana]: …`) y lo guarda como atributo del mensaje para la interfaz.
   - Un solo turno a la vez: los mensajes que llegan durante un turno se encolan (`queued`/`session.steer` ya existen) y la interfaz muestra "el agente está trabajando para Ana".
   - Aprobaciones de herramientas (decidido): las responde un `admin` (Hermes ya limita quién puede responder una aprobación). **Excepción: si el chat está en modo automático (sin permisos), no se pide aprobación a nadie.** **Decidido: solo un `admin` puede poner un chat compartido en modo automático.**
6. **Chat principal y privacidad (decidido 2026-12-04):**
   - Accede sin pedir nada a los archivos del proyecto y a **todos los chats públicos** (`proyecto`), y puede escribirles.
   - Un chat `privado` solo puede consultarlo **el de la persona que le mandó el prompt** en ese turno, y **tiene que pedirle permiso** (tarjeta de confirmación). Nunca los privados de otro miembro.
   - **Solo se guarda lo que el agente extrajo** de ese chat; la conversación privada no se copia a ningún almacén compartido.
   - Problema técnico: todo resultado de herramienta queda en el historial de la sesión, y la sesión del principal es compartida. Si el principal leyera el chat privado directamente, el contenido quedaría visible para todos los miembros. Por eso la lectura **no la hace el principal**: el Hub le pide al **asistente privado de esa persona** que extraiga lo pedido (`chats.ask_private(chat_id, pregunta)`) y al principal solo vuelve el extracto. El contenido crudo nunca entra al hilo compartido.
   - Quién es "la persona que pidió": el autor del mensaje que inició el turno (el Hub ya sabe el autor de cada mensaje). Si un turno junta mensajes de varias personas, vale solo el del mensaje que lo inició.
   - Riesgo de que un chat público induzca a pedir un privado: **aceptado por el usuario** (es un chat dentro de un proyecto y la persona da el permiso). La tarjeta de permiso se mantiene igual.
   - Cada persona además tiene su asistente privado.
7. **Riesgo a tener claro:** cualquiera con rol `colaborador` hace que el agente común ejecute cosas en la carpeta del proyecto. Por eso `colaborador` equivale a confianza para tocar esa carpeta.

### Decisiones abiertas

- ~~"Accesible por cualquiera"~~ **Decidido (2026-12-04): solo miembros del proyecto.** Se elimina el nivel `todos`; la visibilidad queda en `privado` y `proyecto`. Acceso = ser miembro del proyecto, con su rol.
- ~~¿El principal respeta los chats privados?~~ **Decidido:** ver punto 6.
- ~~¿Quién aprueba acciones en un chat compartido?~~ **Decidido: un `admin`.**
- Qué pasa si no hay ningún `admin` conectado: la acción queda pendiente y visible hasta que alguien con ese rol la resuelva (propuesta; sin tiempo límite que apruebe solo).

## 14. Referencia: Bot Mode de Hermes

Leído de `website/docs/user-guide/bot-mode.md` y `apps/desktop/docs/canonical-groups.md`.

- **Un Bot es un perfil** (config, memoria, habilidades, credenciales e historial aislados) presentado con nombre, título, avatar, modelo propio, `SOUL.md` y voz propia. No hay primitivo nuevo; `hermes -p <bot> chat` abre el mismo agente.
- **Qué lo diferencia de un chat normal:**
  - Tiene **un Bot Chat permanente** (conversación canónica fijada). `/new` y `/reset` se convierten en `/compact`: contexto nuevo, misma conversación. Solo archivarlo manualmente lo retira; la limpieza automática nunca lo toca. Un chat normal se bifurca y archiva libremente.
  - Solo el Bot Chat recibe la herramienta `message_agent` y el protocolo de mensajería entre bots en su prompt (`agent.bot_mode_protocol`).
  - **Rutinas**: trabajos cron con nombre `[bot:<nombre>]` cuyos resultados caen en el chat del Bot.
  - **Mensajería entre bots**: `@menciones`, `message_agent(target, message)`, otras máquinas por `bot_relay.*`; protección contra bucles (`gateway.bot_loop_guard`: 4 saltos, respuestas entre bots sin respuesta esperada); tokens de silencio para no responder.
  - **Grupos**: salas de 2 a 6 bots cuyo registro y turnos son del gateway (siguen funcionando con la app cerrada), con `@all`/`@everyone`, órdenes de parar, aprobaciones como tarjetas, adjuntos y bots de otros gateways.
- **No es lo mismo que** un bot de mensajería (cuenta de Telegram/Discord/Slack conectada al gateway) ni que un subagente (`delegate_task`, conversación nueva para una tarea).
- **Para este diseño:**
  - El **chat principal de cada proyecto** es el equivalente natural del Bot Chat: conversación permanente (`/new` → `/compact`) con herramientas para escribir a otros chats. Se puede hacer con nuestro propio servidor MCP, sin crear un perfil por proyecto.
  - En este servidor **un perfil es una persona**, así que los "bots especialistas" serían perfiles adicionales dentro del usuario de cada persona, sin tocar el esquema de un usuario Unix por persona.
  - El protocolo de mensajería y la protección contra bucles de Hermes sirven de modelo para `chats.send` del Hub.

## 15. Vocabulario: persona, perfil, agente, bot

Bot Mode de Hermes dice "un Bot es un perfil". Este diseño dice "una persona es un usuario Unix". No chocan si se separan los niveles, pero hay que fijar los términos:

| Término | Qué es aquí | Dónde vive |
|---|---|---|
| **Persona** | Un humano. | Un usuario Unix con su propio `~/.hermes`. |
| **Perfil** | Una identidad de agente aislada (config, memoria, claves, historial). Es el concepto de Hermes. | `~/.hermes/profiles/<nombre>` dentro del usuario de la persona. |
| **Agente** | Un perfil usado como asistente. El **asistente privado** de cada persona es su perfil principal (`default`). | Igual. |
| **Bot** | Un agente extra de una persona con nombre, rol y chat permanente (lo que Hermes llama Bot Mode). **No está en la versión 1.** | Perfiles adicionales de esa persona. |
| **Agente común** | El agente de la instancia `commons`, dueño de los chats compartidos. | Usuario Unix `commons`. |

Consecuencias:

- Los perfiles `alice` y `bob` de hoy **dejan de ser "la persona"** y pasan a ser el perfil principal dentro del `~/.hermes` de cada usuario Unix. Es lo que la migración (§9) ya hace.
- **Choque real: `project-memory`.** El plugin nombra los bancos privados `person-<perfil>`. Si una persona tuviera varios perfiles (bots), su memoria se partiría. Propuesta: el banco privado se llama por **persona** (`person-<usuario Unix>`) y todos sus perfiles lo comparten; las notas propias de un bot irían a un banco aparte. Requiere tocar el plugin.
- La interfaz usa **"agente"** para lo que está dentro de una persona y reserva **"Bot"** por si más adelante se quieren especialistas con chat permanente. El chat principal de un proyecto **no es un Bot** (§14).
- Si algún día se activan los bots, no cambia el aislamiento entre personas: viven dentro del usuario de cada una.

## 16. A CORREGIR: choque entre `project-memory` y el esquema de usuarios/bots

Registrado el 2026-12-04. El plugin (`project_memory/`) asume **perfil = persona**. Con un usuario Unix por persona y, más adelante, varios perfiles (bots) por persona, falla en tres puntos:

1. **Banco privado por perfil.** `private_target(home, profile)` (`project_memory/core.py:211`) toma `bank_id_template` de `$HERMES_HOME/hindsight/config.json` y reemplaza `{profile}`; hoy da `person-<perfil>`. Corrección: banco privado **por persona** (un nombre fijo por usuario Unix, p. ej. `person-<usuario>`), compartido por todos sus perfiles; el banco propio de un bot, aparte. Cambia la plantilla que escribe `setup-profiles.sh` y la sustitución de `{profile}`. Migrar los bancos existentes (`person-alice`, `person-bob`) sin perder datos.
2. **Identidad de administrador por nombre de perfil.** `is_admin` compara `self.profile in c["admin_profiles"]` (`project_memory/__init__.py`). Con varios perfiles por persona hay que identificar por persona (usuario Unix) o por perfil principal.
3. **Cola de propuestas compartida.** `Queue(c["queue_path"])` es un SQLite compartido entre perfiles; con usuarios Unix distintos necesita ruta común con permisos de grupo, y definir qué usuario corre el servidor Hindsight. Conecta con el pendiente de §12.

Nada de esto se toca todavía: solo documentación.

## 17. Cómo implementar bots

Hechos leídos del código de Hermes:

- El **servidor** decide qué es un Bot Chat por el **título exacto** de la sesión: `BOT_CHAT_TITLE = "Bot Chat"` (`tools/bot_mode_probe.py`). Solo esa sesión recibe la sección "Messaging other agents" del prompt, la herramienta `message_agent` y el manejo de tokens de silencio (`tui_gateway/prompt_turn.py`).
- Un perfil cuenta como Bot "gestionado" si tiene `ui_meta['hermes-bots']` en su `profile.yaml`. Se escribe con `profiles.configure` (campo `ui_meta`, con control de revisión por clave).
- Mensajes entre bots: `message_agent` y los métodos `bot_relay.*` (entre máquinas).
- Rutinas: trabajos cron con nombre `[bot:<nombre>]`.
- La lógica de pantalla (lista, avatares, `/new` → `/compact`) vive en el plugin del Desktop (`apps/desktop/src/plugins/hermes-bots/`), no en el gateway. Hay que reimplementarla en nuestro cliente.

Plan, usando solo métodos que ya existen (no hay que modificar Hermes):

1. **Crear un bot:** `profiles.create` (clonar, modelo propio, `SOUL.md`, habilidades, herramientas, servidores MCP) dentro del `~/.hermes` de la persona; luego `profiles.configure` con `ui_meta['hermes-bots']` (título, avatar, sección). Guardar los datos de presentación ahí, y no solo en el Hub, mantiene compatible al Desktop original instalado en paralelo.
2. **Chat permanente:** el Hub crea con `session.create(profile=<bot>, title="Bot Chat")` y guarda su id. Nuestro cliente convierte `/new` y `/reset` en `/compact` en ese chat y no lo archiva solo.
3. **Mensajería entre bots de una persona:** ya la da `message_agent`; el Hub solo la muestra en el hilo con la atribución.
4. **Rutinas:** métodos de cron de Hermes con el prefijo `[bot:<nombre>]`.
5. **Bots compartidos de un proyecto:** un bot que vive en la instancia común (`commons`) y se puede `@mencionar` desde los chats compartidos. Es distinto de los bots privados de cada persona. Las menciones entre instancias distintas irían por `bot_relay.*`; **queda fuera de la primera entrega**.
6. **Grupos de bots de Hermes (`groups.*`):** no se usan; son de bots con una persona, y nuestros chats compartidos son de varias personas (§13).

Sin verificar: el formato exacto de `ui_meta['hermes-bots']` (hay que leerlo en `data.ts` y `canonical-chat.ts` del plugin) y que el servidor acepte `session.create` con ese título desde un cliente de terceros.

Fase sugerida: después del chat principal y antes de la pizarra.

## 18. WhatsApp: un agente en un grupo (`@bob`)

Hechos leídos de `website/docs/user-guide/messaging/whatsapp.md` y `sessions.md`:

- **Sí se puede**, pero solo con el puente **Baileys** (emula WhatsApp Web, no es la API oficial). La API oficial en la nube (`whatsapp-cloud`) soporta solo mensajes directos en la versión actual de Hermes.
- Los grupos se habilitan con `whatsapp.group_policy: allowlist` y la lista de grupos en `group_allow_from` (JID del grupo, tipo `120363…@g.us`). Por defecto no entra nada de los grupos.
- **Responder solo cuando lo llaman:** `require_mention: true` (responde a @menciones, respuestas al bot y `/comandos`). Con `mention_patterns` se pueden agregar palabras de activación por expresión regular, por ejemplo `\bbob\b`, así que escribir "@bob" o "bob, …" como texto también lo activa.
- El bot es **una cuenta de WhatsApp** vinculada por QR. Una @mención real etiqueta ese número; el nombre "bob" sale del nombre de esa cuenta o de la palabra de activación. Recomendado un número dedicado: el puente no es oficial y el número se puede bloquear.
- **Contexto del grupo:** por defecto `group_sessions_per_user: true` (cada participante tiene su propia conversación con el agente, sin ver las de los demás). Para consultas del grupo sobre el mismo tema (como un reglamento) conviene `group_sessions_per_user: false`: una sola conversación compartida del grupo.
- **Seguridad:** todos los participantes admitidos pueden pedirle cosas al agente. Para un bot de consultas, dedicar un perfil `bob` con herramientas limitadas (sin terminal ni escritura), con el reglamento como archivo o memoria del perfil, y comandos de administración restringidos con `group_allow_admin_from`.
- **Encaje con este diseño:** `bob` es un perfil (un bot) de la persona o de la instancia común, y su gateway de WhatsApp corre bajo ese usuario Unix. No pasa por el Hub, salvo para verlo en la interfaz.
