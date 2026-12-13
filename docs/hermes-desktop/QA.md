# QA de punta a punta (2026-12-10)

Cinco pruebas en Docker, cada una con su contenedor, turnos con `claude-haiku-5-5` (salvo 8 turnos de la prueba 5 que usaron sonnet por el bug M1). El disco del host se llenó a mitad: las pruebas 1 y 4 quedaron incompletas y Hindsight no llegó a instalarse en ninguna (se usó un stub).

## Notas (1-10)

| Área | Funcionalidad | Estética | Practicidad / uso | Robustez | Otras |
|---|---|---|---|---|---|
| 1 · Instalación Debian 13 (parcial) | 5 | – | 4 | 4 | Mensajes 5 |
| 2 · Ubuntu 24.04 y Arch | 6 | – | 7 | 5 | Portabilidad 4, TUI 7 |
| 3 · Chat (5 tamaños, chromium/webkit, claro/oscuro) | 7 | 7 | 6 | 6 | Responsive 5, Rendimiento 8 |
| 4 · Funciones de producto | bloqueada | | | | |
| 5 · Estética, UX y accesibilidad | – | 6 | Primer uso 4 | – | Consistencia 5, Responsive 6, Accesibilidad 6, Textos 5 |

**Promedio aproximado: 5,7.** Lo que mejor anda: el chat (streaming, replay sin duplicar, carga <250 ms, primer token 2-7 s, 0 errores de consola). Lo más flojo: primer uso, instalador fuera de Debian y paneles secundarios.

## Bugs, por gravedad

### Alta
- **I1** `installer/run.sh:63`: `$ID_LIKE` con `set -u`; en Arch cae a apt y falla en «Instalando Claude Code». Arreglo: `${ID:-} ${ID_LIKE:-}` (verificado: Arch pasa completo).
- **I2** Reinstalar sobre una instalación activa falla en la purga (`run.sh:44-58`, «Directory not empty»): hay que parar servicios antes de borrar.
- **U1** Panel Menús (Cron/Plugins/Configuración) roto en todos los tamaños: aplasta el chat a 280 px en 1440 y sale sin estilo en 375 (`web/src/routes/+page.svelte` ~475).
- **U2** Token inválido: app vacía con «reconectando…» eterno, sin error ni salida (`web/src/lib/hub.svelte.ts`).
- **M1** El modelo mostrado/usado es sonnet aunque la config dice haiku; cambiarlo al crear el chat da `stale_generation`.
- **S1** Un `rm -rf` corrió sin tarjeta de aprobación (prueba 3). Revisar si es el modo de permisos por defecto de la instalación.

### Media
- **I3** Hindsight baja torch con CUDA (varios GB) sin GPU ni chequeo de espacio; usar torch CPU y un preflight de disco. `inst_hindsight` no es idempotente si falla a mitad.
- **I4** Sin preflight de puertos ni validación de nombres de persona (root, repetidos, existentes); con 7001 ocupado, verify puede dar 200 contra otro servidor.
- **I5** Debian 13: `apt install nodejs npm` trae Node 20 (+~600 paquetes) y Claude Code pide ≥22; usar `--no-install-recommends` y Node 22. ~760 MB de caché uv por persona.
- **C1** Tablet 768: el panel Contexto abre por defecto y deja el chat en ~236 px.
- **C2** 360 px: mensaje con imagen recién enviado desborda 35 px (`.att-img`).
- **C3** F5 pierde el chat y el proyecto abiertos.
- **C4** Pizarras, dashboards y setups no aparecen en la lista de chats: no se pueden reabrir.
- **P1** `agora project add-member` solo edita el marcador: con homes 700 la otra persona no puede leer la carpeta del proyecto. `hub.project.mark` devuelve `created:false` en silencio.
- **U3** Primer uso: cae en un chat de setup con jerga («hub pair», «Hub», «Hermes»); textos con «id del perfil» y botones «Bench» visibles.

