{
  description = "Everything needed to build and check this repository, at one pinned version";

  # A plain address, because some of the places we work in cannot reach GitHub's API.
  # To update: put the newest commit of the nixos-26.11 branch here, then run `nix flake lock`.
  inputs.nixpkgs.url = "https://codeload.github.com/NixOS/nixpkgs/tar.gz/1fbe61b5b2777efca71359c92e61e1a638760997";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
      each = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = [
            # Rust itself is pinned in rust-toolchain.toml, because Kani needs rustup too.
            pkgs.rustup
            pkgs.nodejs_22
            pkgs.postgresql_16
            pkgs.jdk21_headless
            # What serves repositories. The server runs it, so installations need it as well.
            pkgs.git
            pkgs.ffmpeg-headless
            pkgs.python3
            # spec/check.sh unpacks its own pinned Lean, which is newer than the one in nixpkgs.
            pkgs.zstd
          ];
          # scripts/*.sh look for this, so that they enter the environment once.
          IN_DEV_ENV = "1";
          TLA2TOOLS_JAR = "${pkgs.tlaplus}/share/java/tla2tools.jar";
          # @playwright/test in web/package.json has to be the same version as this.
          PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers-chromium}";
          PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";
        };
      });
    };
}
