//! Wear cutter compensation on the contour (#38): the centre path is
//! walked exactly as under Control (same ring, same mid-run seam, same
//! leads) and each ring records a span flagged `wear` whose programmed
//! moves ARE those centre moves - the register then holds only the
//! wear delta. The lead law and the refusals are Control's, named for
//! wear.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour,
//! contour_comp), camcraft_motion::cl (CompSpan), camcraft_motion::links.

use camcraft_motion::cl::{CompSide, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Compensation, Link, Links};
use camcraft_motion::machining2d::{contour, ContourParams, Lead, Side};

fn square() -> Region {
    let pts = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

fn params(lead: Lead, climb: bool, comp: Compensation) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb,
        side: Side::Auto,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: Links { approach: Approach { compensation: comp, ..Approach::DEFAULT }, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn levels(t: &Toolpath) -> usize {
    let mut zs: Vec<f64> = Vec::new();
    for m in &t.moves {
        if m.kind == MoveKind::Feed && m.from.z == m.to.z && !zs.contains(&m.to.z) {
            zs.push(m.to.z);
        }
    }
    zs.len()
}

fn refusal(p: &ContourParams) -> String {
    match contour(&square(), p) {
        Ok(t) => panic!("expected a refusal, got {} moves with {} spans", t.moves.len(), t.comps.len()),
        Err(e) => e.to_string(),
    }
}

#[test]
fn wear_walks_controls_centre_path_and_programs_it_verbatim() {
    // #3891: the Perpendicular lead - the Linear shape is refused under
    // wear as under control (its dive point rides the ring's own offset).
    let lead = Lead::Perpendicular { length: 8.0 };
    let wear = contour(&square(), &params(lead, true, Compensation::Wear)).unwrap();
    let control = contour(&square(), &params(lead, true, Compensation::Control)).unwrap();
    // The machine runs the same centre moves in both modes.
    assert_eq!(wear.moves, control.moves);
    assert!(levels(&wear) >= 2);
    assert_eq!(wear.comps.len(), levels(&wear), "one span per level: {:?}", wear.notes);
    for (w, c) in wear.comps.iter().zip(&control.comps) {
        assert!(w.wear && !c.wear);
        assert_eq!((w.side, w.first, w.last, w.radius), (c.side, c.first, c.last, c.radius));
        assert_eq!(w.side, CompSide::Left, "climb keeps the centre left of the part (G41, #1555)");
        assert!(w.is_sane(&wear.moves));
        // The programmed text is the centre walk itself.
        assert_eq!(w.programmed.as_slice(), &wear.moves[w.first..=w.last]);
    }
    // Conventional travel engages G41.
    let conv = contour(&square(), &params(lead, false, Compensation::Wear)).unwrap();
    assert!(!conv.comps.is_empty() && conv.comps.iter().all(|c| c.side == CompSide::Right && c.wear));
}

#[test]
fn wear_keeps_the_control_lead_law_and_refuses_by_its_own_name() {
    let arc = refusal(&params(Lead::Arc { radius: 3.0 }, true, Compensation::Wear));
    assert!(arc.contains("wear compensation needs a straight lead-in"), "{arc}");
    let none = refusal(&params(Lead::None, true, Compensation::Wear));
    assert!(none.contains("wear compensation") && none.contains("straight lead-in"), "{none}");
    let short = refusal(&params(Lead::Linear { length: 2.0 }, true, Compensation::Wear));
    assert!(short.contains("at least the tool radius (3.000 mm)"), "{short}");
    let mut p = params(Lead::Perpendicular { length: 8.0 }, true, Compensation::Wear);
    p.links.approach.lead_out = Some(Lead::Arc { radius: 3.0 });
    assert!(refusal(&p).contains("wear compensation needs a straight lead-out"));
    let mut p = params(Lead::Perpendicular { length: 8.0 }, true, Compensation::Wear);
    p.tab_count = 2;
    p.tab_width = 4.0;
    p.tab_height = 1.0;
    assert!(refusal(&p).contains("wear compensation does not ride tabs"));
    let mut p = params(Lead::Perpendicular { length: 8.0 }, true, Compensation::Wear);
    p.links.level = Link::KeepDown;
    assert!(refusal(&p).contains("wear compensation needs Clearance or Retract links"));
}

/// A synthetic circular bore of diameter `d` mm.
fn bore(d: f64) -> Region {
    let pts = (0..360)
        .map(|k| f64::from(k).to_radians())
        .map(|a| Point2::new(d * 0.5 * a.cos(), d * 0.5 * a.sin()))
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

/// Wear on a straight-then-arc lead: straight extension for G41, tangent arc
/// onto the wall, optional overlap, arc off the wall, and straight for G40 (#9911).
fn arc_wear(tool: f64, side: Side, radius: f64, ext: f64, lap: f64) -> ContourParams {
    let mut p = ContourParams {
        tool_diameter: tool,
        side,
        tolerance: 0.002,
        ..params(Lead::Arc { radius }, true, Compensation::Wear)
    };
    p.links.approach.ext_in = ext;
    p.links.approach.ext_out = ext;
    p.links.approach.overlap = lap;
    p
}

fn span_length(m: &camcraft_motion::cl::Move) -> f64 {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y)
}

#[test]
fn wear_rides_a_straight_then_an_arc_onto_the_wall_and_off_it() {
    // Outside and inside a square, plus a tight 8.0 mm bore with a 6.0 mm cutter
    // (1.0 mm radial clearance, where a 3.0 mm full-radius lead can never fit).
    let cases = [
        (square(), arc_wear(6.0, Side::Auto, 1.5, 1.0, 0.0)),
        (square(), arc_wear(6.0, Side::Inside, 1.5, 1.0, 0.0)),
        (bore(8.0), arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.5)),
    ];
    for (region, p) in cases {
        let t = contour(&region, &p).unwrap();
        assert_eq!(t.comps.len(), levels(&t), "one span per level: {:?}", t.notes);
        for c in &t.comps {
            assert!(c.wear && c.side == CompSide::Left);
            assert!(c.is_sane(&t.moves));
            let walk = &t.moves[c.first..=c.last];
            assert_eq!((c.programmed[0].from, c.programmed.last().unwrap().to), (walk[0].from, walk.last().unwrap().to));
            let (a, z) = (&t.moves[c.first], &t.moves[c.last]);
            assert!(a.arc.is_none() && z.arc.is_none(), "G41 and G40 ride straight blocks");
            assert!(span_length(a) >= 0.25 && span_length(z) >= 0.25);
            let (pa, pz) = (&c.programmed[0], c.programmed.last().unwrap());
            assert!(pa.arc.is_none() && pz.arc.is_none(), "posted G41 and G40 blocks are straight");
            assert!(span_length(pa) >= 0.25 && span_length(pz) >= 0.25, "posted engage/cancel meet WEAR_LEAD_MIN");
            assert!(t.moves[c.first + 1].arc.is_some() && t.moves[c.last - 1].arc.is_some(), "arc onto and off the wall");
            // The plunge lands at the start of the straight extension, clear of the wall.
            let down = &t.moves[c.first - 1];
            assert_eq!((down.to.x, down.to.y), (a.from.x, a.from.y));
        }
    }
}

#[test]
fn a_wear_arc_lead_needs_a_straight_the_register_can_ramp_on() {
    let short = refusal(&arc_wear(6.0, Side::Auto, 1.5, 0.1, 0.0));
    assert!(short.contains("wear compensation needs a straight lead-in extension of at least 0.25 mm"), "{short}");
    // A 6.2 mm bore under a 6.0 mm cutter leaves no room for the straight extension.
    match contour(&bore(6.2), &arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.0)) {
        Ok(t) => panic!("{} spans in a bore with no room", t.comps.len()),
        Err(e) => assert!(e.to_string().contains("wear compensation needs a"), "{e}"),
    }
    // Control compensation keeps its full-radius straight lead rule.
    let mut p = arc_wear(6.0, Side::Auto, 1.5, 1.0, 0.0);
    p.links.approach.compensation = Compensation::Control;
    assert!(refusal(&p).contains("control compensation needs a straight lead-in"));
}
