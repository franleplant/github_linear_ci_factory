#!/usr/bin/env bash
# Tries the command line program and the runner as they are on other systems, from Linux on x86-64
# (MCP-17, CI-22):
#   Windows: builds them and runs their tests through those programs, with Wine in place of Windows.
#   macOS: compiles them for both kinds of Mac, and runs nothing, because that needs a Mac.
# Fetches about 2 GB the first time. Arguments go to the tests, such as the name of one.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -z "${MINGW:-}" ]; then
  exec nix --extra-experimental-features "nix-command flakes" develop .#other-systems -c "$0" "$@"
fi
export CARGO_INCREMENTAL=0
rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin x86_64-apple-darwin
own=$(mktemp -d)
# Wine reads the words it is given as this locale says.
export WINEPREFIX="$own/wine" WINEDEBUG=-all LC_ALL=C.UTF-8
trap '"$WINE/bin/wineserver" -k || true; rm -rf "$own"' EXIT

# Zig has the headers of macOS. It names systems in its own way, and does not know all of clang's options.
for kind in aarch64 x86_64; do
  cat >"$own/$kind-cc" <<END
#!/usr/bin/env bash
args=() skip=
for x in "\$@"; do
  if [ -n "\$skip" ]; then skip=; continue; fi
  case "\$x" in
    --target=* | -mmacosx-version-min=* | -gdwarf-*) ;;
    -arch | -isysroot | -target) skip=1 ;;
    *) args+=("\$x") ;;
  esac
done
exec "$ZIG/bin/zig" cc -target $kind-macos "\${args[@]}"
END
done
printf '#!/usr/bin/env bash\nexec "%s/bin/zig" ar "$@"\n' "$ZIG" >"$own/ar"
chmod +x "$own"/*
for kind in aarch64 x86_64; do
  env SDKROOT="$own" "CC_${kind}_apple_darwin=$own/$kind-cc" "AR_${kind}_apple_darwin=$own/ar" \
    ZIG_GLOBAL_CACHE_DIR="$own/zig" CARGO_TARGET_DIR=target/other \
    cargo clippy -q -p cli -p runner --target "$kind-apple-darwin" -- -D warnings
  echo "They compile for macOS on $kind."
done

(
  export PATH="$MINGW/bin:$PATH" CARGO_TARGET_DIR=target/other AWS_LC_SYS_PREBUILT_NASM=1
  # By name, because the environment names the compiler for this machine.
  export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
  export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
  export CFLAGS_x86_64_pc_windows_gnu="-isystem $PTHREADS/include" RUSTFLAGS="-L native=$PTHREADS/lib"
  cargo clippy -q -p runner --target x86_64-pc-windows-gnu -- -D warnings
  cargo build -q -p cli -p runner --target x86_64-pc-windows-gnu
)
echo "They are built for Windows."
# Stays while the tests run, so that each command starts at once.
mkdir "$WINEPREFIX"
"$WINE/bin/wineserver" -p </dev/null >/dev/null 2>&1
"$WINE/bin/wine" wineboot -i </dev/null >/dev/null 2>&1
export PROGRAM="$WINE/bin/wine $PWD/target/other/x86_64-pc-windows-gnu/debug/plumbline.exe"
cargo test -q -p cli --test program --test offline --no-fail-fast "$@"
echo "The command line program passes its tests as the one for Windows."
export RUNNER="$WINE/bin/wine $PWD/target/other/x86_64-pc-windows-gnu/debug/runner.exe"
cargo test -q -p runner --test directly -- --ignored a_step_runs_directly_on_windows
echo "The runner passes its test as the one for Windows."
