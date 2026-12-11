//! #6549: a Face with a stepdown and no Top Z stages from the stock top
//! (two 0.5 mm passes for 1 mm of stock), and every plunge rapids to a
//! plunge height over the material before it feeds down.
//!
//! Gate map (#6549): covers camcraft_motion::machining2d (face, face_stage).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{face_over, face_over_kept, FaceHoles, FaceKeep, FaceParams, GenError};

fn plate() -> Region {
    let (hx, hy) = (20.0, 10.0);
    Region::new(vec![Loop::new(vec![
        Point2::new(-hx, -hy),
        Point2::new(hx, -hy),
        Point2::new(hx, hy),
        Point2::new(-hx, hy),
    ])
    .unwrap()])
    .unwrap()
}

/// Face at Z 0 under clearance 26, stock top at +1.
fn p(stepdown: Option<f64>, stock_top: Option<f64>) -> FaceParams {
    FaceParams {
        tool_diameter: 12.0,
        stepover: 8.0,
        clearance_z: 26.0,
        cut_z: 0.0,
        top_z: None,
        stepdown,
        feed: 500.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::default(),
        stock_top,
    }
}

fn run(p: &FaceParams) -> Toolpath {
    face_over(&plate(), p, 0.0, None).expect("a face path")
}

/// The Z of each level a feed move cuts at, in order, once each.
fn levels(t: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        if zs.last() != Some(&m.to.z) {
            zs.push(m.to.z);
        }
    }
    zs
}

/// The Z each plunge starts from and ends at.
fn plunges(t: &Toolpath) -> Vec<(f64, f64)> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect()
}

#[test]
fn stepdown_without_top_z_cuts_two_half_millimetre_passes() {
    let t = run(&p(Some(0.5), Some(1.0)));
    assert_eq!(levels(&t), vec![0.5, 0.0], "1 mm of stock, 0.5 mm stepdown: two passes");
    assert!(t.notes.iter().any(|n| n.contains("staged from the stock top")), "the staging is stated: {:?}", t.notes);
}

#[test]
fn plunge_rapids_to_the_feed_height_over_the_stock() {
    let t = run(&p(Some(0.5), Some(1.0)));
    let ps = plunges(&t);
    assert_eq!(ps.len(), 2);
    // First level: over the stock top (1) by the 2 mm plunge height; the
    // second level: over the level above (0.5).
    assert_eq!(ps[0], (3.0, 0.5), "first plunge feeds only from stock top + 2");
    assert_eq!(ps[1], (2.5, 0.0), "second plunge feeds only from the cut level + 2");
}

#[test]
fn one_level_plunge_stops_over_the_stock_not_the_clearance_plane() {
    let t = run(&p(None, Some(1.0)));
    assert_eq!(levels(&t), vec![0.0]);
    assert_eq!(plunges(&t), vec![(3.0, 0.0)]);
}

#[test]
fn unknown_stock_keeps_the_whole_drop_at_plunge_feed() {
    let t = run(&p(Some(0.5), None));
    assert_eq!(levels(&t), vec![0.0], "no stock top: no staging");
    assert_eq!(plunges(&t), vec![(26.0, 0.0)], "no stock top: the drop starts at the clearance plane");
}

#[test]
fn stock_within_one_stepdown_stays_one_level() {
    let t = run(&p(Some(1.5), Some(1.0)));
    assert_eq!(levels(&t), vec![0.0]);
    assert!(!t.notes.iter().any(|n| n.contains("staged from the stock top")));
}

#[test]
fn a_set_top_z_without_stock_feeds_later_levels_from_the_level_above() {
    let mut q = p(Some(0.5), None);
    q.top_z = Some(1.0);
    let t = run(&q);
    // No stock top: the first drop starts at the clearance plane as before;
    // the second level is entered over the cut level above (0.5 + 2).
    assert_eq!(plunges(&t), vec![(26.0, 0.5), (2.5, 0.0)]);
}

#[test]
fn a_keepout_on_the_level_feeds_from_the_stock_top_not_the_level_above() {
    // A keep-out in the middle cuts rows short, so the level above need not
    // have cut where this level plunges: every drop stops over the stock.
    let at = |_z: f64| -> Result<Region, GenError> {
        Ok(Region::new(vec![Loop::new(vec![
            Point2::new(-2.0, -2.0),
            Point2::new(2.0, -2.0),
            Point2::new(2.0, 2.0),
            Point2::new(-2.0, 2.0),
        ])
        .unwrap()])
        .unwrap())
    };
    let keep = FaceKeep { names: "box".into(), at: &at };
    let t = face_over_kept(&plate(), &p(Some(0.5), Some(1.0)), 0.0, None, Some(&keep)).expect("a path");
    let ps = plunges(&t);
    assert!(ps.len() >= 2, "{ps:?}");
    assert!(ps.iter().all(|&(from, _)| from == 3.0), "every drop stops at stock top + 2: {ps:?}");
}
