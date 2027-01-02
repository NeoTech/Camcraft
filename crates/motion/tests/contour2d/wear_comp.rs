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
use camcraft_motion::machining2d::{contour, contour_avoid, ContourParams, Lead, Side};
use camcraft_motion::path_picks::PathPick;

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
    // Arc lead with zero extension names the straight extension option (SHOULD-FIX 4).
    let no_ext = refusal(&arc_wear(6.0, Side::Auto, 1.5, 0.0, 0.0));
    assert!(no_ext.contains("straight lead-in extension of at least 0.25 mm"), "{no_ext}");
    // Extension 0.2499 prints with enough decimals not to round to 0.250 (NIT).
    let near = refusal(&arc_wear(6.0, Side::Auto, 1.5, 0.2499, 0.0));
    assert!(near.contains("0.2499 mm") && !near.contains("0.250 mm"), "{near}");
    // Tiny arc lead radius (< 0.25 mm) is refused so wear deltas up to 0.25 mm do not alarm (M3 / SHOULD-FIX 2).
    let tiny_arc = refusal(&arc_wear(6.0, Side::Auto, 0.1, 0.3, 0.0));
    assert!(tiny_arc.contains("arc lead-in radius of at least 0.25 mm"), "{tiny_arc}");
    // A 6.2 mm bore under a 6.0 mm cutter leaves no room for the straight extension.
    match contour(&bore(6.2), &arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.0)) {
        Ok(t) => panic!("{} spans in a bore with no room", t.comps.len()),
        Err(e) => assert!(e.to_string().contains("wear compensation needs"), "{e}"),
    }
    // Control compensation keeps its full-radius straight lead rule.
    let mut p = arc_wear(6.0, Side::Auto, 1.5, 1.0, 0.0);
    p.links.approach.compensation = Compensation::Control;
    assert!(refusal(&p).contains("control compensation needs a straight lead-in"));
}

#[test]
fn wear_arc_refuses_tight_g40_stand_and_notes_usable_wear_limit() {
    // BLOCKER: 7.0 mm bore with 6.0 mm cutter, arc 0.4, ext 0.3 leaves only ~0.052 mm
    // wall stand at the uncompensated plunge and G40 end - must refuse by name.
    let tight = contour(&bore(7.0), &arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.0))
        .expect_err("7.0 mm bore G40 stand is too close for positive wear")
        .to_string();
    assert!(tight.contains("wall clearance at the uncompensated"), "{tight}");
    // 8.0 mm bore with oversized arc 1.5 / ext 1.0 (shrunk to ~0.21 mm stand) also refuses.
    let tight_shrunk = contour(&bore(8.0), &arc_wear(6.0, Side::Inside, 1.5, 1.0, 0.0))
        .expect_err("shrunk 8.0 mm bore leaves < 0.25 mm G40 stand")
        .to_string();
    assert!(tight_shrunk.contains("wall clearance at the uncompensated") || tight_shrunk.contains("wear compensation needs"), "{tight_shrunk}");
    // 8.0 mm bore with arc 0.4 / ext 0.3 holds ~0.297 mm wear limit (0.300 minus inch margin) and states it once.
    let ok = contour(&bore(8.0), &arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.5)).expect("8.0 mm bore");
    let wear_notes: Vec<&String> = ok
        .notes
        .iter()
        .filter(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to") && n.contains("keep |D| strictly below"))
        .collect();
    assert_eq!(wear_notes.len(), 1, "one tightest wear-limit note: {:?}", ok.notes);
    let note = wear_notes[0];
    let limit: f64 = note
        .split("hold up to ")
        .nth(1)
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("unparseable wear limit in {note}"));
    assert!((0.24..=0.300).contains(&limit), "unexpected wear limit {limit} in {note}");
}

