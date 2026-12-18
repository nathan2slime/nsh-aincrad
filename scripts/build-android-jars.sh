#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"

# Detect the latest installed Android SDK.
if [[ -z "${ANDROID_JAR:-}" ]]; then
  if [[ ! -d "$sdk/platforms" ]]; then
    echo "Android SDK not found."
    exit 1
  fi

  android_jar="$(
    find "$sdk/platforms" -name android.jar -type f |
      sort -V |
      tail -n 1
  )"
else
  android_jar="$ANDROID_JAR"
fi

if [[ ! -f "$android_jar" ]]; then
  echo "android.jar not found."
  exit 1
fi

echo "Using Android SDK: $android_jar"

classes="$(mktemp -d)"
trap 'rm -rf "$classes"' EXIT

sources="$root/android/com/asuna/mediadetection"

javac --release 11 \
  -classpath "$android_jar" \
  -d "$classes/core" \
  "$sources/MediaDetectionService.java" \
  "$sources/MediaSessions.java"

jar cf "$classes/aincrad-core.jar" \
  -C "$classes/core" .

javac --release 11 \
  -classpath "$android_jar:$classes/core" \
  -d "$classes/monitor" \
  "$sources/MediaMonitorService.java" \
  "$sources/MediaMonitorEvents.java"

jar cf "$classes/aincrad-background-monitor.jar" \
  -C "$classes/monitor" .

if jar tf "$classes/aincrad-core.jar" | grep -q 'MediaMonitorService'; then
  echo "Foreground service leaked into the snapshot-only JAR."
  exit 1
fi

mv "$classes/aincrad-core.jar" "$root/android/aincrad-core.jar"
mv "$classes/aincrad-background-monitor.jar" "$root/android/aincrad-background-monitor.jar"

echo "Android JARs built successfully."