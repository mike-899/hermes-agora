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