/// A synthetic `w x w` mm pocket with rounded corners of radius `cr` mm.
fn rounded_pocket_sized(ox: f64, w: f64, cr: f64) -> Region {
    let corners = [
        (ox + w - cr, cr, -90.0),
        (ox + w - cr, w - cr, 0.0),
        (ox + cr, w - cr, 90.0),
        (ox + cr, cr, 180.0),
    ];
    let mut pts = Vec::new();
    for (cx, cy, a0) in corners {
        for k in 0..=16 {
            let a = (a0 + 90.0 * f64::from(k) / 16.0).to_radians();
            pts.push(Point2::new(cx + cr * a.cos(), cy + cr * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn parse_wear_limit(notes: &[String]) -> (usize, f64) {
    let matching: Vec<&String> = notes
        .iter()
        .filter(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to"))
        .collect();
    let val = matching
        .first()
        .and_then(|n| n.split("hold up to ").nth(1))
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or_else(|| panic!("unparseable wear limit in {notes:?}"));
    (matching.len(), val)
}

#[test]
fn wear_limit_note_accounts_for_tight_pocket_corner_arcs_and_reports_one_tightest_limit() {
    // 40 mm pocket with R = 3.1 mm inside corners and 6.0 mm cutter -> 0.1 mm centre corner arcs.
    // The wear-limit note must reflect the <= 0.100 mm corner arc (kills N5).
    let mut p = arc_wear(6.0, Side::Inside, 0.4, 0.3, 0.0);
    p.tolerance = 0.002;
    let pocket = contour(&rounded_pocket_sized(0.0, 40.0, 3.1), &p).expect("3.1 mm corner pocket");
    let (count, limit) = parse_wear_limit(&pocket.notes);
    assert_eq!(count, 1, "one note per operation: {:?}", pocket.notes);
    assert!(limit <= 0.101 && limit > 0.0, "corner arc bounds D to <= 0.1 mm, got {limit}");

    // Kills N9 in BOTH ring orders: largest-area ring tight (50x50 R=3.1 processed FIRST) +
    // smaller loose square (30x30 processed SECOND), and reversed (50x50 loose FIRST + 30x30 tight SECOND).
    let small_sq = |ox: f64, w: f64| {
        Loop::new(vec![
            Point2::new(ox, 0.0), Point2::new(ox + w, 0.0), Point2::new(ox + w, w), Point2::new(ox, w),
        ]).unwrap()
    };
    for multi in [
        Region::new(vec![rounded_pocket_sized(0.0, 50.0, 3.1).loops()[0].clone(), small_sq(100.0, 30.0)]).unwrap(),
        Region::new(vec![small_sq(100.0, 50.0), rounded_pocket_sized(0.0, 30.0, 3.1).loops()[0].clone()]).unwrap(),
    ] {
        let both = contour(&multi, &p).expect("multi-ring wear");
        let (mc, ml) = parse_wear_limit(&both.notes);
        assert_eq!(mc, 1, "multi-ring emits one tightest note: {:?}", both.notes);
        assert!(ml <= 0.101 && ml > 0.0, "tightest ring must win regardless of ring order, got {ml}");
    }
}

#[test]
fn wear_arc_picked_corner_leaves_no_seam_stub() {
    // SHOULD-FIX 1: 40 mm square, outside, 6 mm mill, wear, arc 1.5, ext 1.0, tol 0.01,
    // start point picked at a corner must not leave a 4-6 um stub beside the lead-out arc.
    let pts = [(10.0, 10.0), (50.0, 10.0), (50.0, 50.0), (10.0, 50.0)];
    let sq = Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap();
    let mut p = arc_wear(6.0, Side::Outside, 1.5, 1.0, 0.0);
    p.tolerance = 0.01;
    p.picks.start = vec![PathPick::xy(Point2::new(50.0, 50.0))];
    let t = contour(&sq, &p).expect("picked corner wear arc");
    assert_eq!(t.comps.len(), levels(&t));
    for c in &t.comps {
        assert!(c.is_sane(&t.moves));
        let shortest = c.programmed.iter().map(span_length).fold(f64::INFINITY, f64::min);
        assert!(shortest > 0.05, "no micron stub beside lead arc: shortest {shortest:.6} mm in {:?}", c.programmed);
    }
}

#[test]
fn wear_arc_pins_micro_tool_mixed_overlap_and_keep_out() {
    // M2: micro end mill (0.4 mm, r = 0.20 mm) caps wear minimum at tool radius.
    let micro = contour(&square(), &arc_wear(0.4, Side::Outside, 0.22, 0.22, 0.0)).expect("micro wear arc");
    assert_eq!(micro.comps.len(), levels(&micro));
    // M5: overlap requires wear arc leads on BOTH ends (one arc + one Perpendicular refuses).
    for flip in [false, true] {
        let mut p = arc_wear(6.0, Side::Outside, 1.5, 1.0, 0.5);
        if flip {
            p.lead = Lead::Perpendicular { length: 4.0 };
            p.links.approach.ext_in = 0.0;
            p.links.approach.lead_out = Some(Lead::Arc { radius: 1.5 });
        } else {
            p.links.approach.lead_out = Some(Lead::Perpendicular { length: 4.0 });
            p.links.approach.ext_out = 0.0;
        }
        let err = refusal(&p);
        assert!(err.contains("does not ride an overlap past the start"), "flip={flip}: {err}");
    }
    // M10 integration pin: vertical lead-in (`lead_height > 0`) makes the span non-planar -> refused.
    let mut p_vert = arc_wear(6.0, Side::Outside, 1.5, 1.0, 0.0);
    p_vert.links.approach.lead_height = 1.0;
    let err_vert = refusal(&p_vert);
    assert!(err_vert.contains("needs one planar feed walk between its leads"), "{err_vert}");

    // M11 + N8: keep-out ("Do not touch") contour path runs push_wear_arcs AND emits the wear-limit note.
    let far = super::contour_blend_arc::box_item([200.0, 0.0, -5.0], [204.0, 4.0, 5.0]);
    let avoid = contour_avoid(&square(), &arc_wear(6.0, Side::Outside, 1.5, 1.0, 0.0), &far).expect("keep-out wear arc");
    assert_eq!(avoid.comps.len(), levels(&avoid));
    assert!(avoid.comps.iter().all(|c| c.wear && c.is_sane(&avoid.moves)));
    let (ac, al) = parse_wear_limit(&avoid.notes);
    assert_eq!(ac, 1, "keep-out wear path must emit wear-limit note: {:?}", avoid.notes);
    assert!((0.95..=1.00).contains(&al), "unexpected keep-out wear limit {al}");
}
