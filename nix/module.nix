self: { config, lib, pkgs, ... }:
let
  inherit (lib) mkOption mkEnableOption types mkIf;
  cfg = config.services.agora;
  p = import ./packages.nix { inherit pkgs; src = self; };
  var = "/var/lib/agora";
  shared = "/srv/hermes-shared";

  # anfitrión 7001, commons 7002, el resto desde 7003 (igual que el instalador)
  others = lib.sort (a: b: a < b) (builtins.attrNames cfg.personas);
  autoPort = name: 7003 + lib.lists.findFirstIndex (x: x == name) 0 others;
  people =
    { ${cfg.host} = { port = 7001; model = cfg.model; public = cfg.publicUrl; }; }
    // lib.optionalAttrs cfg.commons.enable { commons = { port = 7002; model = cfg.model; public = ""; }; }
    // lib.mapAttrs (n: v: { port = if v.port != null then v.port else autoPort n; model = if v.model != null then v.model else cfg.model; public = ""; }) cfg.personas;

  hermesBin = "/run/current-system/sw/bin/hermes";
  venvHermes = pkgs.writeShellScriptBin "hermes" ''exec ${var}/venv/bin/hermes "$@"'';
  uvEnv = { UV_PYTHON_DOWNLOADS = "never"; UV_CACHE_DIR = "${var}/.uv-cache"; };
  tools = [ p.agora-hub pkgs.git pkgs.curl pkgs.coreutils pkgs.gnused pkgs.bash pkgs.gnugrep pkgs.getent pkgs.shadow cfg.claudeCode.package ];

  common = {
    serviceConfig = {
      NoNewPrivileges = true; PrivateTmp = true; ProtectSystem = "strict";
      ProtectKernelTunables = true; ProtectKernelModules = true; ProtectControlGroups = true;
      RestrictSUIDSGID = true; LockPersonality = true; UMask = "0007";
      RestrictAddressFamilies = [ "AF_UNIX" "AF_INET" "AF_INET6" ];
    };
  };
  home = n: config.users.users.${n}.home;
  rw = n: [ (home n) shared ];

  perPerson = n: v: {
    # Config de la persona (Hermes, plugin, MCP, token del MCP). Idempotente; el Hub arranca después.
    "agora-setup-${n}" = lib.recursiveUpdate common {
      description = "hermes-agora: configurar a ${n}";
      wantedBy = [ "multi-user.target" ];
      after = [ "agora-python.service" ] ++ lib.optional cfg.hindsight.enable "agora-hindsight.service";
      requires = [ "agora-python.service" ];
      restartTriggers = [ ./persona.sh p.agora-plugin ];
      path = tools ++ [ config.services.agora.hermes.package ];
      environment = {
        AGORA_PORT = toString v.port; AGORA_MODEL = v.model; AGORA_HOST = cfg.listenAddress; AGORA_PUBLIC = v.public;
        AGORA_QUEUE = "${shared}/queue.db"; AGORA_PLUGIN = "${p.agora-plugin}"; AGORA_WEB = "${p.agora-web}";
        AGORA_HINDSIGHT = if cfg.hindsight.enable then "1" else "0"; AGORA_HERMES_BIN = hermesBin;
      };
      serviceConfig = {
        Type = "oneshot"; RemainAfterExit = true; User = n; Group = config.users.users.${n}.group; WorkingDirectory = home n;
        ReadWritePaths = rw n; ExecStart = "${pkgs.bash}/bin/bash ${./persona.sh}";
        TimeoutStartSec = 600;
        # Clave de Hindsight de la persona (como root): sin ella Hindsight rechaza sus pedidos.
        ExecStartPre = lib.optional cfg.hindsight.enable
          "+${pkgs.bash}/bin/bash ${../installer/hs-key.sh} ${n} ${cfg.host}"
          ++ lib.optional (cfg.shareClaudeLogin && n != cfg.host) "+${pkgs.writeShellScript "agora-claude-${n}" ''
          src=${home cfg.host}/.claude/.credentials.json
          [ -f "$src" ] && [ ! -f ${home n}/.claude/.credentials.json ] || exit 0
          install -d -o ${n} -g ${config.users.users.${n}.group} -m 700 ${home n}/.claude
          install -o ${n} -g ${config.users.users.${n}.group} -m 600 "$src" ${home n}/.claude/.credentials.json
        ''}";
      };
    };
    "agora-hub-${n}" = lib.recursiveUpdate common {
      description = "Agora-Hub de ${n}";
      wantedBy = [ "multi-user.target" ];
      after = [ "agora-setup-${n}.service" "network-online.target" ];
      wants = [ "network-online.target" ];
      requires = [ "agora-setup-${n}.service" ];
      path = tools ++ [ config.services.agora.hermes.package ];
      environment = {
        HUB_ADDR = "${cfg.listenAddress}:${toString v.port}"; HUB_STATE = "${home n}/.local/state/agora-hub";
        HUB_WEB = "${p.agora-web}"; HERMES_BIN = hermesBin; HOME = home n;
      } // lib.optionalAttrs (v.public != "") { HUB_PUBLIC_URL = v.public; };
      serviceConfig = {
        ExecStart = "${p.agora-hub}/bin/hub serve"; User = n; Group = config.users.users.${n}.group; WorkingDirectory = home n;
        ReadWritePaths = rw n; Restart = "on-failure"; RestartSec = 3;
      };
    };
  };
