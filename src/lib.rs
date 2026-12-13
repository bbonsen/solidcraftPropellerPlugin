//! SolidCraft propeller plugin: air propellers, marine propellers, wind turbine rotors and
//! ducted fans. Each entry works out the blade's sections and builds the rotor with native
//! sketches, an extrude for the hub and one loft per blade, so the result is ordinary editable
//! features.

pub mod blade;
pub mod design;
pub mod toroid;

use blade::{bounds, placed, self_intersects, Station};
use design::{pitch_at_75, Barrel, Detail, Duct, DuctedFan, Marine, Propeller, Rotor, WindTurbine};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// A failure reported back to the host, mirroring the WIT `plugin-error` cases we use.
#[derive(Debug)]
pub enum Failure {
    Input(&'static str, String),
    Command(String, String),
    Cancelled,
}

impl From<(&'static str, String)> for Failure {
    fn from((f, r): (&'static str, String)) -> Self {
        Failure::Input(f, r)
    }
}

/// The host calls the plugin needs. Lets `build` run in native tests with a fake host.
pub trait Host {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure>;
    fn progress(&mut self, fraction: f32, message: &str);
    fn cancelled(&mut self) -> bool;
}

fn num(params: &Value, key: &'static str, default: f64) -> Result<f64, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| Failure::Input(key, "must be a number".into())),
    }
}

fn int(params: &Value, key: &'static str, default: u32) -> Result<u32, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_u64().and_then(|x| u32::try_from(x).ok()).ok_or_else(|| Failure::Input(key, "must be a whole number".into())),
    }
}

/// One of `options` (the first is the default); returns its index.
fn choice(params: &Value, key: &'static str, options: &[&str]) -> Result<usize, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(0),
        Some(v) => {
            v.as_str().and_then(|s| options.iter().position(|o| *o == s)).ok_or_else(|| Failure::Input(key, format!("must be one of {}", options.join(", "))))
        }
    }
}

fn flag(params: &Value, key: &'static str, default: bool) -> Result<bool, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(Failure::Input(key, "must be true or false".into())),
    }
}

/// The plugin's entries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Propeller,
    Marine,
    MarineHighSpeed,
    WindTurbine,
    DuctedFan,
    Toroidal,
    ToroidalMarine,
}

impl Kind {
    pub fn from_entry(entry: &str) -> Option<Kind> {
        match entry {
            "propeller" => Some(Kind::Propeller),
            "marine" => Some(Kind::Marine),
            "marine-high-speed" => Some(Kind::MarineHighSpeed),
            "wind-turbine" => Some(Kind::WindTurbine),
            "ducted-fan" => Some(Kind::DuctedFan),
            "toroidal" => Some(Kind::Toroidal),
            "toroidal-marine" => Some(Kind::ToroidalMarine),
            _ => None,
        }
    }
}

/// How each section's outline is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Curve {
    /// One fit point spline round the leading edge, and a line across the trailing edge.
    Spline,
    /// A closed polyline.
    Polyline,
}

fn detail(params: &Value, sections: u32, points: u32, te: f64, mirror_word: &str) -> Result<Detail, Failure> {
    Ok(Detail {
        sections: int(params, "sections", sections)?,
        points: int(params, "section_points", points)?,
        trailing_edge: num(params, "trailing_edge", te)?,
        mirror: rotation(params)? == mirror_word,
    })
}

fn rotation(params: &Value) -> Result<&'static str, Failure> {
    match params.get("rotation").and_then(Value::as_str) {
        None => Ok("default"),
        Some("ccw") => Ok("ccw"),
        Some("cw") => Ok("cw"),
        Some("right") => Ok("right"),
        Some("left") => Ok("left"),
        Some(_) => Err(Failure::Input("rotation", "must be ccw or cw (right or left for a marine propeller)".into())),
    }
}

