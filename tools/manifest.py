#!/usr/bin/env python3
"""Writes package/plugin.json: one entry, `propeller`, whose `type` field chooses what it builds.

Each field shows only for the types that use it (`x-solidcraft-visible-when`), and its default
follows the type (`x-solidcraft-defaults`). The defaults here must match the plugin's own
(src/lib.rs, src/design.rs, src/toroid.rs), which it uses for any field a caller leaves out.
Needs SolidCraft 0.55.0 or later for the conditions, defaults, pictures and the job.
"""
import json
import os
import tomllib

# The version is Cargo.toml's: the one place it is set.
with open(os.path.join(os.path.dirname(__file__), "..", "Cargo.toml"), "rb") as f:
    VERSION = tomllib.load(f)["package"]["version"]

# The types, in the order the dialog offers them: (value, title, icon).
TYPES = [
    ("propeller", "Propeller (drone, RC, aircraft)", "icons/propeller.svg"),
    ("marine", "Marine propeller", "icons/marine.svg"),
    ("marine-high-speed", "High-speed marine propeller (through-hub exhaust)", "icons/marine-high-speed.svg"),
    ("toroidal", "Toroidal propeller", "icons/toroidal.svg"),
    ("toroidal-marine", "Toroidal marine propeller", "icons/toroidal-marine.svg"),
    ("ducted-fan", "Ducted fan", "icons/ducted-fan.svg"),
    ("wind-turbine", "Wind turbine rotor", "icons/wind-turbine.svg"),
]
ALL = [t for t, _, _ in TYPES]
BLADED = ["propeller", "marine", "marine-high-speed", "ducted-fan", "wind-turbine"]
TOROIDAL = ["toroidal", "toroidal-marine"]
AIR_ROTATION = ["propeller", "toroidal", "ducted-fan", "wind-turbine"]
MARINE_ROTATION = ["marine", "marine-high-speed", "toroidal-marine"]


def when(types):
    """The condition `type` is one of `types` (none needed for all of them)."""
    if sorted(types) == sorted(ALL):
        return None
    if len(types) == 1:
        return {"field": "type", "eq": types[0]}
    return {"field": "type", "in": list(types)}


def field(schema, types=ALL, defaults=None, section=None, visible=None):
    """A field shown for `types`, with a default per type: `defaults` maps type to value."""
    f = dict(schema)
    cond = visible if visible is not None else when(types)
    if cond is not None:
        f["x-solidcraft-visible-when"] = cond
    if defaults:
        values = [defaults[t] for t in types]
        f["default"] = values[0]
        if len(set(map(json.dumps, values))) > 1:
            f["x-solidcraft-defaults"] = [{"when": {"field": "type", "eq": t}, "value": defaults[t]} for t in types]
    if section is not None:
        f["x-solidcraft-section"] = section
    return f


def num(title, lo=None, hi=None, integer=False, exclusive=False, default=None):
    d = {"type": "integer" if integer else "number", "title": title}
    if lo is not None:
        d["exclusiveMinimum" if exclusive else "minimum"] = lo
    if hi is not None:
        d["maximum"] = hi
    if default is not None:
        d["default"] = default
    return d


P = {}
P["type"] = {
    "type": "string",
    "title": "Type",
    "default": "propeller",
    "oneOf": [{"const": t, "title": title, "x-solidcraft-icon": icon} for t, title, icon in TYPES],
    "x-solidcraft-section": "What to build",
}
P["build"] = field({"type": "string", "title": "Build", "oneOf": [
    {"const": "rotor", "title": "Hub and blades"}, {"const": "blade", "title": "One blade"}]},
    ["wind-turbine"], {"wind-turbine": "rotor"})

# Size and pitch.
P["diameter"] = field(num("Diameter (mm)", 10, 20000), ALL,
                      {"propeller": 254, "marine": 250, "marine-high-speed": 356, "toroidal": 254, "toroidal-marine": 250, "ducted-fan": 64, "wind-turbine": 1000},
                      section="Size")
P["pitch"] = field(num("Pitch (mm)", 0, exclusive=True), [t for t in ALL if t != "wind-turbine"],
                   {"propeller": 114.3, "marine": 250, "marine-high-speed": 483, "toroidal": 114.3, "toroidal-marine": 250, "ducted-fan": 60})
P["blades"] = field(num("Blades", 1, 12, integer=True), BLADED,
                    {"propeller": 2, "marine": 3, "marine-high-speed": 4, "ducted-fan": 7, "wind-turbine": 3})