in {
  options.services.agora = {
    enable = mkEnableOption "hermes-agora (Hub, Hermes y memoria por persona)";
    host = mkOption { type = types.str; description = "Anfitrión: usuario de la instalación (puerto 7001). Se crea si no existe; no puede ser root."; };
    personas = mkOption {
      default = { };
      description = "Otras personas: nombre de usuario Unix → opciones. Cada una tiene su Hub.";
      type = types.attrsOf (types.submodule { options = {
        port = mkOption { type = types.nullOr types.port; default = null; description = "Puerto del Hub; por defecto el siguiente libre desde 7003 (orden alfabético)."; };
        model = mkOption { type = types.nullOr types.str; default = null; description = "Modelo; por defecto `services.agora.model`."; };
      }; });
    };
    commons.enable = mkEnableOption "la persona commons (dueña de lo compartido, puerto 7002)";
    model = mkOption { type = types.str; default = "claude-sonnet-5-5"; description = "Modelo por defecto."; };
    publicUrl = mkOption { type = types.str; default = ""; example = "https://agora.example.org"; description = "URL pública del Hub del anfitrión (la usa el QR de emparejado)."; };
    listenAddress = mkOption { type = types.str; default = "127.0.0.1"; description = "Dirección donde escuchan los Hubs (0.0.0.0 = toda la red)."; };
    openFirewall = mkOption { type = types.bool; default = false; description = "Abre los puertos de los Hubs en el firewall."; };
    shareClaudeLogin = mkOption { type = types.bool; default = false; description = "Copia el login de Claude del anfitrión a las demás personas."; };
    hindsight = {
      enable = mkOption { type = types.bool; default = true; description = "Servidor de memoria Hindsight (127.0.0.1:8888, corre como el anfitrión)."; };
      package = mkOption { type = types.str; default = "hindsight-api"; example = "hindsight-api==0.10.1"; description = "Requisito de pip (no está fijado por hash: fijalo acá)."; };
      torchBackend = mkOption { type = types.str; default = "cpu"; description = "`uv pip --torch-backend`: cpu, auto, cu126…"; };
    };
    claudeCode.package = mkOption { type = types.package; default = pkgs.claude-code; defaultText = "pkgs.claude-code"; description = "Claude Code (unfree: hace falta `nixpkgs.config.allowUnfreePredicate`)."; };
    hermes = {
      bootstrap = mkOption { type = types.bool; default = true; description = "Arma el venv de Hermes en ${var}/venv con `uv sync --frozen` (necesita red). Con false, aportá `hermes.package`."; };
      package = mkOption { type = types.package; default = venvHermes; description = "Ejecutable `hermes`."; };
    };
  };

  config = mkIf cfg.enable {
    assertions = [{ assertion = cfg.host != "root" && !(cfg.personas ? commons) && !(cfg.personas ? root);
                    message = "services.agora: el anfitrión no puede ser root y las personas no pueden llamarse commons ni root."; }];

    users.groups = { hermes-mem = { }; } // lib.mapAttrs (_: _: { }) people;
    users.users = lib.mapAttrs (n: _: {
      isNormalUser = lib.mkDefault true; homeMode = "700"; group = lib.mkOverride 900 n;
      extraGroups = [ "hermes-mem" ] ++ lib.optional (n == cfg.host) "wheel";
    }) people;

    environment.systemPackages = [ p.agora-cli p.agora-hub cfg.hermes.package cfg.claudeCode.package ];
    # Las ruedas de PyPI (torch, etc.) esperan un loader FHS.
    programs.nix-ld.enable = mkIf cfg.hermes.bootstrap true;
    networking.firewall.allowedTCPPorts = mkIf cfg.openFirewall (lib.mapAttrsToList (_: v: v.port) people);
    systemd.tmpfiles.rules = [ "d ${shared} 2770 root hermes-mem -" "d ${var} 0755 root root -" ];

    systemd.services = lib.mkMerge ([
      (mkIf cfg.hermes.bootstrap {
        # Impuro (red + uv.lock de Hermes): venv fijado en ${var}/venv. Se rehace solo si cambia la fuente fijada por hash.
        agora-python = {
          description = "hermes-agora: venv de Hermes (uv sync --frozen)";
          wantedBy = [ "multi-user.target" ]; after = [ "network-online.target" ]; wants = [ "network-online.target" ];
          path = [ pkgs.uv pkgs.git pkgs.gcc pkgs.coreutils ]; environment = uvEnv;
          serviceConfig = { Type = "oneshot"; RemainAfterExit = true; TimeoutStartSec = "30min"; };
          script = ''
            [ "$(cat ${var}/hermes.stamp 2>/dev/null)" = "${p.hermesSrc}" ] && exit 0
            rm -rf ${var}/hermes-agent; cp -r --no-preserve=mode ${p.hermesSrc} ${var}/hermes-agent
            cd ${var}/hermes-agent
            UV_PROJECT_ENVIRONMENT=${var}/venv uv sync --frozen --no-dev --python ${pkgs.python314}/bin/python \
              --extra anthropic --extra mcp --extra pty --extra web
            uv pip install --python ${var}/venv/bin/python "hindsight-client>=0.10.1,<2"
            chmod -R a+rX ${var}; echo ${p.hermesSrc} > ${var}/hermes.stamp
          '';
        };
      })
      (mkIf (!cfg.hermes.bootstrap) { agora-python = { description = "hermes-agora: Hermes provisto por el usuario"; serviceConfig = { Type = "oneshot"; RemainAfterExit = true; ExecStart = "${pkgs.coreutils}/bin/true"; }; }; })
      (mkIf cfg.hindsight.enable {
        agora-hindsight = lib.recursiveUpdate common {
          description = "Hindsight (memoria de hermes-agora)";
          wantedBy = [ "multi-user.target" ]; after = [ "network.target" ];
          path = [ pkgs.uv pkgs.coreutils cfg.claudeCode.package ] ; # uv solo para el venv de la primera vez
          environment = uvEnv // {
            HINDSIGHT_API_HOST = "127.0.0.1"; HINDSIGHT_API_PORT = "8888"; HINDSIGHT_API_LLM_PROVIDER = "claude-code"; HINDSIGHT_API_LLM_MODEL = "haiku";
            HOME = home cfg.host; UV_CACHE_DIR = "${home cfg.host}/.cache/uv";
            # Una clave por persona y cada una solo en sus bancos (hindsight/agora_auth.py).
            PYTHONPATH = "${../hindsight}"; HINDSIGHT_API_TENANT_EXTENSION = "agora_auth:Tenant";
            HINDSIGHT_API_OPERATION_VALIDATOR_EXTENSION = "agora_auth:Validator";
            HINDSIGHT_API_TENANT_KEYS = "/etc/agora/hindsight-keys"; HINDSIGHT_API_OPERATION_VALIDATOR_KEYS = "/etc/agora/hindsight-keys";
          };
          serviceConfig = {
            User = cfg.host; StateDirectory = "agora-hindsight"; ReadWritePaths = [ (home cfg.host) ];
            # Impuro: instala hindsight-api (sin lock) en el primer arranque; torch en CPU salvo hindsight.torchBackend.
            ExecStartPre = pkgs.writeShellScript "agora-hindsight-venv" ''
              v=/var/lib/agora-hindsight/venv
              [ -f $v/.ok-${builtins.hashString "sha256" cfg.hindsight.package} ] && exit 0
              rm -rf $v; uv venv --python ${pkgs.python314}/bin/python $v
              uv pip install --python $v/bin/python --torch-backend ${cfg.hindsight.torchBackend} '${cfg.hindsight.package}'
              touch $v/.ok-${builtins.hashString "sha256" cfg.hindsight.package}
            '';
            ExecStart = "/var/lib/agora-hindsight/venv/bin/hindsight-api";
            Restart = "on-failure"; RestartSec = 5; TimeoutStopSec = 75; TimeoutStartSec = "30min";
          };
        };
      })
    ] ++ lib.mapAttrsToList perPerson people);
  };
}
