{
  description = "hikari — пиксельный шелл для niri (и sway, Hyprland, umbriel, labwc) в одном бинарнике";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          call = args: pkgs.callPackage ./nix/package.nix args;
          hikari = call { };
        in
        {
          default = hikari;
          inherit hikari;

          # сборка под конкретный компоновщик (как install.sh --sway / --hyprland / …)
          hikari-sway = call { compositor = "sway"; };
          hikari-hyprland = call { compositor = "hyprland"; };
          hikari-umbriel = call { compositor = "umbriel"; };
          hikari-labwc = call { compositor = "labwc"; };
        }
      );

      overlays.default = final: _prev: {
        hikari = final.callPackage ./nix/package.nix { };
      };

      nixosModules.default = import ./nix/module.nix self;
      nixosModules.hikari = self.nixosModules.default;

      homeManagerModules.default = import ./nix/hm-module.nix self;
      homeManagerModules.hikari = self.homeManagerModules.default;

      formatter = forAllSystems (pkgs: pkgs.nixfmt-rfc-style);

      checks = forAllSystems (pkgs: {
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      });
    };
}
