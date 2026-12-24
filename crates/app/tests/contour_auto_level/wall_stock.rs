//! #8172: a 2D Contour on a model source takes a negative wall stock (an
//! undersize wall). The rings stand that far inside the model's wall; the
//! depth ladder, the whole-model slices and the gouge check keep the floor
//! at 0, so every floor is where it is at 0 mm. The undersize wall is not
//! a gouge, a cut past it is, and a dive into the floor is too.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! generate), camcraft_motion::machining2d (contour_depth, contour_whole,
//! contour_whole_slice), camcraft_sim::verify (section, solid).
//!
//! Provenance: our own fixtures (common::solid_part); a negative wall
//! allowance of published CAM practice, bounded by the tool radius. No
//! vendor material consulted.

use camcraft_app::cl::Move;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::Point3;
use camcraft_app::verify::{Cutter, Mode, VerifyContext, verify};

use super::*;

/// The undersize of every case, mm.
const UNDER: f64 = -0.05;

fn with_leave(leave: f64) -> OpParams {
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, .. } = &mut p {
        *stock_to_leave = leave;
    }
    p
}

/// Create and generate "C" on `src` at `leave`: the path and warnings,
/// or the refusal.
fn cut(world: &World, h: &mut History, src: SrcRef, leave: f64) -> Result<(Toolpath, Vec<Warning>), String> {
    let create = CreateOperation::new(world, "C", TOOL, src, with_leave(leave)).map_err(|e| format!("{e:?}"))?;
    h.execute(world, create);
    let g = GenerateOperation::new(world, "C").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "C").expect("op");
    let status = camcraft_app::operation::status_of(world, &e);
    let tp = model::toolpath_of(world, &e).expect("cached path");
    if status != OpStatus::Ok {
        return Err(format!("status {status:?}: {:?} {:?}", tp.warnings, tp.path.notes));
    }
    Ok((tp.path.clone(), tp.warnings.clone()))
}

/// Every feed below `top` stands `R + leave` off `wall` on the side
/// `inside`; returns the deepest feed Z.
fn rides_at(tag: &str, t: &Toolpath, wall: &[P2], inside: bool, leave: f64, top: f64) -> f64 {
    let f: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < top - EPS).map(|m| m.to).collect();
    assert!(!f.is_empty(), "{tag}: the wall is cut");
    let mut lo = f64::INFINITY;
    for p in &f {
        let (d, side) = to_wall(wall, p.x, p.y);
        assert_eq!(side, inside, "{tag}: the centre stands on the air side: {p:?}");
        assert!((d - (R + leave)).abs() < EPS, "{tag}: centre {d} off the wall, want {}: {p:?}", R + leave);
        lo = lo.min(p.z);
    }
    lo
}

/// The cutting levels of a path, descending.
fn levels(t: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| (m.to.z * 1e6).round() / 1e6).collect();
    z.sort_by(|a, b| b.total_cmp(a));
    z.dedup();
    z
}

#[test]
fn a_picked_blind_bore_takes_an_undersize_wall_and_keeps_its_floor() {
    let wall = circle((0.0, 0.0), 10.0, 32);
    let (world, mut h) = world_with(bored_plate(4.0));
    let items = hole_rim(&world, 10.0);
    let (t, w) = cut(&world, &mut h, SrcRef::Selection(items), UNDER).expect("an undersize bore wall generates");
    assert_eq!(gouges(&w), 0, "the asked-for undersize is not a gouge: {w:?}");
    let lo = rides_at("bore", &t, &wall, true, UNDER, 10.0);
    assert!((lo - 4.0).abs() < EPS, "the bore floor stays at Z 4 ({lo})");
}

#[test]
fn a_picked_boss_takes_an_undersize_wall_and_keeps_its_floor() {
    let (world, mut h) = world_with(bossed_base());
    let items = top_face(&world, 10.0);
    let (t, w) = cut(&world, &mut h, SrcRef::Selection(items), UNDER).expect("an undersize boss wall generates");
    assert_eq!(gouges(&w), 0, "{w:?}");
    let lo = rides_at("boss", &t, &rect(-10.0, -10.0, 10.0, 10.0), false, UNDER, 10.0 + EPS);
    assert!((lo - 5.0).abs() < EPS, "the boss is cut down to its floor at Z 5, not below ({lo})");
}

/// [`bossed_base`] with the base's top at `base` (a step that ends just
/// above the 2.5 mm level at Z 5 when `base` is 5.02).
fn stepped_base(base: f64) -> Vec<Triangle> {
    let (o, b) = (rect(-30.0, -30.0, 30.0, 30.0), rect(-10.0, -10.0, 10.0, 10.0));
    let mut f = Vec::new();
    walls(&o, 0.0, base, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), base, true, &mut f);
    walls(&b, base, 10.0, true, &mut f);
    cap(&b, None, 10.0, true, &mut f);
    f
}

#[test]
fn a_whole_model_contour_takes_an_undersize_wall_at_the_levels_of_zero() {
    // The base's top on a level, and 0.02 mm over it: the slices read the
    // floor at 0, so the step above the level is in that level's outline.
    for base in [5.0, 5.02] {
        whole_model_at_the_levels_of_zero(base);
    }
}

