#!/usr/bin/env bash
# Build VELEHO 3.0 as a self-contained static WebGL2 site in dist/.
# Requirements:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <matching your wasm-bindgen version>
# Optional: binaryen's `wasm-opt` for a smaller download.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
  echo "Missing wasm target. Run: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "Missing wasm-bindgen CLI. Run: cargo install wasm-bindgen-cli" >&2
  exit 1
fi

TARGET_DIR="target/wasm32-unknown-unknown/release"
cargo build --release --target wasm32-unknown-unknown

rm -rf dist
mkdir -p dist
wasm-bindgen --target web --out-dir dist --out-name veleho "$TARGET_DIR/veleho.wasm"
cp -r assets dist/assets
cp web/index.html dist/index.html
cp web/manifest.webmanifest dist/manifest.webmanifest
touch dist/.nojekyll

if command -v wasm-opt >/dev/null 2>&1; then
  echo "Optimising wasm with wasm-opt -Oz (optional)…"
  wasm-opt -Oz dist/veleho_bg.wasm -o dist/veleho_bg.wasm
fi

echo
echo "Web build ready in dist/."
echo "Serve it over HTTP (ES modules do not run from file://), for example:"
echo "  python3 -m http.server 8080 --directory dist"
echo "Then open http://localhost:8080/ in a WebGL2 browser."
