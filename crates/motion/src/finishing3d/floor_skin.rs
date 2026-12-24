//! The programmed floor against 32-bit model coordinates (#8355).
//!
//! A mesh file (binary STL above all) stores 32-bit numbers, while
//! `bottom_z` is worked out in 64 bits. A flat floor that the user names
//! as Bottom Z can therefore read a few ten-millionths of a millimetre
//! "below" it, and `TOUCH_EPS`, the skin of 64-bit sums, dropped the whole
//! floor from the pass without a word.
//!
//! The law here: LEVEL ground that lies under the floor by no more than
//! the skin is cut AT the floor. The tip is held at `bottom_z`; it never
//! follows the ground down, so nothing is cut deeper than before. Ground
//! with a slope keeps the exact floor (a slope loses microns at its foot,
//! never a floor), an answer that keeps the exact floor always wins over a
//! held one, and the clearance test (`ball_clear`) keeps `TOUCH_EPS`.
//!
//! Provenance: IEEE-754 binary32 spacing and our own design notes
//! (`docs/decisions/8355-floor-at-bottom-z.md`). No vendor material.

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::grid::SupSet;
use super::params::{below_floor, Finish3DParams, FinishPattern, TOUCH_EPS};
use super::support::{ball_clear, build_sups, column_clear, Sup};

/// 32-bit steps that the skin spans at the model's reach. The floor and
/// the face that Bottom Z is measured from are each half a step off; a
/// turned setup mixes three axes (times 1.8) and a file in inches is
/// rounded before it is scaled (times 2 at most): 3.5 steps.
const STEPS: f64 = 4.0;
/// The skin of a small model (mm): its file may stand up to 128 mm away
/// from the origin that the setup later gives it.
const MIN_SKIN: f64 = 1e-5;
/// The skin never passes a micron, however far out the coordinates lie.
const MAX_SKIN: f64 = 1e-3;
/// The most a level normal leans (a sine): room for 32-bit corners on a
/// small facet, far under any slope a user models.
const LEVEL: f64 = 1e-3;

/// The skin under the programmed floor for a model of these facets.
pub(super) fn floor_skin(sups: &[Sup]) -> f64 {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for v in sups.iter().flat_map(|s| s.tri) {
        for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
            lo[i] = lo[i].min(c);
            hi[i] = hi[i].max(c);
        }
    }
    // The span too: an origin at the part's middle halves its coordinates.
    let reach = (0..3).fold(0.0f64, |m, i| m.max(lo[i].abs()).max(hi[i].abs()).max(hi[i] - lo[i]));
    (STEPS * f64::from(f32::EPSILON) * reach).clamp(MIN_SKIN, MAX_SKIN)
}

/// Does a face with the sky normal `m` lie level?
pub(super) fn level(m: Point3) -> bool {
    m.z > 0.0 && m.x.hypot(m.y) <= LEVEL
}

/// The held height: the ball centre that rests its tip ON the floor, for
/// a centre `cz` over level ground whose own tip `below_floor` drops by no
/// more than `skin`. `None` for every other centre.
pub(super) fn held(cz: f64, r: f64, floor_tip: f64, skin: f64) -> Option<f64> {
    let tip = cz - r;
    (below_floor(tip, floor_tip) && tip >= floor_tip - skin).then_some(floor_tip + r)
}

/// [`held`] for a centre `c` that rests on a face with normal `m`: lifted
/// onto the floor where the law holds it, else `c` itself.
pub(super) fn lift(c: Point3, m: Point3, r: f64, floor_tip: f64, skin: f64) -> Point3 {
    match held(c.z, r, floor_tip, skin) {
        Some(z) if level(m) => Point3::new(c.x, c.y, z),
        _ => c,
    }
}

/// The centre held at the floor over level ground a 32-bit hair below it
/// (#8355), where the ball is clear there: it answers only where no
/// candidate keeps the exact floor.
pub(super) fn hold_on(s: &Sup, x: f64, y: f64, cz: f64, r: f64, floor_tip: f64, sups: &SupSet) -> Option<f64> {
    let z = held(cz, r, floor_tip, sups.skin()).filter(|_| level(s.m))?;
    ball_clear(Point3::new(x, y, z), sups, r).then_some(z)
}

/// Does this pattern promise to cut level ground? The ring and crease
/// patterns do not (Waterline, Morph's lofts, Pencil, Corner), nor does
/// Project, which rides outlines.
fn cuts_floors(pattern: FinishPattern) -> bool {
    !matches!(
        pattern,
        FinishPattern::Waterline
            | FinishPattern::Morph
            | FinishPattern::Pencil
            | FinishPattern::Corner
            | FinishPattern::Project
    )
}

/// Say what the floor law still drops inside the tolerance: level ground
/// under Bottom Z by more than the skin and by no more than `tolerance`,
/// where the ball could rest and plunge, is left standing, and the path
/// says so as lost coverage. Deeper ground is outside the depths the user
/// asked for and gets no note. `area` is the tool-centre area that the
/// path is clipped to.
pub fn note_floor_left(path: &mut Toolpath, facets: &[Triangle], p: &Finish3DParams, area: Option<&Region>) {
    if !cuts_floors(p.pattern) {
        return;
    }
    let r = p.tool_diameter * 0.5;
    let in_band = |z: f64| z < p.bottom_z - TOUCH_EPS && z >= p.bottom_z - p.tolerance;
    if !facets.iter().any(|f| in_band(f.a.z) && in_band(f.b.z) && in_band(f.c.z)) {
        return; // the common case: no support set is built for it
    }
    let sups = build_sups(facets, r);
    let (mut left, mut low) = (0usize, f64::INFINITY);
    for s in &sups {
        let (z0, z1) = s.tri.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v.z), b.max(v.z)));
        if !level(s.m) || !in_band(z0) || z1 >= p.bottom_z - sups.skin() {
            continue;
        }
        if probes(s).into_iter().any(|q| dropped(q, r, p, area, &sups)) {
            left += 1;
            low = low.min(z0);
        }
    }
    if left > 0 {
        let msg = format!(
            "3D Finish: {left} flat facet(s) lie up to {:.6} mm under Bottom Z {:.6}, inside the tolerance, and are not cut - lower Bottom Z by that much to finish them",
            p.bottom_z - low,
            p.bottom_z
        );
        path.lost.push(msg.clone());
        path.notes.push(msg);
    }
}

/// Four points of a facet: its middle and the points halfway to a corner.
fn probes(s: &Sup) -> [Point3; 4] {
    let [a, b, c] = s.tri;
    let m = Point3::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
    let half = |v: Point3| Point3::new((m.x + v.x) * 0.5, (m.y + v.y) * 0.5, (m.z + v.z) * 0.5);
    [m, half(a), half(b), half(c)]
}

/// Could the ball rest on the level ground at `q`, inside `area`, down a
/// clear column? Then the floor alone kept the pass off it.
fn dropped(q: Point3, r: f64, p: &Finish3DParams, area: Option<&Region>, sups: &SupSet) -> bool {
    let c = Point3::new(q.x, q.y, q.z + r + TOUCH_EPS);
    area.is_none_or(|a| a.contains(Point2::new(q.x, q.y)))
        && ball_clear(c, sups, r)
        && column_clear(c.x, c.y, c.z, p.clearance_z + r, r - TOUCH_EPS, sups)
}