/// The rotor an entry's inputs describe, plus facts only that kind knows.
pub fn design(kind: Kind, p: &Value) -> Result<(Rotor, Value), Failure> {
    match kind {
        Kind::Toroidal | Kind::ToroidalMarine => Err(Failure::Input("entry", "a toroidal propeller has loops, not blades: see toroid_design".into())),
        Kind::Propeller => {
            if !matches!(rotation(p)?, "default" | "ccw" | "cw") {
                return Err(Failure::Input("rotation", "must be ccw or cw".into()));
            }
            let pr = Propeller {
                blades: int(p, "blades", 2)?,
                diameter: num(p, "diameter", 254.0)?,
                pitch: num(p, "pitch", 114.3)?,
                hub_diameter: num(p, "hub_diameter", 0.0)?,
                hub_length: num(p, "hub_length", 0.0)?,
                bore: num(p, "bore", 5.0)?,
                root_chord: num(p, "root_chord", 0.0)?,
                max_chord: num(p, "max_chord", 0.0)?,
                max_chord_at: num(p, "max_chord_at", 0.35)?,
                tip_chord: num(p, "tip_chord", 0.0)?,
                root_thickness: num(p, "root_thickness", 0.16)?,
                tip_thickness: num(p, "tip_thickness", 0.08)?,
                camber: num(p, "camber", 4.0)?,
                camber_pos: num(p, "camber_position", 0.4)?,
                detail: detail(p, 12, 16, 0.3, "cw")?,
            };
            let rotor = pr.rotor()?;
            let rpm = num(p, "rpm", 0.0)?;
            let mut facts = json!({
                "rotation": if rotor.mirror { "cw" } else { "ccw" },
                "rotation_note": "seen from the front (+Z, the way the thrust points); the propeller pushes air towards -Z",
                "pitch_mm": pr.pitch,
                "pitch_inches": pr.pitch / 25.4,
                "diameter_inches": pr.diameter / 25.4,
                "pitch_ratio": pr.pitch / pr.diameter,
            });
            if rpm > 0.0 {
                facts["rpm"] = json!(rpm);
                facts["tip_speed_m_s"] = json!(PI * pr.diameter / 1000.0 * rpm / 60.0);
                facts["pitch_speed_m_s"] = json!(pr.pitch / 1000.0 * rpm / 60.0);
                facts["speed_note"] = json!("pitch speed is how fast the propeller would advance with no slip; real flight speed is lower");
            }
            Ok((rotor, facts))
        }
        Kind::DuctedFan => {
            if !matches!(rotation(p)?, "default" | "ccw" | "cw") {
                return Err(Failure::Input("rotation", "must be ccw or cw".into()));
            }
            let duct = if flag(p, "duct", true)? {
                Some(Duct { clearance: num(p, "tip_clearance", 0.3)?, wall: num(p, "duct_wall", 1.5)?, length: num(p, "duct_length", 0.0)? })
            } else {
                None
            };
            let f = DuctedFan {
                blades: int(p, "blades", 7)?,
                diameter: num(p, "diameter", 64.0)?,
                pitch: num(p, "pitch", 60.0)?,
                hub_diameter: num(p, "hub_diameter", 0.0)?,
                hub_length: num(p, "hub_length", 0.0)?,
                bore: num(p, "bore", 2.0)?,
                root_chord: num(p, "root_chord", 0.0)?,
                tip_chord: num(p, "tip_chord", 0.0)?,
                root_thickness: num(p, "root_thickness", 0.12)?,
                tip_thickness: num(p, "tip_thickness", 0.08)?,
                camber: num(p, "camber", 4.0)?,
                duct,
                detail: detail(p, 8, 10, 0.25, "cw")?,
            };
            let rotor = f.rotor()?;
            Ok((
                rotor.clone(),
                json!({
                    "rotation": if rotor.mirror { "cw" } else { "ccw" },
                    "rotation_note": "seen from the front (+Z), the intake side; the fan pushes air towards -Z",
                    "pitch_mm": f.pitch,
                }),
            ))
        }
        Kind::Marine | Kind::MarineHighSpeed => {
            // A high-speed propeller: four raked, skewed, cupped blades on a through-hub-exhaust
            // barrel. Otherwise the same B-series blades.
            let hs = kind == Kind::MarineHighSpeed;
            let mirror = match rotation(p)? {
                "default" | "right" => false,
                "left" => true,
                _ => return Err(Failure::Input("rotation", "must be right or left".into())),
            };
            let m = Marine {
                blades: int(p, "blades", if hs { 4 } else { 3 })?,
                diameter: num(p, "diameter", if hs { 356.0 } else { 250.0 })?,
                pitch: num(p, "pitch", if hs { 483.0 } else { 250.0 })?,
                area_ratio: num(p, "area_ratio", if hs { 0.8 } else { 0.55 })?,
                skew: num(p, "skew", if hs { 25.0 } else { 15.0 })?,
                rake: num(p, "rake", if hs { 15.0 } else { 10.0 })?,
                hub_diameter: num(p, "hub_diameter", 0.0)?,
                hub_length: num(p, "hub_length", 0.0)?,
                bore: num(p, "bore", if hs { 22.0 } else { 0.0 })?,
                camber: num(p, "camber", 2.0)?,
                thickness_scale: num(p, "thickness_scale", 1.0)?,
                cup: num(p, "cup", if hs { 1.5 } else { 0.0 })?,
                barrel: if hs { Some((num(p, "exhaust_diameter", 0.0)?, num(p, "shaft_hub_diameter", 0.0)?, num(p, "flare", 0.12)?)) } else { None },
                detail: Detail { mirror, ..detail(p, 20, 16, 0.5, "")? },
            };
            let rotor = m.rotor()?;
            Ok((
                rotor,
                json!({
                    "rotation": if mirror { "left" } else { "right" },
                    "rotation_note": "right hand turns clockwise seen from astern (from -Z) when going ahead; ahead is +Z",
                    "pitch_mm": m.pitch,
                    "pitch_inches": m.pitch / 25.4,
                    "diameter_inches": m.diameter / 25.4,
                    "pitch_ratio": m.pitch / m.diameter,
                    "expanded_area_ratio": m.area_ratio,
                    "skew_deg": m.skew,
                    "rake_deg": m.rake,
                    "outline_note": "Wageningen B-series chord and thickness; the outline stops at 0.99 R with a short flat tip",
                    "cup_pct": m.cup,
                }),
            ))
        }
        Kind::WindTurbine => {
            let mirror = match rotation(p)? {
                "default" | "cw" => true,
                "ccw" => false,
                _ => return Err(Failure::Input("rotation", "must be cw or ccw".into())),
            };
            let blade_only = choice(p, "build", &["rotor", "blade"])? == 1;
            let w = WindTurbine {
                blades: int(p, "blades", 3)?,
                diameter: num(p, "diameter", 1000.0)?,
                tip_speed_ratio: num(p, "tip_speed_ratio", 6.0)?,
                design_cl: num(p, "design_cl", 1.0)?,
                angle_of_attack: num(p, "angle_of_attack", 6.0)?,
                hub_diameter: num(p, "hub_diameter", 0.0)?,
                hub_length: num(p, "hub_length", 0.0)?,
                bore: num(p, "bore", 0.0)?,
                root_diameter: num(p, "root_diameter", 0.0)?,
                root_transition: num(p, "root_transition", 0.25)?,
                root_thickness: num(p, "root_thickness", 0.21)?,
                tip_thickness: num(p, "tip_thickness", 0.12)?,
                camber: num(p, "camber", 4.0)?,
                blade_only,
                detail: Detail { mirror, ..detail(p, 12, 16, 0.5, "")? },
            };
            let rotor = w.rotor()?;
            let v = num(p, "wind_speed", 8.0)?;
            if !(v > 0.0 && v <= 100.0) {
                return Err(Failure::Input("wind_speed", "must be more than 0 and at most 100 m/s".into()));
            }
            let d_m = w.diameter / 1000.0;
            let area = PI * d_m * d_m / 4.0;
            Ok((
                rotor,
                json!({
                    "rotation": if mirror { "cw" } else { "ccw" },
                    "rotation_note": "seen from upwind (+Z); the wind blows towards -Z",
                    "tip_speed_ratio": w.tip_speed_ratio,
                    "design_cl": w.design_cl,
                    "angle_of_attack_deg": w.angle_of_attack,
                    "wind_speed_m_s": v,
                    "design_rpm": w.tip_speed_ratio * v / (PI * d_m) * 60.0,
                    "power_estimate_w": 0.5 * 1.225 * area * v.powi(3) * 0.4,
                    "power_note": "a rough figure: 40% of the wind's power through the rotor disc at wind_speed (Betz's limit is 59%); real small rotors get 25-40%",
                    "design_note": "chord and twist from Schmitz's optimum (Betz with wake rotation) for the design lift coefficient and angle of attack of the airfoil",
                }),
            ))
        }
    }
}

/// Micrometre precision keeps the JSON small.
fn round(x: f64) -> f64 {
    // `+ 0.0` turns -0.0 into 0.0.
    (x * 1e6).round() / 1e6 + 0.0
}

fn pt2(p: [f64; 2]) -> Value {
    json!([round(p[0]), round(p[1])])
}

fn pt3(p: [f64; 3]) -> Value {
    json!([round(p[0]), round(p[1]), round(p[2])])
}

/// A plane as `sketch.create` takes it: `{origin, x_dir, y_dir}`.
fn plane_json(plane: ([f64; 3], [f64; 3], [f64; 3])) -> Value {
    json!({"origin": pt3(plane.0), "x_dir": pt3(plane.1), "y_dir": pt3(plane.2)})
}

/// Sketch one closed section on a plane given as `{origin, x_dir, y_dir}`.
fn sketch_section(host: &mut dyn Host, name: &str, plane: ([f64; 3], [f64; 3], [f64; 3]), pts: &[[f64; 2]], curve: Curve) -> Result<(), Failure> {
    host.run("sketch.create", json!({"name": name, "plane": {"origin": pt3(plane.0), "x_dir": pt3(plane.1), "y_dir": pt3(plane.2)}}))?;
    let list: Vec<Value> = pts.iter().map(|p| pt2(*p)).collect();
    match curve {
        Curve::Polyline => {
            host.run("sketch.line", json!({"points": list, "closed": true}))?;
        }
        Curve::Spline => {
            let (first, last) = (list[0].clone(), list[list.len() - 1].clone());
            host.run("sketch.spline.fit_point", json!({"points": list}))?;
            host.run("sketch.line", json!({"points": [last, first]}))?;
        }
    }
    host.run("sketch.finish", json!({}))?;
    Ok(())
}

/// The host calls a run may make (commands, progress and cancel checks). The entry is a job,
/// which SolidCraft 0.55 gives at least 2^20 calls; ordinary entries get far fewer.
const MAX_HOST_CALLS: usize = 1 << 20;

/// A ring (or disc) on the XY plane at `z`, extruded `length` along +Z as a new body.
fn ring(host: &mut dyn Host, name: &str, body: &str, z: f64, outer: f64, inner: f64, length: f64) -> Result<(), Failure> {
    let mut args = json!({"plane": "XY", "name": name});
    if z != 0.0 {
        args["offset"] = json!(round(z));
    }
    host.run("sketch.create", args)?;
    host.run("sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": round(outer)}))?;
    if inner > 0.0 {
        host.run("sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": round(inner)}))?;
    }
    host.run("sketch.finish", json!({}))?;
    host.run("solid.extrude", json!({"sketch": name, "distance": round(length), "operation": "new", "body_name": body}))?;
    Ok(())
}

