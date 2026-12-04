# Contribuir a Hermes Agora

¡Gracias por querer sumar! Esta guía te lleva de cero a un pull request.

## Antes de empezar

- Para algo más que un arreglo chico, **abrí un issue primero** y contá qué querés hacer; evita trabajo duplicado.
- Leé [`AGENTS.md`](AGENTS.md) (reglas del repo) y [`docs/hermes-desktop/ESTADO.md`](docs/hermes-desktop/ESTADO.md) (qué está probado y qué no).

## Preparar el entorno

Requisitos: Rust estable, Node 20+ y un gateway de Hermes local. Para el shell de escritorio, `cargo tauri`; para Android, el SDK y NDK indicados en `AGENTS.md`.

```bash
git clone https://github.com/mike-899/hermes-agora.git && cd hermes-agora
cargo build --release --manifest-path hub/Cargo.toml
(cd web && npm ci && npm run build)
HUB_ADDR=127.0.0.1:7002 HUB_WEB=$PWD/web/build hub/target/release/hub serve
HUB_ADDR=127.0.0.1:7002 hub/target/release/hub pair dev      # token + QR
```

Usá un puerto y un `HUB_STATE` distintos del Hub que uses a diario, y recordá que el gateway de Hermes es compartido: lo que crees en pruebas queda en él.

Para iterar en la web: `cd web && npm run dev`.

## Flujo de trabajo

1. Hacé un fork y una rama desde `main`: `feat/…`, `fix/…` o `docs/…`.
2. Cambios chicos y enfocados: un tema por pull request.
3. Corré las comprobaciones:

   ```bash
   (cd web && npm run check && npm test)
   cargo test --manifest-path hub/Cargo.toml
   python -m pytest project_memory/tests      # si tocaste el plugin
   ```

4. Si tocaste el shell o Android, compilá como indica `AGENTS.md` y decí en el PR qué probaste y en qué dispositivo.
5. Si el cambio se ve en pantalla, adjuntá una captura.
6. Actualizá `docs/hermes-desktop/ESTADO.md`: qué hiciste y qué quedó **sin probar**.

## Estilo

- **Rust**: `cargo fmt`, sin warnings nuevos; errores con mensajes accionables.
- **Web**: Svelte 5 (runes) y TypeScript estricto; estilos con los tokens del tema (`var(--accent)`, `var(--surface)`…), nunca colores fijos.
- **Textos y docs**: español rioplatense, claros y sin relleno.
- Tests para la lógica nueva (ramas, parsers, seguridad).
- Sin dependencias nuevas salvo que haga falta de verdad.

## Commits y pull requests

- Mensajes en imperativo y en español: «Agrega la pizarra con iconos», «Corrige el cierre de sesión en el setup».
- El PR explica **qué** cambia, **por qué** y cómo lo probaste. Enlazá el issue.
- Las versiones las sube quien mantiene el repo con `scripts/release.sh`; no cambies la versión en tu PR.

## Seguridad y privacidad

- No subas claves, tokens, keystores ni datos personales (nombres, IPs, rutas absolutas).
- Para vulnerabilidades, no abras un issue público: escribile a quien mantiene el repo por GitHub.
- Los widgets corren en un iframe sandbox sin red; cualquier cambio que amplíe esos permisos necesita justificación explícita.

## Documentación y landing

La landing de GitHub Pages es `docs/index.html` (HTML estático, imágenes en `docs/img/*.webp`). Si cambiás la interfaz de forma visible, actualizá las capturas.
