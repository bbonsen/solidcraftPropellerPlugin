![Propeller design, a SolidCraft plugin: 3D renders of a drone propeller, a marine propeller, a high-speed marine propeller, a toroidal propeller, a ducted fan and a wind turbine rotor](banner.jpg)



# Propellers: a SolidCraft plugin

Makes propellers and rotors in SolidCraft. It adds one **Propeller** button to the Model tab
(and the Plugins menu). Its dialog starts with a **Type** drop-down, with a picture of each type,
and shows only the fields that type uses, each with that type's default:

| Type | For | Builds it as |
|---|---|---|
| Propeller | Drones, RC models, light aircraft | A hub, extruded; one blade, lofted through its airfoil sections, its root extruded into the hub and filleted; a circular pattern for the other blades |
| Marine propeller | Outboard and inboard engines, boats, ROV thrusters | The same, with Wageningen B-series blade outline and thickness, skew and rake |
| High-speed marine propeller | Outboards and sterndrives at speed | Four raked, skewed, cupped B-series blades on a through-hub-exhaust barrel with a flared aft end, ribs and a shaft hub inside |
| Toroidal propeller | Quiet drone and fan propellers | Closed loops instead of blades: one loop lofted between two roots extruded into the hub and filleted, patterned |
| Toroidal marine propeller | Outboards, boats and thrusters with looped blades | The same, with wider loops sized for water |
| Ducted fan | EDF units, cooling and blower fans | Many blades, plus a duct ring around the tips as its own body |
| Wind turbine rotor | Small horizontal-axis wind turbines | Blades shaped by Schmitz's optimum with a round root; or one blade on its own |

The result is ordinary editable features (sketches, extrudes, a loft and a circular pattern), so
you can modify it later: change the pattern's count, say, or edit a section sketch. The whole
run is a single undo step, shown with a progress bar in the operations panel while it builds,
and you can cancel it there. The plugin needs no file, network or settings access.

![A drone propeller, a marine propeller, a wind turbine rotor and a ducted fan](preview.png)

## Install

**Requires SolidCraft 0.55.0 or later.** (Versions up to 0.2.0 of this plugin ran on 0.43.0 and
had one command per type.)

Download `propellers-0.5.1.zip` from the
[latest release](https://github.com/bbonsen/solidcraftPropellerPlugin/releases/latest). In
SolidCraft (desktop), open **Preferences > Plugins > Install plugin…** and pick it. It asks for
no permissions. You can also install it from a script:

```json
[{"command":"plugin.install","params":{"path":"propellers-0.5.1.zip"}}]
```

To upgrade an earlier version by script, add `"replace": true`.

## The button and the dialog

The plugin has one entry, `propeller`, placed in the Model tab (a `ribbon` slot named `Model`).
SolidCraft shows it there in a group named for the plugin, with the plugin's icon, and in the
Plugins menu. The dialog is declared with SolidCraft's form annotations:

- **Type** is a drop-down of the seven types, each with its picture (`x-solidcraft-icon` on each
  option).
- Every other field shows only for the types that use it (`x-solidcraft-visible-when`), so a
  marine propeller asks for area ratio, skew and rake, and a wind turbine for its tip speed
  ratio. The duct's fields show only while **Duct** is on, and the hub's are hidden when a wind
  turbine builds one blade on its own.
- Each field's default follows the type (`x-solidcraft-defaults`): a 254 mm drone propeller, a
  250 mm marine one, a 64 mm fan, a 1 m turbine. A value you type yourself stays when you change
  the type, as SolidCraft does for conditional defaults.
- Fields are grouped under headings that fold away: What to build, Size, Design point, Blade
  shape, Duct, Hub, Reply and Detail.
- The entry runs as a **job** (`"job": true`): it has a progress bar and a Cancel button in the
  operations panel, and no live preview, which would rebuild the whole rotor on every change.

Scripts and agents call the same entry with a `type`:

```json
{"command":"plugin.run","params":{"path":"…/propellers","approval":"…","entry":"propeller",
  "params":{"type":"marine","blades":4,"diameter":330,"pitch":483}}}
```

A field left out takes that type's default; a field another type uses is dropped, as SolidCraft
drops hidden fields before the run. `tools/manifest.py` writes `package/plugin.json`, and a unit
test checks that every type's dialog defaults build exactly what the plugin builds on its own.

### Icons

The plugin's icon, on its button and dialog, is a three-bladed propeller seen from the front, in
SolidCraft's own blue icon style: pale blue blades round a mid-blue hub with its bore, outlined in
ink. Each type's picture in the drop-down is that rotor seen along its axis in the same style (the
ducted fan's duct is a grey ring, as SolidCraft draws reference geometry).

![The type pictures at 96 px and at 24 px in light and dark themes](icons/contact-sheet.png)

The icons are drawn from the plugin's own geometry (`cargo run --example icons`): the real blade
planforms and toroidal loops seen along the axis. They follow SolidCraft's icon rules: a 64 × 64
view box, artwork inside 5…59, absolute `M`/`L` paths and circles, 2.55-unit outlines with round
joins and caps, and only the icon palette's role colours (ink `#34465b`, the blues `#b9ddf8` and
`#328bd3`, grey `#b8c3cf`, and the knockout `#ffffff` for the bores). SolidCraft maps each role to
its light, dark, accent and colour-vision colour, as it does for its own icons. `solidcraft-cli plugin check` checks them.