/// A through-hub-exhaust barrel (`body`, new): revolved from its profile, a tube of radius `rh`
/// from `z.0` to `z.1` round the exhaust passage, chamfered at the front and flaring out aft of
/// `z.0`; inside it, ribs holding a shaft hub with the bore.
/// Where a barrel's ribs start: halfway between the bore and the shaft hub's outside, so they
/// overlap the hub's wall and never reach into the bore.
fn rib_root(bore: f64, shaft_hub_radius: f64) -> f64 {
    let rb = (bore / 2.0).max(0.0);
    rb + 0.5 * (shaft_hub_radius - rb)
}

fn barrel(host: &mut dyn Host, body: &str, b: &Barrel, rh: f64, bore: f64, z: (f64, f64)) -> Result<(), Failure> {
    let re = b.exhaust_radius;
    let (front, aft) = (z.1, z.0);
    let flare_len = 0.55 * rh;
    let rf = rh * (1.0 + b.flare);
    let chamfer = 0.05 * rh;
    // The profile in the XZ plane, as (radius, height): sketch y is -Z there.
    let mut prof: Vec<[f64; 2]> = vec![[re, front], [rh - chamfer, front], [rh, front - chamfer], [rh, aft]];
    for k in 1..=8 {
        let u = f64::from(k) / 8.0;
        prof.push([rh + (rf - rh) * u * u, aft - flare_len * u]);
    }
    prof.push([re, aft - flare_len]);
    let pts: Vec<Value> = prof.iter().map(|p| pt2([p[0], -p[1]])).collect();
    let name = format!("{body} barrel profile");
    host.run("sketch.create", json!({"plane": "XZ", "name": name}))?;
    host.run("sketch.line", json!({"points": pts, "closed": true}))?;
    host.run("sketch.finish", json!({}))?;
    host.run("solid.revolve", json!({"sketch": name, "axis": "Z", "operation": "new", "body_name": body, "name": format!("{body} barrel")}))?;
    // The ribs: from halfway through the shaft hub's wall out into the barrel's wall, the length
    // of the blades' roots, one sketched and the others patterned. Starting inside the wall, not
    // the hub's middle, keeps them out of the bore while still overlapping the hub for the join.
    let rs = b.shaft_hub_radius;
    let t = (0.12 * re).max(1.5);
    let (r0, r1) = (rib_root(bore, rs), re + 0.4 * (rh - re));
    let rib = format!("{body} rib");
    host.run("sketch.create", json!({"plane": "XY", "name": rib, "offset": round(aft)}))?;
    host.run("sketch.line", json!({"points": [pt2([r0, -t / 2.0]), pt2([r1, -t / 2.0]), pt2([r1, t / 2.0]), pt2([r0, t / 2.0])], "closed": true}))?;
    host.run("sketch.finish", json!({}))?;
    host.run("solid.extrude", json!({"sketch": rib, "distance": round(front - aft), "operation": "join", "targets": [body], "name": rib}))?;
    if b.ribs > 1 {
        host.run("solid.pattern.circular", json!({"features": [rib], "axis": "Z", "count": b.ribs, "name": format!("{body} ribs")}))?;
    }
    // The shaft hub, with the bore.
    let hub = format!("{body} shaft hub");
    host.run("sketch.create", json!({"plane": "XY", "name": hub, "offset": round(aft)}))?;
    host.run("sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": round(2.0 * rs)}))?;
    if bore > 0.0 {
        host.run("sketch.circle.center", json!({"center": [0.0, 0.0], "diameter": round(bore)}))?;
    }
    host.run("sketch.finish", json!({}))?;
    host.run("solid.extrude", json!({"sketch": hub, "distance": round(front - aft), "operation": "join", "targets": [body], "name": hub}))?;
    Ok(())
}

