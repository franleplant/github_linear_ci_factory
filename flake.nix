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
        default = pkgs.mkShell ({
          packages = [
            # Rust itself is pinned in rust-toolchain.toml, because Kani needs rustup too.
            pkgs.rustup
            pkgs.nodejs_22
            pkgs.postgresql_16
            pkgs.jdk21_headless
            # What serves repositories. The server runs it, so installations need it as well.
            pkgs.git
            pkgs.openssl
            # What people sign with, to compare with. The tests of Git over SSH use ssh as well.
            pkgs.gnupg
            pkgs.git-lfs
            pkgs.openssh
            pkgs.ffmpeg-headless
            pkgs.python3
            # spec/check.sh unpacks its own pinned Lean, which is newer than the one in nixpkgs.
            pkgs.zstd
          ] ++ nixpkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
            # What the runner isolates steps with. A machine that runs work needs them too.
            pkgs.bubblewrap
            pkgs.util-linux
            pkgs.skopeo
            pkgs.umoci
            # A service like S3, to test keeping files in one.
            pkgs.garage_2
          ];
          # scripts/*.sh look for this, so that they enter the environment once.
          IN_DEV_ENV = "1";
          TLA2TOOLS_JAR = "${pkgs.tlaplus}/share/java/tla2tools.jar";
          # @playwright/test in web/package.json has to be the same version as this.
          PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers}";
          PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";
          # It looks for libraries where Ubuntu has them. These browsers bring their own.
          PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "1";
        } // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          # WebKit does not start without something to draw with. This draws in software.
          __EGL_VENDOR_LIBRARY_DIRS = "${pkgs.mesa}/share/glvnd/egl_vendor.d";
          LIBGL_DRIVERS_PATH = "${pkgs.mesa}/lib/dri";
          LIBGL_ALWAYS_SOFTWARE = "1";
          # Without these, the engine of Safari stops at any page with a video.
          GST_PLUGIN_SYSTEM_PATH_1_0 = pkgs.lib.makeSearchPathOutput "lib" "lib/gstreamer-1.0" (with pkgs.gst_all_1; [ gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav ]);
        });
      } // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
        # For scripts/reader.sh: a desktop without a screen, and the screen reader that people use on it.
        reader = pkgs.mkShell {
          packages = [ pkgs.orca pkgs.xvfb pkgs.openbox pkgs.xdotool pkgs.dbus pkgs.glib.bin ];
          AT_SPI = pkgs.at-spi2-core;
          SESSION = "${pkgs.dbus}/share/dbus-1/session.conf";
          SCHEMAS = "${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}";
        };
      } // nixpkgs.lib.optionalAttrs (pkgs.stdenv.hostPlatform.system == "x86_64-linux") {
        # For scripts/other_systems.sh. Only places, because these packages would take over the compiler.
        other-systems = pkgs.mkShell {
          packages = [ pkgs.rustup ];
          MINGW = pkgs.pkgsCross.mingwW64.stdenv.cc;
          PTHREADS = pkgs.pkgsCross.mingwW64.windows.pthreads;
          WINE = pkgs.wineWow64Packages.minimal;
          ZIG = pkgs.zig;
        };
      });
    };
}
