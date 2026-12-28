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
mkdir -p _site/examples
cp examples/*.svg examples/*.diagram _site/examples/
cp site/*.css site/*.js site/*.mjs site/*.svg site/*.png site/llms.txt _site/
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/diagrams_web.wasm" _site/diagrams.wasm
for page in site/*.html; do
  sed 's|\.\./examples/|examples/|g' "$page" > "_site/$(basename "$page")"
done
# Any relative link still leaving the site would be broken there.
if grep -n '"\.\./' _site/*.html; then echo "a link still leaves the site" >&2; exit 1; fi
