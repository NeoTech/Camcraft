//! #7794: the helix of each level of the V2 2D Pocket descends by the pitch
//! that the old planner reads for that level; a pre-drilled entry and each
//! other approach setting are refused by name. The app laws compare the
//! old planner (`view_prefs/planner_compare_pocket_entry.rs`).

use super::super::*;
use super::PREDRILLED;
use crate::cl::{Move, Toolpath};
use crate::geo2d::Loop as Ring;
use crate::links::{Link, Links};
use crate::machining2d::v2_links::APPROACH_SETTINGS;

const HELIX_R: f64 = 1.5;

/// A round pocket of radius 15, two levels of 2 mm, the Waterline.
fn params(links: Links) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: HELIX_R,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links,
    }
}

fn plan(links: Links) -> Result<Toolpath, GenError> {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(15.0 * a.cos(), 15.0 * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    pocket_v2(&params(links), &walls, &CornerRelief::default())
}

/// The sweep (radians) of an arc move; a closed arc is a whole turn.
fn sweep(m: &Move) -> f64 {
    let Some(arc) = &m.arc else { return 0.0 };
    let c = arc.center;
    let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
    let s = if arc.ccw { (a1 - a0).rem_euclid(std::f64::consts::TAU) } else { (a0 - a1).rem_euclid(std::f64::consts::TAU) };
    if s < 1e-9 { std::f64::consts::TAU } else { s }
}

/// The pitch (drop per turn, mm) of each helix of `path`: each run of
/// descending arcs.
fn pitches(path: &Toolpath) -> Vec<f64> {
    let (mut out, mut drop, mut turn) = (Vec::new(), 0.0, 0.0);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            drop += m.from.z - m.to.z;
            turn += sweep(m);
        } else if turn > 0.0 {
            out.push(drop / turn * std::f64::consts::TAU);
            (drop, turn) = (0.0, 0.0);
        }
    }
    if turn > 0.0 {
        out.push(drop / turn * std::f64::consts::TAU);
    }
    out
}

fn assert_pitches(path: &Toolpath, want: [f64; 2]) {
    let got = pitches(path);
    assert_eq!(got.len(), 2, "one helix for each level: {got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-4, "pitch {g}, want {w}: {got:?}");
    }
}

/// Each level's helix descends by the pitch that the old planner reads
/// there, capped as it caps it (whole turns over its drop of the level),
/// then fitted in whole turns to the V2 drop from the top plus the air.
/// Here the old planner drops 4 mm at each level: from the plunge height 2
/// over the top at the first, from the plunge height 2 over the level above
/// at the second after the lift. Its cap there is the least of that drop's
/// and of the 2 mm drop from the level above itself (a keep-down link, or
/// its stand-in). V2 drops 2.5 and 4.5 mm.
#[test]
fn each_helix_descends_by_the_pitch_that_the_old_planner_reads() {
    let of_angle = |deg: f64| std::f64::consts::TAU * HELIX_R * deg.to_radians().tan();
    let base = Links::PLANAR;
    // No pitch: the V2 law, the ramp angle of the links.
    let plain = plan(base).expect("plans");
    assert_pitches(&plain, [of_angle(base.ramp_angle); 2]);
    // The entry's pitch 0.6: the old planner 4/7, and at the second level
    // the least of 2/4 and 4/7; V2 2.5/5 and 4.5/9.
    let pitched = Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(pitched).expect("plans"), [0.5, 0.5]);
    // The angle wins over the pitch: 5 degrees is 0.8246 a turn; the old
    // planner 4/5, then the least of 2/3 and 4/5; V2 2.5/4 and 4.5/7.
    let angled = Links { approach: crate::approach::Approach { helix_angle: 5.0, helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(angled).expect("plans"), [0.625, 4.5 / 7.0]);
    // 89 degrees, 540 a turn: one turn of each drop, the old planner 4/1,
    // then the least of 2/1 and 4/1; V2 2.5/1 and 4.5/3. The first level's
    // cap reads the plunge height over the top.
    let steep = Links { approach: crate::approach::Approach { helix_angle: 89.0, ..base.approach }, ..base };
    assert_pitches(&plan(steep).expect("plans"), [2.5, 1.5]);
    // A Helix transition: the level after the first by its own pitch 0.8
    // (the least of 2/3 and 4/5, V2 4.5/7).
    let transition = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..pitched };
    assert_pitches(&plan(transition).expect("plans"), [0.5, 4.5 / 7.0]);
    // A Helix transition of pitch 0: the old planner's own law, 2 r = 3 a
    // turn, not the entry's pitch (the least of 2/1 and 4/2, V2 4.5/3).
    let own_law = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.0, ..pitched };
    assert_pitches(&plan(own_law).expect("plans"), [0.5, 1.5]);
    // With no pitch anywhere a Helix transition keeps the V2 law.
    let bare = Links { transition: Some(Entry3D::Helix), ..base };
    assert_pitches(&plan(bare).expect("plans"), [of_angle(base.ramp_angle); 2]);
    // A transition's pitch with the entry's pitch 0 was refused before: it
    // follows the old planner's law on each level, 2 r = 3 a turn on the
    // first (4/2, V2 2.5/2), its own pitch after (the least of 2/3 and 4/5).
    let first_own = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..base };
    assert_pitches(&plan(first_own).expect("plans"), [1.25, 4.5 / 7.0]);
    // With no transition the old planner does not read the transition's
    // pitch: 2 r on each level (4/2, then the least of 2/1 and 4/2).
    assert_pitches(&plan(Links { helix_pitch: 0.8, ..base }).expect("plans"), [1.25, 1.5]);
}