### Baja
- «Parar» tarda 5-8 s; la UI no detecta un corte de red de 10 s; el esfuerzo no persiste; borrar chat inalcanzable en 1280.
- Accesibilidad: sin foco inicial ni trampa de foco en diálogos, textarea sin foco visible, objetivos táctiles de 22-32 px.
- `agora status` marca el Hub caído sin `XDG_RUNTIME_DIR` (`su -` en Arch).
- Landing `docs/index.html` dice v0.1.2.
- Entorno de pruebas: `hub@.service` en contenedor necesita capabilities; el Hub compilado en el host (glibc nueva) no corre en Debian 12: compilar releases en un contenedor con glibc vieja.

## Sin probar
Memoria y aislamiento entre personas, bots, pizarra con agente, widgets y su allowlist, estilo por proyecto, commons, `agora user add/remove` real, Hindsight real, shell de escritorio, Android y Firefox. Hay que repetir las pruebas 1 y 4 con ≥20 GB libres y sin correr en paralelo las instalaciones de Hindsight.

## Arreglos (2026-12-10, sin versionar)

| Bug | Estado |
|---|---|
| I1 Arch / `ID_LIKE` | Arreglado y **probado en Docker (Arch)**: base + rest, Hindsight, verify, emparejado y turno con haiku |
| I2 Reinstalar encima | Arreglado (para `hub@*`, gateway, `terminate-user`, borra también `~/.pg0`); **probado en Arch** |
| I3 Hindsight CUDA / disco | torch CPU salvo `nvidia-smi` (venv 2,3 GB), marca `.ok` para reintentos, preflight de 6 GB; **probado en Arch** |
| I4 Puertos, nombres, verify | Preflight de puertos y nombres; verify compara el `index.html` servido por sha256. Verify probado en Arch; el preflight de puertos ocupados, sin probar |
| I5 Node | Node 22 si falta o es viejo (NodeSource en Debian/Ubuntu, pacman en Arch). Rama NodeSource **sin probar** |
| `agora status` sin `XDG_RUNTIME_DIR` | Arreglado, sin probar |
| U1 Menús | Modal propio (como BotForm). Sin verificar en pantalla |
| U2 Token inválido | Pantalla de acceso con error; heurística (WS no abre pero `HEAD /` responde). Sin probar con Hub real |
| U3 Textos y primer uso | Sin jerga; «Bench» solo en dev; bienvenida con «Crear mi primer proyecto» |
| M1 Modelo / `stale_generation` | Causa en la web (sonnet fijo en `startSetup`); ahora usa `models.pick`; `mutate` reintenta con la generación refrescada |
| S1 `rm -rf` sin aprobación | No es de Agora: el Hub no fuerza modo; Hermes pide aprobación por defecto salvo `/yolo`, `approvals.mode: off` o backend Docker. Probablemente la ruta no era «peligrosa». Confirmar con haiku |
| C1-C4 | Contexto como hoja bajo 1024 px; `.att-img` a 100 %; último proyecto/chat en `localStorage`; pizarras/dashboards/setups en la lista |
| P1 marcador existente | `hub.project.mark` devuelve admin y miembros; la web lo muestra |
| Menores web | Heartbeat `hub.ping` (12 s / 25 s), «Deteniendo…», esfuerzo por chat, borrar chat alcanzable, trampa de foco (`lib/ui/focus.ts`), foco visible, objetivos táctiles de 40 px, landing en v0.2.0-rc1 |
| Release glibc | `release.sh` compila el Hub en `rust:1-bookworm`; el binario corre en Debian 12 |
| `hub@.service` en contenedor | Sin cambiar las directivas; comentario con el drop-in para contenedores. Sin probar |

Tests: Hub 26, web 34, plugin 17 (+1 saltado), shell `rutas_sensibles`. **Falta**: repetir las pruebas 3, 4 y 5 en pantalla con un Hub real para verificar los arreglos de la web, y las pruebas 1 y 4 completas.

## Re-prueba sobre v0.2.0-rc2 publicada (2026-12-10)

Hub del release real (`HERMES_RELEASE=v0.2.0-rc2`), instalador de `main`, Docker, turnos con `claude-haiku-5-5`.

