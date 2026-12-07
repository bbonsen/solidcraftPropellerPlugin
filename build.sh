#!/usr/bin/env bash
# Builds propellers-0.5.0.zip, ready for SolidCraft's Preferences > Plugins > Install plugin…
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-tools
set -euo pipefail
cd "$(dirname "$0")"
cargo test --quiet
python3 tools/manifest.py
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/propellers.wasm -o package/propellers.wasm
wasm-tools validate package/propellers.wasm
mkdir -p package/icons
cp icons/*.svg package/icons/
rm -f propellers-0.5.0.zip
python3 - <<'PY'
import glob, os, zipfile
with zipfile.ZipFile("propellers-0.5.0.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for f in ("plugin.json", "propellers.wasm"):
        z.write(f"package/{f}", f"propellers-0.5.0/{f}")
    z.write("LICENSE", "propellers-0.5.0/LICENSE")
    for svg in sorted(glob.glob("package/icons/*.svg")):
        z.write(svg, "propellers-0.5.0/icons/" + os.path.basename(svg))
PY
echo "built propellers-0.5.0.zip"