fn whole_model_at_the_levels_of_zero(base_top: f64) {
    let mut at = Vec::new();
    for leave in [0.0, UNDER] {
        let (world, mut h) = world_with(stepped_base(base_top));
        let (t, w) = cut(&world, &mut h, SrcRef::Entity("part".into()), leave).expect("the whole model generates");
        assert_eq!(gouges(&w), 0, "base {base_top} leave {leave}: {w:?}");
        // Each feed rides the boss's wall or the base's, from outside.
        let (boss, base) = (rect(-10.0, -10.0, 10.0, 10.0), rect(-30.0, -30.0, 30.0, 30.0));
        let feeds: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < 10.0 - EPS).collect();
        for (tag, wall) in [("boss", &boss), ("base", &base)] {
            assert!(feeds.iter().any(|m| (to_wall(wall, m.to.x, m.to.y).0 - (R + leave)).abs() < EPS), "base {base_top} leave {leave}: the {tag} wall is cut");
        }
        for m in &feeds {
            let ride = |wall: &[P2]| {
                let (d, inside) = to_wall(wall, m.to.x, m.to.y);
                !inside && (d - (R + leave)).abs() < EPS
            };
            assert!(ride(&boss) || ride(&base), "base {base_top} leave {leave}: a feed off both walls: {m:?}");
        }
        at.push(levels(&t));
    }
    assert_eq!(at[0], at[1], "base {base_top}: the undersize wall moves no level");
}

/// A move of `t` moved `dx` along X and `dz` along Z.
fn shifted(t: &Toolpath, dx: f64, dz: f64) -> Toolpath {
    let mut out = t.clone();
    for m in &mut out.moves {
        m.from = Point3::new(m.from.x + dx, m.from.y, m.from.z + dz);
        m.to = Point3::new(m.to.x + dx, m.to.y, m.to.z + dz);
    }
    out
}

#[test]
fn verify_takes_the_undersize_wall_but_not_a_cut_past_it_or_into_the_floor() {
    // A straight pass of a bull nose along the boss's +X wall at Z 6, the
    // tool centre its radius less 0.05 off it, judged at a wall stock of
    // -0.05 with the model. The section law reads a bull nose a corner
    // radius above its tip, so only the solid law sees the floor under it.
    let (bull, radius) = ("BB-1000-R1", 5.0);
    let facets = bossed_base();
    let x = 10.0 + radius + UNDER;
    let pass = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, Point3::new(x, -20.0, 30.0), Point3::new(x, -20.0, 6.0), None),
        Move::new(MoveKind::Feed, Point3::new(x, -20.0, 6.0), Point3::new(x, 20.0, 6.0), Some(800.0)),
    ]);
    let tool = catalog().into_iter().find(|(n, _)| *n == bull).map(|(_, t)| t).expect("catalog");
    let geom = tool.geom();
    assert!((geom.radius - radius).abs() < 1e-9, "{geom:?}");
    let square = |p: &[P2]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    let region = Region::new(vec![square(&rect(-10.0, -10.0, 10.0, 10.0))]).expect("region");
    let judge = |t: &Toolpath| {
        let w = verify(t, &VerifyContext {
            region: &region, model: Some(&facets), tool: &geom, cutter: Some(Cutter::of(&tool)),
            mode: Mode::Boundary, stock_top_z: 10.0, clearance_z: 30.0, stock_to_leave: UNDER,
            gouge_tol: 0.01, z_tol: 1e-6, ..Default::default()
        });
        gouges(&w)
    };
    assert_eq!(judge(&pass), 0, "the asked-for undersize wall is clean");
    assert!(judge(&shifted(&pass, -0.05, 0.0)) > 0, "0.05 mm past the undersize wall is a gouge");
    // The same pass beside the boss on the base top at Z 5, then sunk
    // 0.04 mm into it: the wall's allowance buys no depth at the tip.
    assert_eq!(judge(&shifted(&pass, 0.0, 5.0 - 6.0)), 0, "on the floor at Z 5 is clean");
    assert!(judge(&shifted(&pass, 0.0, 5.0 - 6.0 - 0.04)) > 0, "a dive into the floor is a gouge");
}

#[test]
fn a_whole_model_blind_bore_keeps_its_floor_under_an_undersize_wall() {
    // The bore's floor 0.02 mm over the level at Z 5: read at 0, the floor
    // closes the bore at that level, as at 0 mm.
    let mut at = Vec::new();
    for leave in [0.0, UNDER] {
        let (world, mut h) = world_with(bored_plate(5.02));
        let (t, w) = cut(&world, &mut h, SrcRef::Entity("part".into()), leave).expect("the whole model generates");
        assert_eq!(gouges(&w), 0, "leave {leave}: {w:?}");
        let bore: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.x.hypot(m.to.y) < 10.0).collect();
        let lo = bore.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(lo >= 5.02 - EPS, "leave {leave}: the bore is never cut below its floor ({lo})");
        at.push((levels(&t), bore.len()));
    }
    assert_eq!(at[0], at[1], "the undersize wall moves no level and no bore pass");
}
