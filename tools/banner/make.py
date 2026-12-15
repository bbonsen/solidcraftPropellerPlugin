"""make.py <type> <params> <out.json> <yaw> <pitch> <zoom> <colours...>

Writes a SolidCraft command script that builds one type with the given params, colours its
bodies, and saves a render setup named "Banner" whose camera looks at the rotor from (yaw, pitch)
at zoom x its diameter. Used by render.sh."""
import json, subprocess, sys
t, params, out, yaw, pitch, zoom = sys.argv[1:7]
colors = sys.argv[7:]
r = subprocess.run(["cargo", "run", "-q", "--example", "script", "--", t, params], capture_output=True, text=True, cwd=__import__("os").path.join(__import__("os").path.dirname(__file__), "..", ".."))
s = json.loads(r.stdout); reply = json.loads(r.stderr[r.stderr.index("{"):])
bodies = reply["bodies"]
d = reply.get("duct_outer_diameter_mm") or reply["diameter_mm"]
z0, z1 = reply.get("axial_extent_mm", [0, 0])
for b, c in zip(bodies, colors):
    s["commands"].append({"command": "appearance.assign", "params": {"bodies": [b], "color": c}})
cam = {"target": [0, 0, (z0 + z1) / 2], "yaw": float(yaw), "pitch": float(pitch), "roll": 0, "distance": float(zoom) * d, "fov": 0.5, "up": "z"}
s["commands"].append({"command": "render.settings.set", "params": {"name": "Banner", "set": {"camera": cam}}})
json.dump(s, open(out, "w"))
print(out, bodies, d)
