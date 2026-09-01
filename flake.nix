{
  description = "Gothic 3: The Beginning (J2ME) decompilation, resource analysis, and native Rust port environment";

  # Pinned to the same rev as the sibling decomp flakes so the projects share
  # one toolchain closure (bump deliberately, together). Never `path:.` — a
  # git-backed flake ref copies only tracked files into the store, which is why
  # this repository keeps every bulk/derived path git-ignored.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/1559d3daa3ecc813a650b79375ea61b6741b8746";

  outputs =
    { self, nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      runtimeLibraries =
        pkgs: with pkgs; [
          alsa-lib
          libGL
          libpulseaudio
          libxkbcommon
          udev
          vulkan-loader
          wayland
          libx11
          libxcursor
          libxi
          libxrandr
        ];
    in
    {
      apps = forAllSystems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          # Binary resources live in the private `gothic-resources` repository
          # (this repo is CC0 and resource-free). The app takes the resources
          # location explicitly — a local checkout path or a git URL — copies
          # `originals/` into git-ignored `_originals/`, and verifies every
          # payload against builds.toml. No location is ever baked into the repo.
          #   nix run .#fetch-resources -- ../gothic-resources
          #   nix run .#fetch-resources -- git@github.com:OWNER/gothic-resources.git
          #   GOTHIC_RESOURCES=... nix run .#fetch-resources
          fetchResources = {
            type = "app";
            program = toString (
              pkgs.writeShellScript "fetch-resources" ''
                set -euo pipefail
                if [ ! -f java/reconstruction/builds.toml ]; then
                  echo "run from the repository root" >&2
                  exit 1
                fi
                source="''${1:-''${GOTHIC_RESOURCES:-}}"
                if [ -z "$source" ]; then
                  echo "usage: nix run .#fetch-resources -- <checkout-path-or-git-url>" >&2
                  echo "   or: GOTHIC_RESOURCES=<same> nix run .#fetch-resources" >&2
                  exit 1
                fi
                if [ -d "$source" ]; then
                  resources=$source
                else
                  tmp=$(${pkgs.coreutils}/bin/mktemp -d)
                  trap 'rm -rf "$tmp"' EXIT
                  ${pkgs.git}/bin/git clone --quiet --depth 1 "$source" "$tmp/resources"
                  resources=$tmp/resources
                fi
                ${pkgs.python3}/bin/python3 tools/originals/fetch.py "$resources"
              ''
            );
            meta.description = "Materialize and verify the binary resources from an explicit checkout path or git URL";
          };
        in
        {
          fetch-resources = fetchResources;
          default = fetchResources;
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          libraries = runtimeLibraries pkgs;
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              # Rust implementation and native debugging.
              cargo
              cargo-nextest
              clippy
              rust-analyzer
              rustc
              rustfmt
              clang
              cmake
              gdb
              lld
              mold
              pkg-config

              # Java ME bytecode inspection and decompilation.
              cfr
              jadx
              jdk17_headless
              # Exact external rendering inputs for the FreeJ2ME frame oracle.
              # Keep these in the shell closure; the capture still verifies their
              # file hashes before it accepts a reference frame.
              jdk21
              dejavu_fonts
              fontconfig

              # In-process audio output (cpal -> libasound via pkg-config).
              alsa-lib

              # Archive, binary, image, and resource inspection.
              binutils
              diffutils
              file
              ffmpeg
              hexyl
              imagemagick
              jq
              p7zip
              pngcheck
              python3
              ripgrep
              sox
              sqlite
              timidity
              tree
              unzip
              which
              xxd
              zip

              # Browser play page and Rust/WASM.
              binaryen
              chromium
              firefox
              geckodriver
              nodejs
              pnpm
              wasm-bindgen-cli
              wasm-pack
              wasm-tools

              # Workspace utilities.
              git
              just
              nixfmt
            ];

            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
            JAVA_HOME = "${pkgs.jdk17_headless}";
            GOTHIC_JAVAME_JAVA_HOME = "${pkgs.jdk21}";
            GOTHIC_JAVAME_FONT = "${pkgs.dejavu_fonts}/share/fonts/truetype/DejaVuSans.ttf";
            PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH = "${pkgs.chromium}/bin/chromium";
            FIREFOX_EXECUTABLE_PATH = "${pkgs.firefox}/bin/firefox";
            GECKODRIVER_EXECUTABLE_PATH = "${pkgs.geckodriver}/bin/geckodriver";
            PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";
            RUST_BACKTRACE = "1";

            shellHook = ''
              echo "Gothic 3: The Beginning — J2ME recovery environment"
              echo "  bootstrap: just bootstrap <gothic-resources checkout>"
              echo "  verify:    just originals-verify"
              echo "  test:      cargo test --workspace"
              echo "  all gates: just check"
            '';
          };
        }
      );

      formatter = forAllSystems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        pkgs.writeShellApplication {
          name = "gothic-nix-format";
          runtimeInputs = [ pkgs.nixfmt ];
          text = ''
            if [ "$#" -eq 0 ]; then
              nixfmt flake.nix
            else
              nixfmt "$@"
            fi
          '';
        }
      );
    };
}
