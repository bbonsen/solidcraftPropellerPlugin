//! Toroidal propellers: each blade is a closed loop. A leading arm leaves the hub forward and
//! ahead in the direction of rotation, runs out to a tip bridge, and comes back to the hub as a
//! trailing arm, aft and behind. The loop is one loft through airfoil sections square to its
//! centreline, each turned to the blade angle of the propeller's pitch.
//!
//! A section's chord turns from the blade angle on the leading arm,
//! through axial at the tip, to the blade angle on the trailing arm, so both arms meet the air
//! leading edge first. The section's two faces swap sides on the way round (the face on top of
//! the leading arm is underneath on the trailing arm), so the sections are symmetric: a cambered
//! airfoil would be cambered the wrong way on one arm.
//!
//! Conventions as for the other rotors: the rotor turns about +Z, counter-clockwise seen from
//! +Z unless mirrored, and pushes air towards -Z.

use crate::blade::{bounds, placed, self_intersects, Station};
use crate::design::{fmt, Check};
use std::f64::consts::PI;

/// A toroidal propeller.
#[derive(Clone, Debug)]
pub struct Toroid {
    pub marine: bool,
    pub loops: u32,
    pub diameter: f64,
    pub pitch: f64,
    pub hub_diameter: f64,
    pub hub_length: f64,
    pub bore: f64,
    /// Chord where the arms meet the hub, and at the tip bridge, mm.
    pub root_chord: f64,
    pub tip_chord: f64,
    /// Thickness as a fraction of the chord, at the roots and at the tip.
    pub root_thickness: f64,
    pub tip_thickness: f64,
    /// The angle between a loop's two roots, as a fraction of the spacing between loops.
    pub spread: f64,
    /// Axial distance between a loop's two roots, mm.
    pub offset: f64,
    pub sections: u32,
    pub points: u32,
    pub trailing_edge: f64,
    pub mirror: bool,
    /// The root fillet's radius as a fraction of the root's thickness; 0 for none.
    pub fillet: f64,
}

/// A point and its sketch plane: (origin, x_dir, y_dir).
pub type Plane = ([f64; 3], [f64; 3], [f64; 3]);

/// The loop worked out, ready to build.
#[derive(Clone, Debug)]
pub struct Loop {
    pub name: String,
    pub hub_radius: f64,
    /// Each section's plane and its outline in that plane, from the leading arm's root to the
    /// trailing arm's.
    pub sections: Vec<(Plane, Vec<[f64; 2]>)>,
    /// Section facts for the reply: (distance along the loop as a fraction, radius, chord,
    /// chord angle from the plane of rotation in degrees, axial position).
    pub table: Vec<[f64; 5]>,
    /// The loop's two roots: each end section's plane and outline (the loop's first and last
    /// sections, just outside the hub), extruded `root_depth` straight in towards the axis, and
    /// a point on the edge where that extrusion meets the hub, for the fillet.
    pub roots: [(Plane, Vec<[f64; 2]>, [f64; 3]); 2],
    pub root_depth: f64,
    /// The root fillets' radius, mm (0 for none).
    pub fillet_radius: f64,
    /// Where the loop's ends are, from the axis.
    pub r_s: f64,
    pub hub_z: (f64, f64),
    pub axial_extent: (f64, f64),
    pub warnings: Vec<String>,
}

fn within(field: &'static str, v: f64, lo: f64, hi: f64, unit: &str) -> Check<f64> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(v)
    } else {
        Err((field, format!("must be {lo}…{hi}{unit}")))
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    if n > 0.0 {
        scale(a, 1.0 / n)
    } else {
        a
    }
}

/// Radial and tangential unit vectors at `angle`.
fn radial(angle: f64) -> [f64; 3] {
    [angle.cos(), angle.sin(), 0.0]
}

fn tangential(angle: f64) -> [f64; 3] {
    [-angle.sin(), angle.cos(), 0.0]
}

const Z: [f64; 3] = [0.0, 0.0, 1.0];

