<div align="center">

# Hermes Agora

**Un escritorio propio para [Hermes](https://github.com/NousResearch/hermes-agent): chat, proyectos, widgets, pizarra y memoria por proyecto, en tu navegador, tu escritorio y tu celular.**

`v0.1` · Hub en Rust · Web en Svelte 5 · Shell en Tauri 2 · Server First

</div>

<p align="center">
  <img src="docs/img/home.jpg" width="48%" alt="Pantalla principal de Hermes Agora">
  <img src="docs/img/nuevo-proyecto.jpg" width="48%" alt="Crear un proyecto nuevo">
</p>

## Qué es

Todo corre en un servidor; los clientes son delgados. Un **Hub** (Rust) habla con el gateway de Hermes y sirve la web; la misma interfaz se abre en el navegador, en la app de escritorio y en la de Android, y las tres **se actualizan solas** desde el Hub.

```
 navegador ─┐
 escritorio ─┼─ WebSocket (token por dispositivo) ─► Hub ─► gateway de Hermes ─► agente(s)
 Android   ─┘                                        └─► MCP (widgets, pizarra, chats, temas)
```

## Funciones

- **Chat en streaming** con razonamiento, herramientas, aprobaciones, clarify/secret y reanudación tras cortes.
- **Proyectos** con tema propio (`<proyecto>/.hermes-ui/`), adjuntos y descargas.
- **Widgets** parametrizables que el agente crea por MCP (iframe sandbox, permisos aprobados por widget): gráficos 2D/3D, diagramas, secretos temporales.
- **Pizarra** SVG propia por proyecto que el agente puede dibujar.
- **Bots**: perfiles de Hermes con memoria y alcance propios (personales o de proyecto).
- **Chats compartidos** entre personas con consentimiento del dueño.
- **Memoria por proyecto** ([`project_memory/`](project_memory)): plugin de Hermes sobre Hindsight, con bancos aislados por persona y por proyecto.
- **Tipos de chat y vistas personalizadas** (Fase 8).
- **Actualización automática** en escritorio (AppImage firmado) y Android (APK verificado por sha256).

## Estructura

| Carpeta | Contenido |
|---|---|
| `hub/` | Hub en Rust (axum): proxy al gateway, tokens, MCP, widgets, bots, pizarra |
| `web/` | Interfaz SvelteKit estática (la sirve el Hub) |
| `shell/` | App Tauri 2: escritorio y Android (abre la web del Hub) |
| `project_memory/` | Plugin de memoria por proyecto para Hermes |
| `deploy/` | Servicio systemd del Hub |
| `scripts/release.sh` | Release único: versión compartida + publicación de updates |
| `docs/hermes-desktop/` | Plan, estado, despliegue y notas por fase |

## Empezar

```bash
cargo build --release --manifest-path hub/Cargo.toml
(cd web && npm ci && npm run build)
HUB_ADDR=127.0.0.1:7001 HUB_WEB=$PWD/web/build hub/target/release/hub          # sirve la web
HUB_ADDR=127.0.0.1:7001 hub/target/release/hub pair mi-pc                      # token + QR
```

Despliegue completo en [`deploy/README.md`](deploy/README.md); apps nativas y actualizaciones en [`shell/README.md`](shell/README.md).

## Versión y releases

Hub, web, escritorio y Android comparten **una sola versión** (hoy `0.1.0`, fuente: `shell/src-tauri/tauri.conf.json`).

```bash
HUB_PUBLIC_URL=https://tu-hub scripts/release.sh 0.2.0 "qué cambió"
```

Sube la versión en todos lados, compila, firma y publica en `$HUB_SHELL`; las apps instaladas detectan la nueva versión al abrir.

## Documentación

[Estado](docs/hermes-desktop/ESTADO.md) · [Plan](docs/hermes-desktop/PLAN.md) · [Despliegue](docs/hermes-desktop/DESPLIEGUE.md) · [Fase 8](docs/hermes-desktop/FASE8.md) · [Pendientes](ToDo.md) · [Guía para agentes](CLAUDE.md)

> Proyecto en desarrollo temprano: varias piezas siguen sin probarse en dispositivos reales (ver [ToDo](ToDo.md)).
