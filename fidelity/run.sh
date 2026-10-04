#!/bin/sh
# Web vs native fidelity for kitchensink stories, end to end.
#
# Usage: fidelity/run.sh <slot> <Comp/Story[@width],...> [light|dark|both]
#
#   1. web shots of each story (fidelity/shoot-web.mjs, needs the web server: fidelity/serve.sh)
#   2. native shots with `kitchensink shot <Comp/Story>` at the web PNG's CSS size (PNG px / 2)
#   3. fidelity/compare.py: scores (% of pixels whose channel difference exceeds 24) + web | native | diff sheets
#
# Everything lands in .tmp/fid/<slot>/{web,native,out}; look at out/*.sheet.png, not only the numbers.
# Env: FIDELITY_PORT (web server port, default 5199); CARGO_TARGET_DIR (as for cargo); KS_FEATURES (build only these
# kitchensink categories, e.g. `basics`; default: all).
set -eu

if [ $# -lt 2 ]; then
  sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
fi
slot=$1
list=$2
themes=${3:-both}

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
port=${FIDELITY_PORT:-5199}
out=.tmp/fid/$slot
rm -rf "$out"
mkdir -p "$out/web" "$out/native"

if ! curl -fsS -o /dev/null "http://localhost:$port/"; then
  echo "fidelity: no web server on :$port; start one with \`FIDELITY_PORT=$port fidelity/serve.sh\`" >&2
  exit 1
fi

if [ -n "${KS_FEATURES:-}" ]; then
  features="--no-default-features --features $KS_FEATURES,shot"
else
  features=""
fi
# shellcheck disable=SC2086 # $features is a word list
cargo build --release -q -p kitchensink $features
ks="${CARGO_TARGET_DIR:-$root/target}/release/kitchensink"

FIDELITY_PORT=$port node fidelity/shoot-web.mjs "$out/web" "$list" "$themes"

case $themes in
  both) theme_list="light dark" ;;
  *) theme_list=$themes ;;
esac
for item in $(echo "$list" | tr ',' ' '); do
  story=${item%%@*}
  file=$(echo "$story" | sed 's|/|--|')
  for theme in $theme_list; do
    web="$out/web/$file--$theme.png"
    if [ ! -f "$web" ]; then
      echo "fidelity: no web shot for $story ($theme), skipped" >&2
      continue
    fi
    size=$(python3 -c "from PIL import Image; w, h = Image.open('$web').size; print(round(w / 2), round(h / 2))")
    width=${size% *}
    height=${size#* }
    "$ks" shot "$story" "$out/native/$file--$theme.png" --theme "$theme" --width "$width" --height "$height"
  done
done

python3 fidelity/compare.py "$out/web" "$out/native" "$out/out"
echo "sheets: $out/out/*.sheet.png"