impl Toroid {
    fn hub_radius(&self) -> Check<f64> {
        let d = self.diameter;
        let auto = if self.marine { 0.24 * d } else { 0.12 * d };
        let h = if self.hub_diameter > 0.0 { self.hub_diameter } else { auto.max(self.bore + 4.0) };
        if !(h.is_finite() && h > self.bore + 1.0) {
            return Err(("hub_diameter", format!("must be more than the bore + 1 mm ({:.3} mm)", self.bore + 1.0)));
        }
        if h >= 0.6 * d {
            return Err(("hub_diameter", format!("must be less than 60% of the diameter ({:.3} mm)", 0.6 * d)));
        }
        Ok(h / 2.0)
    }

    pub fn auto_root_chord(&self) -> f64 {
        if self.root_chord > 0.0 {
            self.root_chord
        } else if self.marine {
            0.15 * self.diameter
        } else {
            0.1 * self.diameter
        }
    }

    pub fn auto_tip_chord(&self) -> f64 {
        if self.tip_chord > 0.0 {
            self.tip_chord
        } else {
            0.6 * self.auto_root_chord()
        }
    }

    /// Work out the loop.
    pub fn design(&self) -> Check<Loop> {
        let (lo, hi) = if self.marine { (2, 6) } else { (2, 8) };
        if !(lo..=hi).contains(&self.loops) {
            return Err(("loops", format!("must be {lo}…{hi}")));
        }
        let d = within("diameter", self.diameter, 20.0, 10_000.0, " mm")?;
        let pitch = within("pitch", self.pitch, 0.1 * d, 3.0 * d, " mm (0.1…3 × diameter)")?;
        let bore = within("bore", self.bore, 0.0, 0.5 * d, " mm")?;
        let rh = self.hub_radius()?;
        let c_root = within("root_chord", self.auto_root_chord(), 0.5, 0.5 * d, " mm")?;
        let c_tip = within("tip_chord", self.auto_tip_chord(), 0.5, 0.5 * d, " mm")?;
        let t_root = within("root_thickness", self.root_thickness, 0.04, 0.3, "")?;
        let t_tip = within("tip_thickness", self.tip_thickness, 0.04, 0.3, "")?;
        let spread = within("spread", self.spread, 0.2, 0.9, " (fraction of the spacing between loops)")?;
        let offset = if self.offset > 0.0 { self.offset } else { c_root };
        let offset = within("axial_offset", offset, 0.0, d, " mm")?;
        within("hub_length", self.hub_length, 0.0, 10.0 * d, " mm")?;
        within("trailing_edge", self.trailing_edge, 0.0, 5.0, " mm")?;
        if !(9..=45).contains(&self.sections) {
            return Err(("sections", "must be 9…45".into()));
        }
        if !(6..=60).contains(&self.points) {
            return Err(("section_points", "must be 6…60".into()));
        }
        let n = self.points as usize;
        let te = self.trailing_edge;
        let r = d / 2.0;
        // The tip bridge's chord runs axially, so the loop's outer edge is its centreline plus
        // half the tip's thickness.
        let rt = r - 0.5 * t_tip * c_tip;
        if rt <= rh * 1.3 {
            return Err(("hub_diameter", "the hub leaves no room for the loops: make it smaller or the diameter larger".into()));
        }
        let dtheta = spread * 2.0 * PI / f64::from(self.loops);
        let (ta, tb) = (0.5 * dtheta, -0.5 * dtheta);
        let (za, zb) = (0.5 * offset, -0.5 * offset);
        let m = if self.mirror { -1.0 } else { 1.0 };
        let mirror3 = |p: [f64; 3]| [p[0], m * p[1], p[2]];
        let mirror_plane = |(o, x, y): Plane| (mirror3(o), mirror3(x), mirror3(y));

        // A section of the given chord, thickness and chord angle, centred on its point.
        // Near its roots the loop is a rounded oval shank, as a blade's root is, blending into
        // the airfoil over the first part of each arm: `u` is how far along the arm, as a fraction
        // of the way from the root to the tip's radius (0 at a root). The root extrusion's
        // smooth outline follows an oval easily; round a thin airfoil it would kink.
        let shank_w = 0.6 * c_root;
        let shank_t = (1.5 * t_root * c_root).max(0.4 * shank_w);
        let section = |c: f64, t: f64, alpha: f64, u: f64| -> Vec<[f64; 2]> {
            let b = (u / 0.15).clamp(0.0, 1.0);
            let round = 1.0 - b * b * (3.0 - 2.0 * b);
            let s = Station { pivot: 0.5, round, round_diameter: shank_w, round_thickness: shank_t, ..Station::foil(0.0, c, alpha, t) };
            placed(&s, n, te, true, false)
        };
        // Chord and thickness by s = sin(π t): the roots at s = 0, the tip at s = 1.
        let chord = |s: f64| c_root + (c_tip - c_root) * s;
        let thick = |s: f64| t_root + (t_tip - t_root) * s;

        // The root sections, square to the radial direction.
        let root_a = section(c_root, t_root, (pitch / (2.0 * PI * rh)).atan(), 0.0);
        let (y0, y1, _, _) = bounds(&root_a);
        let wy = y0.abs().max(y1.abs());
        if wy >= 0.9 * rh {
            return Err((
                "hub_diameter",
                format!("the loop roots are {:.3} mm across; make the hub diameter more than {:.3} mm or the root chord smaller", 2.0 * wy, 2.0 * wy / 0.9),
            ));
        }
        // The root fillets: a fraction of the root's thickness, no bigger than the hub can take.
        let fillet = within("root_fillet", self.fillet, 0.0, 1.5, " (fraction of the root's thickness)")?;
        let r_f = (fillet * t_root * c_root).min(0.3 * rh).min(0.5 * (rh - wy));
        // The loop's ends lie just outside the hub, high enough for the fillet to fit on the sides
        // of the root extrusions that reach from them into the hub.
        let r_s = rh + (1.5 * r_f).max((0.02 * rh).max(0.2));
        let r_in = 0.9 * (rh * rh - wy * wy).sqrt();
        if r_in < bore / 2.0 + 0.15 * (rh - bore / 2.0) {
            return Err(("bore", "the loop roots would reach the bore: make the bore or the root chord smaller, or the hub larger".into()));
        }
        if rt <= r_s * 1.25 {
            return Err(("hub_diameter", "the hub leaves no room for the loops: make it smaller or the diameter larger".into()));
        }

        // The centreline: r rises from r_s, just outside the hub, as √sin(πt), so both ends leave the hub
        // radially, and the angle and axial position move from root A to root B with zero slope
        // at both ends.
        let q = 0.5;
        let t0 = 0.0;
        let point = |t: f64| -> [f64; 3] {
            let s = (PI * t).sin().max(0.0);
            let g = 0.5 * (1.0 - (PI * t).cos());
            let rr = r_s + (rt - r_s) * s.powf(q);
            let th = ta + (tb - ta) * g;
            add(scale(radial(th), rr), [0.0, 0.0, za + (zb - za) * g])
        };
        // A section of the loop between its ends: its plane (square to the centreline), chord
        // angle and centre, at `t` of the way round.
        let on_loop = |t: f64| -> (Plane, f64, [f64; 3]) {
            let p = point(t);
            let h = 1e-5;
            let tan = unit(add(point(t + h), scale(point(t - h), -1.0)));
            let w = unit(add(Z, scale(tan, -dot(Z, tan))));
            let v = cross(w, tan);
            let rr = (p[0] * p[0] + p[1] * p[1]).sqrt();
            let th = p[1].atan2(p[0]);
            // How far the section's x axis runs along the direction of rotation: 1 on the
            // leading arm's root, 0 across the tip bridge, -1 on the trailing arm's root. The
            // chord takes the blade angle of a helix of the pitch, scaled by that, so it turns
            // smoothly through axial at the tip. (Projecting the helix itself onto the section
            // fails at the tip, where the bridge runs nearly along it.)
            let e = dot(v, tangential(th));
            ((p, v, w), pitch.atan2(2.0 * PI * rr * e), p)
        };
        let count = self.sections as usize;
        let mut sections = Vec::with_capacity(count);
        let mut table = Vec::with_capacity(count);
        for k in 0..count {
            let t = t0 + (1.0 - 2.0 * t0) * k as f64 / (count - 1) as f64;
            let s = (PI * t).sin();
            let c = chord(s);
            let (plane, alpha, p) = if k == 0 || k == count - 1 {
                // The ends lie on planes square to the radial direction, at r_s.
                let (th, z, sign) = if k == 0 { (ta, za, 1.0) } else { (tb, zb, -1.0) };
                let o = add(scale(radial(th), r_s), [0.0, 0.0, z]);
                let v = scale(tangential(th), sign);
                let alpha = pitch.atan2(sign * 2.0 * PI * r_s);
                ((o, v, Z), alpha, o)
            } else {
                on_loop(t)
            };
            let pts = section(c, thick(s), alpha, s.max(0.0).sqrt());
            if self_intersects(&pts) {
                return Err(("trailing_edge", format!("a section {:.3} mm long folds over itself: lower trailing_edge or the thickness", c)));
            }
            let rr = (p[0] * p[0] + p[1] * p[1]).sqrt();
            table.push([(t - t0) / (1.0 - 2.0 * t0), rr, c, alpha.to_degrees(), p[2]]);
            sections.push((mirror_plane(plane), pts));
        }

        // Near each end, sections of the loop itself at spacing that doubles out to its first
        // regular section, so the loft's spacing, and the section's turn, grow gradually.
        let first = table[1][1].min(table[count - 2][1]);
        let graded = |leading: bool| -> Check<Vec<(Plane, Vec<[f64; 2]>)>> {
            let mut out = Vec::new();
            let mut step = 0.06 * (first - r_s);
            let mut rr = r_s + step;
            while rr < first - step && out.len() < 6 {
                let sv = ((rr - r_s) / (rt - r_s)).powf(1.0 / q).clamp(0.0, 1.0);
                let t = sv.asin() / PI;
                let t = if leading { t } else { 1.0 - t };
                let (plane, alpha, _) = on_loop(t);
                let sec = section(chord(sv), thick(sv), alpha, sv.sqrt());
                if self_intersects(&sec) {
                    return Err(("trailing_edge", "a section near a loop's root folds over itself: lower trailing_edge or the thickness".into()));
                }
                out.push((mirror_plane(plane), sec));
                step *= 2.0;
                rr += step;
            }
            Ok(out)
        };
        let (ga, gb) = (graded(true)?, graded(false)?);
        let mut all: Vec<(Plane, Vec<[f64; 2]>)> = vec![sections[0].clone()];
        all.extend(ga);
        all.extend(sections[1..count - 1].iter().cloned());
        all.extend(gb.into_iter().rev());
        all.push(sections[count - 1].clone());
        if all.len() > 50 {
            return Err(("sections", "near the roots the loop needs more than 50 sections: use fewer sections".into()));
        }
        let (end_a, end_b) = (sections[0].clone(), sections[count - 1].clone());
        sections = all;

        // The roots' footprints, in each root's standard radial plane (x along rotation). Root B's
        // section was drawn with x against rotation; flip it into that frame.
        let footprint = |pts: &[[f64; 2]], z: f64, flip: bool| -> (f64, f64, f64, f64) {
            let f = if flip { -1.0 } else { 1.0 };
            let moved: Vec<[f64; 2]> = pts.iter().map(|p| [f * p[0], p[1] + z]).collect();
            bounds(&moved)
        };
        let pa = footprint(&end_a.1, za, false);
        let pb = footprint(&end_b.1, zb, true);
        // The roots, with their fillets, must not overlap on the hub, as (arc along the
        // circumference, axial) boxes: a loop's own two roots, nor one loop's trailing root and
        // the next loop's leading root.
        let foot = |th: f64, (y0, y1, z0, z1): (f64, f64, f64, f64)| (th * rh + y0 - r_f, th * rh + y1 + r_f, z0 - r_f, z1 + r_f);
        let overlap = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)| a.0 < b.1 && b.0 < a.1 && a.2 < b.3 && b.2 < a.3;
        if overlap(foot(ta, pa), foot(tb, pb)) {
            return Err(("spread", "a loop's two roots overlap on the hub: increase spread or axial_offset, or make the root chord smaller".into()));
        }
        if overlap(foot(tb, pb), foot(ta - 2.0 * PI / f64::from(self.loops), pa)) {
            return Err(("spread", "neighbouring loops' roots overlap on the hub: decrease spread, use fewer loops, or make the root chord smaller".into()));
        }
        // A point on the edge where each root extrusion meets the hub: the outline's highest
        // point, carried in to the cylinder.
        let pick = |(o, x, y): Plane, pts: &[[f64; 2]]| -> [f64; 3] {
            let top = pts.iter().copied().fold(pts[0], |m, p| if p[1] > m[1] { p } else { m });
            let w = add(o, add(scale(x, top[0]), scale(y, top[1])));
            let r = (w[0] * w[0] + w[1] * w[1]).sqrt();
            [w[0] * rh / r, w[1] * rh / r, w[2]]
        };
        let roots = [(end_a.0, end_a.1.clone(), pick(end_a.0, &end_a.1)), (end_b.0, end_b.1.clone(), pick(end_b.0, &end_b.1))];

