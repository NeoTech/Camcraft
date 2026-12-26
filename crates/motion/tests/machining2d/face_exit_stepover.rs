//! #8124: a Face with a start and an exit pick whose typed stepover ends the
//! last row on the other side takes one more row at an even, smaller
//! stepover, ends at the exit and says both stepovers. Where one more row
//! cannot help, the refusal stands. Each face that the typed stepover
//! already cuts keeps its path to the byte.
//!
//! Provenance: our own rule over the row count's parity (plain arithmetic);
//! no vendor material.
//!
//! Gate map (#8124): covers camcraft_motion::machining2d (face, face_raster,
//! face_rows, face_flat).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{EXIT_STEPOVER_NOTE, FaceHoles, FaceKeep, FaceParams, GenError, exit_stepover_in, face_flat_rest, face_over, face_picked};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::units::Unit;

const CUT_Z: f64 = -2.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// A 40 mm wide plate, `h` mm in Y, centred on the origin.
fn plate(h: f64) -> Region {
    Region::new(vec![rect(-20.0, -h * 0.5, 20.0, h * 0.5)]).unwrap()
}

fn p(stepover: f64) -> FaceParams {
    FaceParams {
        tool_diameter: 6.0,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 5.0,
        cut_z: CUT_Z,
        top_z: None,
        stepdown: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::default(),
        stock_top: None,
    }
}

fn picks(start: (f64, f64), exit: (f64, f64)) -> PathPicks {
    let of = |(x, y)| vec![PathPick::xy(Point2::new(x, y))];
    PathPicks { start: of(start), exit: of(exit), tabs: Vec::new() }
}

fn run(region: &Region, p: &FaceParams, k: &PathPicks) -> Result<Toolpath, GenError> {
    face_picked(region, p, 0.0, None, None, k, Unit::Millimeters)
}

/// The Y of the rows in cut order.
fn rows(t: &Toolpath) -> Vec<f64> {
    let mut ys: Vec<f64> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.y == m.to.y && m.from.x != m.to.x) {
        if ys.last() != Some(&m.to.y) {
            ys.push(m.to.y);
        }
    }
    ys
}

fn leave(t: &Toolpath) -> (f64, f64) {
    let m = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a feed");
    (m.to.x, m.to.y)
}

fn widest(ys: &[f64]) -> f64 {
    ys.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max)
}

fn stepover_note(t: &Toolpath) -> Option<&String> {
    t.notes.iter().find(|n| n.starts_with(EXIT_STEPOVER_NOTE))
}

#[test]
fn an_exit_on_the_other_side_takes_one_more_row_and_ends_there() {
    // 14 mm between the first and the last row: six rows at 3.0, five at 3.5.
    for (typed, count, used) in [(3.0, 7, "2.333"), (3.5, 6, "2.800")] {
        for (sx, sy) in [(-19.0, -9.5), (19.0, -9.5), (-19.0, 9.5), (19.0, 9.5)] {
            // An even count ends on the start's side, an odd one across.
            let ex = if count % 2 == 0 { sx } else { -sx };
            let t = run(&plate(20.0), &p(typed), &picks((sx, sy), (ex, -sy))).expect("one more row reaches the exit");
            assert_eq!(leave(&t), (ex.signum() * 23.0, -sy.signum() * 7.0), "{typed} from ({sx}, {sy})");
            let ys = rows(&t);
            assert_eq!(ys.len(), count, "{ys:?}");
            assert_eq!((ys[0], ys[count - 1]), (sy.signum() * 7.0, -sy.signum() * 7.0), "the outer rows stay");
            assert!(widest(&ys) < typed, "never wider than the typed stepover: {ys:?}");
            let note = stepover_note(&t).expect("the change is stated");
            assert!(note.contains(&format!("typed {typed:.3} mm")) && note.contains(&format!("used {used} mm")), "{note}");
            assert!(note.contains(&format!("{} rows end on the other side", count - 1)), "the reason: {note}");
        }
    }
}

#[test]
fn the_rows_after_the_change_cover_the_whole_face() {
    // Each point of the face is under the cutter of one row, for spans that
    // the typed stepover divides and spans that it does not, and never with
    // two rows on one another (a row that cuts nothing).
    for h in [6.5, 7.0, 11.9, 20.0, 33.3, 47.0] {
        for typed in [0.7, 2.0, 3.0, 4.1, 6.0] {
            let auto = rows(&face_over(&plate(h), &p(typed), 0.0, None).expect("automatic"));
            let ex = if auto.len() % 2 == 1 { -19.0 } else { 19.0 };
            let t = run(&plate(h), &p(typed), &picks((-19.0, -h), (ex, h))).unwrap_or_else(|e| panic!("{h} at {typed}: {e}"));
            let ys = rows(&t);
            assert_eq!(ys.len(), auto.len() + 1, "{h} at {typed}");
            assert_eq!((ys[0] - 3.0, ys[ys.len() - 1] + 3.0), (auto[0] - 3.0, auto[auto.len() - 1] + 3.0), "the same edges");
            assert!(widest(&ys) < typed, "{h} at {typed}: {ys:?}");
            let least = ys.windows(2).map(|w| w[1] - w[0]).fold(f64::MAX, f64::min);
            assert!(least > widest(&ys) * 0.999, "{h} at {typed}: an even pitch: {ys:?}");
            assert_eq!(leave(&t).0.signum(), ex.signum(), "{h} at {typed}");
        }
    }
}

