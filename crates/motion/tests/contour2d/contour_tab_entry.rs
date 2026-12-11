//! 2D Contour tab entry (#3453): the first tabbed level of an Outside
//! contour on a sheet enters at the start the untabbed levels entered at,
//! one stepdown at most below the floor that they left under the FULL tool
//! disc - not only the tool centre. #3678: every dive is one stepdown at
//! most below that floor, a deeper one pecks. The oracle is the posted path
//! alone: the floor at a point is the lowest cut (a feed at one height, or
//! a straight plunge column) whose swept disc holds it, else the stock top.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, contour_start, contour_step, contour_link, contour_peck).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const D: f64 = 6.0;
const R: f64 = D / 2.0;
const TOP: f64 = 0.0;
const STEP: f64 = 4.5;

fn l_shape() -> Region {
    let pts = [(0.0, 0.0), (40.0, 0.0), (40.0, 15.0), (15.0, 15.0), (15.0, 40.0), (0.0, 40.0)];
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

/// The reporter's sheet (#3453): 18 mm, 0.3 mm through, stepdown 4.5,
/// four 10 x 3 tabs, a plunge entry.
fn params(lead: Lead, links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 12.0,
        top_z: TOP,
        bottom_z: -18.3,
        stepdown: STEP,
        feed: 1950.0,
        plunge_feed: 600.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 4,
        tab_width: 10.0,
        tab_height: 3.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
    }
}

/// The stay-down ramp preset of the contour page (`project/links.rs`).
fn keep_down_ramp() -> Links {
    Links { transition: Some(Entry3D::Ramp), level: Link::KeepDown, ramp_angle: 3.0, ..Links::PLANAR }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// Distance to the actual flat cut, including the circular sweep.
/// Inscribed arc chords leave artificial gaps at the cutter's full rim.
fn cut_distance(q: Point2, m: &Move) -> f64 {
    let a = Point2::new(m.from.x, m.from.y);
    let b = Point2::new(m.to.x, m.to.y);
    let Some(arc) = m.arc else { return seg_dist(q, a, b) };
    let angle = |p: Point2| (p.y - arc.center.y).atan2(p.x - arc.center.x);
    let directed = |from: f64, to: f64| {
        (if arc.ccw { to - from } else { from - to }).rem_euclid(std::f64::consts::TAU)
    };
    let endpoints = (q.x - a.x).hypot(q.y - a.y).min((q.x - b.x).hypot(q.y - b.y));
    if directed(angle(a), angle(q)) <= directed(angle(a), angle(b)) {
        let radius = (a.x - arc.center.x).hypot(a.y - arc.center.y);
        let radial = (q.x - arc.center.x).hypot(q.y - arc.center.y);
        endpoints.min((radial - radius).abs())
    } else {
        endpoints
    }
}

/// Points of the tool disc at `c`: the centre and rings out to the rim.
fn disc(c: Point2) -> Vec<Point2> {
    let mut out = vec![c];
    for ring in 1..=6 {
        let rr = R * f64::from(ring) / 6.0;
        for k in 0..72 {
            let t = std::f64::consts::TAU * f64::from(k) / 72.0;
            out.push(Point2::new(c.x + rr * t.cos(), c.y + rr * t.sin()));
        }
    }
    out
}

/// One feed move down (a plunge or a ramp step), judged against the cuts
/// posted before it.
#[derive(Debug)]
struct Descent {
    at: Point2,
    from_z: f64,
    to_z: f64,
    /// The floor under the tool centre, and the highest floor under the disc.
    floor_centre: f64,
    floor_disc: f64,
    /// How far the disc reaches past the cut under its centre (mm): the
    /// width of the crescent of material that is higher than that floor.
    crescent: f64,
}

/// Every feed move that descends, with the floors before it.
fn descents(t: &Toolpath) -> Vec<Descent> {
    let mut cuts: Vec<Move> = Vec::new();
    let mut out = Vec::new();
    for m in &t.moves {
        let flat = (m.from.z - m.to.z).abs() < 1e-12;
        if m.kind == MoveKind::Rapid {
            continue;
        }
        if m.to.z < m.from.z - 1e-9 {
            let at = Point2::new(m.to.x, m.to.y);
            let floor = |q: Point2| {
                cuts.iter()
                    .filter(|cut| cut_distance(q, cut) <= R + 1e-6)
                    .map(|cut| cut.to.z)
                    .fold(TOP, f64::min)
            };
            let fc = floor(at);
            let pts = disc(at);
            let fd = pts.iter().map(|&q| floor(q)).fold(f64::NEG_INFINITY, f64::max);
            let crescent = pts
                .iter()
                .filter(|&&q| floor(q) > fc + 1e-9)
                .map(|q| R - (q.x - at.x).hypot(q.y - at.y))
                .fold(0.0, f64::max);
            out.push(Descent { at, from_z: m.from.z, to_z: m.to.z, floor_centre: fc, floor_disc: fd, crescent });
        }
        if flat && m.kind == MoveKind::Feed {
            cuts.push(*m);
        }
        // #3678: a straight plunge cuts the column under its disc to its
        // depth (a peck stands on the one before it).
        let vertical = m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z;
        if vertical {
            cuts.push(*m);
        }
    }
    out
}

/// The heights the feed moves rise to (the tab hops and the lifts).
fn rises(t: &Toolpath) -> Vec<(f64, f64)> {
    t.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.to.z > m.from.z + 1e-9)
        .map(|m| (m.from.z, m.to.z))
        .collect()
}