P["loops"] = field(num("Loops", 2, 8, integer=True), TOROIDAL, {"toroidal": 3, "toroidal-marine": 3})
P["rotation"] = {
    "type": "string",
    "title": "Rotation",
    "default": "ccw",
    "oneOf": [
        {"const": "ccw", "title": "Counter-clockwise, seen from the front (+Z)", "x-solidcraft-when": when(AIR_ROTATION)},
        {"const": "cw", "title": "Clockwise, seen from the front (+Z)", "x-solidcraft-when": when(AIR_ROTATION)},
        {"const": "right", "title": "Right hand", "x-solidcraft-when": when(MARINE_ROTATION)},
        {"const": "left", "title": "Left hand", "x-solidcraft-when": when(MARINE_ROTATION)},
    ],
    "x-solidcraft-defaults": [
        {"when": when(["propeller", "toroidal", "ducted-fan"]), "value": "ccw"},
        {"when": when(["wind-turbine"]), "value": "cw"},
        {"when": when(MARINE_ROTATION), "value": "right"},
    ],
}

# Wind turbine design point.
WT = ["wind-turbine"]
P["tip_speed_ratio"] = field(num("Design tip speed ratio", 1, 15), WT, {"wind-turbine": 6}, section="Design point")
P["design_cl"] = field(num("Design lift coefficient", 0.2, 1.8), WT, {"wind-turbine": 1})
P["angle_of_attack"] = field(num("Design angle of attack (°)", -5, 15), WT, {"wind-turbine": 6})
P["wind_speed"] = field(num("Wind speed, for the reply (m/s)", 0, 100, exclusive=True), WT, {"wind-turbine": 8})

# Blade or loop shape.
CHORDED = ["propeller", "ducted-fan", "toroidal", "toroidal-marine"]
P["root_chord"] = field(num("Root chord (mm, 0 = auto)", 0), CHORDED, {t: 0 for t in CHORDED}, section="Blade shape")
P["max_chord"] = field(num("Widest chord (mm, 0 = auto)", 0), ["propeller"], {"propeller": 0})
P["max_chord_at"] = field(num("Widest chord at (fraction of radius)", 0, 0.95), ["propeller"], {"propeller": 0.35})
P["tip_chord"] = field(num("Tip chord (mm, 0 = auto)", 0), CHORDED, {t: 0 for t in CHORDED})
M = ["marine", "marine-high-speed"]
P["area_ratio"] = field(num("Expanded area ratio", 0.25, 1.2), M, {"marine": 0.55, "marine-high-speed": 0.8}, section="Blade shape")
P["skew"] = field(num("Skew (°)", 0, 60), M, {"marine": 15, "marine-high-speed": 25})
P["rake"] = field(num("Rake (°)", -10, 25), M, {"marine": 10, "marine-high-speed": 15})
P["cup"] = field(num("Trailing edge cup (% of chord)", 0, 5), M, {"marine": 0, "marine-high-speed": 1.5})
P["thickness_scale"] = field(num("Blade thickness (× B-series)", 0.3, 3), M, {"marine": 1, "marine-high-speed": 1})
P["spread"] = field(num("Loop spread (fraction of the spacing between loops)", 0.2, 0.9), TOROIDAL,
                    {"toroidal": 0.55, "toroidal-marine": 0.6})
P["axial_offset"] = field(num("Axial offset between a loop's roots (mm, 0 = root chord)", 0), TOROIDAL, {t: 0 for t in TOROIDAL})
P["root_diameter"] = field(num("Round root diameter (mm, 0 = auto)", 0), WT, {"wind-turbine": 0}, section="Blade shape")
P["root_transition"] = field(num("Airfoil starts at (fraction of radius)", 0.05, 0.6), WT, {"wind-turbine": 0.25})
THICK = ["propeller", "ducted-fan", "wind-turbine", "toroidal", "toroidal-marine"]
P["root_thickness"] = field(num("Root thickness (fraction of chord)", 0.04, 0.4), THICK,
                            {"propeller": 0.16, "ducted-fan": 0.12, "wind-turbine": 0.21, "toroidal": 0.12, "toroidal-marine": 0.12})
P["tip_thickness"] = field(num("Tip thickness (fraction of chord)", 0.03, 0.3), THICK,
                           {"propeller": 0.08, "ducted-fan": 0.08, "wind-turbine": 0.12, "toroidal": 0.1, "toroidal-marine": 0.08})
CAMBERED = ["propeller", "marine", "marine-high-speed", "ducted-fan", "wind-turbine"]
P["camber"] = field(num("Camber (% of chord)", 0, 9), CAMBERED, {"propeller": 4, "marine": 2, "marine-high-speed": 2, "ducted-fan": 4, "wind-turbine": 4})

