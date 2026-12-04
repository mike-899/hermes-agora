# Resultados del spike (2026-12-04)

Código descartable que vivió en `spike/` (eliminado; queda en el historial de git) (no es la base del programa). Probado **solo en local**: Hub en `127.0.0.1:7001` contra el gateway de esta máquina, cliente en el navegador integrado. **No se tocó `el servidor`.**

## Qué se probó y qué salió

| Prueba | Resultado |
|---|---|
| Hablar el protocolo desde un cliente propio | Funciona. El ticket de `hermes gateway attach --json` va como **subprotocolo del WebSocket** (`hermes-gateway-v1` + `hermes-gateway-ticket.<t>`). Primer frame: evento `gateway.ready`. Eventos con forma `{method:"event", params:{type, session_id?, payload}}`. |
| Crear sesión y enviar | `session.create` (`source:"gui"`, `model`, `provider`, `client`) y `prompt.submit` (con `submission_id`) funcionan. |
| Markdown en streaming | Título, lista, tabla y bloque de código se renderizan bien con `markdown-it` (HTML crudo escapado). |
| Primer texto con Haiku | 0,67–0,94 s sin razonamiento largo. Con razonamiento activo, un turno de 30 ítems tardó ~25 s. |
| Costo del Hub en una llamada | RPC `runtime.describe`, mediana ≈ 0,9 ms directo y 0,9–1,0 ms por el Hub (loopback). Despreciable. |
| Costo de abrir conexión | ~0,6 s hasta `gateway.ready` (el Hub lanza `hermes gateway attach` por cada conexión). |
| Reconexión a mitad de un turno | Funciona: el turno sigue en el gateway, el cliente reconecta en ~1,6 s (1 s de espera + 0,6 s), hace `session.resume` y los eventos siguientes llegan. El texto final se recupera con el payload de `message.complete`. |
| Móvil | Layout correcto a 375 px, sin scroll horizontal. **Sin probar en un celular real.** |
| Autenticación | El Hub rechaza (401) un WebSocket sin token. El token viaja como subprotocolo, no en la URL. |

## Hallazgos que cambian o precisan el plan

1. **`session.create` con un título ya usado devuelve la sesión existente** y descarta `model`/`provider`. Me pasó: un turno que debía ir a Haiku corrió con Opus. Usar títulos únicos y mostrar el modelo de `info.model` antes de enviar.
2. **No existe `session.delete`** en esta versión de Hermes (`unknown_method`). Borrar se hace por CLI (`hermes sessions delete|prune`), que además solo borra sesiones cerradas.
3. **`requestAnimationFrame` no corre con la pestaña oculta.** Para pintar el streaming hay que usar temporizadores (importa para el celular en segundo plano).
4. **Reconstruir el hilo desde el historial al reconectar** deja referencias viejas del mensaje en curso. Hay que reiniciar ese estado. La solución completa es el replay: `session.resume` devuelve `last_sequence` y `subscription_id`, y existe `session.events.since`. **No implementado en el spike**; los eventos perdidos durante el corte no se recuperan, solo el texto final.
5. **Conexión por `attach` en cada cliente es lenta (~0,6 s).** El Hub debería mantener una conexión upstream de larga vida (o usar `hermes gateway tickets --serve`) y repartir a los clientes.
6. Las sesiones de este spike con razonamiento largo hacen que "no hay texto" durante segundos: la interfaz tiene que mostrar el razonamiento/estado, no quedar vacía.

## Qué NO se probó

- Celular real, Tailscale, o `el servidor`.
- Varios clientes a la vez (fan-out), latidos/ping del gateway con conexión inactiva, documentos largos de markdown (el spike re-renderiza todo el mensaje en cada paso: cuadrático).
- Replay por secuencia, aprobaciones, herramientas, archivos.
- Seguridad: el spike reenvía **todos** los métodos sin filtrar. No exponerlo fuera de loopback.

## Costos y restos

- Se usaron dos turnos con Opus (la prueba inicial del protocolo y el primer turno del navegador, por el hallazgo 1); el resto con `claude-haiku-5-5`.
- Quedan **5 sesiones de prueba abiertas** con título `hub-spike…` en el Hermes local (se crearon ocultas, salvo una). `hermes sessions prune --title hub-spike --newer-than 1d` las borra cuando estén cerradas, o `hermes sessions delete <id>`.