fn report(name: &str, t: &Toolpath) -> Vec<Descent> {
    let ds = descents(t);
    eprintln!("== {name}");
    for d in &ds {
        eprintln!(
            "descent at ({:8.3}, {:8.3}) Z {:8.3} -> {:8.3}  floor centre {:8.3} disc {:8.3}  below disc floor {:6.3}  crescent {:5.3}",
            d.at.x,
            d.at.y,
            d.from_z,
            d.to_z,
            d.floor_centre,
            d.floor_disc,
            d.floor_disc - d.to_z,
            d.crescent
        );
    }
    for (a, b) in rises(t) {
        eprintln!("rise Z {a:8.3} -> {b:8.3}");
    }
    for n in &t.notes {
        eprintln!("note: {n}");
    }
    ds
}

/// The descents onto the first tabbed level (Z -18), in cut order, and the
/// XY where the first level (Z -4.5) entered.
fn tabbed_entries(name: &str, links: Links, lead: Lead) -> (Point2, Vec<Descent>) {
    let t = contour(&l_shape(), &params(lead, links)).unwrap();
    let ds = report(name, &t);
    let first = ds.iter().find(|d| (d.to_z + 4.5).abs() < 1e-9).map(|d| d.at);
    let Some(first) = first else { panic!("{name}: no entry onto Z -4.5") };
    (first, ds.into_iter().filter(|d| (d.to_z + 18.0).abs() < 1e-9).collect())
}

fn same_xy(a: Point2, b: Point2) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

/// Each window's (depth below the disc floor, crescent). The crescent is
/// measured against the floor under the centre, so a disc that stands
/// wholly in uncut stock reads 0 there and 18 below the disc floor.
fn readings(ds: &[Descent]) -> Vec<(f64, f64)> {
    ds.iter().map(|d| (d.floor_disc - d.to_z, d.crescent)).collect()
}

fn assert_readings(name: &str, got: &[(f64, f64)], want: &[(f64, f64)]) {
    assert_eq!(got.len(), want.len(), "{name}: tab windows {got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g.0 - w.0).abs() < 1e-6 && (g.1 - w.1).abs() < 1e-3, "{name}: window readings {got:?}, want {want:?}");
    }
}

#[test]
fn the_first_tabbed_window_enters_where_the_levels_above_cut_its_lead_in() {
    // #3453: the reporter's shape (each level retracts and re-enters). On
    // origin/main window 0 entered at (46.000, 8.865), 18 mm below the disc
    // floor with a 2.5 mm crescent of uncut sheet.
    let name = "plunge, arc lead";
    let (first, ds) = tabbed_entries(name, Links::PLANAR, Lead::Arc { radius: 3.0 });
    assert!(same_xy(ds[0].at, first), "{name}: window 0 enters at {:?}, not at the untabbed start {first:?}", ds[0].at);
    assert!((ds[0].from_z - 2.0).abs() < 1e-9, "{name}: the dive starts at the plunge height");
    // Windows 1 to 3: their lead-in starts stand 3 mm outside the ring,
    // with a 2.5 mm crescent of the disc in stock that no level above cut.
    // On origin/main that was an 18 mm plunge; #3678 pecks it one stepdown
    // at a time, so the last peck is 4.5 mm below the one before it.
    assert_readings(name, &readings(&ds), &[(2.7, 0.0), (4.5, 2.5), (4.5, 2.5), (4.5, 2.5)]);
    assert!(ds[0].to_z >= ds[0].floor_disc - STEP - 1e-6, "{name}: window 0 is one stepdown at most below the disc floor");
}

