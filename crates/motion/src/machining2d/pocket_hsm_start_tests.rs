//! Pins of #3355 on a square boundary (a sketch 96 mm wide) over a
//! 70 x 70 stock with a 30 x 30 part in its middle, one level: Outside
//! cuts the open band from the air, Inside starts on the part wall, and
//! Auto ignores the stock outline (byte for byte). Ours.

use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2};
use crate::geometry::Point3;
use crate::load::DEFAULT_OPTIMAL_LOAD;
use crate::machining2d::{CornerRelief, StartSide, pocket_started, pocket_started_on};

const R: f64 = 5.0;

fn square(s: f64, ccw: bool) -> Loop {
    let mut pts = vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)];
    if !ccw {
        pts.reverse();
    }
    let Ok(l) = Loop::new(pts) else { panic!("loop") };
    l
}

fn reg(loops: Vec<Loop>) -> Region {
    let Ok(r) = Region::new(loops) else { panic!("region") };
    r
}

fn params() -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 2.0 * R,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 40.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 5.0,
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: crate::links::Links::PLANAR,
    }
}

/// The band: the sketch less the part.
fn band() -> Region {
    reg(vec![square(48.0, true), square(15.0, false)])
}

fn stock() -> Region {
    reg(vec![square(35.0, true)])
}

fn cut(region: &Region, start: PassStart, stock: Option<&Region>) -> Toolpath {
    let side = StartSide { start, stock: stock.cloned(), around_part: false };
    match pocket_started_on(region, &params(), &[], &CornerRelief::default(), &side) {
        Ok(t) => t,
        Err(e) => panic!("{start:?}: {e}"),
    }
}

/// Where the first planar feed ends and where the last one ends.
fn first_last(t: &Toolpath) -> (Point3, Point3) {
    let mut planar = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9);
    let Some(first) = planar.next().map(|m| m.to) else { panic!("no planar feed") };
    (first, planar.next_back().map_or(first, |m| m.to))
}

/// How far `p` stands outside the axis square of half-width `s`.
fn outside(p: Point3, s: f64) -> f64 {
    let (dx, dy) = ((p.x.abs() - s).max(0.0), (p.y.abs() - s).max(0.0));
    dx.hypot(dy)
}

#[test]
fn outside_cuts_the_band_from_the_air_and_ends_on_the_part_wall() {
    let t = cut(&band(), PassStart::Outside, Some(&stock()));
    assert!(t.notes.iter().any(|n| n.contains("air plan")), "the air plan cut it: {:?}", t.notes);
    let (first, last) = first_last(&t);
    assert!(outside(first, 35.0) >= R, "the first pass starts in the stock: {first:?}");
    assert!((outside(last, 15.0) - R).abs() < 0.05, "the level ends off the part wall: {last:?}");
}

#[test]
fn outside_without_a_stock_outline_rides_the_rings_from_the_outer_edge_said() {
    let t = cut(&band(), PassStart::Outside, None);
    assert!(t.notes.iter().any(|n| n.contains("Pass starts at Outside") && n.contains("no stock outline")), "{:?}", t.notes);
    let (first, last) = first_last(&t);
    assert!((first.x.abs().max(first.y.abs()) - (48.0 - R)).abs() < 0.05, "the first ring is off the outer edge: {first:?}");
    assert!((outside(last, 15.0) - R).abs() < 0.05, "the level ends off the part wall: {last:?}");
}

/// A closed pocket inside the stock has no air side: the growth spiral
/// would start in its core, so Outside rides the rings from its wall in.
#[test]
fn outside_on_a_closed_pocket_rides_the_rings_from_its_wall_said() {
    let pocket = reg(vec![square(30.0, true)]);
    let t = cut(&pocket, PassStart::Outside, Some(&stock()));
    assert!(t.notes.iter().any(|n| n.contains("Pass starts at Outside") && n.contains("in the air")), "{:?}", t.notes);
    let (first, _) = first_last(&t);
    assert!((first.x.abs().max(first.y.abs()) - (30.0 - R)).abs() < 0.05, "the first ring is off the pocket wall: {first:?}");
}

#[test]
fn inside_with_holes_starts_on_the_part_wall_said() {
    let t = cut(&band(), PassStart::Inside, Some(&stock()));
    assert!(t.notes.iter().any(|n| n.contains("Pass starts at Inside") && n.contains("hole wall")), "{:?}", t.notes);
    let (first, _) = first_last(&t);
    assert!((outside(first, 15.0) - R).abs() < 0.05, "the first ring is off the part wall: {first:?}");
}

#[test]
fn inside_without_holes_is_the_growth_plan_and_auto_ignores_the_stock() {
    let pocket = reg(vec![square(30.0, true)]);
    let auto = cut(&pocket, PassStart::Auto, None);
    assert_eq!(cut(&pocket, PassStart::Inside, Some(&stock())), auto, "Inside on a pocket is the growth plan");
    let Ok(old) = pocket_started(&band(), &params(), &[], &CornerRelief::default(), PassStart::Auto) else { panic!("auto") };
    assert_eq!(cut(&band(), PassStart::Auto, Some(&stock())), old, "Auto reads no stock outline");
}

