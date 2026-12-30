#!/usr/bin/env bash
# Builds the interface and runs the browser tests against the real server.
set -euo pipefail
cd "$(dirname "$0")/../app"
pnpm build --logLevel warn
pnpm exec playwright test "$@"