#[test]
fn the_first_tabbed_window_of_the_stay_down_ramp_enters_at_the_untabbed_start() {
    // The stay-down levels cut the lead-in only on the first level: the
    // disc floor at the start is -4.5. On origin/main window 0 plunged
    // 13.5 mm below it; #3678 pecks it (and windows 1 to 3) one stepdown
    // at a time.
    let name = "keep-down ramp, arc lead";
    let (first, ds) = tabbed_entries(name, keep_down_ramp(), Lead::Arc { radius: 3.0 });
    assert!(same_xy(ds[0].at, first), "{name}: window 0 enters at {:?}, not at the untabbed start {first:?}", ds[0].at);
    assert_readings(name, &readings(&ds), &[(4.5, 2.5), (4.5, 2.5), (4.5, 2.5), (4.5, 2.5)]);
}

#[test]
fn no_contour_descent_goes_more_than_one_stepdown_below_the_disc_floor() {
    // #3678: every feed down of the three presets (and Lead None) stands
    // at most one stepdown below the floor that the cuts before it left
    // under the full tool disc. A deeper dive pecks, and says so once.
    let presets = [
        ("plunge, arc lead", Links::PLANAR, Lead::Arc { radius: 3.0 }),
        ("keep-down ramp, arc lead", keep_down_ramp(), Lead::Arc { radius: 3.0 }),
        ("plunge, no lead", Links::PLANAR, Lead::None),
        ("keep-down ramp, no lead", keep_down_ramp(), Lead::None),
    ];
    for (name, links, lead) in presets {
        let t = contour(&l_shape(), &params(lead, links)).unwrap();
        for d in report(name, &t) {
            assert!(
                d.to_z >= d.floor_disc - STEP - 1e-6,
                "{name}: the descent at ({:.3}, {:.3}) Z {:.3} -> {:.3} is {:.3} mm below the disc floor {:.3}",
                d.at.x,
                d.at.y,
                d.from_z,
                d.to_z,
                d.floor_disc - d.to_z,
                d.floor_disc
            );
        }
        let pecked = t.notes.iter().filter(|n| n.contains("pecked")).count();
        assert!(pecked <= 1, "{name}: the peck is said once, not {pecked} times");
    }
}

#[test]
fn a_tabbed_level_without_a_lead_enters_in_the_kerf_of_the_level_above() {
    // Lead None: every window dives on the ring, 2.7 mm below the tab-top
    // level, with the whole disc in its kerf - as before #3453.
    for (name, links) in [("plunge, no lead", Links::PLANAR), ("keep-down ramp, no lead", keep_down_ramp())] {
        let (first, ds) = tabbed_entries(name, links, Lead::None);
        assert!(same_xy(ds[0].at, first), "{name}: window 0 enters at {:?}, not at the untabbed start {first:?}", ds[0].at);
        assert_readings(name, &readings(&ds), &[(2.7, 0.0); 4]);
    }
}

/// The full rim at Y-6.002 stands outside the earlier Y-6 kerf.
/// The old 0.999-radius oracle missed this 0.002 mm crescent.
#[test]
fn a_short_perpendicular_lead_pecks_below_the_uncut_rim() {
    let mut p = params(Lead::Perpendicular { length: 0.002 }, Links::PLANAR);
    p.tolerance = 0.0001;
    let path = contour(&l_shape(), &p).unwrap();
    let ds = descents(&path);
    assert!(ds.iter().any(|d| d.at.y < -3.001 && d.to_z < -4.5));
    for d in ds {
        assert!(
            d.to_z >= d.floor_disc - STEP - 1e-6,
            "the full rim at {:?} has floor {}, but the descent reaches {}",
            d.at,
            d.floor_disc,
            d.to_z
        );
    }
}

fn dist_point_to_segment(pt: Point2, a: Point2, b: Point2) -> f64 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len2 = abx * abx + aby * aby;
    let t = if len2 < 1e-18 {
        0.0
    } else {
        (((pt.x - a.x) * abx + (pt.y - a.y) * aby) / len2).clamp(0.0, 1.0)
    };
    let cx = a.x + t * abx;
    let cy = a.y + t * aby;
    (pt.x - cx).hypot(pt.y - cy)
}

fn assert_rapid_chords_outside_part(path: &Toolpath, part: &Region, top_z: f64, tool_radius: f64) {
    let verts = part.loops()[0].points();
    for m in &path.moves {
        if m.kind != MoveKind::Rapid || (m.from.x - m.to.x).hypot(m.from.y - m.to.y) <= 1e-6 {
            continue;
        }
        if m.from.z >= top_z - 1e-9 && m.to.z >= top_z - 1e-9 {
            continue;
        }
        for i in 0..=8 {
            let t = f64::from(i) / 8.0;
            let pt = Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t);
            assert!(!part.contains(pt), "rapid XY chord below top_z entered part at {pt:?}: {m:?}");
            let d = (0..verts.len())
                .map(|k| dist_point_to_segment(pt, verts[k], verts[(k + 1) % verts.len()]))
                .fold(f64::INFINITY, f64::min);
            assert!(
                d >= tool_radius - 1e-6,
                "rapid XY chord below top_z gouged part (dist={d:.4} < r={tool_radius}) at {pt:?}: {m:?}"
            );
        }
    }
}

