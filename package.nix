{ lib
, rustPlatform
,
}:
rustPlatform.buildRustPackage {
  pname = "spek-cli";
  version = (lib.importTOML ./Cargo.toml).package.version;
  src = lib.cleanSource ./.;
  cargoLock.lockFile = ./Cargo.lock;
  meta = with lib; {
    description = "A terminal based spectogram to verify authencity of lossless audio files";
    homepage = "https://github.com/SwagRGB/spek-cli";
    license = licenses.gpl3Only;
    maintainers = with lib.maintainers; [ SwagRGB ];
    mainProgram = "spek-cli";
  };
}