# Ducted fan's duct.
DF = ["ducted-fan"]
P["duct"] = field({"type": "boolean", "title": "Duct"}, DF, {"ducted-fan": True}, section="Duct")
duct_on = {"all": [when(DF), {"field": "duct", "eq": True}]}
P["tip_clearance"] = field(num("Tip clearance (mm)", 0), DF, {"ducted-fan": 0.3}, visible=duct_on)
P["duct_wall"] = field(num("Duct wall (mm)", 0.2), DF, {"ducted-fan": 1.5}, visible=duct_on)
P["duct_length"] = field(num("Duct length (mm, 0 = auto)", 0), DF, {"ducted-fan": 0}, visible=duct_on)

# Hub.
HUBBED = ALL
hub_on = {"not": {"all": [when(WT), {"field": "build", "eq": "blade"}]}}
P["hub_diameter"] = field(num("Hub (barrel) diameter (mm, 0 = auto)", 0), HUBBED, {t: 0 for t in ALL}, section="Hub", visible=hub_on)
P["hub_length"] = field(num("Hub length (mm, 0 = auto)", 0), HUBBED, {t: 0 for t in ALL}, visible=hub_on)
P["bore"] = field(num("Bore diameter (mm, 0 = none)", 0), HUBBED,
                  {"propeller": 5, "marine": 0, "marine-high-speed": 22, "toroidal": 5, "toroidal-marine": 0, "ducted-fan": 2, "wind-turbine": 0}, visible=hub_on)
HS = ["marine-high-speed"]
P["exhaust_diameter"] = field(num("Exhaust passage diameter (mm, 0 = auto)", 0), HS, {"marine-high-speed": 0})
P["shaft_hub_diameter"] = field(num("Shaft hub diameter (mm, 0 = auto)", 0), HS, {"marine-high-speed": 0})
P["flare"] = field(num("Barrel flare at the aft end (× radius)", 0, 0.4), HS, {"marine-high-speed": 0.12})
P["root_fillet"] = field(num("Root fillet (× root thickness, 0 = none)", 0, 1.5), HUBBED, {t: 0.5 for t in ALL}, visible=hub_on)

# Reply-only figures.
P["rpm"] = field(num("RPM, for the reply (0 = none)", 0), ["propeller"], {"propeller": 0}, section="Reply")

# Detail.
P["sections"] = field(num("Sections per blade or loop", 4, 45, integer=True), ALL,
                      {"propeller": 12, "marine": 20, "marine-high-speed": 20, "toroidal": 25, "toroidal-marine": 25, "ducted-fan": 8, "wind-turbine": 12},
                      section="Detail")
P["section_points"] = field(num("Points per section side", 6, 60, integer=True), ALL,
                            {"propeller": 16, "marine": 16, "marine-high-speed": 16, "toroidal": 14, "toroidal-marine": 14, "ducted-fan": 10, "wind-turbine": 16})
P["trailing_edge"] = field(num("Trailing edge thickness (mm)", 0, 5), ALL,
                           {"propeller": 0.3, "marine": 0.5, "marine-high-speed": 0.5, "toroidal": 0.3, "toroidal-marine": 0.5, "ducted-fan": 0.25, "wind-turbine": 0.5})
P["section_curve"] = {
    "type": "string",
    "title": "Section outline",
    "default": "polyline",
    "oneOf": [
        {"const": "polyline", "title": "Polyline (fast, robust)"},
        {"const": "spline", "title": "Spline (smoothest; slower, and can fail on some designs)"},
    ],
}

manifest = {
    "id": "propellers",
    "name": "Propellers",
    "version": VERSION,
    "min_host_version": "0.55.0",
    "description": "Propellers and rotors from one dialog: air, marine and toroidal propellers, ducted fans and wind turbine rotors, as airfoil blades lofted onto a hub.",
    "capabilities": ["commands@0.2"],
    "runtime": {
        "module": "propellers.wasm",
        "commands": sorted(["sketch.create", "sketch.finish", "sketch.line", "sketch.spline.fit_point", "sketch.circle.center",
                            "solid.extrude", "solid.fillet", "solid.loft", "solid.pattern.circular", "solid.revolve"]),
        "limits": {"fuel": 400000000, "memory_mib": 32, "deadline_ms": 30000},
        "entries": [{
            "name": "propeller",
            "effect": "edit",
            "job": True,
            "slots": [{"kind": "ribbon", "name": "Model"}],
            "input_schema": {
                "type": "object",
                "x-solidcraft-icon": "icons/plugin.svg",
                "x-solidcraft-field-order": "declared",
                "x-solidcraft-sections": "collapsible",
                "properties": P,
            },
        }],
    },
}

here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
with open(os.path.join(here, "package", "plugin.json"), "w", encoding="utf-8") as f:
    f.write(json.dumps(manifest, ensure_ascii=False, separators=(",", ":")) + "\n")
print(f"package/plugin.json: {len(P)} fields")
