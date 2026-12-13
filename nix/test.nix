# Test de NixOS: un anfitrión, commons y una persona; los Hubs responden HTTP 200 (sin modelo ni red: Hermes es un doble).
{ pkgs, self }:
pkgs.testers.runNixOSTest {
  name = "agora";
  nodes.m = { pkgs, ... }: {
    imports = [ self.nixosModules.default ];
    services.agora = {
      enable = true; host = "anfi"; commons.enable = true; personas.ana = { };
      claudeCode.package = pkgs.hello;   # claude-code es unfree
      hindsight.enable = false; hermes.bootstrap = false;
      hermes.package = pkgs.writeShellScriptBin "hermes" ''
        # doble: `hub pair` ya probó el token; `config set`, `plugins …` son no-ops
        exit 0
      '';
    };
    virtualisation.memorySize = 2048;
  };
  testScript = ''
    m.wait_for_unit("multi-user.target")
    try:
        m.wait_for_unit("agora-hub-anfi.service")
    except Exception:
        print(m.execute("systemctl --no-pager -l status 'agora-*'; journalctl -u 'agora-*' --no-pager | tail -60")[1])
        raise
    for port in (7001, 7002, 7003):
        m.wait_until_succeeds(f"curl -sf -o /dev/null -w '%{{http_code}}' http://127.0.0.1:{port}/ | grep -q 200")
    m.succeed("sudo -u ana agora devices")
    m.succeed("stat -c %a /srv/hermes-shared | grep -q 2770")
    m.succeed("stat -c %a /home/ana | grep -q 700")
  '';
}
