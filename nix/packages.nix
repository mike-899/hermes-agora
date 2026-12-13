# Paquetes de hermes-agora. Hermes e Hindsight (Python con uv.lock) NO están acá: los arma el módulo en /var/lib/agora.
{ pkgs, src }:
let
  version = "0.2.0-rc2";
  hermesSrc = pkgs.fetchFromGitHub {
    owner = "NousResearch"; repo = "hermes-agent";
    rev = "ae2a81ccc00e9b7c06301523e5bb09608397149c";   # mismo commit que installer/run.sh
    hash = "sha256-IgtyKYVzRbDmeyMuRqSkyV9ev+4tx2Qcg8QRvJkoSS8=";
  };
  agora-hub = pkgs.rustPlatform.buildRustPackage {
    pname = "agora-hub"; inherit version;
    src = src + "/hub";
    cargoLock.lockFile = src + "/hub/Cargo.lock";
    buildInputs = [ pkgs.sqlite ];
    doCheck = false;   # los tests usan el gateway real
  };
  agora-web = pkgs.buildNpmPackage {
    pname = "agora-web"; inherit version;
    src = src + "/web";
    npmDepsHash = "sha256-brmEOFreizmkZBaizx2/zrLjRBjZxsH5eOB0TG7kggE=";
    installPhase = "cp -r build $out";   # adapter-static escribe en build/
  };
  # El plugin es un directorio de plugin de Hermes (no un paquete instalable): se copia a ~/.hermes/plugins/agora.
  agora-plugin = pkgs.runCommand "agora-plugin-${version}" { } ''
    cp -r ${src + "/plugin_agora"} $out; chmod -R u+w $out; rm -rf $out/tests $out/scripts
  '';
  agora-cli = pkgs.runCommand "agora-cli-${version}" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
    install -Dm755 ${src + "/installer/agora"} $out/bin/agora
    # Bajo NixOS el Hub es un servicio de sistema (agora-hub-<persona>), no hub@<puerto> de systemd --user.
    substituteInPlace $out/bin/agora \
      --replace-fail 'systemctl --user is-active "hub@$PORT"' 'systemctl is-active "agora-hub-$(id -un)"' \
      --replace-fail 'PY=/opt/hermes-agora/venv/bin/python' 'PY=/var/lib/agora/venv/bin/python'
    patchShebangs $out/bin/agora
    wrapProgram $out/bin/agora --prefix PATH : ${pkgs.lib.makeBinPath [ agora-hub pkgs.curl pkgs.coreutils pkgs.gnused pkgs.gawk pkgs.gnugrep pkgs.util-linux pkgs.systemd ]}
  '';
in { inherit agora-hub agora-web agora-plugin agora-cli hermesSrc; }