/// Build a rotor. Every check runs before the first command.
pub fn build_rotor(host: &mut dyn Host, rotor: &Rotor, curve: Curve, fillet: f64) -> Result<Value, Failure> {
    let n = rotor.points;
    let te = rotor.trailing_edge;
    let mut sections: Vec<Vec<[f64; 2]>> = rotor.stations.iter().map(|s| placed(s, n, te, rotor.suction_up, rotor.mirror)).collect();
    for (s, pts) in rotor.stations.iter().zip(&sections) {
        if self_intersects(pts) {
            return Err(Failure::Input(
                "trailing_edge",
                format!(
                    "the section at r = {:.3} mm folds over itself: its chord ({:.3} mm) is too short for the thickness; lower trailing_edge or the thickness",
                    s.r, s.chord
                ),
            ));
        }
    }
    // The root: the blade's loft stops at `r_s`, just outside the hub, where its root section's
    // plane clears the hub's cylinder. That same section is extruded straight down into the hub,
    // and a fillet rounds the corner where the extrusion meets the hub's cylinder. (A loft that
    // itself crosses the cylinder gives SolidCraft's kernel an intersection it often refuses; a
    // straight extrusion meets the cylinder cleanly, and a fillet can round that edge.)
    // `root`: (r_s, the extrusion's inner end, the fillet's radius, a point on each edge to round).
    let mut root: Option<(f64, f64, f64, Vec<Value>)> = None;
    let mut w = 0.0;
    let mut hub_z = (0.0, 0.0);
    let mut lofted: Vec<(f64, usize)> = Vec::with_capacity(sections.len() + 8);
    let s0 = &rotor.stations[0];
    let root_thickness = if s0.round >= 1.0 && s0.round_thickness > 0.0 { s0.round_thickness } else { s0.thickness * s0.chord };
    let rh = rotor.hub_radius;
    let mut r_f = 0.0;
    if rotor.hub {
        let (y0, y1, z0, z1) = bounds(&sections[0]);
        let wy = y0.abs().max(y1.abs());
        if wy >= 0.9 * rh {
            return Err(Failure::Input(
                "hub_diameter",
                format!("the blade roots are {:.3} mm across; make the hub diameter more than {:.3} mm or the root chord smaller", 2.0 * wy, 2.0 * wy / 0.9),
            ));
        }
        w = wy;
        // Just clear of the cylinder (a plane touching it along a line is a contact the kernel
        // handles badly), and deep enough inside that the extrusion's end is wholly in the hub.
        let inside = (rh * rh - wy * wy).sqrt();
        let r_in = if let Some(b) = &rotor.barrel {
            // In a barrel the root ends inside the barrel's wall, clear of the exhaust passage.
            if inside - b.exhaust_radius < 0.1 * rh {
                return Err(Failure::Input(
                    "exhaust_diameter",
                    "the barrel's wall is too thin for these blade roots: make the exhaust smaller, the hub larger or the root chord smaller".into(),
                ));
            }
            0.5 * (b.exhaust_radius + inside)
        } else {
            let r_in = 0.9 * inside;
            let wall = rotor.bore / 2.0 + 0.15 * (rh - rotor.bore / 2.0);
            if r_in < wall {
                return Err(Failure::Input("bore", "the blade roots would reach the bore: make the bore or the root chord smaller, or the hub larger".into()));
            }
            r_in
        };
        // The fillet: a fraction of the root's thickness, and no bigger than the hub can take.
        r_f = (fillet * root_thickness).min(0.3 * rh).min(0.5 * (rh - wy));
        // The extrusion stands out of the hub far enough for the fillet to fit on its sides.
        let r_s = rh + (1.5 * r_f).max((0.02 * rh).max(0.2));
        // A point on each edge where the extrusion's sides meet the cylinder: each side face's
        // middle, carried in to the cylinder.
        // The extrusion's side is one smooth closed spline, so the edge is one tangent chain:
        // one point on it is enough, the outline's highest point carried in to the cylinder.
        let pts = &sections[0];
        let top = pts.iter().copied().fold(pts[0], |m, p| if p[1] > m[1] { p } else { m });
        let picks: Vec<Value> = vec![pt3([(rh * rh - top[0] * top[0]).max(0.0).sqrt(), top[0], top[1]])];
        // The loft: the root section at r_s, then sections whose spacing doubles out to the
        // first station clear of it, so its spacing grows gradually and it does not overshoot.
        lofted.push((r_s, 0));
        let last = rotor.stations.len() - 1;
        let clear = r_s + 0.03 * (rotor.radius - rh);
        let next = rotor.stations.iter().enumerate().skip(1).find(|(i, s)| *i == last || s.r > clear).map(|(i, _)| i).unwrap_or(last);
        let (start, end) = (r_s, rotor.stations[next].r);
        let mut step = 0.06 * (end - start);
        let mut r = start + step;
        while r < end - step && lofted.len() < 8 {
            let t = (r - start) / (end - start);
            let st = blade::lerp_station(&Station { r: start, ..rotor.stations[0].clone() }, &rotor.stations[next], t);
            sections.push(placed(&st, n, te, rotor.suction_up, rotor.mirror));
            lofted.push((r, sections.len() - 1));
            step *= 2.0;
            r += step;
        }
        lofted.extend(rotor.stations.iter().enumerate().skip(next).filter(|(i, s)| *i == last || s.r > clear).map(|(i, s)| (s.r, i)));
        if rotor.stations[last].r <= clear || lofted.len() < 3 {
            return Err(Failure::Input("hub_diameter", "the blade roots are too wide for this hub: make the hub larger or the root chord smaller".into()));
        }
        // The hub spans the root and its fillet, with a margin, and runs on past them.
        let pm = 1.2 * r_f + 0.04 * (z1 - z0) + 0.3;
        let (pz0, pz1) = (z0 - pm, z1 + pm);
        let span = pz1 - pz0;
        let boss = (0.08 * span).max(0.8);
        let len = if rotor.hub_length > 0.0 {
            if rotor.hub_length < span {
                return Err(Failure::Input("hub_length", format!("must be at least {:.3} mm to hold the blade roots (0 = automatic)", span)));
            }
            rotor.hub_length
        } else if rotor.barrel.is_some() {
            // A barrel is long: at least 0.9 times its diameter (its aft flare comes on top).
            (span + 2.0 * boss).max(1.8 * rh)
        } else {
            span + 2.0 * boss
        };
        let mid = 0.5 * (pz0 + pz1);
        hub_z = (mid - len / 2.0, mid + len / 2.0);
        root = Some((r_s, r_in, r_f, picks));
    } else {
        lofted.extend(rotor.stations.iter().enumerate().map(|(i, s)| (s.r, i)));
    }
    let blades = if rotor.single_blade { 1 } else { rotor.blades };
    let loft_count = lofted.len();
    if loft_count > 50 {
        return Err(Failure::Input("sections", "a loft takes at most 50 sections".into()));
    }
    // The overall axial extent, for the duct and the reply.
    let (blade_lo, blade_hi) = sections.iter().fold((f64::MAX, f64::MIN), |(lo, hi), pts| {
        let (_, _, a, b) = bounds(pts);
        (lo.min(a), hi.max(b))
    });
    let duct = match &rotor.duct {
        Some(d) => {
            let inner = 2.0 * (rotor.radius + d.clearance);
            let len = if d.length > 0.0 { d.length } else { (blade_hi - blade_lo + 4.0 * d.wall).max(0.3 * rotor.radius * 2.0) };
            let mid = 0.5 * (blade_lo + blade_hi);
            Some((inner, inner + 2.0 * d.wall, mid - len / 2.0, len))
        }
        None => None,
    };

    // Host calls: the hub (4), the root's extrusion and fillet (2), each section (4), the loft,
    // the pattern, the duct
    // (4), and a few progress and cancel checks.
    let calls = 4 + 4 + 4 * loft_count + 2 + 4 + 8;
    if calls > MAX_HOST_CALLS {
        return Err(Failure::Input("sections", format!("too many sections for one plugin run: use at most {}", (MAX_HOST_CALLS - 22) / 4 - 1)));
    }

    let body = rotor.name.clone();
    let mut bodies = vec![body.clone()];
    if rotor.hub {
        host.progress(0.02, "hub");
        match &rotor.barrel {
            Some(b) => barrel(host, &body, b, rh, rotor.bore, hub_z)?,
            None => ring(host, &format!("{body} hub"), &body, hub_z.0, 2.0 * rh, rotor.bore, hub_z.1 - hub_z.0)?,
        }
    }
    // One blade, on +X: its root extrusion, its loft and its root fillet. A circular pattern of
    // those features makes the others and joins them to the same body.
    let blade_name = format!("{body} blade");
    let root_name = format!("{body} blade root");
    let fillet_name = format!("{body} blade root fillet");
    let mut names = Vec::with_capacity(loft_count);
    for (j, &(r, i)) in lofted.iter().enumerate() {
        if j % 8 == 0 {
            host.progress(0.05 + 0.6 * j as f32 / loft_count as f32, "sketching sections");
            if host.cancelled() {
                return Err(Failure::Cancelled);
            }
        }
        let name = format!("{body} section {}", j + 1);
        sketch_section(host, &name, blade::plane(r, 0.0), &sections[i], curve)?;
        if j == 0 {
            if let Some((r_s, r_in, ..)) = &root {
                // The root, extruded straight in towards the axis: the root outline as one smooth
                // closed spline (no corners, so it meets the hub in one smooth edge the fillet can
                // follow), on the same plane as the loft's first section, which it contains.
                let root_sketch = format!("{body} root profile");
                let pts: Vec<Value> = sections[i].iter().map(|p| pt2(*p)).collect();
                host.run("sketch.create", json!({"name": root_sketch, "plane": plane_json(blade::plane(*r_s, 0.0))}))?;
                host.run("sketch.spline.fit_point", json!({"points": pts, "periodic": true}))?;
                host.run("sketch.finish", json!({}))?;
                host.run(
                    "solid.extrude",
                    json!({"sketch": root_sketch, "distance": round(r_s - r_in), "direction": "negative", "operation": "join", "targets": [body], "name": root_name}),
                )?;
            }
        }
        names.push(json!({"sketch": name}));
    }
    host.progress(0.7, "lofting the blade");
    let mut loft = json!({"sections": names, "name": blade_name});
    if rotor.hub {
        loft["operation"] = json!("join");
        loft["targets"] = json!([body]);
    } else {
        loft["operation"] = json!("new");
        loft["body_name"] = json!(body);
    }
    host.run("solid.loft", loft)?;
    let mut features = vec![];
    if let Some((_, _, r_f, picks)) = &root {
        features.push(json!(root_name));
        features.push(json!(blade_name));
        if *r_f > 0.0 {
            host.progress(0.75, "filleting the root");
            host.run("solid.fillet", json!({"edges": picks, "radius": round(*r_f), "body": body, "name": fillet_name}))?;
            features.push(json!(fillet_name));
        }
    } else {
        features.push(json!(blade_name));
    }
    if blades > 1 {
        host.progress(0.8, "the other blades");
        host.run("solid.pattern.circular", json!({"features": features, "axis": "Z", "count": blades, "name": format!("{body} blades")}))?;
    }
    if let Some((inner, outer, z, len)) = duct {
        host.progress(0.97, "duct");
        let name = format!("{body} duct");
        ring(host, &name, &name, z, outer, inner, len)?;
        bodies.push(name);
    }
    host.progress(1.0, "done");

    let r = rotor.radius;
    let span = r - rh;
    // Expanded blade area over the disc, by the trapezoid rule over the stations.
    let st = &rotor.stations;
    let blade_area: f64 = st.windows(2).map(|p| 0.5 * (p[0].chord + p[1].chord) * (p[1].r - p[0].r)).sum();
    let table: Vec<Value> = st
        .iter()
        .map(|s: &Station| {
            json!({
                "r_mm": round(s.r),
                "r_over_R": round(s.r / r),
                "chord_mm": round(s.chord),
                "blade_angle_deg": round(s.beta.to_degrees()),
                "thickness_pct": round(100.0 * s.thickness),
                "round": round(s.round),
            })
        })
        .collect();
    let beta75 = (pitch_at_75(rotor) / (2.0 * PI * 0.75 * r)).atan();
    let mut warnings = Vec::new();
    // Neighbouring roots overlap at the hub when their footprints fill its circumference.
    if rotor.hub && blades > 1 && 2.0 * (w / rh).min(1.0).asin() * f64::from(blades) > 2.0 * PI * 0.95 {
        warnings.push("neighbouring blade roots overlap where they meet the hub; they are joined into one body".to_string());
    }
    let mut out = json!({
        "body": body,
        "bodies": bodies,
        "blades": blades,
        "diameter_mm": 2.0 * r,
        "hub_diameter_mm": 2.0 * rh,
        "bore_mm": rotor.bore,
        "blade_span_mm": span,
        "pitch_at_75_mm": pitch_at_75(rotor),
        "blade_angle_at_75_deg": beta75.to_degrees(),
        "blade_area_ratio": f64::from(rotor.blades) * blade_area / (PI * r * r),
        "axial_extent_mm": [round(blade_lo), round(blade_hi)],
        "sections": table,
        "section_points": 2 * n + 1,
        "axis_note": "the rotor turns about the Z axis through the origin; blade 1 points along +X",
        "root_fillet_mm": r_f,
        "warnings": warnings,
    });
    if rotor.hub {
        out["hub_length_mm"] = json!(hub_z.1 - hub_z.0);
        out["hub_z_mm"] = json!([round(hub_z.0), round(hub_z.1)]);
    }
    if let Some((inner, outer, z, len)) = duct {
        out["duct"] = json!({"inner_diameter_mm": inner, "outer_diameter_mm": outer, "z_mm": [round(z), round(z + len)], "length_mm": len});
    }
    Ok(out)
}

