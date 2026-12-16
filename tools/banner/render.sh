#!/usr/bin/env bash
# Rebuilds banner.jpg, the README's first picture (and the plugin overview page's display picture).
# Renders each type with SolidCraft's own renderer, crops the renders, lays them out in
# banner.html beside the title and the plugin icon, and screenshots that at 3200 x 1800 (16:9, the shape of the plugin overview's cards).
# Needs: a SolidCraft 0.55+ solidcraft-cli (set CLI), Python 3 with Pillow, Node with Playwright,
# and the Inter / Inter Display and JetBrains Mono fonts.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
CLI=${CLI:-solidcraft-cli}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
# name type params yaw pitch zoom colours...
shots=(
  "propeller propeller {} 0.5 0.6 2.0 #eef2f6"
  "marine marine {} 0.5 0.6 2.1 #c8893a"
  "hs marine-high-speed {} 0.6 0.55 2.3 #b9c4cf"
  "toroidal toroidal {} 0.5 0.6 2.7 #ff8a3d"
  "fan ducted-fan {} 0.5 1.0 2.4 #4da3ff #9aa8b8"
  "wind wind-turbine {} 0.5 0.6 2.0 #f3f4f0"
)
for s in "${shots[@]}"; do
  read -r name type params yaw pitch zoom colours <<< "$s"
  python3 "$here/make.py" "$type" "$params" "$out/$name.json" "$yaw" "$pitch" "$zoom" $colours > /dev/null
  "$CLI" render "$out/$name.json" --setup Banner --out "$out/r-$name.png" --width 800 --height 800 \
    --transparent --overwrite --timeout 900 > "$out/$name.log" 2>&1 &
done
wait
python3 - "$out" "$here" "$root" <<'PY'
import sys
from PIL import Image
out, here, root = sys.argv[1:]
for n in ["propeller", "marine", "hs", "toroidal", "fan", "wind"]:
    im = Image.open(f"{out}/r-{n}.png")
    im.crop(im.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox()).save(f"{out}/c-{n}.png")
icon = open(f"{root}/icons/plugin.svg").read().strip()
open(f"{out}/banner.html", "w").write(open(f"{here}/banner.html").read().replace("ICON", icon))
PY
node - "$out" <<'JS'
const { chromium } = require('playwright');
(async () => {
  const out = process.argv[2];
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 2 });
  await p.goto('file://' + out + '/banner.html');
  await (await p.$('#b')).screenshot({ path: out + '/banner.png' });
  await b.close();
})();
JS
python3 -c "from PIL import Image; Image.open('$out/banner.png').convert('RGB').save('$root/banner.jpg', quality=90, optimize=True, progressive=True)"
echo "wrote banner.jpg"
