#!/bin/sh
# Serves single web HorizonUI preview stories for fidelity/run.sh: http://localhost:$FIDELITY_PORT/?c=<Comp>&s=<Story>
# &theme=light|dark[&w=<px>] (default port 5199). Stories, React and the vite plugin all come from the web repo
# ../horizon-ui (needs its node_modules); this folder installs nothing.
# Builds the web library's CSS into fidelity/web/horizon-ui.css first if it is missing (delete it to rebuild after the
# web styles change). Runs in the foreground; stop with Ctrl-C.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dom=$(cd "$here/../../horizon-ui" && pwd)
if [ ! -f "$here/web/horizon-ui.css" ]; then
  (cd "$dom" && node_modules/.bin/tailwindcss -i src/styles/index.css -o "$here/web/horizon-ui.css")
fi
cd "$here/web"
exec "$dom/node_modules/.bin/vite" --config vite.config.mts
