# Fase 8 — Tipos de chat custom (base de Dashboard y Pizarra)

Idea: un **tipo de chat** describe una **vista** (qué se dibuja) + instrucciones para el agente. Cada chat de ese tipo tiene una **instancia de vista** con su propio **estado** (JSON) que el agente modifica por MCP y la interfaz dibuja en vivo. Dashboard (Fase 4) y Pizarra (Fase 6) son tipos de chat construidos sobre esto, no código aparte.

## Piezas

| Pieza | Dónde | Qué es |
|---|---|---|
| Tipo de chat | `$HUB_STATE/chattypes/<proyecto\|_global>/<id>.json` | `{id, name, description, prompt, chat, layout, initial_state}` |
| Vista (instancia) | `$HUB_STATE/views/<view_id>.json` | `{view_id, type, project, session_id, layout?, state}` |
| Componentes | `web/src/lib/view/` | Nodos declarativos que la UI sabe dibujar |

- `chat`: dónde va la conversación: `"main"` (como un chat normal, la vista arriba), `"dock"` (chat plegable abajo a la izquierda, la vista ocupa todo — dashboard), `"button"` (la conversación detrás de un botón; arriba del prompt se muestra la última respuesta corta — pizarra).
- `layout`: árbol de nodos. La instancia puede sobreescribirlo (`view_set_layout`): el agente puede rediseñar su propia vista.

## Nodos de layout

Cualquier valor de texto que empiece con `$state.` se reemplaza por ese camino del estado (`$state.kpis.0.value`).

| Nodo | Props |
|---|---|
| `stack` | `children`, `gap`, `direction: "row"\|"column"` |
| `grid` | `children`, `columns` (número o mínimo en px: `"240px"`) |
| `tabs` | `tabs: [{label, children}]` |
| `widget` | `widget` (id), `params` (con bindings) |
| `each` | `items` (`$state.x`), `node` (plantilla; dentro, `$item.campo`) |
| `markdown` | `text` |
| `heading` | `text`, `level` |
| `stat` | `label`, `value`, `hint` (tarjeta de KPI) |
| `list` | `items`, `text` opcional (con `$item.`) |
| `table` | `rows` (lista de objetos), `columns` opcional |
| `canvas` | Fase 6 (`elements`, subconjunto de Excalidraw) |

## Cómo sabe el agente en qué chat está

Hermes no le pasa la sesión al servidor MCP. **Verificado:** el socket del gateway que usa el Hub (`hermes-gateway-v1`, contrato canónico) **rechaza `messages` en `session.create`** (`4001 invalid_params`), así que no hay mensajes semilla ocultos. En su lugar, el Hub antepone el contexto (`view_id`, proyecto, tipo, herramientas y el `prompt` del tipo) al **primer `prompt.submit`** de la sesión, terminado en `[/contexto]`, y marca la vista como `primed`. La interfaz oculta ese bloque al mostrar el mensaje. Sin turnos extra. Si el agente pierde el contexto (compactación), `view_get(view)` devuelve también las instrucciones.

Caminos: `view_patch` acepta `kpis.0.v`, y también `state.kpis…` / `$state.kpis…` (Haiku los usa así).

**Herramientas nuevas del Hub:** Hermes carga la lista de herramientas MCP al arrancar el gateway. Después de actualizar el Hub con herramientas nuevas hay que correr `hermes gateway restart` (`reload.mcp` no está en este socket).

## Herramientas MCP nuevas

`chattype_list/get/save/delete`, `view_get`, `view_patch` (lista de operaciones `set`/`merge`/`push`/`remove` sobre caminos del estado), `view_set_layout`. Cada cambio emite `hub.view.changed {view_id}` y la UI vuelve a pedir la vista.

## Métodos del Hub para la UI

`hub.chattype.list(project)`, `hub.chat.create(project, type, cwd?, model?, provider?)` → `{session_id, view_id}`, `hub.view.get(view_id)`, `hub.view.by_project(project)` → mapa `session_id → {view_id, type}`.

## Riesgos / límites

- El estado lo escribe el agente: se dibuja solo con los componentes de arriba y widgets sanitizados (sin JS).
- Tamaño: estado ≤ 1 MB por vista.
- Compactación puede perder el contexto oculto: mitigado por `view_get`.

## Estado (2026-12-04)

Hecho y probado con un turno real de Haiku: tipo global `tablero` (chat `dock`) creado por MCP; `hub.chat.create`; Haiku llamó `view_patch`, la vista se actualizó en vivo y se dibuja en la web (KPIs + lista). Interfaz: botones "+ <tipo>" bajo "Nuevo chat", vista arriba del hilo (`main`), a pantalla completa con chat plegable (`dock`) o con la última respuesta sobre el prompt (`button`).

Falta: probar `main` y `button` en pantalla, `tabs`/`table`/`widget` dentro de vistas, borrar sesiones de prueba (`session.delete` no existe en este socket).