/// One helix: its start Z, its end Z, its turns.
type Helix = (f64, f64, f64);

/// The helix of each descending run of arcs.
fn helices(path: &Toolpath) -> Vec<Helix> {
    let (mut out, mut run): (Vec<Helix>, Option<Helix>) = (Vec::new(), None);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            let (top, _, turns) = run.unwrap_or((m.from.z, 0.0, 0.0));
            run = Some((top, m.to.z, turns + sweep(m) / std::f64::consts::TAU));
        } else if let Some(h) = run.take() {
            out.push(h);
        }
    }
    out.extend(run);
    out
}

/// A round pocket of radius `r`.
fn round(r: f64) -> Region {
    let pts = (0..256).map(|i| f64::from(i) * std::f64::consts::TAU / 256.0).map(|t| Point2::new(r * t.cos(), r * t.sin())).collect();
    Region::new(vec![Ring::new(pts).expect("loop")]).expect("region")
}

/// The laws of each V2 helix against the old planner's path of the same
/// job: no move over the clearance plane; one helix for each level, which
/// starts at the top plus the air (or on the level above, after a
/// keep-down link), takes at least one whole turn, and is
/// never steeper than the old planner's helix that ends on the same level.
fn check_laws(what: &str, p: &PocketParams, walls: &Region) {
    let new = pocket_v2(p, walls, &CornerRelief::default()).expect(what);
    let old = crate::machining2d::pocket(walls, p).expect(what);
    let top = new.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
    assert!(top <= p.clearance_z + 1e-9, "{what}: a move at Z{top}, over the clearance plane Z{}", p.clearance_z);
    let levels = crate::machining2d::cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown).expect(what);
    let (got, was) = (helices(&new), helices(&old));
    assert_eq!(got.len(), levels.len(), "{what}: one helix for each level: {got:?}");
    let air = super::super::HELIX_AIR.min(p.clearance_z - p.top_z);
    for (k, &(from, to, turns)) in got.iter().enumerate() {
        // A keep-down link between levels stays on the level above and
        // descends by the rest of the level's helix (#7796).
        let above = (p.links.level == Link::KeepDown).then(|| k.checked_sub(1).map(|j| levels[j])).flatten();
        let starts = (from - (p.top_z + air)).abs() < 1e-9 || above.is_some_and(|a| (from - a).abs() < 1e-9);
        assert!(starts, "{what}: the helix starts at Z{from}, not the top plus the air");
        assert!(turns >= 1.0 - 1e-9, "{what}: {turns} turns, under one whole turn");
        let pitch = (from - to) / turns;
        let v1 = was.iter().find(|h| (h.1 - to).abs() < 1e-9).map(|h| (h.0 - h.1) / h.2);
        let v1 = v1.unwrap_or_else(|| panic!("{what}: the old planner has no helix down to Z{to}: {was:?}"));
        assert!(pitch <= v1 * (1.0 + 1e-9), "{what}: {pitch} a turn at Z{to}, steeper than the old planner's {v1}: {got:?} / {was:?}");
    }
}

