#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

if [[ $# -gt 0 ]]; then
  printf '%s\n' "The editor task takes no arguments." >&2
  exit 2
fi

# The editor workspace can move to the repository root, so follow whichever
# manifest owns the crates.
if [[ -f "$root/editor/Cargo.toml" ]]; then
  cd "$root/editor"
else
  cd "$root"
fi

cargo build -p slop-ovl
exec cargo run -p slop-editor
