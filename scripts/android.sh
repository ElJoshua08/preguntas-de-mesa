#!/usr/bin/env bash
# Builds the APK inside the devbox. Usage: scripts/android.sh debug|release [target...]
set -euo pipefail
cd "$(dirname "$0")/../app"
[ -f /cache/android/env.sh ] && . /cache/android/env.sh
mode=${1:-debug}
shift || true
targets=("${@:-aarch64}")
flags=(--apk --target "${targets[@]}")
[ "$mode" = debug ] && flags+=(--debug)
pnpm tauri android build "${flags[@]}"
find src-tauri/gen/android/app/build/outputs -name '*.apk' -exec ls -la {} +