/// A steep pitch or angle is capped as the old planner caps it: each V2
/// helix takes at least one whole turn, starts at the top plus the air and
/// never over the clearance plane, and is never steeper than the old
/// planner's helix of the same level. Before, 89 degrees started the helix
/// 255 mm over the clearance plane and cut the level in 0.005 of a turn.
#[test]
fn a_steep_pitch_is_capped_at_the_old_planners_whole_turn() {
    let base = Links::PLANAR;
    let a = |helix_pitch: f64, helix_angle: f64| crate::approach::Approach { helix_pitch, helix_angle, ..base.approach };
    let cases = [
        ("angle 89", Links { approach: a(0.0, 89.0), ..base }),
        ("angle 45", Links { approach: a(0.0, 45.0), ..base }),
        ("pitch 500", Links { approach: a(500.0, 0.0), ..base }),
        ("pitch 20", Links { approach: a(20.0, 0.0), ..base }),
        ("pitch 3", Links { approach: a(3.0, 0.0), ..base }),
        ("transition 50", Links { approach: a(2.0, 0.0), transition: Some(Entry3D::Helix), helix_pitch: 50.0, ..base }),
        ("transition 0.8, entry 0", Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..base }),
        ("transition pitch 0.8, no transition", Links { helix_pitch: 0.8, ..base }),
    ];
    let walls = round(15.0);
    for (what, links) in cases {
        check_laws(what, &params(links), &walls);
        if !["angle 89", "pitch 3", "transition 0.8, entry 0"].contains(&what) {
            continue;
        }
        // The retract link lifts each later level to the retract plane;
        // the keep-down link starts it on the level above.
        let mut p = params(Links { level: Link::Retract, ..links });
        p.retract_z = Some(1.0);
        check_laws(&format!("{what}, retract 1"), &p, &walls);
        check_laws(&format!("{what}, keep down"), &params(Links { level: Link::KeepDown, ..links }), &walls);
    }
}