#[test]
fn a_reachable_exit_and_an_exit_alone_keep_the_typed_rows() {
    for (typed, ex) in [(3.0, -19.0), (3.5, 19.0)] {
        let auto = face_over(&plate(20.0), &p(typed), 0.0, None).expect("automatic");
        let t = run(&plate(20.0), &p(typed), &picks((-19.0, -9.5), (ex, 9.5))).expect("reached");
        assert_eq!(t, auto, "{typed}: the path of today, notes too");
        for ex in [-19.0, 19.0] {
            let only = PathPicks { start: Vec::new(), ..picks((0.0, 0.0), (ex, 9.5)) };
            let t = run(&plate(20.0), &p(typed), &only).expect("an exit alone");
            assert_eq!(rows(&t), rows(&auto), "{typed} to {ex}");
            assert_eq!(stepover_note(&t), None);
        }
    }
}

/// The refusals that stay: one row has no count to change, and a pitch under
/// the 0.001 mm posting lattice would post two rows as one.
#[test]
fn an_exit_that_no_smaller_stepover_reaches_is_refused_as_before() {
    let why = |r: Result<Toolpath, GenError>| r.map(|t| rows(&t)).expect_err("refused").to_string();
    for (h, typed, count) in [(5.0, 3.0, "1 row"), (6.0, 3.0, "1 row"), (6.0015, 3.0, "2 rows")] {
        let ex = if count == "1 row" { -19.0 } else { 19.0 };
        let e = why(run(&plate(h), &p(typed), &picks((-19.0, -h), (ex, h))));
        assert!(e.contains("the exit point is nearest the other side") && e.contains(count) && e.contains("clear the exit point"), "{h}: {e}");
        assert!(e.contains("start at the other corner of the first row"), "names the start corner as a way out: {e}");
    }
    // 100,000 steps are the most of one face: there is no room for one more.
    let e = why(run(&plate(156.0), &p(0.0015), &picks((-19.0, -78.0), (-19.0, 78.0))));
    assert!(e.contains("100001 rows"), "{e}");
    // The typed stepover is judged first: one wider than the tool is not cured.
    let e = why(run(&plate(20.0), &p(7.5), &picks((-19.0, -9.5), (19.0, 9.5))));
    assert!(e.contains("leaves bands"), "{e}");
    let mut two = picks((-19.0, -9.5), (19.0, 9.5));
    two.start.push(two.start[0]);
    assert!(why(run(&plate(20.0), &p(3.0), &two)).contains("one start point"));
}

/// The posting lattice is 0.001 mm: a pitch just over it cuts, one just
/// under it does not. Two rows `gap` apart take a third one between them.
#[test]
fn the_smallest_pitch_is_the_posting_lattice() {
    let at = |pitch: f64| {
        let h = 6.0 + 2.0 * pitch;
        run(&plate(h), &p(3.0), &picks((-19.0, -h), (19.0, h)))
    };
    let t = at(0.00101).expect("a pitch over the lattice is cut");
    assert_eq!(rows(&t).len(), 3, "{:?}", rows(&t));
    assert!(at(0.00099).is_err(), "a pitch under the lattice is refused");
}

/// The note gives the two lengths in the unit of the document, with as many
/// decimals as tell them apart and hold a small one.
#[test]
fn the_note_tells_the_two_stepovers_apart_in_the_unit_of_the_document() {
    for (h, typed, unit, says) in [
        (20.0, 3.0, Unit::Millimeters, "typed 3.000 mm, used 2.333 mm - 6 rows"),
        (20.0, 3.0, Unit::Inches, "typed 0.11811 in, used 0.09186 in - 6 rows"),
        (20.0, 0.06, Unit::Millimeters, "typed 0.0600 mm, used 0.0596 mm - 235 rows"),
        (6.003, 3.0, Unit::Millimeters, "typed 3.0000 mm, used 0.0015 mm - 2 rows"),
        (6.003, 3.0, Unit::Inches, "typed 0.118110 in, used 0.000059 in - 2 rows"),
    ] {
        let t = [-19.0, 19.0].map(|x| face_picked(&plate(h), &p(typed), 0.0, None, None, &picks((-19.0, -h), (x, h)), unit).expect("cut"));
        let note = t.iter().find_map(stepover_note).expect("one of the two sides takes one more row");
        assert!(note.contains(says), "{h} at {typed}: {note}");
        assert_eq!(exit_stepover_in(note, typed, unit).as_ref(), Some(note), "as it stands in its own unit");
    }
}