## Where the rotor lies

- The rotor turns about the **Z axis** through the origin. Blade 1 points along +X.
- A propeller or fan pushes air towards **−Z**, so its thrust points along +Z: +Z is the front.
  A marine propeller going ahead moves towards +Z. A wind turbine faces the wind on its +Z
  side; the wind blows towards −Z.
- The hub is a cylinder centred on the blade roots along Z; the reply gives its extent
  (`hub_z_mm`) and the blades' (`axial_extent_mm`).

## Fields every type has

| Field | Meaning |
|---|---|
| `type` | `propeller` (the default), `marine`, `toroidal`, `toroidal-marine`, `ducted-fan` or `wind-turbine` |
| `diameter` | Tip diameter, mm |
| `hub_diameter` | 0 picks a size for the type |
| `hub_length` | 0 makes the hub just long enough to hold the blade roots, with a small margin |
| `bore` | Centre hole diameter, mm. 0 means no hole |
| `rotation` | Which way it turns: `ccw` or `cw` seen from the front (+Z), or `right` or `left` hand for the marine types |
| `trailing_edge` | The thinnest the trailing edge may be, mm. Real trailing edges are nearly sharp; 3D printing and casting need some thickness |
| `sections` | Airfoil sections per blade (or round a loop), 4–45. More follow the blade's shape more closely; the loft gets heavier |
| `section_points` | Points on each side of a section, 6–60 |
| `root_fillet` | Root fillet radius as a fraction of the root's thickness, 0–1.5 (0.5; 0 = none): see below |
| `section_curve` | `polyline` (the default) or `spline`: see below |

**Section outline.** Each section is drawn as a closed polyline by default. SolidCraft 0.55's
kernel lofts these quickly and reliably, and with the default 16 points a side the blade's faces
look smooth. `spline` draws one fit-point spline round the leading edge and a line across the
trailing edge: the smoothest faces, but in SolidCraft 0.55 and later it lofts many times more
slowly, and some designs fail with it.

### How a blade is drawn

Each section is a NACA 4-digit airfoil: the standard thickness distribution and a mean line with
the given camber. It lies on a plane square to the blade at its radius, turned to the blade
angle, so the result is what a propeller designer would call "planar sections". The sections
are lofted into one blade, and the tip ends in a short flat face at the tip chord.