/// The old planner starts each later level's helix at the plunge height
/// over the level above, after the lift, and its whole-turn cap is a
/// sawtooth of the drop: the cap of the drop from the level above alone was
/// up to 1.52 times steeper than its helix on a deep stepdown (#8786). A
/// clearance plane under the plunge height over the top caps the first
/// level's start, and a transition of pitch 0 descends by 2 r a turn, under
/// the drop of a deep level.
#[test]
fn a_deep_stepdown_is_never_steeper_than_the_old_planners_helix() {
    let base = Links::PLANAR;
    let pitch = |helix_pitch: f64| Links { approach: crate::approach::Approach { helix_pitch, ..base.approach }, ..base };
    let deep = |bottom: f64, stepdown: f64, clearance: f64, links: Links| {
        let mut p = params(links);
        (p.tool_diameter, p.stepover, p.helix_radius) = (10.0, 4.0, 4.5);
        (p.bottom_z, p.stepdown, p.clearance_z) = (bottom, stepdown, clearance);
        p
    };
    let walls = round(25.0);
    let own_law = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.0, ..pitch(0.6) };
    let cases = [
        // The old planner: 12/2 = 6 a turn on every level, from 2 over the level above.
        ("z-50 / 10, pitch 10", deep(-50.0, 10.0, 60.0, pitch(10.0))),
        // 22/2 = 11 a turn on every level.
        ("z-100 / 20, pitch 20", deep(-100.0, 20.0, 120.0, pitch(20.0))),
        ("z-30 / 3, pitch 3", deep(-30.0, 3.0, 40.0, pitch(3.0))),
        ("z-12 / 4, pitch 4", deep(-12.0, 4.0, 10.0, pitch(4.0))),
        // 2 r = 9 a turn: the old planner 22/3 after the first level.
        ("z-60 / 20, transition 0", deep(-60.0, 20.0, 80.0, own_law)),
        ("z-60 / 20, transition 0.8, entry 0", deep(-60.0, 20.0, 80.0, Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..base })),
    ];
    for (what, p) in cases {
        check_laws(what, &p, &walls);
        check_laws(&format!("{what}, offset rings"), &PocketParams { strategy: PocketStrategy::OffsetRings, ..p }, &walls);
    }
    // The first level's start under a clearance plane 1 mm over the top:
    // the old planner drops 2 mm (from Z1) at 2/2 = 1 a turn, V2 1.5/2.
    let mut tight = params(pitch(1.8));
    (tight.clearance_z, tight.bottom_z, tight.stepdown) = (1.0, -2.0, 1.0);
    check_laws("clearance 1, pitch 1.8", &tight, &round(15.0));
    // A clearance plane under the air (0.5 mm) over the top clamps the air:
    // the helix starts at the clearance plane, not 0.5 over the top (it
    // went to Z0.3748 on a clearance of 0.3). The pitch of the transition
    // with the entry's pitch 0 is the repro of #8786.
    let mut air = params(Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..base });
    (air.tool_diameter, air.stepover, air.helix_radius) = (3.0, 1.0, 0.9);
    (air.bottom_z, air.stepdown, air.clearance_z) = (-0.001, 2.0, 0.3);
    check_laws("clearance 0.3, transition 0.8, entry 0", &air, &round(6.0));
    // The same clamp makes V2's drop equal the old planner's: a pitch of
    // 0.01 is 230 whole turns of the 2.3 drop for both, so a cap that is 1 %
    // too coarse (227.7 turns, rounded up to 228) is steeper than the old one.
    let mut fine = params(pitch(0.01));
    (fine.bottom_z, fine.stepdown, fine.clearance_z) = (-2.0, 2.0, 0.3);
    check_laws("clearance 0.3, pitch 0.01", &fine, &round(15.0));
    // Transition 0 on a 5 mm stepdown: 2 r = 3 a turn, the old planner
    // 7/3 at the second level.
    let mut own = params(own_law);
    (own.bottom_z, own.stepdown) = (-10.0, 5.0);
    check_laws("z-10 / 5, transition 0", &own, &round(15.0));
    // The retract link: the old planner's second level starts at the
    // retract plane Z0.25, under the plunge height over the level above,
    // and drops 1.25 mm at 1.25/3 a turn; V2 1.5/4.
    let mut retract = params(Links { level: Link::Retract, ..pitch(0.5) });
    (retract.retract_z, retract.bottom_z, retract.stepdown) = (Some(0.25), -1.0, 0.5);
    check_laws("retract 0.25, pitch 0.5", &retract, &round(15.0));
    // The keep-down link: the old planner's second level starts on the
    // level above and drops 2 mm at 2/2 a turn; V2 4.5/5.
    check_laws("keep down, pitch 1.5", &params(Links { level: Link::KeepDown, ..pitch(1.5) }), &round(15.0));
}

#[test]
fn a_pre_drilled_entry_and_each_other_approach_setting_are_refused_by_name() {
    let base = Links::PLANAR;
    let drilled = Links { approach: crate::approach::Approach { predrilled: true, ..base.approach }, ..base };
    let e = plan(drilled).expect_err("a pre-drilled entry").to_string();
    assert!(e.contains(PREDRILLED), "{e}");
    assert!(!pocket_v2_settings(&params(drilled), &CornerRelief::default()));
    // Only the two helix settings are planned: the sense of the helix is not.
    let cw = Links { approach: crate::approach::Approach { helix_cw: true, helix_pitch: 0.6, ..base.approach }, ..base };
    let e = plan(cw).expect_err("a clockwise helix").to_string();
    assert!(e.contains(APPROACH_SETTINGS), "{e}");
    assert!(pocket_v2_settings(&params(Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base }), &CornerRelief::default()));
}

