# VELEHO 3.0 — Cinder Gambit

A single-player arcane card game built in Rust with Bevy 0.20.1.

## Requirements

Rust and Cargo (tested with Rust 1.101).

On Linux, Bevy also needs a C compiler, `pkg-config`, X11 development packages and ALSA development files:

```bash
# Fedora
sudo dnf install alsa-lib-devel

# Debian / Ubuntu
sudo apt-get install -y build-essential pkg-config libasound2-dev libx11-dev libxkbcommon-dev libxcursor-dev libxi-dev libxrandr-dev
```

No udev or gamepad development package is required.

## Run on desktop

```bash
cargo run
```

For a release build:

```bash
cargo run --release
```

`./scripts/run.sh` forwards arguments to `cargo run`, including `--release`.

The game looks for its assets in `assets/`. Native development builds find this folder automatically; packaged builds should place `assets/` next to the executable.

## Build for the web

Install the WebAssembly target and `wasm-bindgen-cli` version 0.2.130 (matching `Cargo.lock`):

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
```

Optionally install `wasm-opt` from binaryen for a smaller build.

Build the site:

```bash
./scripts/build_web.sh
```

The output is written to `dist/` with `index.html`, the JavaScript/WASM bundle and `assets/`. Serve it over HTTP:

```bash
python3 -m http.server 8080 --directory dist
```

Then open <http://localhost:8080> in a WebGL2-capable browser.

## Build for mobile

The game is a standard Bevy application and can be wrapped with [cargo-mobile2](https://github.com/tauri-apps/cargo-mobile2):

```bash
cargo install cargo-mobile2
cargo mobile init
cargo android run
# or
cargo ios run
```

Make sure `assets/` is bundled with the app, and use landscape orientation.

## Tests

```bash
cargo test
```
