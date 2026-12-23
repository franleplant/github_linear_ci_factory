# Sourced by the other scripts: runs them inside the pinned environment when Nix is here. Without
# Nix they use whatever is installed, which CI does not.
if [ -z "${IN_DEV_ENV:-}" ] && command -v nix >/dev/null; then
  exec nix develop "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" --command "$0" "$@"
fi