At the root, the blade starts as a rounded oval shank (the turbine's is round) and blends into
the airfoil over the first eighth or so of the span, as real blades do. (A marine propeller's
shank is narrower, 30% of its wide root chord, and blends over 30% of the span.)

**Root and fillet.** The hub is a plain round cylinder. The blade's loft stops just outside it,
on a plane square to the blade that stands clear of the hub by one and a half fillet radii. From
there the root section is extruded straight in, into the hub, and a fillet rounds the edge where
that extrusion meets the hub's cylinder. The extrusion's profile is the root outline as one
smooth closed spline, so it meets the hub in a single smooth edge that SolidCraft's fillet can
follow (a polyline root's creases defeat it), and the loft's first section lies inside it on the
same plane.

![A marine propeller's blade roots, extruded into the round hub and filleted](preview-root-fillet.png)

The fillet's radius is `root_fillet` times the root's thickness (0.5 by default; 0 for none, which
leaves the extrusion's sharp edge), no bigger than the hub can take; the reply gives the radius
used (`root_fillet_mm`). Why this construction: a loft that itself crosses the hub's cylinder is
an intersection SolidCraft's kernel often refuses ("extremely small radius of curvature"), while
a straight extrusion meets the cylinder cleanly. Above the loft's first section, a few more at
gradually growing spacing lead to the blade's regular stations, so the loft does not overshoot.

The first blade points along +X; a circular pattern of its root extrusion, its loft and its root
fillet about Z makes the others and joins them to the hub.

The sections are placed on planes rather than wrapped on cylinders; for a narrow blade the
difference is tiny. For very wide blades close to the hub (a marine propeller with a high area
ratio), the true cylindrical section would curve slightly round the hub.

## Propeller (type `propeller`)

| Field | Default | Meaning |
|---|---|---|
| `blades` | 2 | 2–8 |
| `diameter` | 254 | mm (10 in) |
| `pitch` | 114.3 | Geometric pitch, mm (4.5 in): how far one turn would screw the propeller forward through a solid |
| `rotation` | ccw | Seen from the front, the way the thrust points. Drone props come in pairs: `ccw` and `cw` |
| `hub_diameter` | 0 | 0 = 6% of the diameter, at least the bore + 4 mm |
| `bore` | 5 | mm |
| `root_chord`, `max_chord`, `tip_chord` | 0 | Blade width at the hub, at its widest and at the tip, mm. 0 = 6%, 9% and 3.5% of the diameter |
| `max_chord_at` | 0.35 | Where the blade is widest, as a fraction of the radius |
| `root_thickness`, `tip_thickness` | 0.16, 0.08 | Section thickness as a fraction of the chord, varying linearly from hub to tip |
| `camber` | 4 | % of the chord, at 40% of the chord (`camber_position` in scripts) |
| `rpm` | 0 | Optional: the reply then gives the tip speed and the pitch speed |

The blade angle at each radius r is atan(pitch / 2πr), which gives the same geometric pitch all
along the blade. The reply checks it at 0.75 R, where propellers are usually measured
(`pitch_at_75_mm`).

## Marine propeller (type `marine`)

![A three-bladed marine propeller](preview-marine.png)

| Field | Default | Meaning |
|---|---|---|
| `blades` | 3 | 2–7 |
| `diameter` | 250 | mm |
| `pitch` | 250 | mm. Outboard props are sold as diameter × pitch in inches: 13 × 19 is 330 × 483 mm |
| `rotation` | right | `right` turns clockwise seen from astern when going ahead, as on most outboards; `left` for the other engine of a twin installation |
| `area_ratio` | 0.55 | Expanded blade area / disc area, 0.25–1.2. Higher for heavily loaded props, to avoid cavitation |
| `skew` | 15 | Degrees the blade tip sweeps back, against the direction of rotation; skew grows with the square of the distance from the hub. Skew smooths the blade's entry into the wake and cuts vibration |
| `rake` | 10 | Degrees the blades lean aft. Rake helps a surface-piercing or high-speed prop hold the water |
| `hub_diameter` | 0 | 0 = 20% of the diameter |
| `camber` | 2 | % of the chord, at mid-chord |
| `thickness_scale` | 1 | Multiplies the B-series blade thickness: more for a printed or cast prop that needs to be stronger |

The blade's outline (chord at each radius) and its maximum thickness follow the Wageningen
B-series, the classic systematic series of marine propellers, for the given area ratio. The
chord is greatest at about 0.6 R and rounds off towards the tip like √(1 − r/R); the outline
stops at 0.99 R with a short flat tip. Sections are stacked at mid-chord. Pitch is constant.
The B-series tip is very thin; sections are kept at least 5% thick, since a sharper leading edge
is more than the kernel's checks (or a printer) will take.

## High-speed marine propeller (type `marine-high-speed`)

![A four-bladed high-speed marine propeller on a through-hub-exhaust barrel](preview-marine-high-speed.png)

The kind of stainless propeller fitted to outboards and sterndrives running fast: wide, heavily
raked and skewed blades with a cupped trailing edge, on a long barrel that the engine's exhaust
runs through.

| Field | Default | Meaning |
|---|---|---|
| `blades` | 4 | 2–7 |
| `diameter` | 356 | mm (14 in) |
| `pitch` | 483 | mm (19 in) |
| `rotation` | right | As for the marine propeller |
| `area_ratio` | 0.8 | Expanded area ratio |
| `skew` | 25 | Degrees |
| `rake` | 15 | Degrees of aft rake |
| `cup` | 1.5 | Trailing edge cup, % of the chord: the last 20% of each section bends towards the pressure face, as a high-speed propeller's cupped trailing edge does |
| `camber`, `thickness_scale` | 2, 1 | As for the marine propeller |
| `hub_diameter` | 0 | The barrel's diameter; 0 = 30% of the diameter |
| `exhaust_diameter` | 0 | The exhaust passage through the barrel; 0 = 72% of the barrel's diameter |
| `shaft_hub_diameter` | 0 | The hub for the shaft inside the barrel; 0 = 35% of the exhaust passage, at least the bore + 6 mm |
| `bore` | 22 | The shaft hub's bore, mm |
| `flare` | 0.12 | How far the barrel flares out at its aft end, as a fraction of its radius |

The blades are the marine propeller's (Wageningen B-series outline and thickness) with the cup
added. The barrel is revolved from its profile: a tube round the exhaust passage, chamfered at
the front, at least 0.9 times its diameter long, flaring out over its last stretch aft. Inside
it, three ribs hold the shaft hub; they start inside the hub's wall, so the bore stays clear. The blade roots are extruded into the barrel's wall, not into
the exhaust passage, and filleted where they meet it. Everything is one body.

The barrel's wall must be thick enough for the blade roots; the plugin says which input to change
if it is not. Real propellers of this kind fit their shaft through a rubber or plastic hub
insert with splines; the shaft hub here is a plain bore to fit one to.

## Wind turbine rotor (type `wind-turbine`)

![A three-bladed wind turbine rotor](preview-wind-turbine.png)

| Field | Default | Meaning |
|---|---|---|
| `build` | rotor | `rotor` builds the hub and every blade; `blade` builds one blade on its own (no hub), with its round root, to print or mould separately |
| `blades` | 3 | 1–6 |
| `diameter` | 1000 | Rotor diameter, mm |
| `tip_speed_ratio` | 6 | Blade tip speed / wind speed at the design point, 1–15. Three-bladed rotors usually run at 5–8 |
| `design_cl` | 1.0 | The airfoil's lift coefficient at the design angle of attack |
| `angle_of_attack` | 6 | Degrees: the design angle of attack, where the airfoil's lift-to-drag ratio is best |
| `rotation` | cw | Seen from upwind |
| `hub_diameter` | 0 | 0 = 10% of the diameter |
| `root_diameter` | 0 | The round root's diameter, mm; 0 picks one that fits the hub and the first airfoil section |
| `root_transition` | 0.25 | Where the full airfoil begins, as a fraction of the radius |
| `root_thickness`, `tip_thickness` | 0.21, 0.12 | Airfoil thickness at the transition and at the tip |
| `camber` | 4 | % (NACA 44xx-like sections) |
| `wind_speed` | 8 | m/s, only for the reply's design rpm and rough power figure |

Chord and twist follow Schmitz's optimum (Betz's with wake rotation): with
φ₁ = atan(R / (λ·r)), the inflow angle is φ = ⅔ φ₁, the blade angle φ − α, and the chord
16π·r / (B·C_L) · sin²(φ₁/3). This gives the wide, strongly twisted inner blade and the slim
outer blade of a real turbine. Inside `root_transition`, the blade keeps the transition
section's chord and angle and blends smoothly from the airfoil into a round root, which buries
itself in the hub. The reply gives the design rpm, ω = λ·V/R, at `wind_speed`.

## Ducted fan (type `ducted-fan`)

![A seven-bladed ducted fan in its duct](preview-ducted-fan.png)

| Field | Default | Meaning |
|---|---|---|
| `blades` | 7 | 3–12 |
| `diameter` | 64 | Fan (blade tip) diameter, mm: a 64 mm EDF |
| `pitch` | 60 | mm |
| `rotation` | ccw | Seen from the intake (+Z) |
| `hub_diameter` | 0 | 0 = 45% of the diameter |
| `bore` | 2 | mm |
| `root_chord` | 0 | 0 = the chord at which the roots fill 60% of the hub's circumference, seen along the axis |
| `tip_chord` | 0 | 0 = the same as the root chord |
| `root_thickness`, `tip_thickness` | 0.12, 0.08 | |
| `camber` | 4 | % |
| `duct` | true | Build the duct ring, as its own body |
| `tip_clearance` | 0.3 | Gap between the blade tips and the duct, mm |
| `duct_wall` | 1.5 | mm |
| `duct_length` | 0 | 0 = the blades' axial extent plus a margin, at least 0.3 × the diameter |

Fans default to 8 sections of 10 points a side: their blades are short, and it keeps the run
quick.

## Toroidal propellers (types `toroidal` and `toroidal-marine`)

![A toroidal air propeller and a toroidal marine propeller](preview-toroidal.png)

A toroidal propeller replaces each blade with a closed loop. The loop's **leading arm** leaves the
hub forward (+Z) and ahead in the direction of rotation, runs out to a **tip bridge**, and comes
back to the hub as the **trailing arm**, aft and behind. With no free blade tip, there is no
concentrated tip vortex; such propellers are reported to be markedly quieter in air, and are
sold for boats as well.

| Field | `toroidal` | `toroidal-marine` | Meaning |
|---|---|---|---|
| `loops` | 3 | 3 | 2–8 (air), 2–6 (marine) |
| `diameter` | 254 | 250 | mm, across the loops' outer edges |
| `pitch` | 114.3 | 250 | Geometric pitch, mm |
| `rotation` | ccw | right | As for the propeller and marine types respectively |
| `spread` | 0.55 | 0.6 | The angle between a loop's two roots, as a fraction of the spacing between loops (0.2–0.9). Wider makes rounder loops |
| `axial_offset` | 0 | 0 | Axial distance between a loop's two roots, mm. 0 = the root chord |
| `root_chord` | 0 | 0 | mm. 0 = 10% (air) or 15% (marine) of the diameter |
| `tip_chord` | 0 | 0 | Chord across the tip bridge, mm. 0 = 60% of the root chord |
| `root_thickness`, `tip_thickness` | 0.12, 0.1 | 0.12, 0.08 | Fraction of the chord |
| `hub_diameter` | 0 | 0 | 0 = 12% (air) or 24% (marine) of the diameter |
| `bore` | 5 | 0 | mm |
| `sections` | 25 | 25 | Sections round the loop, 9–45 |

`hub_length`, `trailing_edge`, `section_points` and `section_curve` work as for the other types.

How the loop is drawn:

- **The centreline** rises from the hub as √sin(πt) of the way round, so both arms leave the hub
  radially, and moves smoothly from the leading root's angle and axial position to the trailing
  root's. Its outer edge is at the diameter.
- **Each section** is square to the centreline. Its chord takes the blade angle of the pitch,
  atan(pitch / 2πr), scaled by how far the section's width runs along the direction of rotation:
  so on each arm the chord lies at the blade angle with its leading edge towards the direction of
  travel, and across the tip bridge the chord turns through axial. Both arms meet the air leading
  edge first.
- **The sections are symmetric (NACA 00xx).** As the chord turns through axial, the section's
  two faces swap sides: the face on top of the leading arm is underneath on the trailing arm. A
  cambered airfoil would be cambered the wrong way on one of them, so the loop has no `camber`
  input.
- **Both roots are built as a blade's root is:** near each root the loop is a rounded oval
  shank, the loft stops just outside the hub, and the end section is extruded into the hub and
  filleted. The loop is one loft joined to the hub between them. A circular pattern of the two
  root extrusions, the loop and the root fillets makes the other loops. An automatic hub grows,
  up to 1.6 times its usual size, until the roots fit.

The plugin refuses a design whose loop roots would cross: a loop's own two roots (make `spread`
or `axial_offset` larger, or the root chord smaller) or neighbouring loops' roots (make `spread`
smaller or use fewer loops). It does not optimise the loop's shape aerodynamically; the
published designs differ in sweep, loop shape and section, so treat the result as a starting
point to tune and test.

## The reply

Every run returns the type and the bodies it made, the diameter, hub and bore sizes, the pitch and blade
angle at 0.75 R, the blade area ratio (expanded blade area over disc area), and a table of every
section: radius, chord, blade angle and thickness. Each kind adds its own figures (pitch in
inches, tip speed, design rpm and so on) and notes on rotation. A `warnings` list says when
neighbouring blade roots overlap at the hub.

## Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-tools
./build.sh          # unit tests, manifest, component, icons: writes propellers-<version>.zip
```

`package/tests/` holds test cases for SolidCraft's own plugin test, which installs the package
in a scratch folder and runs each case through `plugin.run` against the real kernel. With a
SolidCraft 0.55 or later checkout built (`cargo build --release -p solidcraft-cli`), copy
`package/` to a folder named `propellers` (the plugin's id) and run:

```bash
solidcraft-cli plugin check propellers-0.5.1.zip
solidcraft-cli plugin test path/to/propellers
```

The banner at the top (`banner.jpg`) is rendered by SolidCraft itself: `tools/banner/render.sh`
renders each type and lays the renders out beside the title.

`cargo run --example script -- marine '{"blades": 4}' > marine.json` prints the commands a type
would run as a SolidCraft command script, which `solidcraft-cli run` and
`solidcraft-cli snapshot` take directly. The preview pictures were made that way.

### Releasing

The version is set in one place, `Cargo.toml`. To release, raise it there, add
`release-notes/<version>.md`, and push to `main`. The **Release** workflow
(`.github/workflows/release.yml`) then runs the unit tests, builds the package with `build.sh`,
and publishes release `v<version>` with the zip attached and the notes as its description. It
runs on every push to `main` but does nothing when that version's release already exists; it can
also be started by hand from the Actions tab. If tag `v<version>` already exists, it must point at
the commit being built (an annotated tag is followed to its commit), or the workflow stops
without publishing, so a release never pairs a zip with different source. It does not run SolidCraft's `plugin check` or
`plugin test`, which need a SolidCraft build: run those before raising the version.

`wit/plugin.wit` is copied unchanged from SolidCraft 0.55.0 (`crates/craft-plugin/wit/plugin.wit`,
`craft:plugin@0.2.0`, MIT OR Apache-2.0).

## Status

Tested with SolidCraft's own headless CLI and kernel on **0.55.0** (the minimum), but not yet in
the desktop app:

- `solidcraft-cli plugin check` finds no problems in the package: the manifest, the dialog's
  conditions and defaults, the icons and the component.
- `solidcraft-cli plugin test` passes all 17 cases in `package/tests/`: every type's defaults,
  variants (rotation, a 13 × 19 outboard prop, a twelve-bladed fan without its duct, one turbine
  blade, spline outlines, no root fillet and a large one, a left-hand three-bladed high-speed
  prop) and two refusals.
- 70 random designs (10 of each type) through `plugin test`: all 70 build, including the
  four-loop, very-low-pitch toroidal propeller that 0.4.0 could not pattern. The slowest design
  takes about 76 s.
- A unit test checks that each type's dialog defaults build exactly what the plugin builds when
  a script leaves the fields out.

On 0.55.0 a run takes about 1–30 s, and up to about 95 s for large toroidal and many-bladed
marine propellers (newer SolidCraft versions are several times faster). The entry runs as a job,
so the kernel's time does not count against the plugin's limits, and the operations panel shows
its progress. If a design fails in SolidCraft's kernel, lower **Root fillet** (or set it to 0),
or for a thick-rooted marine propeller raise **Sections per blade**.

## License

[MIT](LICENSE). `wit/plugin.wit` is SolidCraft's plugin interface, copied unchanged and
licensed by its authors under MIT OR Apache-2.0.