        // The hub spans both roots and their fillets, with a margin, and runs on past them.
        let (lo, hi) = (pa.2.min(pb.2), pa.3.max(pb.3));
        let pm = 1.2 * r_f + 0.04 * (hi - lo) + 0.3;
        let (lo, hi) = (lo - pm, hi + pm);
        let span = hi - lo;
        let len = if self.hub_length > 0.0 {
            if self.hub_length < span {
                return Err(("hub_length", format!("must be at least {:.3} mm to hold the loop roots (0 = automatic)", span)));
            }
            self.hub_length
        } else {
            span + 2.0 * (0.08 * span).max(0.8)
        };
        let mid = 0.5 * (lo + hi);
        let hub_z = (mid - len / 2.0, mid + len / 2.0);

        // The overall axial extent: each section's points lifted into 3D.
        let mut ext = (f64::MAX, f64::MIN);
        for ((o, x, y), pts) in &sections {
            for p in pts {
                let z = o[2] + p[0] * x[2] + p[1] * y[2];
                ext = (ext.0.min(z), ext.1.max(z));
            }
        }
        let mut warnings = Vec::new();
        // Neighbouring loops: root B of one and root A of the next are this far apart.
        let gap = 2.0 * PI / f64::from(self.loops) - dtheta;
        if gap * rh < 0.5 * c_root {
            warnings.push("neighbouring loops' roots are close together on the hub; consider a smaller spread or fewer loops".to_string());
        }
        let kind = if self.marine { "Toroidal marine propeller" } else { "Toroidal propeller" };
        Ok(Loop {
            name: format!("{kind} {}x{} {}-loop", fmt(d), fmt(pitch), self.loops),
            hub_radius: rh,
            sections,
            table,
            roots,
            root_depth: r_s - r_in,
            fillet_radius: r_f,
            r_s,
            hub_z,
            axial_extent: ext,
            warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toroid() -> Toroid {
        Toroid {
            marine: false,
            loops: 3,
            diameter: 254.0,
            pitch: 114.3,
            hub_diameter: 0.0,
            hub_length: 0.0,
            bore: 5.0,
            root_chord: 0.0,
            tip_chord: 0.0,
            root_thickness: 0.12,
            tip_thickness: 0.1,
            spread: 0.55,
            offset: 0.0,
            sections: 25,
            points: 14,
            trailing_edge: 0.3,
            mirror: false,
            fillet: 0.0,
        }
    }

    #[test]
    fn ends_sit_just_outside_the_hub_and_the_tip_reaches_the_diameter() {
        let l = toroid().design().unwrap();
        let (o, x, y) = l.sections[0].0;
        assert!(((o[0] * o[0] + o[1] * o[1]).sqrt() - l.r_s).abs() < 1e-9);
        assert!(l.r_s > l.hub_radius);
        // The roots are the loop's end sections, extruded into the hub.
        assert_eq!(l.roots[0].0, l.sections[0].0);
        assert_eq!(l.roots[1].1, l.sections[l.sections.len() - 1].1);
        assert!(l.root_depth > l.r_s - l.hub_radius);
        assert_eq!(y, Z);
        // Root A's x runs along rotation; root B's against it.
        assert!(dot(x, tangential(o[1].atan2(o[0]))) > 0.999);
        let (ob, xb, _) = l.sections[l.sections.len() - 1].0;
        assert!(dot(xb, tangential(ob[1].atan2(ob[0]))) < -0.999);
        // Root A is forward (+Z), root B aft.
        assert!(o[2] > 0.0 && ob[2] < 0.0);
        let rmax = l.table.iter().map(|s| s[1]).fold(0.0, f64::max);
        assert!(rmax > 0.97 * 127.0 && rmax < 127.0, "{rmax}");
    }

    #[test]
    fn chord_turns_through_axial_at_the_tip() {
        let l = toroid().design().unwrap();
        let first = l.table[0][3];
        let mid = l.table[l.table.len() / 2][3];
        let last = l.table[l.table.len() - 1][3];
        assert!(first > 0.0 && first < 90.0, "{first}");
        assert!((mid - 90.0).abs() < 15.0, "{mid}");
        assert!((last - (180.0 - first)).abs() < 1e-9, "{last}");
        // Continuous on the way round: always between flat and reversed, and no flips.
        for w in l.table.windows(2) {
            assert!(w[1][3] > 0.0 && w[1][3] < 180.0);
            assert!((w[1][3] - w[0][3]).abs() < 50.0, "{} -> {}", w[0][3], w[1][3]);
        }
    }

    #[test]
    fn filleted_roots_stand_clear_of_the_hub_by_more_than_the_fillet() {
        let l = Toroid { fillet: 0.5, ..toroid() }.design().unwrap();
        assert!(l.fillet_radius > 0.0);
        assert!(l.r_s - l.hub_radius >= 1.5 * l.fillet_radius - 1e-9);
        // The fillet picks lie on the hub's cylinder.
        for (_, _, p) in &l.roots {
            assert!(((p[0] * p[0] + p[1] * p[1]).sqrt() - l.hub_radius).abs() < 1e-9);
        }
    }

    #[test]
    fn mirror_swaps_sides() {
        let a = toroid().design().unwrap();
        let b = Toroid { mirror: true, ..toroid() }.design().unwrap();
        let (oa, ob) = (a.sections[5].0 .0, b.sections[5].0 .0);
        assert!((oa[1] + ob[1]).abs() < 1e-9 && (oa[0] - ob[0]).abs() < 1e-9);
        let (pa, pb) = (a.roots[0].2, b.roots[0].2);
        assert!((pa[1] + pb[1]).abs() < 1e-9 && (pa[0] - pb[0]).abs() < 1e-9);
    }

    #[test]
    fn bad_inputs() {
        assert_eq!(Toroid { loops: 1, ..toroid() }.design().err().map(|e| e.0), Some("loops"));
        assert_eq!(Toroid { spread: 1.5, ..toroid() }.design().err().map(|e| e.0), Some("spread"));
        assert_eq!(Toroid { hub_diameter: 200.0, ..toroid() }.design().err().map(|e| e.0), Some("hub_diameter"));
        assert_eq!(Toroid { sections: 5, ..toroid() }.design().err().map(|e| e.0), Some("sections"));
        // A loop's two roots close together and nearly level: they collide.
        let close = Toroid { spread: 0.2, offset: 0.5, ..toroid() };
        assert_eq!(close.design().err().map(|e| e.0), Some("spread"));
        assert!(Toroid { offset: 60.0, ..close }.design().is_ok());
    }
}