/// #3685: a tab hop on a straight span rises to `tab_top + 1.0` (-14.3 on the
/// L-shape sheet) rather than `retract_z` (12.0), while a corner-spanning tab
/// whose rapid chord leaves the cleared kerf rises to `retract_z` (12.0).
#[test]
fn tab_hops_rise_to_tab_top_plus_clearance_and_keep_dive_depth_within_stepdown() {
    let tab_top = -18.3 + 3.0; // -15.3
    let want_hop = tab_top + 1.0; // -14.3
    let part = l_shape();

    // Lead::None: straight-span tab hops rise to -14.3; the corner-spanning
    // tab chord rises to retract_z (12.0) so it never crosses the part.
    let p_none = params(Lead::None, Links::PLANAR);
    let path_none = contour(&part, &p_none).unwrap();
    assert_rapid_chords_outside_part(&path_none, &part, p_none.top_z, R);
    let none_rises: Vec<f64> = rises(&path_none)
        .into_iter()
        .filter(|&(from_z, _)| (from_z - -18.0).abs() < 1e-9 || (from_z - p_none.bottom_z).abs() < 1e-9)
        .map(|(_, to_z)| to_z)
        .collect();
    assert_eq!(
        none_rises,
        vec![want_hop, want_hop, p_none.retract_z, want_hop, want_hop, p_none.retract_z],
        "unexpected Lead::None tab hops: {none_rises:?}"
    );

    // Lead::Perpendicular: straight-span tab hops rise to -14.3, corner-spanning
    // tab hops stay at retract_z (12.0), and every descent stays within one
    // stepdown below the #3678 disc floor.
    let p = params(Lead::Perpendicular { length: 2.0 }, Links::PLANAR);
    let path = contour(&part, &p).unwrap();
    assert_rapid_chords_outside_part(&path, &part, p.top_z, R);
    let final_rises: Vec<f64> = rises(&path)
        .into_iter()
        .filter(|&(from_z, _)| (from_z - p.bottom_z).abs() < 1e-9)
        .map(|(_, to_z)| to_z)
        .collect();
    assert!(!final_rises.is_empty(), "expected tab hops from Z {}", p.bottom_z);
    for z in &final_rises {
        assert!(
            (*z - want_hop).abs() < 1e-9 || (*z - p.retract_z).abs() < 1e-9,
            "tab hop rose to {z}, expected {want_hop} or {}",
            p.retract_z
        );
    }
    for d in descents(&path) {
        assert!(
            d.to_z >= d.floor_disc - STEP - 1e-6,
            "descent at {:?} from {} to {} exceeds one stepdown below disc floor {}",
            d.at,
            d.from_z,
            d.to_z,
            d.floor_disc
        );
    }
}

#[test]
fn single_level_tab_hops_clear_stock_top() {
    // Perpendicular lead with large stepdown: e2 sits outside the -15.3 kerf,
    // so disc_floor is stock top (0.0) and tab hops must stay at retract_z (12.0).
    let mut p = params(Lead::Perpendicular { length: 2.0 }, Links::PLANAR);
    p.stepdown = 30.0;
    let path = contour(&l_shape(), &p).unwrap();
    for m in &path.moves {
        if m.kind == MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6 {
            assert!(
                m.from.z >= p.top_z - 1e-9 && m.to.z >= p.top_z - 1e-9,
                "rapid XY move dropped below stock top {}: {:?}",
                p.top_z,
                m
            );
        }
    }

    // First-level tabbed pass (uncut_floor == None): Lead::None must also
    // stay above stock top rather than dropping to tab_top + 1.0.
    let mut p_first = params(Lead::None, Links::PLANAR);
    p_first.bottom_z = -2.0;
    p_first.tab_height = 2.0;
    p_first.stepdown = 30.0;
    let path_first = contour(&l_shape(), &p_first).unwrap();
    for m in &path_first.moves {
        if m.kind == MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6 {
            assert!(
                m.from.z >= p_first.top_z - 1e-9 && m.to.z >= p_first.top_z - 1e-9,
                "first-level tabbed rapid XY move dropped below stock top {}: {:?}",
                p_first.top_z,
                m
            );
        }
    }
}
