//! #9241 in the keep-out pocket ("Do not touch"): a ring arc that bows
//! past the verifier's reading of the wall goes back to the lines of its
//! vertices there too, with the turns blended or not, and the path's arc
//! note counts it.
//! Gate map: covers motion::machining2d::pocket_avoid (the two ring fits
//! of `pocket_avoid_over`), motion::machining2d::arc_side (`ring_fit`,
//! `ring_fit_rounded`) and motion::machining2d::fillet (the vertices of a
//! held arc stay sharp).
//! Provenance: our own fixture, after the job of the #9276 pre-review (a
//! round pocket wall of short chords with one protected item). No vendor
//! material consulted.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{pocket, pocket_avoid, PocketParams, PocketStrategy};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

/// The radius of the pocket's wall and its count of chords.
const WALL: (f64, usize) = (17.0, 96);

fn round_pocket() -> Region {
    let (r, n) = WALL;
    let pts = (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| Point2::new(r * t.cos(), r * t.sin())).collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// A pin of 2 mm at the middle of the floor, the protected item.
fn pin() -> AvoidSpec {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (a, b) = (-1.0, 1.0);
    let mut tris = Vec::new();
    let (z0, z1) = (-3.0, 0.0);
    for (u, v) in [((a, a), (b, a)), ((b, a), (b, b)), ((b, b), (a, b)), ((a, b), (a, a))] {
        tris.push(Triangle::new(p(u.0, u.1, z0), p(v.0, v.1, z0), p(v.0, v.1, z1)));
        tris.push(Triangle::new(p(u.0, u.1, z0), p(v.0, v.1, z1), p(u.0, u.1, z1)));
    }
    tris.push(Triangle::new(p(a, a, z1), p(b, a, z1), p(b, b, z1)));
    tris.push(Triangle::new(p(a, a, z1), p(b, b, z1), p(a, b, z1)));
    let cutter = Cutter::flat(&ToolGeom { radius: 1.5, nose_radius: 0.0, flute_len: 22.0, shank_radius: 1.5, shank_len: 40.0, holder_radius: 10.0, holder_len: 25.0 });
    AvoidSpec { items: vec![AvoidItem { label: "pin".into(), tris, edges: vec![] }], cutter, clearance: 0.05 }
}

fn params(leave: f64, blend: bool) -> PocketParams {
    PocketParams {
        tool_diameter: 3.0,
        stepover: 1.2,
        stock_to_leave: leave,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -3.0,
        stepdown: 3.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: Some(2.0),
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: blend,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn arcs(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.arc.is_some()).count()
}

fn arc_note(path: &Toolpath) -> Option<&String> {
    path.notes.iter().find(|n| n.starts_with("arc output:"))
}

fn has(path: &Toolpath, word: &str) -> bool {
    path.notes.iter().any(|n| n.contains(word))
}

/// The arc note at a leave: 2 of the 42 arcs walked at leave 0, 1 at 0.019.
fn held(leave: f64) -> (usize, String) {
    let n = if leave == 0.0 { 2 } else { 1 };
    (n, format!("of 42 fitted arcs, {n} could not be proved inside the cutter-centre area"))
}

// The ring beside the wall bows 0.0083 mm off its 96 chords, over the
// budget of 0.007 mm: of its 3 arcs 2 are walked, and the note says so.
// The third stays, as on main: a vertex of it is more than the lattice
// (1e-6 mm) past its circle, and the chords at such a vertex stay the arc
// of main; here each chord is over the budget, so the whole arc stays
// (#9276). At leave 0.019 two of the 3 stay so. The rings farther in and
// the ring round the pin keep their 39 arcs. From 0.02 mm nothing is read
// and all 42 are arcs, as on main.
#[test]
fn a_keep_out_pocket_walks_the_arcs_that_bow_past_the_wall() {
    for leave in [0.0, 0.019] {
        let path = pocket_avoid(&round_pocket(), &params(leave, false), &pin()).expect("pocket_avoid");
        assert_eq!(arcs(&path), 42 - held(leave).0, "leave {leave}: {:?}", path.notes);
        assert!(has(&path, &held(leave).1), "leave {leave}: {:?}", path.notes);
    }
    let path = pocket_avoid(&round_pocket(), &params(0.02, false), &pin()).expect("pocket_avoid");
    assert_eq!((arcs(&path), arc_note(&path)), (42, None), "{:?}", path.notes);
    // The plain pocket of the same wall holds the same two.
    let plain = pocket(&round_pocket(), &params(0.0, false)).expect("pocket");
    assert!(has(&plain, "of 39 fitted arcs, 2 could not be proved"), "{:?}", plain.notes);
}

// With the turns blended the same arcs are walked and named. The
// vertices of the walked arcs are judged as the fit had them: those
// where it had no corner stay sharp and are not counted, and the corner
// at an end of a walked arc that the fillet law refuses on the fitted
// pieces stays refused. So the 25 corners of the plan get the verdicts
// that they have at a leave that keeps every arc (24 rounded, 1 blocked),
// and each corner arc is one more move than the walk that is not blended
// has. (Before this was pinned, the wall ring's vertices were rounded as
// corners of lines, which left stock that the fitted arc did not.)
#[test]
fn a_blended_keep_out_pocket_walks_them_too_and_rounds_no_vertex_of_theirs() {
    const ROUNDED: &str = "turn blends: 24 of 25 pass corner(s) rounded";
    const BLOCKED: &str = "turn blends: 1 of 25 pass corner(s) kept sharp - live geometry blocks";
    for leave in [0.0, 0.019] {
        let sharp = pocket_avoid(&round_pocket(), &params(leave, false), &pin()).expect("pocket_avoid");
        let path = pocket_avoid(&round_pocket(), &params(leave, true), &pin()).expect("pocket_avoid");
        assert!(has(&path, &held(leave).1), "leave {leave}: {:?}", path.notes);
        assert!(has(&path, ROUNDED) && has(&path, BLOCKED), "leave {leave}: {:?}", path.notes);
        assert_eq!(arcs(&path), 42 - held(leave).0 + 24, "leave {leave}: the kept arcs and the corner arcs");
        assert_eq!(path.moves.len(), sharp.moves.len() + 24, "leave {leave}: one move more for each corner arc");
    }
    let path = pocket_avoid(&round_pocket(), &params(0.02, true), &pin()).expect("pocket_avoid");
    assert_eq!(arc_note(&path), None, "{:?}", path.notes);
    assert!(has(&path, ROUNDED) && has(&path, BLOCKED), "the same verdicts with every arc: {:?}", path.notes);
    assert_eq!(arcs(&path), 42 + 24, "{:?}", path.notes);
}
