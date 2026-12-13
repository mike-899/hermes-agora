<div align="center">

# Agora

**El escritorio propio de [Hermes](https://github.com/NousResearch/hermes-agent): chat, proyectos, widgets, pizarra y memoria por proyecto, en el navegador, en el escritorio y en el celular.**

`v0.1.2` · Hub en Rust · Web en Svelte 5 · Shell en Tauri 2 · _server first_

<img src="docs/img/tema-cocina-de-barrio.webp" alt="Agora con el tema «Cocina de barrio»" width="92%">

</div>

**NixOS:** instalación declarativa con un flake, ver [`docs/NIXOS.md`](docs/NIXOS.md).

## Qué es

Todo corre en tu servidor y los clientes son delgados. Un **Hub** (Rust) habla con el gateway de Hermes y sirve la web; la misma interfaz se abre en el navegador, en la app de escritorio y en la de Android, y las tres **se actualizan solas** desde el Hub.

```
 navegador ─┐
 escritorio ─┼─ WebSocket (token por dispositivo) ─► Hub ─► gateway de Hermes ─► agente(s)
 Android   ─┘                                        └─► MCP (widgets, pizarra, chats, temas)
```

## Un setup que es una conversación

Crear un proyecto pide solo un nombre y una carpeta. El resto lo arma un **agente de setup** que te entrevista: qué querés lograr, para quién es, cómo organizar la carpeta y qué extras valen la pena. La primera vez que abrís el Home pasa lo mismo, pero sobre vos y tu agente. Nada de formularios de siete pasos.

<p align="center">
  <img src="docs/img/setup-1-proyecto.webp" width="49%" alt="Nuevo proyecto: nombre y carpeta">
  <img src="docs/img/setup-2-conversacion.webp" width="49%" alt="El agente de setup abre la entrevista con una pregunta">
</p>

Mientras dura el setup la interfaz solo deja seguir esa conversación; podés **cerrar sesión** (para entrar con otro token o en otro Hub) o **terminar el setup** cuando quieras.

### La estética se elige mirando, no leyendo

El agente propone tres direcciones pensadas para tu proyecto. Tocás una y **la página entera se transforma** para previsualizarla; «Aceptar» la guarda como tema del proyecto.

<p align="center"><img src="docs/img/setup-3-variantes.webp" width="92%" alt="Tres variantes de estética previsualizadas en vivo"></p>

## El mismo producto, distinto carácter

Cada proyecto tiene su tema (`<proyecto>/.hermes-ui/`): paleta, forma (cuadrada, suave, redonda o chaflanada), grosor de borde, tipografía y sombra. Son los mismos componentes con otros tokens.

<table>
  <tr>
    <td><img src="docs/img/tema-fogon-nocturno.webp" alt="Fogón nocturno"><br><sub><b>Fogón nocturno</b> · ámbar, bordes chanflados</sub></td>
    <td><img src="docs/img/tema-verde-mercado.webp" alt="Verde mercado"><br><sub><b>Verde mercado</b> · redondeado y fresco</sub></td>
  </tr>
  <tr>
    <td><img src="docs/img/tema-terminal.webp" alt="Terminal"><br><sub><b>Terminal</b> · monoespaciada, fósforo verde</sub></td>
    <td><img src="docs/img/tema-tinta-y-papel.webp" alt="Tinta y papel"><br><sub><b>Tinta y papel</b> · editorial, serif</sub></td>
  </tr>
  <tr>
    <td><img src="docs/img/tema-neon-rosa.webp" alt="Neón rosa"><br><sub><b>Neón rosa</b> · oscura y juguetona</sub></td>
    <td><img src="docs/img/pizarra.webp" alt="Pizarra"><br><sub><b>Pizarra</b> · SVG por proyecto; el agente dibuja por MCP</sub></td>
  </tr>
</table>

## Widgets que el agente crea y vos usás

El agente define widgets por MCP (`widget_save`) y los muestra en el chat con un bloque ```` ```widget ````. Heredan los tokens del proyecto, así que cada tema los viste distinto; pueden ser tarjetas de datos o botones que mandan un mensaje al chat.

<p align="center">
  <img src="docs/img/widgets-fogon-nocturno.webp" width="49%" alt="Widgets de métricas y de elección de receta con el tema Fogón nocturno">
  <img src="docs/img/widgets-terminal.webp" width="49%" alt="Los mismos widgets con el tema Terminal">
</p>

## Barra lateral: proyecto, contexto, conectores

A la derecha siempre ves dónde estás y qué está consumiendo el agente: el **proyecto** (carpeta, chats, costo), el **contexto** del chat abierto (porcentaje usado, prompt del sistema, herramientas, skills, mensajes, caché, compactaciones) y los **conectores** MCP con su estado.

## Funciones

> **Depende del plugin `plugin_agora`.** El escritorio (y Android) es solo un cliente del Hub: los **proyectos**, su memoria aislada y todo lo que cuelga de ellos requieren el plugin [`plugin_agora/`](plugin_agora) instalado en Hermes y el Hub conectado a ese mismo Hermes. Sin el plugin, el chat funciona pero sin proyectos ni memoria por proyecto.

- **Chat en streaming** con razonamiento, herramientas, aprobaciones, clarify/secret y reanudación tras cortes de conexión.
- **Proyectos** con tema propio, adjuntos y descargas.
- **Widgets** parametrizables que el agente crea por MCP (iframe sandbox, permisos aprobados por widget): gráficos 2D/3D, diagramas, secretos temporales.
- **Pizarra** SVG propia por proyecto, editable por vos y por el agente.
- **Bots**: perfiles de Hermes con memoria y alcance propios (personales o de proyecto).
- **Chats compartidos** entre personas, con consentimiento del dueño.
- **Memoria por proyecto** ([`plugin_agora/`](plugin_agora)): plugin de Hermes sobre Hindsight, con bancos aislados por persona y por proyecto.
- **Tipos de chat y vistas personalizadas** que el agente puede definir.
- **Cambiar de Hub** desde la pantalla de acceso (dirección o enlace de emparejamiento) y **actualización automática** en escritorio (AppImage firmado) y Android (APK verificado por sha256).

<p align="center"><img src="docs/img/login-cambiar-hub.webp" width="55%" alt="Pantalla de acceso con opción para cambiar de Hub"></p>

## Estructura

| Carpeta | Contenido |
|---|---|
| `hub/` | Hub en Rust (axum): proxy al gateway, tokens, MCP, widgets, bots, pizarra |
| `web/` | Interfaz SvelteKit estática (la sirve el Hub) |
| `shell/` | App Tauri 2: escritorio y Android (abre la web del Hub) |
| `plugin_agora/` | Plugin de memoria por proyecto para Hermes |
| `deploy/` | Servicio systemd del Hub |
| `scripts/` | `release.sh` (versión compartida + publicación de updates) y utilidades |
| `docs/hermes-desktop/` | Plan, estado, despliegue y notas por fase |

## Empezar

```bash
cargo build --release --manifest-path hub/Cargo.toml
(cd web && npm ci && npm run build)
HUB_ADDR=127.0.0.1:7001 HUB_WEB=$PWD/web/build hub/target/release/hub serve    # sirve la web
HUB_ADDR=127.0.0.1:7001 hub/target/release/hub pair mi-pc                      # token + QR
```

Requisitos: Rust estable, Node 20+ y un gateway de Hermes en la misma máquina. El MCP `hermes-ui` de Hermes debe apuntar **al mismo Hub** que crea los chats (si no, el agente de setup no puede publicar variantes). Despliegue completo en [`deploy/README.md`](deploy/README.md); apps nativas y actualizaciones en [`shell/README.md`](shell/README.md).

## Versión y releases

Hub, web, escritorio y Android comparten **una sola versión** (hoy `0.1.2`; fuente: `shell/src-tauri/tauri.conf.json`).

```bash
scripts/release.sh 0.2.0 "qué cambió"
```

Sube la versión en todos lados, compila, firma y publica un GitHub Release; las apps instaladas detectan la nueva versión al abrir (no dependen de ningún Hub).

## Documentación

[Estado y pendientes](docs/hermes-desktop/ESTADO.md) · [Plan](docs/hermes-desktop/PLAN.md) · [Despliegue](docs/hermes-desktop/DESPLIEGUE.md) · [Fase 8](docs/hermes-desktop/FASE8.md) · [Contribuir](CONTRIBUTING.md) · [Guía para agentes](AGENTS.md)

> Desarrollo temprano: varias piezas siguen sin probarse en dispositivos reales. Lo verificado y lo que no está en [ESTADO.md](docs/hermes-desktop/ESTADO.md).
