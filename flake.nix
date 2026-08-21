{
  description = "spek-cli - terminal based spectrogram to verify authenticity of lossless audio files";
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };
  outputs =
    { self
    , nixpkgs
    , flake-utils
    ,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
        };
        spek-cli = pkgs.callPackage ./package.nix { };
      in
      {
        packages = {
          inherit spek-cli;
          default = spek-cli;
        };
        checks = {
          inherit spek-cli;
          clippy = spek-cli.overrideAttrs (old: {
            pname = "${old.pname}-clippy";
            nativeBuildInputs = old.nativeBuildInputs ++ [ pkgs.clippy ];
            buildPhase = "cargo clippy --all-targets -- -D warnings";
            installPhase = "touch $out";
          });
          fmt = spek-cli.overrideAttrs (old: {
            pname = "${old.pname}-fmt";
            nativeBuildInputs = old.nativeBuildInputs ++ [ pkgs.rustfmt ];
            buildPhase = "cargo fmt --check";
            installPhase = "touch $out";
          });
        };
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
          ];
        };
      }
    );
}