| Área | Antes | rc2 |
|---|---|---|
| Web: Funcionalidad / Estética / Responsive / Accesibilidad / Primer uso | 7 / 7 / 5 / 6 / 4 | 8 / 8 / 7 / 8 / 7 |
| Instalador: Funcionalidad / Robustez / Practicidad | 5-6 / 4-5 / 4-7 | 6 / 7 / 6 (parcial, ver abajo) |

**Verificado OK**: U1, U2, U3, M1 (haiku en UI y gateway), C1, C3 (también a mitad de turno), C4, P1, corte de red (detecta a ~27 s y reconecta), «Deteniendo…» inmediato, esfuerzo por chat, borrar chat, trampa y foco visible; Node 20 → 22 en Debian, puerto ocupado, nombres inválidos, Hindsight en CPU, verify contra el release real, turno con haiku por WS, `agora status` con `su -`, miembros (admin vs no admin), `agora user add/remove`, reinstalar encima con todo corriendo. `hub@.service` arrancó sin drop-in en Debian 13 (en Debian 12 dio 218/CAPABILITIES).

**Arreglado después de rc2** (en `main`, sin release): el anfitrión no puede ser `root`; `agora user add` asignaba siempre el puerto 7003 (`free_port`).

**Sigue fallando o nuevo**:
- C2 (media): a 360 px la burbuja con imagen mide 427 px; falta `min-width: 0` en el contenedor de mensajes (`+page.svelte`).
- Cambiar modelo y esfuerzo seguido al crear el chat da `revision_conflict` crudo (media).
- Editor de imagen: el campo Texto no recibe foco tras el clic en el lienzo (media).
- Home y pizarra siguen usando `prompt()`, bloqueado en el shell (media).
- Menores: Menús sin fondo ni título; textos en inglés en Plugins; un chat nuevo no aparece en la lista hasta recargar; «Tipos de chat» de 30 px; la bienvenida sigue con proyectos existentes; `agora project <slug>` no resuelve un proyecto sin chats ni para un miembro.

**Sin probar todavía**: memoria y aislamiento entre personas (Hindsight no arrancó en el contenedor de la web), bots, widgets, commons, S1 con haiku, Firefox, shell de escritorio y Android, Ubuntu en rc2.

## QA de funciones (2026-12-11, commit 631ab6a)

Instalación completa en Debian 13 (anfitrión, bob, commons; Hindsight arrancó de verdad). **La credencial de Claude copiada a los contenedores quedó vencida**: no se pudieron probar turnos con modelo. Para repetir, usar un token propio (`claude setup-token`), nunca copiar `~/.claude/.credentials.json`.

Notas (cobertura parcial): Funcionalidad 5, Seguridad/aislamiento 5, Coherencia del modelo 6, Practicidad 5.

**OK**: aislamiento de archivos (homes 700), propuestas a la cola con revisión solo del admin, widgets (aprobación en el Hub, herramienta no declarada rechazada, persistencia, reaprobación al editar), `wb_*`, `project_set_style`, roles y consentimiento de commons.

**Bugs**:
- **Alta (seguridad)**: Hindsight no tiene autenticación: bob creó y consultó el banco `person-<anfitrión>`. La memoria privada no está aislada entre personas. **Arreglado** (clave por persona y validación por banco; ver ESTADO, «Aislamiento de memoria en Hindsight»).
- **Alta**: `agora project add-member` solo edita el marcador; con homes 700 el miembro no ve la carpeta y su asistente sigue bloqueado; `agora project list` vacío, `add-member <slug>` no resuelve. Depende del diseño de Invitación.
- **Media**: no hay forma de borrar un bot; la primera creación falló al activar el plugin (`AdmissionRefused`).
- **Media**: el preflight de 6 GB no cuenta ~1 GB de dependencias del plugin por persona.
- **Baja**: `bot.list` sin modelo; `chats_list` no acepta el slug.

**S1 resuelto**: `approvals.mode` por defecto de Hermes es `smart` (un revisor automático decide), por eso el `rm -rf` de una ruta temporal pasó sin tarjeta. Se puede poner `manual` desde Configuración → Comportamiento.
