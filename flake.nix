{
  description = "hermes-agora: Hub, web, CLI y módulo declarativo de NixOS";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      p = import ./nix/packages.nix { inherit pkgs; src = self; };
    in {
      packages.${system} = {
        inherit (p) agora-hub agora-web agora-plugin agora-cli;
        default = p.agora-cli;
      };
      nixosModules.default = import ./nix/module.nix self;
      checks.${system}.vm = import ./nix/test.nix { inherit pkgs self; };
    };
}
