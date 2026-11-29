{
  description = "lievre の GPUI 版の試作（spikes/gpui）";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "aarch64-darwin"
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      fontList = lib.importJSON ./fonts.json;
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          # The fonts from lievre-fonts' public release, fixed by hash (fonts.json).
          fonts = pkgs.linkFarm "lievre-gpui-fonts" (
            lib.mapAttrsToList (name: hash: {
              inherit name;
              path = pkgs.fetchurl {
                url = "https://github.com/shiroinock/lievre-fonts/releases/download/${fontList.version}/${name}";
                inherit hash;
              };
            }) fontList.files
          );
          # gpui's Linux backend (wgpu on Vulkan, Wayland and X11), as nixpkgs' zed-editor does.
          linuxLibs = with pkgs; [
            wayland
            libxkbcommon
            libxcb
            libx11
            vulkan-loader
            fontconfig
            freetype
          ];
          spike = pkgs.rustPlatform.buildRustPackage {
            pname = "lievre-gpui-spike";
            version = "0.0.0";
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./src
                ./compare/samples.json
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            nativeBuildInputs = [
              pkgs.pkg-config
              pkgs.makeWrapper
            ]
            ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.rustPlatform.bindgenHook ];
            buildInputs = lib.optionals pkgs.stdenv.hostPlatform.isLinux linuxLibs;
            # macOS: Cargo.toml turns on gpui_platform's runtime_shaders, so Xcode's metal is not needed.
            postFixup = ''
              wrapProgram $out/bin/lievre-gpui-spike \
                --set-default LIEVRE_FONT_DIR ${fonts} \
                ${lib.optionalString pkgs.stdenv.hostPlatform.isLinux "--suffix LD_LIBRARY_PATH : ${lib.makeLibraryPath linuxLibs}"}
            '';
            passthru = { inherit fonts; };
            meta = {
              description = "lievre の部品を GPUI で描く試作";
              mainProgram = "lievre-gpui-spike";
              platforms = systems;
            };
          };
        in
        {
          default = spike;
          inherit fonts;
        }
      );

      apps = forAllSystems (pkgs: {
        default = {
          type = "app";
          program = lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          meta.description = "lievre の部品を GPUI で描いた見本の窓";
        };
      });

      devShells = forAllSystems (
        pkgs:
        let
          spike = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        in
        {
          default = pkgs.mkShell {
            inputsFrom = [ spike ];
            packages = with pkgs; [
              cargo
              rustc
              rustfmt
              clippy
              rust-analyzer
              nodejs_24
              nixfmt
            ];
            LIEVRE_FONT_DIR = spike.fonts;
          };
        }
      );

      checks = forAllSystems (
        pkgs:
        {
          default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          # src/tokens.rs must match packages/tokens/tokens.json, schemes/ and proposed/.
          tokens = pkgs.runCommand "lievre-gpui-tokens" { nativeBuildInputs = [ pkgs.nodejs_24 ]; } ''
            mkdir -p repo/spikes/gpui repo/packages/tokens
            cp ${../../packages/tokens/tokens.json} repo/packages/tokens/tokens.json
            cp -r ${./scripts} repo/spikes/gpui/scripts
            cp -r ${./schemes} repo/spikes/gpui/schemes
            cp -r ${./proposed} repo/spikes/gpui/proposed
            cp -r ${./src} repo/spikes/gpui/src
            chmod -R u+w repo
            node repo/spikes/gpui/scripts/gen-tokens.mjs --check
            touch $out
          '';
        }
      );

      formatter = forAllSystems (pkgs: pkgs.nixfmt-tree);
    };
}