/// A toroidal propeller's inputs.
pub fn toroid_design(marine: bool, p: &Value) -> Result<toroid::Toroid, Failure> {
    let mirror = match (marine, rotation(p)?) {
        (false, "default" | "ccw") | (true, "default" | "right") => false,
        (false, "cw") | (true, "left") => true,
        (false, _) => return Err(Failure::Input("rotation", "must be ccw or cw".into())),
        (true, _) => return Err(Failure::Input("rotation", "must be right or left".into())),
    };
    Ok(toroid::Toroid {
        marine,
        loops: int(p, "loops", 3)?,
        diameter: num(p, "diameter", if marine { 250.0 } else { 254.0 })?,
        pitch: num(p, "pitch", if marine { 250.0 } else { 114.3 })?,
        hub_diameter: num(p, "hub_diameter", 0.0)?,
        hub_length: num(p, "hub_length", 0.0)?,
        bore: num(p, "bore", if marine { 0.0 } else { 5.0 })?,
        root_chord: num(p, "root_chord", 0.0)?,
        tip_chord: num(p, "tip_chord", 0.0)?,
        root_thickness: num(p, "root_thickness", 0.12)?,
        tip_thickness: num(p, "tip_thickness", if marine { 0.08 } else { 0.1 })?,
        spread: num(p, "spread", if marine { 0.6 } else { 0.55 })?,
        offset: num(p, "axial_offset", 0.0)?,
        sections: int(p, "sections", 25)?,
        points: int(p, "section_points", 14)?,
        trailing_edge: num(p, "trailing_edge", if marine { 0.5 } else { 0.3 })?,
        mirror,
        fillet: num(p, "root_fillet", 0.5)?,
    })
}

/// Build a toroidal propeller: the hub, one loop (a root extrusion at each end, a loft between
/// them and fillets where the roots meet the hub),
/// and a circular pattern for the other loops.
pub fn build_toroid(host: &mut dyn Host, t: &toroid::Toroid, curve: Curve) -> Result<Value, Failure> {
    let l = t.design()?;
    let calls = 4 + 8 + 4 * l.sections.len() + 2 + 8;
    if calls > MAX_HOST_CALLS || l.sections.len() > 50 {
        return Err(Failure::Input("sections", "too many sections for one plugin run".into()));
    }
    let body = l.name.clone();
    let rh = l.hub_radius;
    host.progress(0.02, "hub");
    ring(host, &format!("{body} hub"), &body, l.hub_z.0, 2.0 * rh, t.bore, l.hub_z.1 - l.hub_z.0)?;
    let mut features = Vec::new();
    // Each root: its end section as one smooth closed spline, extruded straight in towards the
    // axis, so it meets the hub in one smooth edge for the fillet.
    for (i, (plane, pts, _)) in l.roots.iter().enumerate() {
        let side = if i == 0 { "leading" } else { "trailing" };
        let (sketch, name) = (format!("{body} {side} root profile"), format!("{body} {side} root"));
        let list: Vec<Value> = pts.iter().map(|p| pt2(*p)).collect();
        host.run("sketch.create", json!({"name": sketch, "plane": plane_json(*plane)}))?;
        host.run("sketch.spline.fit_point", json!({"points": list, "periodic": true}))?;
        host.run("sketch.finish", json!({}))?;
        // In towards the axis: against the plane's normal when it faces outwards (the leading
        // root), along it when it faces inwards (the trailing root's x runs against rotation).
        let (o, x, y) = *plane;
        let normal = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
        let outward = normal[0] * o[0] + normal[1] * o[1] > 0.0;
        let direction = if outward { "negative" } else { "positive" };
        host.run(
            "solid.extrude",
            json!({"sketch": sketch, "distance": round(l.root_depth), "direction": direction, "operation": "join", "targets": [body], "name": name}),
        )?;
        features.push(json!(name));
    }
    let mut names = Vec::with_capacity(l.sections.len());
    for (j, (plane, pts)) in l.sections.iter().enumerate() {
        if j % 8 == 0 {
            host.progress(0.05 + 0.6 * j as f32 / l.sections.len() as f32, "sketching sections");
            if host.cancelled() {
                return Err(Failure::Cancelled);
            }
        }
        let name = format!("{body} section {}", j + 1);
        sketch_section(host, &name, *plane, pts, curve)?;
        names.push(json!({"sketch": name}));
    }
    host.progress(0.7, "lofting the loop");
    let loop_name = format!("{body} loop");
    host.run("solid.loft", json!({"sections": names, "operation": "join", "targets": [body], "name": loop_name}))?;
    features.push(json!(loop_name));
    if l.fillet_radius > 0.0 {
        host.progress(0.78, "filleting the roots");
        let fillet_name = format!("{body} root fillets");
        let picks: Vec<Value> = l.roots.iter().map(|(_, _, p)| pt3(*p)).collect();
        host.run("solid.fillet", json!({"edges": picks, "radius": round(l.fillet_radius), "body": body, "name": fillet_name}))?;
        features.push(json!(fillet_name));
    }
    if t.loops > 1 {
        host.progress(0.85, "the other loops");
        host.run("solid.pattern.circular", json!({"features": features, "axis": "Z", "count": t.loops, "name": format!("{body} loops")}))?;
    }
    host.progress(1.0, "done");
    let table: Vec<Value> = l
        .table
        .iter()
        .map(|[f, r, c, a, z]| json!({"along_loop": round(*f), "r_mm": round(*r), "chord_mm": round(*c), "chord_angle_deg": round(*a), "z_mm": round(*z)}))
        .collect();
    Ok(json!({
        "body": body,
        "bodies": [body],
        "loops": t.loops,
        "diameter_mm": t.diameter,
        "pitch_mm": t.pitch,
        "pitch_ratio": t.pitch / t.diameter,
        "pitch_inches": t.pitch / 25.4,
        "diameter_inches": t.diameter / 25.4,
        "hub_diameter_mm": 2.0 * rh,
        "bore_mm": t.bore,
        "hub_length_mm": l.hub_z.1 - l.hub_z.0,
        "hub_z_mm": [round(l.hub_z.0), round(l.hub_z.1)],
        "root_chord_mm": t.auto_root_chord(),
        "tip_chord_mm": t.auto_tip_chord(),
        "spread_deg": t.spread * 360.0 / f64::from(t.loops),
        "root_fillet_mm": l.fillet_radius,
        "axial_extent_mm": [round(l.axial_extent.0), round(l.axial_extent.1)],
        "rotation": match (t.marine, t.mirror) { (false, false) => "ccw", (false, true) => "cw", (true, false) => "right", (true, true) => "left" },
        "rotation_note": if t.marine {
            "right hand turns clockwise seen from astern (from -Z) when going ahead; ahead is +Z"
        } else {
            "seen from the front (+Z, the way the thrust points); the propeller pushes air towards -Z"
        },
        "loop_note": "each loop leaves the hub forward and ahead (its leading root) and returns aft and behind (its trailing root); the sections are symmetric airfoils, their chords following the pitch helix and turning through axial at the tip",
        "sections": table,
        "section_points": 2 * t.points + 1,
        "axis_note": "the rotor turns about the Z axis through the origin; loop 1 is centred on +X",
        "warnings": l.warnings,
    }))
}

