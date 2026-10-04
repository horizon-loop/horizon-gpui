#!/usr/bin/env bash
set -euo pipefail
# Deploy the app.
export TARGET="${CARGO_TARGET_DIR:-/tmp/target}"
for crate in core text chat; do
  echo "building $crate" # trailing comment
  cargo build -p "horizon-$crate" || exit 1
done
if [ $# -gt 0 ]; then local n=${#1}; fi
url=http://example.com/a#b
count=$((count + 1)); echo 'single $quoted'
