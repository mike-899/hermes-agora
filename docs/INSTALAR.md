# Instalar hermes-agora

Un solo comando, en una máquina sin nada instalado. El instalador tiene una TUI y dos modos:

| Modo | Dónde corre la TUI | Dónde se instala |
|---|---|---|
| **Local** | en esta máquina | en esta máquina |
| **SSH** | en tu PC (cualquier Linux o macOS) | en otra máquina, por SSH |

El modo SSH conviene para servidores: la TUI corre fluida en tu PC y en el servidor solo corren comandos.

## Requisitos

- **Destino**: Debian, Ubuntu o Arch, x86_64, con systemd y salida a internet. Al menos 6 GB libres y los puertos 7001.. y 8888 libres. Si falta Node 22, se instala.
- **Tu PC** (modo SSH): Linux o macOS con `bash`, `curl`, `tar` y `ssh`.
- Un usuario con `sudo` en el destino. Ese usuario pasa a ser el **anfitrión**. No entres como root.
- Una cuenta de Claude: el login se hace durante la instalación.

## Instalar

```bash
curl -fsSL https://raw.githubusercontent.com/mike-899/hermes-agora/main/install.sh | bash
```

Desde un clon del repo también funciona, y usa esos archivos:

```bash
./install.sh
```

## Qué te pregunta

1. **Modo**: esta máquina u otra por SSH. En SSH: `usuario@host` y el puerto. La conexión se abre una sola vez y se reusa para todo.
2. **Contraseña de sudo**, una sola vez. Queda en memoria y viaja por stdin a `sudo -S`; nunca se escribe a disco.
3. **Instalación previa de Hermes**: si encuentra una, te muestra qué va a borrar y pide confirmación.
4. **Personas**: otros usuarios Unix a crear, si querés **commons** y si las demás personas usan tu cuenta de Claude.
5. **Modelo**, **dónde escucha el Hub** (la red o solo localhost/proxy), la **URL pública** opcional y el **nombre del primer dispositivo**.
6. **Resumen**: revisás todo antes de arrancar.

## Qué hace

| Paso | Qué |
|---|---|
| Revisar | systemd, x86_64, que exista el anfitrión, 6 GB libres, nombres de persona válidos |
| **Borrar Hermes previo** | Detiene los servicios y borra `~/.hermes`, `~/.config/agora-hub`, `~/.local/state/agora-hub*`, los binarios `hermes`/`hub` y las unidades de **todos** los usuarios, además de `/opt/hermes-agora`. **Se pierden la memoria, los chats y la configuración anteriores.** |
| Administrar personas desde la app | Escribe `/etc/sudoers.d/agora`: el anfitrión puede correr sin contraseña solo `agora user add *` y `agora user remove *` (los usa Configuración > Usuarios). |
| Dependencias | git, node y npm (paquetes de la distro), [uv](https://docs.astral.sh/uv/) y Python 3.14 (con uv, en `/opt/hermes-agora/python`) |
| Claude Code | `npm install -g @anthropic-ai/claude-code` |
| *Login de Claude* | Interactivo, como el anfitrión: abrís el link y pegás el código |
| Hermes | Instalación propia, sin el instalador de Hermes: clon fijado a un commit probado en `/opt/hermes-agora/hermes-agent`, venv compartido de solo lectura en `/opt/hermes-agora/venv` y wrapper `/usr/local/bin/hermes` |
| Hindsight | Memoria, un servidor por máquina: `hermes-agora-hindsight.service`, como el anfitrión, en `127.0.0.1:8888` |
| Agora-Hub | Binario y web del último GitHub Release en `/opt/hermes-agora/hub`, más la unidad de usuario `hub@.service` |
| Personas | Anfitrión (puerto 7001), commons (7002) y el resto (7003 en adelante). Cada una con su usuario Unix, linger, Hermes configurado, Plugin-Agora, el MCP `hermes-ui` apuntando a **su** Hub y `hub@<puerto>` activo. La cola de memoria de proyecto queda en `/srv/hermes-shared` (grupo `hermes-mem`). |
| Verificar | Hubs activos, la web responde, estado de Hindsight |
| Emparejar | Muestra el token y el QR del primer dispositivo |

Cada paso se puede repetir: si uno falla, la TUI te deja reintentar, ver el log o abortar. El log queda en `./hermes-agora-install.log`.

## Después de instalar

- **Emparejar más dispositivos** (en el destino, como el anfitrión):
  ```bash
  set -a; . ~/.config/agora-hub/7001.env; hub pair notebook
  ```
- **Revocar**: lo mismo con `hub revoke <nombre>`.
- **Logs**: `journalctl --user -u hub@7001 -f`, `journalctl -u hermes-agora-hindsight -f`.
- **Login de otra persona** (si no comparte tu cuenta): entrá como esa persona y corré `claude auth login`.
- **Actualizar el servidor**: `sudo agora update` (o `sudo agora update v0.2.1`). Baja la versión, actualiza Hub, web, plugin, Hermes y Hindsight, y reinicia los servicios sin borrar chats ni memoria. No vuelvas a correr `install.sh` para actualizar: reinstala desde cero. Las apps de escritorio y Android se actualizan solas desde GitHub Releases.
- **Primer arranque de Hindsight**: baja modelos de embeddings y puede tardar unos minutos.

## Problemas comunes

| Síntoma | Qué hacer |
|---|---|
| «Distro no soportada» | Por ahora solo Debian, Ubuntu y Arch como destino. En modo SSH, tu PC puede ser cualquier Linux o macOS. |
| Falla «Instalando Agora-Hub» | El release no tiene `agora-hub-linux-x86_64.tar.gz` (se publica desde la v0.1.3). |
| El QR lleva una IP que no responde | Volvé a emparejar con `HUB_PUBLIC_URL=http://<ip-correcta>:7001 hub pair <nombre>`. |
| Las vistas o variantes «no existen» | El MCP `hermes-ui` apunta a otro Hub: revisá `mcp_servers.hermes-ui.url` en `~/.hermes/config.yaml`. |

## Desinstalar

Volvé a correr el instalador: el paso «Borrar Hermes previo» deja la máquina limpia antes de reinstalar. No hay un desinstalador aparte todavía; los usuarios Unix creados (commons, personas) y el grupo `hermes-mem` no se borran.