/// The plugin's one entry. Its `type` field chooses what it builds.
pub const ENTRY: &str = "propeller";

/// The `type` values, in the order the dialog offers them.
pub const TYPES: [&str; 7] = ["propeller", "marine", "marine-high-speed", "toroidal", "toroidal-marine", "ducted-fan", "wind-turbine"];

/// Run the plugin's entry: build what its `type` field asks for.
pub fn run_entry(host: &mut dyn Host, entry: &str, params: &Value) -> Result<Value, Failure> {
    if entry != ENTRY {
        return Err(Failure::Input("entry", format!("unknown entry {entry}; this plugin has one entry, `{ENTRY}`")));
    }
    let ty = TYPES[choice(params, "type", &TYPES)?];
    let kind = Kind::from_entry(ty).ok_or_else(|| Failure::Input("type", format!("must be one of {}", TYPES.join(", "))))?;
    let mut out = build(host, kind, params)?;
    out["type"] = json!(ty);
    Ok(out)
}

/// Build one kind of rotor. `params` is the entry's JSON input.
pub fn build(host: &mut dyn Host, kind: Kind, params: &Value) -> Result<Value, Failure> {
    // Polyline by default: SolidCraft 0.55's kernel lofts polyline sections far faster than
    // splines, and reliably; splines are smoother, slower, and fail on some designs.
    let curve = match choice(params, "section_curve", &["polyline", "spline"])? {
        0 => Curve::Polyline,
        _ => Curve::Spline,
    };
    if matches!(kind, Kind::Toroidal | Kind::ToroidalMarine) {
        let mut t = toroid_design(kind == Kind::ToroidalMarine, params)?;
        // An automatic hub grows, up to 1.6 times its usual size, until the loops' filleted roots
        // fit on it without crowding each other.
        if t.hub_diameter == 0.0 {
            let usual = t.diameter * if t.marine { 0.24 } else { 0.12 };
            for k in 1..=6 {
                match t.design() {
                    Err(("spread" | "hub_diameter", _)) => t.hub_diameter = usual * 1.6f64.powf(f64::from(k) / 6.0),
                    _ => break,
                }
            }
            if t.design().is_err() {
                t.hub_diameter = 0.0;
            }
        }
        return build_toroid(host, &t, curve);
    }
    let fillet = num(params, "root_fillet", 0.5)?;
    if !(0.0..=1.5).contains(&fillet) {
        return Err(Failure::Input("root_fillet", "must be 0 (none) to 1.5 times the root's thickness".into()));
    }
    let (rotor, facts) = design(kind, params)?;
    let mut out = build_rotor(host, &rotor, curve, fillet)?;
    if let (Some(o), Value::Object(f)) = (out.as_object_mut(), facts) {
        o.extend(f);
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ world: "command-plugin", path: "wit" });

    use super::{Failure, Host};
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use craft::plugin::{commands, control, log};
    use serde_json::Value;

    struct Wasm;
    impl Host for Wasm {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            match commands::run(command, &args.to_string()) {
                Ok(text) => Ok(serde_json::from_str(&text).unwrap_or(Value::Null)),
                Err(e) => Err(Failure::Command(command.to_string(), format!("{e:?}"))),
            }
        }
        fn progress(&mut self, fraction: f32, message: &str) {
            control::progress(fraction, message);
        }
        fn cancelled(&mut self) -> bool {
            control::cancelled()
        }
    }

    struct Plugin;
    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| PluginError::InvalidInput(FieldFailure { field: "params".into(), reason: e.to_string() }))?;
            match super::run_entry(&mut Wasm, &entry, &params) {
                Ok(v) => Ok(v.to_string()),
                Err(Failure::Input(field, reason)) => Err(PluginError::InvalidInput(FieldFailure { field: field.into(), reason })),
                Err(Failure::Command(command, reason)) => {
                    log::log(log::Level::Error, &format!("{command} failed: {reason}"));
                    Err(PluginError::CommandFailed(CommandFailure { command, reason }))
                }
                Err(Failure::Cancelled) => Err(PluginError::Cancelled),
            }
        }
    }

    export!(Plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake(Vec<(String, Value)>);
    impl Host for Fake {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            self.0.push((command.into(), args));
            Ok(json!({}))
        }
        fn progress(&mut self, _: f32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            false
        }
    }

    fn run(kind: Kind, p: Value) -> (Fake, Result<Value, Failure>) {
        let mut h = Fake::default();
        let r = build(&mut h, kind, &p);
        (h, r)
    }

    fn count(h: &Fake, c: &str) -> usize {
        h.0.iter().filter(|(n, _)| n == c).count()
    }

    /// The barrel's ribs start inside the shaft hub's wall: they overlap the hub ring, so they
    /// join, and stay out of the bore, so the shaft fits (bbonsen/solidcraftPropellerPlugin#2).
    #[test]
    fn barrel_ribs_leave_the_bore_clear() {
        for p in [
            json!({}),
            json!({"bore": 30, "shaft_hub_diameter": 34}),
            json!({"bore": 12, "shaft_hub_diameter": 40, "blades": 3}),
            json!({"bore": 0}),
        ] {
            let (h, r) = run(Kind::MarineHighSpeed, p.clone());
            r.unwrap_or_else(|e| panic!("{p}: {e:?}"));
            let at = h.0.iter().position(|(c, a)| c == "sketch.create" && a["name"].as_str().is_some_and(|n| n.ends_with(" rib"))).expect("rib sketch");
            let rib = &h.0[at + 1].1["points"];
            let at = h.0.iter().position(|(c, a)| c == "sketch.create" && a["name"].as_str().is_some_and(|n| n.ends_with(" shaft hub"))).expect("shaft hub sketch");
            let d: Vec<f64> = h.0[at + 1..].iter().take_while(|(c, _)| c == "sketch.circle.center").map(|(_, a)| a["diameter"].as_f64().unwrap()).collect();
            let (rs, rb) = (d[0] / 2.0, d.get(1).map_or(0.0, |d| d / 2.0));
            let inner = rib.as_array().unwrap().iter().map(|q| q[0].as_f64().unwrap()).fold(f64::INFINITY, f64::min);
            assert!(inner > rb + 0.1, "{p}: rib starts at {inner} mm, inside the {rb} mm bore radius");
            assert!(inner < rs - 0.1, "{p}: rib starts at {inner} mm, outside the {rs} mm shaft hub");
        }
    }

    #[test]
    fn every_entry_builds_with_its_defaults() {
        // The hub, one blade's pad and loft, a pattern for the others, and perhaps a duct.
        for (kind, blades, extrudes) in [(Kind::Propeller, 2, 2), (Kind::Marine, 3, 2), (Kind::WindTurbine, 3, 2), (Kind::DuctedFan, 7, 3)] {
            let (h, r) = run(kind, json!({}));
            let out = r.unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            assert_eq!(count(&h, "solid.loft"), 1, "{kind:?}");
            assert_eq!(count(&h, "solid.extrude"), extrudes, "{kind:?}");
            assert_eq!(count(&h, "sketch.create"), count(&h, "sketch.finish"));
            let pattern = &h.0.iter().find(|(c, _)| c == "solid.pattern.circular").unwrap_or_else(|| panic!("{kind:?}")).1;
            assert_eq!(pattern["count"], json!(blades), "{kind:?}");
            assert_eq!(pattern["axis"], json!("Z"));
            assert!(out["warnings"].as_array().is_some(), "{kind:?}");
            assert!(h.0.len() + 8 < MAX_HOST_CALLS, "{kind:?}: {} calls", h.0.len());
        }
    }

    #[test]
    fn toroidal_entries_build_one_loop_and_pattern_it() {
        for (kind, extrudes) in [(Kind::Toroidal, 3), (Kind::ToroidalMarine, 3)] {
            let (h, r) = run(kind, json!({}));
            let out = r.unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            assert_eq!(count(&h, "solid.loft"), 1, "{kind:?}");
            assert_eq!(count(&h, "solid.extrude"), extrudes, "{kind:?}");
            assert_eq!(count(&h, "sketch.create"), count(&h, "sketch.finish"));
            let pattern = &h.0.iter().find(|(c, _)| c == "solid.pattern.circular").unwrap_or_else(|| panic!("{kind:?}")).1;
            assert_eq!(pattern["count"], json!(3));
            // Both root extrusions, the loop and the root fillets are patterned.
            assert_eq!(pattern["features"].as_array().map(Vec::len), Some(4));
            assert_eq!(count(&h, "solid.fillet"), 1);
            let loft = &h.0.iter().find(|(c, _)| c == "solid.loft").unwrap_or_else(|| panic!("{kind:?}")).1;
            // 25 round the loop, plus graded sections near each root.
            assert!(loft["sections"].as_array().map_or(0, Vec::len) > 25);
            assert_eq!(loft["operation"], json!("join"));
            assert_eq!(out["loops"], json!(3));
            assert!(h.0.len() + 8 < MAX_HOST_CALLS, "{kind:?}: {} calls", h.0.len());
        }
        let (_, r) = run(Kind::Toroidal, json!({"rotation": "right"}));
        assert!(matches!(r, Err(Failure::Input("rotation", _))));
        let (_, r) = run(Kind::ToroidalMarine, json!({"rotation": "cw"}));
        assert!(matches!(r, Err(Failure::Input("rotation", _))));
    }

    #[test]
    fn propeller_calls_in_order() {
        let (h, r) = run(Kind::Propeller, json!({"sections": 5}));
        r.unwrap();
        let cmds: Vec<&str> = h.0.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(&cmds[..5], ["sketch.create", "sketch.circle.center", "sketch.circle.center", "sketch.finish", "solid.extrude"]);
        let hub = h.0[1].1["diameter"].as_f64().unwrap() / 2.0;
        // The loft's first section, a closed polyline just outside the hub...
        assert_eq!(&cmds[5..8], ["sketch.create", "sketch.line", "sketch.finish"]);
        assert_eq!(h.0[6].1["closed"], json!(true));
        // ...then the root: that outline as one smooth closed spline on the same plane, extruded
        // in towards the axis and joined to the hub.
        assert_eq!(&cmds[8..12], ["sketch.create", "sketch.spline.fit_point", "sketch.finish", "solid.extrude"]);
        assert_eq!(h.0[8].1["plane"], h.0[5].1["plane"]);
        assert_eq!(h.0[9].1["periodic"], json!(true));
        assert_eq!(h.0[9].1["points"], h.0[6].1["points"]);
        assert_eq!(h.0[11].1["direction"], json!("negative"));
        assert_eq!(h.0[11].1["operation"], json!("join"));
        let radii: Vec<f64> =
            h.0.iter()
                .filter(|(c, a)| c == "sketch.create" && a["name"].as_str().is_some_and(|n| n.contains("section")))
                .map(|(_, a)| a["plane"]["origin"][0].as_f64().unwrap())
                .collect();
        assert!(radii[0] > hub, "{hub} {radii:?}");
        assert!(radii.windows(2).all(|w| w[1] > w[0]), "{radii:?}");
        // The extrusion reaches inside the hub.
        assert!(radii[0] - h.0[11].1["distance"].as_f64().unwrap() < hub);
        // Then the loft, the root fillet (its edge on the hub's cylinder) and the pattern.
        let n = cmds.len();
        assert_eq!(&cmds[n - 3..], ["solid.loft", "solid.fillet", "solid.pattern.circular"]);
        let (loft, fillet, pattern) = (&h.0[n - 3].1, &h.0[n - 2].1, &h.0[n - 1].1);
        assert_eq!(loft["sections"].as_array().map_or(0, Vec::len), radii.len());
        assert_eq!(loft["operation"], json!("join"));
        let e = &fillet["edges"][0];
        assert!((e[0].as_f64().unwrap().hypot(e[1].as_f64().unwrap()) - hub).abs() < 1e-5);
        // The loft starts far enough out for the fillet to fit on the extrusion's sides.
        assert!(radii[0] - hub >= 1.5 * fillet["radius"].as_f64().unwrap() - 1e-6);
        assert_eq!(pattern["features"], json!([h.0[11].1["name"], loft["name"], fillet["name"]]));
        assert_eq!(n, 5 + 3 * radii.len() + 4 + 3);
        // Without a fillet: no fillet step, and a pattern of the root and the loft.
        let (h, _) = run(Kind::Propeller, json!({"sections": 5, "root_fillet": 0}));
        assert_eq!(count(&h, "solid.fillet"), 0);
        assert_eq!(h.0.last().unwrap().1["features"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn one_entry_and_its_type_choose_the_rotor() {
        for ty in TYPES {
            let mut h = Fake::default();
            let out = run_entry(&mut h, ENTRY, &json!({"type": ty})).unwrap_or_else(|e| panic!("{ty}: {e:?}"));
            assert_eq!(out["type"], json!(ty));
        }
        // No type: a propeller.
        let mut h = Fake::default();
        assert_eq!(run_entry(&mut h, ENTRY, &json!({})).unwrap()["type"], json!("propeller"));
        let mut h = Fake::default();
        assert!(matches!(run_entry(&mut h, ENTRY, &json!({"type": "helicopter"})), Err(Failure::Input("type", _))));
        assert!(matches!(run_entry(&mut h, "marine", &json!({})), Err(Failure::Input("entry", _))));
        assert!(h.0.is_empty());
    }

    #[test]
    fn manifest_defaults_match_the_plugin() {
        // Each field's default per type in package/plugin.json is what the plugin uses when the
        // field is left out, so a script and the dialog build the same thing.
        let manifest: Value = serde_json::from_str(include_str!("../package/plugin.json")).unwrap();
        let entry = &manifest["runtime"]["entries"][0];
        assert_eq!(entry["name"], json!(ENTRY));
        let props = entry["input_schema"]["properties"].as_object().unwrap();
        let types: Vec<&str> = props["type"]["oneOf"].as_array().unwrap().iter().map(|o| o["const"].as_str().unwrap()).collect();
        assert_eq!(types, TYPES);
        for ty in TYPES {
            let mut h = Fake::default();
            let plain = run_entry(&mut h, ENTRY, &json!({"type": ty})).unwrap();
            let mut params = json!({"type": ty});
            for (key, f) in props {
                let visible = |c: &Value| -> bool {
                    // The conditions used here: type eq/in, all, not, and field eq.
                    fn eval(c: &Value, ty: &str, p: &Value) -> bool {
                        if let Some(all) = c.get("all") {
                            return all.as_array().unwrap().iter().all(|x| eval(x, ty, p));
                        }
                        if let Some(n) = c.get("not") {
                            return !eval(n, ty, p);
                        }
                        let field = c["field"].as_str().unwrap();
                        let v = if field == "type" { json!(ty) } else { p.get(field).cloned().unwrap_or(Value::Null) };
                        if let Some(eq) = c.get("eq") {
                            return &v == eq;
                        }
                        c["in"].as_array().unwrap().contains(&v)
                    }
                    eval(c, ty, &params)
                };
                if key == "type" || f.get("x-solidcraft-visible-when").is_some_and(|c| !visible(c)) {
                    continue;
                }
                let default = f["x-solidcraft-defaults"]
                    .as_array()
                    .and_then(|rules| rules.iter().find(|r| visible(&r["when"])).map(|r| r["value"].clone()))
                    .unwrap_or_else(|| f["default"].clone());
                params[key] = default;
            }
            let mut h2 = Fake::default();
            let dialog = run_entry(&mut h2, ENTRY, &params).unwrap_or_else(|e| panic!("{ty}: {e:?}"));
            assert_eq!(h.0, h2.0, "{ty}: the dialog's defaults build something else than the plugin's ({params})");
            assert_eq!(plain["sections"], dialog["sections"]);
        }
    }

    #[test]
    fn sections_lie_on_radial_planes() {
        let (h, r) = run(Kind::Propeller, json!({"blades": 4, "sections": 4}));
        r.unwrap();
        for (_, a) in h.0.iter().filter(|(c, a)| c == "sketch.create" && a["plane"].is_object()) {
            let p = &a["plane"];
            assert!(p["origin"][0].as_f64().unwrap() > 0.0);
            assert_eq!(p["origin"][1], json!(0.0));
            assert_eq!(p["x_dir"], json!([0.0, 1.0, 0.0]));
            assert_eq!(p["y_dir"], json!([0.0, 0.0, 1.0]));
        }
    }

    #[test]
    fn polyline_by_default_and_spline_closure() {
        // By default only the root's profile is a spline (closed, periodic); the sections are
        // polylines.
        let (h, _) = run(Kind::Propeller, json!({"sections": 4}));
        assert!(h.0.iter().filter(|(c, _)| c == "sketch.spline.fit_point").all(|(_, a)| a["periodic"] == json!(true)));
        let (h, _) = run(Kind::Propeller, json!({"section_curve": "spline", "sections": 4}));
        let (spline, line) = (&h.0[6].1["points"], &h.0[7].1["points"]);
        let n = spline.as_array().unwrap().len();
        assert_eq!(line[0], spline[n - 1]);
        assert_eq!(line[1], spline[0]);
    }

    #[test]
    fn rotation_mirrors() {
        let (a, _) = run(Kind::Propeller, json!({"sections": 4, "section_curve": "spline"}));
        let (b, _) = run(Kind::Propeller, json!({"sections": 4, "section_curve": "spline", "rotation": "cw"}));
        let (pa, pb) = (&a.0[6].1["points"][16], &b.0[6].1["points"][16]);
        assert!((pa[0].as_f64().unwrap() + pb[0].as_f64().unwrap()).abs() < 1e-9);
        assert_eq!(pa[1], pb[1]);
    }

    #[test]
    fn the_most_sections_stay_within_the_host_call_limit() {
        for kind in [Kind::Propeller, Kind::Marine, Kind::DuctedFan, Kind::WindTurbine, Kind::Toroidal, Kind::ToroidalMarine] {
            let sections = if matches!(kind, Kind::Toroidal | Kind::ToroidalMarine) { 45 } else { 40 };
            let (h, r) = run(kind, json!({"sections": sections, "section_points": 60}));
            match r {
                Ok(_) => assert!(h.0.len() + 8 <= MAX_HOST_CALLS, "{kind:?}: {}", h.0.len()),
                Err(Failure::Input("sections", _)) => assert!(h.0.is_empty()),
                Err(e) => panic!("{kind:?}: {e:?}"),
            }
        }
    }

    #[test]
    fn bad_inputs_are_refused_before_any_command() {
        for (kind, p, field) in [
            (Kind::Propeller, json!({"blades": 1}), "blades"),
            (Kind::Propeller, json!({"rotation": "left"}), "rotation"),
            (Kind::Propeller, json!({"hub_diameter": 5.5}), "hub_diameter"),
            (Kind::Propeller, json!({"bore": 14, "hub_diameter": 16}), "bore"),
            (Kind::Propeller, json!({"hub_length": 1}), "hub_length"),
            (Kind::Propeller, json!({"sections": 60}), "sections"),
            (Kind::Marine, json!({"area_ratio": 2}), "area_ratio"),
            (Kind::Marine, json!({"rotation": "cw"}), "rotation"),
            (Kind::WindTurbine, json!({"tip_speed_ratio": 30}), "tip_speed_ratio"),
            (Kind::WindTurbine, json!({"build": "nacelle"}), "build"),
            (Kind::WindTurbine, json!({"root_transition": 0.05}), "root_transition"),
            (Kind::DuctedFan, json!({"duct": "yes"}), "duct"),
            (Kind::DuctedFan, json!({"diameter": "big"}), "diameter"),
        ] {
            let (h, r) = run(kind, p.clone());
            match r {
                Err(Failure::Input(f, _)) => assert_eq!(f, field, "{kind:?} {p}"),
                other => panic!("{kind:?} {p}: {other:?}"),
            }
            assert!(h.0.is_empty(), "{kind:?} {p}");
        }
    }

    #[test]
    fn wind_turbine_blade_alone_is_a_new_body() {
        let (h, r) = run(Kind::WindTurbine, json!({"build": "blade"}));
        let out = r.unwrap();
        assert_eq!(count(&h, "solid.extrude"), 0);
        assert_eq!(count(&h, "solid.loft"), 1);
        assert_eq!(
            out["sections"].as_array().map(Vec::len),
            h.0.iter().find(|(c, _)| c == "solid.loft").and_then(|(_, a)| a["sections"].as_array().map(Vec::len))
        );
        assert_eq!(h.0.iter().find(|(c, _)| c == "solid.loft").unwrap().1["operation"], json!("new"));
        assert_eq!(out["blades"], json!(1));
    }

    #[test]
    fn ducted_fan_duct_clears_the_tips() {
        let (_, r) = run(Kind::DuctedFan, json!({"tip_clearance": 0.5, "duct_wall": 2}));
        let out = r.unwrap();
        assert_eq!(out["duct"]["inner_diameter_mm"], json!(65.0));
        assert_eq!(out["duct"]["outer_diameter_mm"], json!(69.0));
        let (h, _) = run(Kind::DuctedFan, json!({"duct": false}));
        assert_eq!(count(&h, "solid.extrude"), 2);
    }

    #[test]
    fn hostile_numbers_never_panic() {
        let vals = [json!(-1), json!(0), json!(1e308), json!(-1e308), json!(0.5), json!(3), json!(1000), json!(null), json!("x"), json!(true)];
        let keys = [
            "blades",
            "diameter",
            "pitch",
            "hub_diameter",
            "hub_length",
            "bore",
            "root_chord",
            "max_chord",
            "max_chord_at",
            "tip_chord",
            "root_thickness",
            "tip_thickness",
            "camber",
            "camber_position",
            "sections",
            "section_points",
            "trailing_edge",
            "area_ratio",
            "skew",
            "rake",
            "thickness_scale",
            "tip_speed_ratio",
            "design_cl",
            "angle_of_attack",
            "root_diameter",
            "root_transition",
            "tip_clearance",
            "duct_wall",
            "duct_length",
            "rpm",
            "wind_speed",
        ];
        for kind in [Kind::Propeller, Kind::Marine, Kind::WindTurbine, Kind::DuctedFan] {
            for k in keys {
                for v in &vals {
                    let mut p = json!({});
                    p[k] = v.clone();
                    let _ = run(kind, p);
                }
            }
        }
    }
}