/// #3622 pin (moved to #3754): an Adaptive ring fallback whose rings
/// fall back to the Auto order too (the completeness guard) is one area.
/// It counts one time, its cause is the Adaptive plan, and its note
/// names the order that was cut. Without a guard fallback the notes are
/// as they were.
#[test]
fn an_adaptive_ring_fallback_with_a_guard_fallback_counts_one_area() {
    use crate::machining2d::{pass_start_fallbacks, rings_fallbacks};
    let side = StartSide::from(PassStart::Outside);
    let adaptive = format!("adaptive: Pass starts at Outside - the HSM plan failed{RINGS_FALLBACK}this pocket in that order instead");
    let wall = side.wall_first_note().unwrap_or_default();
    let notes = area_notes(adaptive.clone(), vec![wall.clone(), side.fallback_note(3.2)]);
    assert_eq!(rings_fallbacks(&notes), 1, "{notes:?}");
    assert_eq!(pass_start_fallbacks(&notes), 0, "the Adaptive plan fell back, so the warning names it: {notes:?}");
    assert!(notes[0].ends_with(&format!("{RINGS_FALLBACK}this pocket in the Auto order instead")), "{notes:?}");
    assert!(notes[1] == wall && notes[2].contains("3.2 mm2") && notes[2].ends_with("the Auto order"), "{notes:?}");
    assert_eq!(area_notes(adaptive.clone(), vec![wall.clone()]), vec![adaptive, wall], "no guard fallback: the notes do not change");
}

#[test]
fn trochoidal_refuses_a_forced_start_by_name() {
    assert_eq!(trochoidal_pass_start_refusal(AdaptiveMethod::Spiral, PassStart::Outside), None);
    assert_eq!(trochoidal_pass_start_refusal(AdaptiveMethod::Trochoidal, PassStart::Auto), None);
    let Some(why) = trochoidal_pass_start_refusal(AdaptiveMethod::Trochoidal, PassStart::Inside) else { panic!("refused") };
    assert!(why.contains("Pass starts at Inside") && why.contains("Trochoidal"), "{why}");
}

/// #7377 pin, the control 2 T pocket of the issue (bar X-50..50 Y20..50,
/// stem X-15..15 Y-50..20, depth 4, D8, helix D6, load 0.2) with the star
/// cell forced off (#7376 would find it): the HSM plan falls back to the
/// Offset rings, and the note names the area, counted once - the count
/// the op's warning reads, and that warning holds the post (sim's
/// `StrategyFallback` pin, `adaptive_fallback_holds_the_post`).
#[test]
fn t_pocket_without_a_star_cell_falls_back_to_rings_named_once() {
    use crate::machining2d::rings_fallbacks;
    let outline = t_outline();
    let p = PocketParams { tool_diameter: 8.0, stepover: 1.6, top_z: 0.0, bottom_z: -4.0, stepdown: 4.0, helix_radius: 3.0, optimal_load: 0.2, ..params() };
    super::super::adaptive::STAR_OFF.with(|off| off.set(true));
    let planned = pocket_started(&reg(vec![outline]), &p, &[], &CornerRelief::default(), PassStart::Auto);
    super::super::adaptive::STAR_OFF.with(|off| off.set(false));
    let Ok(t) = planned else { panic!("T pocket: {planned:?}") };
    assert_eq!(rings_fallbacks(&t.notes), 1, "the rings cut the T, named once: {:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.ends_with(&format!("{RINGS_FALLBACK}this pocket instead"))), "{:?}", t.notes);
    // The reading behind the hold: the rings slot through uncut stock at
    // the full tool width (both flanks in stock), far over the load 0.2.
    assert!(full_width_feeds(&t, &reg(vec![t_outline()]), 4.0) > 0, "the rings open full width");
}

fn t_outline() -> Loop {
    let t_pocket = [(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)];
    let Ok(outline) = Loop::new(t_pocket.iter().map(|&(x, y)| Point2::new(x, y)).collect()) else { panic!("loop") };
    outline
}

/// How many feed moves cut with stock on both flanks (0.9 r either side
/// of the cutter, the #7161 meter), on a 0.5 mm grid of `pocket` that
/// every move before them cut away (the entry helix too).
fn full_width_feeds(t: &Toolpath, pocket: &Region, r: f64) -> usize {
    let h = 0.5;
    let n = (110.0 / h) as usize;
    let cell = |q: Point2| (((q.x + 55.0) / h) as usize).min(n - 1) * n + (((q.y + 55.0) / h) as usize).min(n - 1);
    let mut stock: Vec<bool> = (0..n * n).map(|k| pocket.contains(Point2::new((k / n) as f64 * h - 55.0, (k % n) as f64 * h - 55.0))).collect();
    let mut full = 0;
    let k = (r / h).ceil() as i64;
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < -3.9) {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let len = (b.x - a.x).hypot(b.y - a.y);
        let steps = (len / h).ceil().max(1.0) as usize;
        let along: Vec<Point2> = (0..=steps).map(|i| Point2::new(a.x + (b.x - a.x) * i as f64 / steps as f64, a.y + (b.y - a.y) * i as f64 / steps as f64)).collect();
        // Both flanks against the stock as the move starts.
        if len > h && m.from.z < -3.9 {
            let (nx, ny) = (-(b.y - a.y) / len * 0.9 * r, (b.x - a.x) / len * 0.9 * r);
            let flank = |q: &Point2| stock[cell(Point2::new(q.x + nx, q.y + ny))] && stock[cell(Point2::new(q.x - nx, q.y - ny))];
            full += usize::from(along.iter().skip(1).any(flank));
        }
        for q in &along {
            for (dx, dy) in (-k..=k).flat_map(|dx| (-k..=k).map(move |dy| (dx, dy))) {
                if (dx as f64 * h).hypot(dy as f64 * h) <= r {
                    stock[cell(Point2::new(q.x + dx as f64 * h, q.y + dy as f64 * h))] = false;
                }
            }
        }
    }
    full
}
