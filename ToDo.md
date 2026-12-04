# ToDo — Hermes Agora v0.1

Estado actual: [docs/hermes-desktop/ESTADO.md](docs/hermes-desktop/ESTADO.md) · Plan: [docs/hermes-desktop/PLAN.md](docs/hermes-desktop/PLAN.md)

## Pruebas en vivo pendientes
- [ ] Probar el replay con un corte a mitad de turno (`session.events.since`).
- [ ] Probar en un celular real.
- [ ] Ver en pantalla: modo claro, tarjeta de aprobación, herramientas, línea de razonamiento, cursor de streaming.
- [ ] Probar en vivo: tarjetas clarify/secret, barra de estado, handshake `client.capabilities`.
- [ ] Fase 4: probar en pantalla los menús (en particular que `cron.manage` acepte el id en `name`) y el tipo `dashboard`; menú de configuración con escritura.
- [ ] Fase 5: reiniciar el gateway de Hermes y probar con un agente real; el tope de 2 y el evento a la web en pantalla quedan sin probar.
- [ ] Fase 8: probar en pantalla los modos `main` y `button` y los nodos `tabs`/`table`/`widget`.
- [ ] Bot de proyecto leyendo `project-<slug>` y la UI de bots en navegador.

## Plugin `project-memory`
- [ ] Migrar los bancos `person-gael` / `person-amigo` al nombre por persona sin perder datos (script listo en `project_memory/scripts/migrate_private_banks.py`, falta correrlo con `--apply`).
- [ ] Decidir qué usuario corre Hindsight (ruta común de la cola: `PROJECT_MEMORY_QUEUE_PATH` + grupo/setgid documentados en el README del plugin).

## Servidor `vps-1`
- [ ] Swapfile (~4 GB) o zram.
- [ ] Migrar Hermes fuera de root (ensayo de `hermes import`, un perfil por usuario).
- [ ] Usuarios Unix `gael` y `amigo` con linger, home 700.
- [ ] Hub escuchando solo en la IP de Tailscale, un puerto por persona.
- [ ] Verificar `hermes gateway attach` desde systemd de usuario y varios gateways en el mismo host.

## Mejoras y fases siguientes
- [x] Tema y widgets en `<proyecto>/.hermes-ui/` + índice SQLite (`rusqlite`), con migración. Sin probar en vivo: depende de que la web mande `cwd` en `chat.create` (o llamar `hub.project.register`); sin registro sigue en `$HUB_STATE`.
- [x] Respuesta parcial tras refrescar: se reaplican los eventos posteriores al último `message.complete`. Falta probar con un corte real (posible duplicado si el historial ya trae el texto en curso).
- [ ] Seguridad de widgets. Corrección: la nota vieja era falsa; solo los builtin corren nativos, el resto va en iframe sandbox sin `same-origin`, CSP sin red y permisos aprobados por widget (ya hecho; la aprobación ahora incluye hash de la plantilla). Falta: firmar widgets, que el Hub no deje al widget declarar sus propios permisos, restringir qué herramientas puede llamar `hermes.mcp`, guardar la aprobación en el Hub en vez de localStorage.
- [x] `hermes.system.*` (Tauri): leer/escribir archivo, abrir, notificar, portapapeles; deny por defecto con diálogo nativo en cada llamada. Sin probar en la app real. Falta: computer use; verificar que Tauri permita invocar desde la página remota (quizá capability con `remote.urls`); `fsRead/fsWrite` sin restricción de rutas (solo la confirmación); `open` en Windows sin probar.
- [x] API de widgets: vista, herramientas MCP y datos propios (`hermes.view/mcp/store`) ya existían.
- [ ] Instrucciones de widgets bien implementadas. Hoy hay un parche: un párrafo agregado a `~/.hermes/SOUL.md` (respaldo en `SOUL.md.bak-hub`), global y que también afecta a Hermes Desktop. Opciones: contexto que el Hub antepone por sesión, o un skill/plugin de Hermes.
- [x] **Fase 6 — Pizarra**: SVG propia montada (botón «Pizarra» en el panel derecho), guardada por proyecto en el Hub (`hub.wb.get/set`), el agente dibuja con las tools MCP `wb_add_shape/add_text/get/clear` y se recarga con `hub.wb.changed`; deshacer/rehacer, redimensionar, editar texto (doble clic). Sin probar en pantalla. Pendiente: medir con «bench 500/2000» en celular real; `wb.add_latex` y rotación/selección múltiple no hechos.
- [ ] Fase 7: falta el móvil (Android: NDK, `cmdline-tools`, targets de Rust, `cargo tauri android init`).
- [x] **Chats compartidos**: roles, consentimiento y `chats_ask_private*` en `hub/src/commons.rs`; el actor ahora es el dispositivo del token (en MCP, solo `hermes-agent` puede actuar con `user`; `mcp.call` de widgets no tiene identidad y se rechaza). Entrega mediada por el dueño: tarjeta «Peticiones compartidas» (permitir/negar y escribir el extracto a mano), sin puente entre Hubs. Sin probar con dos Hubs/personas reales: crear un dispositivo por persona en el Hub `commons` (`hub pair <persona>`) y uno `hermes-agent`; el primer `commons.member.set` queda admin.
- [ ] **WhatsApp `@bob`** (puente Baileys, perfil con herramientas limitadas).

## Sin verificar (del plan §12)
- [ ] El MCP de `agent-workspace-linux` con varias sesiones a la vez.
- [ ] Que una imagen devuelta por MCP llegue al modelo como imagen.
- [ ] Opciones reales de `hermes import` entre usuarios.

## Release v0.1
- [ ] Ejecutar `scripts/release.sh` de punta a punta y probar la autoactualización real (escritorio y Android) subiendo 0.1.1.
- [ ] Capturas del README: chat, pizarra, widgets (hoy solo 2).
