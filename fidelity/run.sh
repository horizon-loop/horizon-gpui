#!/bin/sh
# Web vs native fidelity for kitchensink stories, end to end.
#
# Usage: fidelity/run.sh <slot> <Comp/Story[@width],...> [light|dark|both]
#
#   1. web shots of each story (fidelity/shoot-web.mjs, needs the web server: fidelity/serve.sh), in the shot mode
#      fidelity/stories.txt gives it (story box, `@width` block, or `vp=WxH` viewport); `DarkTheme` stories dark only
#   2. native shots of each web shot with `kitchensink shot <Comp/Story>` at the web PNG's CSS size (PNG px / 2)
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
# The slot names a directory this script deletes (`rm -rf .tmp/fid/<slot>`): letters, digits, `_` and `-` only.
case $slot in
  '' | *[!A-Za-z0-9_-]*)
    echo "fidelity: slot must match ^[A-Za-z0-9_-]+\$, got '$slot'" >&2
    exit 2
    ;;
esac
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

# A PNG's CSS size (px / 2); the path goes in as an argument, never spliced into the code.
css_size='import sys; from PIL import Image; w, h = Image.open(sys.argv[1]).size; print(round(w / 2), round(h / 2))'
# One native shot per web shot (<Comp>--<Story>--<theme>.png), at its size.
for web in "$out"/web/*.png; do
  [ -f "$web" ] || continue
  file=$(basename "$web" .png)
  theme=${file##*--}
  stem=${file%--*}
  story=$(echo "$stem" | sed 's|--|/|')
  size=$(python3 -c "$css_size" "$web")
  "$ks" shot "$story" "$out/native/$file.png" --theme "$theme" --width "${size% *}" --height "${size#* }"
done

python3 fidelity/compare.py "$out/web" "$out/native" "$out/out"
echo "sheets: $out/out/*.sheet.png"
