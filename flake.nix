{
  description = "Polyglot architectural fitness-function checker (Rust, TypeScript, Blood, and extensible to any language)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
        "x86_64-darwin"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f {
            pkgs = import nixpkgs { inherit system; };
          }
        );
    in
    {
      packages = forAllSystems (
        { pkgs }:
        let
          arch-check = pkgs.rustPlatform.buildRustPackage {
            pname = "arch-check";
            version = "0.5.0";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "arch-check"
            ];
            cargoTestFlags = [ "--workspace" ];

            meta = {
              description = "Polyglot architectural fitness-function checker";
              homepage = "https://github.com/igouss/arch-check";
              mainProgram = "arch-check";
            };
          };
        in
        {
          default = arch-check;
          inherit arch-check;
        }
      );
    };
}
