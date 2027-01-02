#!/bin/sh
# The whole site in _site/, ready to serve from any static host: the pages, the example
# files they show, and the renderer the editor runs. The pages link the examples as
# ../examples/, so index.html and docs.html also open straight from the repository; that
# prefix is rewritten here.
#
# Needs the WebAssembly target once: rustup target add wasm32-unknown-unknown
set -eu
cd "$(dirname "$0")/.."

cargo build --locked --package diagrams-web --profile web --target wasm32-unknown-unknown

rm -rf _site
mkdir -p _site/examples _site/pictures _site/fonts
cp examples/*.svg examples/*.diagram _site/examples/
cp site/pictures/*.svg site/pictures/*.diagram _site/pictures/
cp site/fonts/* _site/fonts/
cp site/*.css site/*.js site/*.mjs site/*.svg site/*.png site/llms.txt _site/
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/diagrams_web.wasm" _site/diagrams.wasm
# Pages caches each file separately. A new example list must load the scripts
# and parser from the same build, even if the previous renderer is still fresh.
# Keep the unversioned files available for standalone use (see llms.txt).
version=$(cat _site/diagrams.wasm site/*.html site/*.css site/*.mjs site/*.js | cksum | cut -d ' ' -f 1)
for script in editor home; do
  sed -E "s@(diagrams\.wasm|renderer\.mjs|links\.mjs|measure\.mjs)\"@\1?v=$version\"@g" "site/$script.mjs" > "_site/$script.mjs"
done
for page in site/*.html; do
  sed -E -e 's|\.\./examples/|examples/|g' \
         -e "s@(src=\"(editor\.mjs|home\.mjs|highlight\.js)|href=\"(editor\.html|style\.css|home\.css))@\1?v=$version@g" \
         "$page" > "_site/$(basename "$page")"
done
# Any relative link still leaving the site would be broken there.
if grep -n '"\.\./' _site/*.html; then echo "a link still leaves the site" >&2; exit 1; fi
