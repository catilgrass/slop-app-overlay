#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"
host_package="com.catilgrass.slopovl"
host_service="com.catilgrass.slopovl/com.catilgrass.slopovl.SlopAccessibilityService"
host_service_short="com.catilgrass.slopovl/.SlopAccessibilityService"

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
  # Waydroid and emulators are not the physical test phone.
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

# A package update can leave the accessibility binding stale. Capture the
# previous state before installing so an enabled service can be refreshed.
enabled_services="$(adb -s "$serial" shell settings get secure enabled_accessibility_services | tr -d '\r')"
accessibility_enabled="$(adb -s "$serial" shell settings get secure accessibility_enabled | tr -d '\r')"
was_enabled=0
shares_accessibility=0
if [[ "$accessibility_enabled" == "1" && -n "$enabled_services" && "$enabled_services" != "null" ]]; then
  IFS=':' read -r -a services <<< "$enabled_services"
  for service in "${services[@]}"; do
    # Android may persist the accessibility component with an abbreviated class name.
    if [[ "$service" == "$host_service" || "$service" == "$host_service_short" ]]; then
      was_enabled=1
    elif [[ -n "$service" ]]; then
      shares_accessibility=1
    fi
  done
fi

printf 'Building the host and sample debug APKs.\n'
(
  cd "$root/app"
  ./gradlew :host:assembleDebug :sample:assembleDebug
)

host_apk="$root/app/host/build/outputs/apk/debug/host-debug.apk"
sample_apk="$root/app/sample/build/outputs/apk/debug/sample-debug.apk"
for apk in "$host_apk" "$sample_apk"; do
  if [[ ! -f "$apk" ]]; then
    printf 'Expected APK not found: %s\n' "$apk" >&2
    exit 1
  fi
done

printf 'Installing the debug APKs on %s.\n' "$serial"
adb -s "$serial" install -r "$host_apk"
adb -s "$serial" install -r "$sample_apk"

if [[ "$was_enabled" == 1 ]]; then
  if [[ "$shares_accessibility" == 0 ]]; then
    printf 'Refreshing the overlay accessibility service.\n'
    # Android must observe the service as removed before it can bind the
    # replaced package.
    adb -s "$serial" shell settings delete secure enabled_accessibility_services >/dev/null
    adb -s "$serial" shell settings put secure accessibility_enabled 0 >/dev/null
    sleep 1
    adb -s "$serial" shell settings put secure enabled_accessibility_services "$host_service"
    adb -s "$serial" shell settings put secure accessibility_enabled 1
    sleep 1
  else
    printf '%s\n' "The overlay service was enabled with other accessibility services, so its settings were left alone." >&2
    printf '%s\n' "If the overlay does not start, toggle the host service in system accessibility settings." >&2
  fi
fi

if ! adb -s "$serial" shell am start -n "$host_package/.MainActivity" >/dev/null; then
  printf '%s\n' "The APKs were installed, but the host app could not be opened." >&2
fi

printf 'Installed the host and sample debug APKs on %s.\n' "$serial"
