#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"
host_package="com.catilgrass.slopovl"

if [[ $# -gt 1 ]]; then
  printf 'Usage: %s [ADB_SERIAL]\n' "${BASH_SOURCE[0]}" >&2
  exit 2
fi

if ! command -v adb >/dev/null 2>&1; then
  printf '%s\n' "adb was not found on PATH. Install the Android platform tools." >&2
  exit 1
fi

serial="${1:-${ANDROID_SERIAL:-${ADB_SERIAL:-}}}"
if [[ -z "$serial" ]]; then
  phones="$(adb devices -l | awk 'NR > 1 && $2 == "device" && $0 !~ /WayDroid|waydroid|emulator-/ { print $1 }')"
  if [[ -z "$phones" ]]; then
    printf '%s\n' "No usable phone found. Connect it with USB debugging enabled." >&2
    adb devices -l >&2 || true
    exit 1
  fi
  if [[ "$phones" == *$'\n'* ]]; then
    printf '%s\n' "Multiple phones found. Pass a serial or set ANDROID_SERIAL." >&2
    adb devices -l >&2 || true
    exit 1
  fi
  serial="$phones"
fi

if [[ "$(adb -s "$serial" get-state 2>/dev/null || true)" != "device" ]]; then
  printf 'Phone %s is not ready.\n' "$serial" >&2
  exit 1
fi

if ! adb -s "$serial" shell run-as "$host_package" true >/dev/null 2>&1; then
  printf 'The debug host is not installed on %s. Run the install task first.\n' "$serial" >&2
  exit 1
fi

stage="/data/local/tmp/slop-hot-$$"
cleanup() {
  adb -s "$serial" shell rm -rf "$stage" >/dev/null 2>&1 || true
}
trap cleanup EXIT

adb -s "$serial" shell "rm -rf '$stage' && mkdir -p '$stage'"
synced=0
for module_dir in "$root"/modules/*/; do
  if [[ ! -d "$module_dir" ]]; then
    continue
  fi
  id="$(basename "$module_dir")"
  if [[ ! -f "$module_dir/module.yaml" || ! -f "$module_dir/ui.xml" ]]; then
    printf 'Skipping %s: module.yaml and ui.xml are both required.\n' "$id" >&2
    continue
  fi
  files=("module.yaml" "ui.xml")
  if [[ -f "$module_dir/icon.png" ]]; then
    files+=("icon.png")
  fi
  adb -s "$serial" shell "mkdir -p '$stage/$id'"
  for file in "${files[@]}"; do
    adb -s "$serial" push "$module_dir$file" "$stage/$id/$file" >/dev/null
  done
  remote="run-as $host_package sh -c 'mkdir -p files/modules/$id && cp $stage/$id/* files/modules/$id/ && echo enabled > files/modules/$id/enabled'"
  adb -s "$serial" shell "$remote"
  printf 'Synced %s.\n' "$id"
  synced=$((synced + 1))
done

if [[ "$synced" == 0 ]]; then
  printf 'No modules found under %s/modules.\n' "$root" >&2
fi

if ! adb -s "$serial" shell am start -n "$host_package/.MainActivity" >/dev/null; then
  printf '%s\n' "The modules were synced, but the host app could not be opened." >&2
fi

printf 'Synced %s module(s) to %s.\n' "$synced" "$serial"
