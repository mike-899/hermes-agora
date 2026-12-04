# spike/ — solo pruebas técnicas, NO es la base del programa

Código descartable para comprobar cosas del plan (`docs/hermes-desktop/PLAN.md`, Fase 0). Se puede borrar entero.

- `hub/`: proxy WebSocket transparente cliente ↔ gateway de Hermes (Rust, axum). Sin lista de métodos permitidos ni fan-out.
- `web/`: chat mínimo en Svelte 5 + markdown en streaming. Las sesiones de prueba usan `claude-haiku-5-5`.

Probar:

```bash
cd web && npm install && npm run build
cd ../hub && HUB_TOKEN=<≥16 caracteres> cargo run --release   # http://127.0.0.1:7001
```
