# lievre-gpui: the crate and its gallery (packages/gpui), for the flake at the repository root.
# `cargo test --workspace` runs in checkPhase, so building this also runs the tests.
{
  lib,
  stdenv,
  rustPlatform,
  fetchurl,
  linkFarm,
  pkg-config,
  makeWrapper,
  wayland,
  libxkbcommon,
  libxcb,
  libx11,
  vulkan-loader,
  fontconfig,
  freetype,
  ps,
}:
let
  fontList = lib.importJSON ./fonts.json;
  # The fonts from lievre-fonts' public release, fixed by hash (fonts.json).
  fonts = linkFarm "lievre-gpui-fonts" (
    lib.mapAttrsToList (name: hash: {
      inherit name;
      path = fetchurl {
        url = "https://github.com/shiroinock/lievre-fonts/releases/download/${fontList.version}/${name}";
        inherit hash;
      };
    }) fontList.files
  );
  # gpui's Linux backend (wgpu on Vulkan, Wayland and X11), as nixpkgs' zed-editor does.
  linuxLibs = [
    wayland
    libxkbcommon
    libxcb
    libx11
    vulkan-loader
    fontconfig
    freetype
  ];
in
rustPlatform.buildRustPackage {
  pname = "lievre-gpui";
  version = "0.0.0";
  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
      ./gallery/Cargo.toml
      ./gallery/src
      ./gallery/tests
      ./gallery/compare/samples.json
    ];
  };
  # No git dependencies in Cargo.lock, so no outputHashes are needed.
  cargoLock.lockFile = ./Cargo.lock;
  cargoBuildFlags = [ "--workspace" ];
  cargoTestFlags = [ "--workspace" ];
  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ]
  ++ lib.optionals stdenv.hostPlatform.isLinux [ rustPlatform.bindgenHook ];
  buildInputs = lib.optionals stdenv.hostPlatform.isLinux linuxLibs;
  # The layout test (gallery/tests/layout.rs) measures with lievre's own fonts.
  preCheck = ''
    export LIEVRE_FONT_DIR=${fonts}
  '';
  # macOS: gpui_platform's runtime_shaders (Cargo.toml) compiles the Metal shaders at run time,
  # so Xcode's metal is not needed and the build stays pure.
  # `--measure` reads the memory with ps. On Linux it comes from procps; on macOS it is the OS's
  # /bin/ps (nixpkgs' ps lacks the entitlement to read another field than its own: `rss` fails).
  postFixup = ''
    wrapProgram $out/bin/lievre-gpui-gallery \
      --set-default LIEVRE_FONT_DIR ${fonts} \
      ${lib.optionalString stdenv.hostPlatform.isLinux "--suffix LD_LIBRARY_PATH : ${lib.makeLibraryPath linuxLibs}"} \
      ${lib.optionalString stdenv.hostPlatform.isLinux "--prefix PATH : ${lib.makeBinPath [ ps ]}"}
  '';
  passthru = { inherit fonts; };
  meta = {
    description = "lievre の部品を GPUI で描く crate と、その見本の窓";
    homepage = "https://github.com/shiroinock/lievre";
    mainProgram = "lievre-gpui-gallery";
    platforms = [
      "aarch64-darwin"
      "x86_64-linux"
      "aarch64-linux"
    ];
  };
}
