{
  inputs = {
    nixpkgs = {
      url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    };
    utils = {
      url = "github:numtide/flake-utils";
    };
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    spacetimedb = {
      url = "github:clockworklabs/SpacetimeDB/v2.6.1";
      inputs = {
        nixpkgs.follows = "nixpkgs";
        rust-overlay.follows = "rust-overlay";
      };
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      utils,
      rust-overlay,
      spacetimedb,
    }:
    utils.lib.eachSystem [ "aarch64-linux" "x86_64-linux" ] (
      system:
      let
        # Use rust overlay to override rust from nixpkgs to the latest nightly rust
        # (and also tools: cargo + clippy)
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
          config.allowUnfree = true;
        };

        rustBuildInputs = with pkgs; [
          (rust-bin.fromRustupToolchainFile ./rust-toolchain.toml)
          mold
          pkg-config
        ];

        pythonWithTestLibs = pkgs.python3.withPackages (
          ps: with ps; [
            pytest
            requests
          ]
        );

        requiredLibsLinux = with pkgs; [
          libudev-zero
          alsa-lib
          vulkan-loader

          libX11
          libXcursor
          libXrandr
          libXi

          libxkbcommon

          freetype
          fontconfig
          expat
          libGL
          wayland
          openssl

          # Chromium (CEF) for the desktop client's embedded HUD, the
          # `native-hud` feature of adventuresim-tactical-client.
          nss
          nspr
          glib
          dbus
          atk
          at-spi2-atk
          at-spi2-core
          cups
          libdrm
          libgbm
          pango
          cairo
          gtk3
          libXcomposite
          libXdamage
          libXext
          libXfixes
          libxcb
          libxshmfence
        ];

        # IDE/shell dependencies
        developPrograms =
          (with pkgs; [
            cargo-edit
            rust-analyzer-unwrapped
            just
            pythonWithTestLibs
            wasm-bindgen-cli_0_2_126
            nodejs
            binaryen
            tracy
          ]) ++ [spacetimedb.packages.${system}.spacetime];

        mkLinuxLdLibraryPathExport = libs: ''
          FLAKE_LIBDIR="${pkgs.lib.makeLibraryPath libs}"
          RUST_LIBDIR=$(rustc --print target-libdir)
          export LD_LIBRARY_PATH="$LD_LIBRARY_PATH:$FLAKE_LIBDIR:$RUST_LIBDIR:target/debug/deps:target/debug:${pkgs.stdenv.cc.cc.lib}/lib"
        '';
      in
      {
        # `nix develop`
        devShells.default = pkgs.mkShell rec {
          nativeBuildInputs = developPrograms ++ rustBuildInputs;
          buildInputs = requiredLibsLinux;

          shellHook = ''
            ${mkLinuxLdLibraryPathExport buildInputs}
            # libcef.so for the client's `native-hud` feature, exported there
            # by `export-cef-dir` (see adventuresim-tactical-client/Cargo.toml).
            export CEF_PATH="$HOME/.local/share/cef"
            export LD_LIBRARY_PATH="$LD_LIBRARY_PATH:$CEF_PATH"
          '';
        };
        devShells.mdbook = pkgs.mkShell {
          nativeBuildInputs = with pkgs; [
            mdbook
            mdbook-linkcheck
          ];
        };
      }
    );
}
