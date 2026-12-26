{
  description = "A 10-band PipeWire equalizer with a terminal UI";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "equrv";
          version = "0.3.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.pipewire ];

          postInstall = ''
            install -Dm644 contrib/systemd/equrv.service $out/lib/systemd/user/equrv.service
            substituteInPlace $out/lib/systemd/user/equrv.service \
              --replace-fail '%h/.local/bin/equrv' "$out/bin/equrv"
          '';

          meta = {
            description = "A 10-band PipeWire equalizer with a terminal UI";
            homepage = "https://github.com/axshx/equrv";
            license = pkgs.lib.licenses.gpl3Only;
            platforms = pkgs.lib.platforms.linux;
            mainProgram = "equrv";
          };
        };
      });
    };
}
