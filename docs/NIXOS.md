# hermes-agora en NixOS

Soporte declarativo: un flake con paquetes y un módulo `services.agora`. Reemplaza al instalador (`install.sh`), que no sirve en NixOS (escribe en `/usr/local`, usa `systemd --user` y `apt`/`pacman`).

## Uso

`/etc/nixos/flake.nix`:

```nix
{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  inputs.agora.url = "github:mike-899/hermes-agora";   # o una rama/tag; inputs.nixpkgs.follows = "nixpkgs" si querés

  outputs = { nixpkgs, agora, ... }: {
    nixosConfigurations.servidor = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        agora.nixosModules.default
        ./hardware-configuration.nix
        {
          # Claude Code es unfree.
          nixpkgs.config.allowUnfreePredicate = p: builtins.elem (nixpkgs.lib.getName p) [ "claude-code" ];

          services.agora = {
            enable = true;
            host = "mike";                       # anfitrión (puerto 7001)
            commons.enable = true;               # commons (7002)
            personas.ana = { };                  # puerto 7003
            personas.beto = { model = "claude-haiku-5-5"; port = 7010; };
            model = "claude-sonnet-5-5";
            listenAddress = "0.0.0.0";           # por defecto 127.0.0.1
            openFirewall = true;
            publicUrl = "https://agora.example.org";
            shareClaudeLogin = true;             # copia el login del anfitrión a las demás personas
          };
        }
      ];
    };
  };
}
```

`sudo nixos-rebuild switch --flake .#servidor` y listo. Paquetes sueltos: `nix build github:mike-899/hermes-agora#agora-hub` (también `agora-web`, `agora-cli`, `agora-plugin`).

## Opciones de `services.agora`

| Opción | Qué hace |
|---|---|
| `enable` | Activa todo |
| `host` | Anfitrión: usuario Unix (se crea si falta; con `wheel`); no puede ser `root` |
| `personas.<nombre>.{port,model}` | Otra persona = un usuario Unix con su Hub. `port`: por defecto desde 7003 en orden alfabético. `commons` y `root` están reservados |
| `commons.enable` | Persona `commons`, puerto 7002 |
| `model` | Modelo por defecto (`claude-sonnet-5-5`) |
| `publicUrl` | URL pública del Hub del anfitrión (la usa el QR) |
| `listenAddress` / `openFirewall` | Dónde escuchan los Hubs / abrir sus puertos |
| `shareClaudeLogin` | Copia `~/.claude/.credentials.json` del anfitrión a las demás |
| `hindsight.{enable,package,torchBackend}` | Memoria (127.0.0.1:8888, como el anfitrión; una clave por persona en `/etc/agora/hindsight-keys`) |
| `claudeCode.package` | Por defecto `pkgs.claude-code` |
| `hermes.{bootstrap,package}` | `bootstrap = false` + `package` para aportar tu propio `hermes` (así corre el test) |

## Qué crea

- Usuarios con home `700`, grupo `hermes-mem`, `/srv/hermes-shared` (`2770`, cola compartida de memoria de proyecto) vía `tmpfiles`.
- Por persona, servicios **de sistema** (con `User=`, `ProtectSystem=strict`, `NoNewPrivileges`, `UMask=0007`; no hace falta linger ni `systemd --user`): `agora-setup-<persona>` (oneshot: configura Hermes, Plugin-Agora, MCP `hermes-ui` y su token) y `agora-hub-<persona>`. El gateway de Hermes lo lanza el Hub, no tiene unidad propia.
- `agora-python` (venv de Hermes) y `agora-hindsight`.
- `agora` (CLI), `hub`, `hermes` y `claude` en el `PATH` del sistema. El `agora` empaquetado está parcheado para NixOS (`status` mira `agora-hub-<persona>`). **`agora user add/remove` no se usa:** las personas se declaran en `personas`.

## Declarativo y no

| Pieza | Estado |
|---|---|
| Hub (Rust, `Cargo.lock`), web (`npm` con hash), CLI, plugin, usuarios, grupos, permisos, unidades, firewall | **Puro**, reproducible |
| Fuente de Hermes | Fijada por commit y hash en `nix/packages.nix` (el mismo commit que `installer/run.sh`; subilo en los dos) |
| **Venv de Hermes** | **Impuro**: `agora-python` corre `uv sync --frozen` (red, ruedas de PyPI) en `/var/lib/agora/venv`; reproducible por `uv.lock` pero no por Nix. Usa `programs.nix-ld` |
| **Hindsight** | **Impuro**: `uv pip install hindsight-api` sin lock en el primer arranque (fijá la versión con `hindsight.package = "hindsight-api==X"`). Baja modelos al arrancar |
| `hermes plugins install hindsight` | Impuro (red), dentro de `agora-setup-*` |
| Claude Code | Paquete de nixpkgs (unfree) |
| Config de Hermes (`~/.hermes`) y token del MCP | Lo reescribe `agora-setup-*` en cada activación (el token rota) |

Empaquetar Hermes e Hindsight con Nix puro (uv2nix + torch) queda fuera de este alcance.

## Después de aplicar (lo único manual)

1. `claude auth login` como el anfitrión (y como cada persona si `shareClaudeLogin = false`).
2. Emparejar un dispositivo: `agora pair <nombre>` (muestra URL, token y QR). Las demás personas: `sudo -iu ana agora pair <nombre>`.
3. Logs: `journalctl -u agora-hub-mike -f`, `-u agora-setup-mike`, `-u agora-hindsight`. El primer arranque de Hindsight y de `agora-python` tardan minutos.

## Verificación

`nix flake check` (NixOS test `checks.x86_64-linux.vm`: VM con anfitrión, commons y una persona; comprueba HTTP 200 en los tres Hubs, permisos y `agora devices`, con un Hermes de mentira y sin red). Lo no probado (venv de Hermes real, Hindsight, emparejado real) está en `docs/hermes-desktop/ESTADO.md`.