/// The kernel makes whole half-turns of the fitted pitch, rounded up from
/// the drop: over a grid of radii, levels and pitches each helix comes out
/// at exactly the whole turns of the fit, so it starts at the top plus the
/// air and not half a turn over it (`FIT`).
#[test]
fn the_fitted_pitch_gives_the_kernel_whole_turns_from_the_top_plus_the_air() {
    use camcraft_pathkernel::entry::ExactHelix;
    let mut over = Vec::new();
    for r in [0.3, 0.45, 0.9, 1.35, 1.5, 2.25, 2.7, 4.5] {
        for (top, air, stepdown) in [(0.0, 0.5, 2.0), (8.0, 0.5, 2.5), (0.0, 0.5, 1.0), (0.0, 0.5, 3.0), (12.7, 0.3, 0.7), (0.0, 0.1, 1.3)] {
            for pitch in [0.05, 0.1, 0.3, 0.6, 0.7, 1.0, 1.1, 2.0, 2.5, 3.0, 5.0, 7.0, 20.0, 500.0] {
                let mut prev = None;
                for k in 1..=8 {
                    let z = top - stepdown * f64::from(k);
                    let mut p = params(Links { approach: crate::approach::Approach { helix_pitch: pitch, ..Links::PLANAR.approach }, ..Links::PLANAR });
                    (p.top_z, p.bottom_z, p.clearance_z, p.helix_radius) = (top, top - 8.0 * stepdown, top + 10.0, r);
                    let angle = super::helix_angle(&p, prev, z, air);
                    let start = (top - z) + air;
                    let h = ExactHelix::new(camcraft_pathkernel::Point2::new(0.0, 0.0), r, angle, 0.0, start, 0.0, true).expect("helix");
                    if h.start_depth() > start + 1e-9 {
                        over.push((r, top, stepdown, pitch, k, h.start_depth() - start));
                    }
                    prev = Some(z);
                }
            }
        }
    }
    assert!(over.is_empty(), "{} helices start over the top plus the air: {:?}", over.len(), &over[..over.len().min(6)]);
}

/// The circles round an island (#7791) open from a helix of the ramp angle
/// and read no pitch, so each of the three settings is refused by name there
/// and none is dropped without a word. The pocket plans without them.
#[test]
fn a_pitch_or_an_angle_with_an_island_is_refused_by_name() {
    let ring = |x: f64, r: f64| Ring::new((0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect()).expect("loop");
    let hole = Ring::new(ring(3.0, 6.0).points().iter().rev().copied().collect()).expect("island");
    let walls = Region::new(vec![ring(0.0, 20.0), hole]).expect("region");
    let planned = |links: Links| pocket_v2(&PocketParams { stepover: 1.2, ..params(links) }, &walls, &CornerRelief::default());
    let base = Links::PLANAR;
    planned(base).expect("no pitch plans");
    let a = |helix_pitch: f64, helix_angle: f64| crate::approach::Approach { helix_pitch, helix_angle, ..base.approach };
    for (what, links) in [
        ("the entry's pitch", Links { approach: a(0.6, 0.0), ..base }),
        ("the entry's angle", Links { approach: a(0.0, 4.0), ..base }),
        ("the transition's pitch", Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..base }),
    ] {
        let e = planned(links).expect_err(what).to_string();
        assert!(e.contains(V2_POCKET) && e.contains("a helix pitch or a helix angle for a pocket with islands"), "{what}: {e}");
    }
}

#[path = "pocket_v2_entry_clearance_tests.rs"]
mod clearance;
