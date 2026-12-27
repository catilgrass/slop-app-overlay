#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"

usage() {
  printf 'Usage: %s [android|editor]...\n' "${BASH_SOURCE[0]}" >&2
  printf 'Writes the selected artifacts into build/; with no parts, exports both.\n' >&2
}

export_android=0
export_editor=0
for part in "$@"; do
  case "$part" in
    android) export_android=1 ;;
    editor) export_editor=1 ;;
    *)
      printf 'Unknown export part: %s\n' "$part" >&2
      usage
      exit 2
      ;;
  esac
done

if [[ "$export_android" == 0 && "$export_editor" == 0 ]]; then
  export_android=1
  export_editor=1
fi

if [[ "$export_android" == 1 ]]; then
  for name in ANDROID_KEYSTORE_FILE ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
    if [[ -z "${!name:-}" ]]; then
      printf 'Android export needs %s.\n' "$name" >&2
      exit 1
    fi
  done

  keystore="$ANDROID_KEYSTORE_FILE"
  if [[ ! -f "$keystore" ]]; then
    printf 'Android keystore file does not exist: %s\n' "$keystore" >&2
    exit 1
  fi
  keystore="$(cd -- "$(dirname -- "$keystore")" && pwd)/$(basename -- "$keystore")"

  apk_dir="$root/app/host/build/outputs/apk/release"
  # Signed and unsigned release APKs have different names; remove both so
  # this export cannot pick up an APK left by an earlier build.
  rm -f "$apk_dir/host-release.apk" "$apk_dir/host-release-unsigned.apk"

  printf 'Building the signed host release APK.\n' >&2
  (
    cd "$root/app"
    ./gradlew --no-daemon :host:assembleRelease \
      "-Pandroid.injected.signing.store.file=$keystore" \
      "-Pandroid.injected.signing.store.password=$ANDROID_KEYSTORE_PASSWORD" \
      "-Pandroid.injected.signing.key.alias=$ANDROID_KEY_ALIAS" \
      "-Pandroid.injected.signing.key.password=$ANDROID_KEY_PASSWORD"
  ) >&2

  signed_apk="$apk_dir/host-release.apk"
  if [[ ! -f "$signed_apk" ]]; then
    printf 'The release build did not produce a signed APK at %s.\n' "$signed_apk" >&2
    exit 1
  fi

  mkdir -p "$root/build"
  cp "$signed_apk" "$root/build/slop-host.apk"
  printf '%s\n' "$root/build/slop-host.apk"
fi

if [[ "$export_editor" == 1 ]]; then
  if [[ "$(uname -s)" != "Linux" ]]; then
    printf 'The shell export packages the Linux editor.\n' >&2
    exit 1
  fi

  printf 'Building the Rust release binaries.\n' >&2
  (
    cd "$root/editor"
    cargo build --release --locked -p slop-editor -p slop-cli -p slop-ovl
  ) >&2

  stage="$(mktemp -d)"
  trap 'rm -rf "$stage"' EXIT

  install -m 0755 "$root/editor/target/release/slop-editor" "$stage/slop-editor"
  install -m 0755 "$root/editor/target/release/slop-ovl" "$stage/slop-ovl"
  install -m 0755 "$root/editor/target/release/slop" "$stage/slop"

  mkdir -p "$root/build"
  archive="$root/build/slop-editor-linux.tar.gz"
  tar -C "$stage" -czf "$archive" slop-editor slop-ovl slop
  printf '%s\n' "$archive"
fi
