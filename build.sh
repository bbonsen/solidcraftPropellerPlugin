#!/usr/bin/env bash
# Builds propellers-<version>.zip, ready for SolidCraft's Preferences > Plugins > Install plugin…
# The version is Cargo.toml's. Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-tools
set -euo pipefail
cd "$(dirname "$0")"
VERSION=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
ZIP="propellers-$VERSION.zip"
cargo test --quiet
python3 tools/manifest.py
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/propellers.wasm -o package/propellers.wasm
wasm-tools validate package/propellers.wasm
mkdir -p package/icons
cp icons/*.svg package/icons/
rm -f "$ZIP"
VERSION="$VERSION" ZIP="$ZIP" python3 - <<'PY'
import glob, os, zipfile
root = f"propellers-{os.environ['VERSION']}"
with zipfile.ZipFile(os.environ["ZIP"], "w", zipfile.ZIP_DEFLATED) as z:
    for f in ("plugin.json", "propellers.wasm"):
        z.write(f"package/{f}", f"{root}/{f}")
    z.write("LICENSE", f"{root}/LICENSE")
    for svg in sorted(glob.glob("package/icons/*.svg")):
        z.write(svg, f"{root}/icons/" + os.path.basename(svg))
PY
echo "built $ZIP"