/// A page can show another unit than the path was generated in.
#[test]
fn the_note_is_given_again_in_the_unit_of_the_page() {
    let mm = format!("{EXIT_STEPOVER_NOTE}typed 3.000 mm, used 2.800 mm - 20 rows end on the other side, 21 rows end on the exit point's side");
    let inch = format!("{EXIT_STEPOVER_NOTE}typed 0.11811 in, used 0.11024 in - 20 rows end on the other side, 21 rows end on the exit point's side");
    assert_eq!(exit_stepover_in(&mm, 3.0, Unit::Inches), Some(inch.clone()));
    assert_eq!(exit_stepover_in(&inch, 3.0, Unit::Millimeters), Some(mm));
    assert_eq!(exit_stepover_in("facing rows lifted", 3.0, Unit::Inches), None);
}

/// An exit on the first row's edge has its own note. It stays beside the
/// note about the stepover.
#[test]
fn an_exit_beside_the_first_row_keeps_its_note_beside_the_stepover_note() {
    let t = run(&plate(20.0), &p(3.0), &picks((-19.0, -9.5), (19.0, -9.5))).expect("one more row");
    assert!(stepover_note(&t).is_some(), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.starts_with("the exit point is nearest the first row")), "{:?}", t.notes);
}

/// The new inner rows can meet a strip between two holes that the typed rows
/// miss: the refusal says that the exit point made the row.
#[test]
fn a_strip_between_two_holes_that_only_the_new_row_meets_names_the_exit_point() {
    let hole = |x0: f64, x1: f64, y0: f64| {
        let mut l = rect(x0, y0, x1, y0 + 1.0).points().to_vec();
        l.reverse();
        Loop::new(l).unwrap()
    };
    let with = |y0| Region::new(vec![rect(-20.0, -10.0, 20.0, 10.0), hole(-5.0, -1.0, y0), hole(1.0, 5.0, y0)]).unwrap();
    let k = picks((-19.0, -9.5), (19.0, 9.5));
    // The typed rows stand at Y -1 and 2, the new ones have one at Y 0.
    assert!(run(&with(-0.5), &p(3.0), &PathPicks::default()).is_ok(), "the typed rows miss the strip");
    let e = run(&with(-0.5), &p(3.0), &k).expect_err("the strip").to_string();
    assert!(e.contains("two holes stand") && e.contains("clear the exit point"), "{e}");
    // A strip on the first row is refused with and without the exit point.
    for k in [&PathPicks::default(), &k] {
        let e = run(&with(-7.5), &p(3.0), k).expect_err("the strip").to_string();
        assert!(e.contains("two holes stand") && !e.contains("exit point"), "{e}");
    }
}

#[test]
fn a_blocked_last_row_is_still_refused_by_name() {
    // One more row stands at the same edge: the item takes it too.
    let ko = Region::new(vec![rect(-30.0, 6.0, 30.0, 8.0)]).unwrap();
    let at = |_z: f64| Ok(ko.clone());
    let keep = FaceKeep { names: "Clamp".to_owned(), at: &at };
    let e = face_picked(&plate(20.0), &p(3.0), 0.0, None, Some(&keep), &picks((-19.0, -9.5), (19.0, 9.5)), Unit::Millimeters).expect_err("blocked");
    assert!(e.to_string().contains("the exit point is blocked"), "{e}");
}

#[test]
fn arc_turns_and_levels_follow_the_used_rows() {
    let fp = FaceParams { blend_turns: true, top_z: Some(0.0), stepdown: Some(1.0), ..p(3.0) };
    let t = run(&plate(20.0), &fp, &picks((-19.0, -9.5), (19.0, 9.5))).expect("staged and blended");
    let arcs: Vec<f64> = t.moves.iter().filter(|m| m.arc.is_some()).map(|m| (m.to.y - m.from.y).abs()).collect();
    assert_eq!(arcs.len(), 12, "six turns on each of the levels Z -1 and -2");
    assert!(arcs.iter().all(|d| (d - 14.0 / 6.0).abs() < 2e-6), "{arcs:?}");
}

#[test]
fn the_rest_of_the_flat_is_read_on_the_used_rows() {
    // A hole between the rows: what a narrow flat leaves beside it depends on
    // where the rows stand, so the reading must take the picked rows.
    let mut hole = rect(-5.0, -3.5, 5.0, 3.1).points().to_vec();
    hole.reverse();
    let region = Region::new(vec![rect(-20.0, -10.0, 20.0, 10.0), Loop::new(hole).unwrap()]).unwrap();
    let k = picks((-19.0, -9.5), (19.0, 9.5));
    let rest = |p: &FaceParams, k: &PathPicks| face_flat_rest(&region, p, None, 4.0, k).expect("rest").holes;
    let used = rest(&p(14.0 / 6.0), &PathPicks::default());
    assert_eq!(rest(&p(3.0), &k), used, "the rows that are cut");
    assert_ne!(rest(&p(3.0), &PathPicks::default()), used, "and not the typed ones");
}
