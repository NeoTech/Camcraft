//! #10159: a contour that the job does not cut, or one that lies on another, turns the Auto side of
//! each contour in it round. A 2D Contour and a 2D Chamfer ask there, the text names the contour,
//! and each way out of the text cuts each contour right. DXF and SVG.
//! Gate map: covers app::operation (dxf_sides, dxf_way_out, dxf_outline, contour_sketch_pick,
//! chamfer_sketch), geometry::sketch_chains (turned).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::cut;
use super::layouts::{layouts, HOLES_OR_PARTS, ONE_SIDE, PART};
use super::open_contours::{drawing, mixed, sides, PLATE, RINGS};
use super::way_out::{layers, off, right_side, two_operations, why, with_side, wrong_with, Ops};
use super::*;
use camcraft_app::commands::ImportSvg;

const ALL: [&str; 3] = ["cut", "holes", "stays"];
/// The answer for two contours on each other that are no copy. `mixed_sides` follows it.
const THIN: &str = "If they are the two edges of a thin part, leave both in the drawing and state their sides: Outside for the outer one \
    and Inside for the inner one, in two operations, or in Per-chain overrides of a Plasma Profile.";

/// The parameters without a lead, so each feed stands beside a contour. `follow` has the lead.
fn plain(contour: bool, to: Side) -> OpParams {
    let mut params = with_side(contour, to);
    if let OpParams::Contour { lead, .. } = &mut params {
        *lead = Lead::None;
    }
    params
}

fn all_right(tag: &str, off: [Option<f64>; 5], cut: &[usize]) {
    for i in 0..5 {
        match off[i] {
            Some(d) if cut.contains(&i) => assert_eq!(d > 0.0, right_side(i) == Side::Outside, "{tag}: contour {i} stands {d}: {off:?}"),
            None if !cut.contains(&i) => {}
            other => panic!("{tag}: contour {i} is at {other:?}, cut are {cut:?}: {off:?}"),
        }
    }
}

/// The text for a side that is in doubt, for a 2D Contour or a 2D Chamfer.
fn asks(tag: &str, text: &str, contour: bool, says: &[&str]) {
    let side: &[&str] = if contour { &["each closed contour of the part in one operation", "with the side on Auto"] } else { &["in two operations", "the outlines and the islands that stay"] };
    for says in says.iter().chain(side).chain(&["cannot determine inside vs outside automatically"]) {
        assert!(text.contains(says), "{tag}: '{says}' is not in: {text}");
    }
    let not: &[&str] = if contour { &["two operations", "per-chain", "Inside or Outside"] } else { &["one operation", "per-chain"] };
    let rest = text.replace(THIN, "");
    for not in not {
        assert!(!rest.contains(not), "{tag}: '{not}' is in: {text}");
    }
    assert_eq!(text.matches("Closed loop").count(), 1, "{tag}: the chain is named one time: {text}");
}

/// The text for picks that a contour which is not cut stands round: the answer in one step. It does not
/// send the person to pick that contour too, which would cut it. With `both`, a hole and the contour round it are
/// picked, so no Side is right for the two: the text names two operations.
fn asks_the_side(tag: &str, text: &str, both: bool, says: &[&str]) {
    let answer: &[&str] = if both { &["make an operation for each of these groups. Operation 1: ", " Operation 2: "] } else { &[ONE_SIDE] };
    assert_eq!(text.contains("Operation 1: "), both, "{tag}: {text}");
    assert!(!text.contains("Operation 3: "), "{tag}: {text}");
    for says in says.iter().chain(answer).chain(&["cannot determine inside vs outside automatically", "stands round it", HOLES_OR_PARTS]) {
        assert!(text.contains(says), "{tag}: '{says}' is not in: {text}");
    }
    for not in ["pick it also", "in one operation", "Auto.", "out of the drawing", "per-chain", "Per-chain"] {
        assert!(!text.contains(not), "{tag}: '{not}' is in: {text}");
    }
    let (finding, _) = text.split_once(HOLES_OR_PARTS).expect("the question");
    assert_eq!(finding.matches("Closed loop").count(), 1, "{tag}: the chain is named one time: {text}");
}

/// The least distance of each move below the retract, over its whole length, from ring `i`: below
/// zero is in the ring. A way out must not go through a contour that stays.
fn nearest(path: &camcraft_app::cl::Toolpath, i: usize) -> f64 {
    let [x, y, r] = RINGS[i].1;
    let low = path.moves.iter().filter(|m| matches!(m.kind, MoveKind::Feed | MoveKind::Plunge));
    let of = |m: &camcraft_app::cl::Move| {
        let (a, b) = ([m.from.x - x, m.from.y - y], [m.to.x - x, m.to.y - y]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0] * d[0] + d[1] * d[1];
        // An arc of these jobs goes round a ring: its ends say its distance.
        let t = if len > 0.0 && m.arc.is_none() { (-(a[0] * d[0] + a[1] * d[1]) / len).clamp(0.0, 1.0) } else { 0.0 };
        (a[0] + t * d[0]).hypot(a[1] + t * d[1]) - r
    };
    low.map(of).fold(f64::INFINITY, f64::min)
}

/// The mixed job of `open_contours`, with one more contour.
fn with(more: &str) -> String {
    mixed(false, false).replace("0\nENDSEC\n0\nEOF", &format!("{more}0\nENDSEC\n0\nEOF"))
}

/// The plate with its three holes and no island, with and without a frame round it.
fn plate(frame: bool) -> String {
    let rings: String = RINGS[..3].iter().map(|r| super::open_contours::circle(r.0, r.1)).collect();
    let frame = if frame { sides("frame", [2.0, 2.0, 290.0, 230.0], 0.0) } else { String::new() };
    drawing(&(sides("cut", PLATE, 0.0) + &rings + &frame))
}

#[test]
fn a_frame_that_the_job_does_not_cut_asks_and_a_stated_side_is_right() {
    for contour in [true, false] {
        for picks in [&ALL[..], &["cut"], &["holes"]] {
            let tag = format!("frame-{contour}-{picks:?}");
            let made = cut("turned-frame", &mixed(false, true), |_| (layers(picks), plain(contour, Side::Auto)));
            asks_the_side(&tag, &why(made, &tag), picks.len() > 1, &["on layer 'frame'", "X2.000 Y2.000 to X290.000 Y230.000"]);
        }
        let flat = plate(true);
        let stated = |picks: &[&str], side| cut("turned-stated", &flat, |_| (layers(picks), plain(contour, side))).expect("a stated side");
        all_right("outside", off(&stated(&["cut"], Side::Outside)), &[4]);
        all_right("inside", off(&stated(&["holes"], Side::Inside)), &[0, 1, 2]);
        let good = cut("turned-good", &mixed(false, false), |_| (layers(&ALL), plain(contour, Side::Auto))).expect("each contour is picked");
        all_right("without the frame", off(&good), &[0, 1, 2, 3, 4]);
        let clear = if contour { 2.0 } else { 0.0 };
        assert!(nearest(&good, 3) > clear - 0.02, "the island stays: {}", nearest(&good, 3));
    }
}

/// The way out of the text, followed up to the post with the lead that a new operation has: holes alone
/// in a plate with Inside, parts alone in a frame with Outside, and both in two operations. Each job
/// is in the drawing that asked: no line is taken out, and nothing more is picked.
#[test]
fn the_stated_side_of_holes_alone_and_of_parts_alone_is_right_up_to_the_post() {
    for contour in [true, false] {
        let mut wrong = Vec::new();
        for l in layouts() {
            for frames in 0..3 {
                let one = |of: &[&'static str], side| -> (Vec<&'static str>, Ops) { (l.layers(of), vec![(l.layers(of), side, false)]) };
                let mut jobs = vec![("holes", one(&["holes"], Side::Inside))];
                if frames > 0 {
                    jobs.push(("parts", one(&["cut"], Side::Outside)));
                    jobs.push(("parts and islands", one(&["cut", "stays"], Side::Outside)));
                    jobs.push(("both", (l.layers(&PART), two_operations(&l))));
                }
                for (what, (picks, ops)) in jobs {
                    let (tag, dxf) = (format!("alone-{contour}-{}-{frames}", l.tag), l.dxf(false, frames));
                    let auto = cut(&tag, &dxf, |_| (layers(&picks), with_side(contour, Side::Auto)));
                    asks_the_side(&tag, &why(auto, &tag), what == "both", &[if frames > 0 { "on layer 'frame'" } else { "on layer 'cut'" }]);
                    wrong.extend(wrong_with(&tag, &dxf, &l, contour, &ops).into_iter().map(|w| format!("{tag}, {what}: {w}")));
                }
            }
        }
        assert!(wrong.is_empty(), "the text names a bad way out:\n{}", wrong.join("\n"));
    }
}

/// With the outline picked too, Auto is sure. The text does not say it, because the outline is then
/// cut, but the guide does. An island that nobody picks stays.
#[test]
fn holes_with_their_outline_are_cut_right_on_auto() {
    for contour in [true, false] {
        for (dxf, deep) in [(plate(false), false), (mixed(false, false), true)] {
            let path = cut("turned-holes", &dxf, |_| (layers(&["cut", "holes"]), plain(contour, Side::Auto))).expect("the outline is cut too");
            if deep {
                assert!(nearest(&path, 3) > -0.02, "{contour}: the island that is not picked stays: {}", nearest(&path, 3));
            } else {
                all_right("with the outline", off(&path), &[0, 1, 2, 4]);
            }
        }
    }
}

/// Programs of the holes alone on Auto, made and saved with `camcraft-cli mcp` on the code of
/// b5c52ed210, before the rule. Never record them again. The first three are a plate and were right.
/// The laser one is a plate in a frame, because it refused the plate alone, and it cut the holes
/// outside. Each reads Stale with the text that a new generation gives, and so does the post.
#[test]
fn an_old_program_of_the_holes_alone_reads_stale_with_the_question() {
    let answers = [("contour", true, ONE_SIDE), ("chamfer", true, ONE_SIDE), ("plasma", true, "In Per-chain overrides, set the side of "), ("laser", false, "A Laser Profile has no Side")];
    for (name, right, answer) in answers {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/side_by_contour_b5c52ed_{name}.camproj"));
        let world = new_world();
        project::open(&world, &std::fs::read_to_string(file).expect("the recorded project")).expect("opens");
        let op = model::find_by_name(&world, "Cut").expect("op");
        let path = model::toolpath_of(&world, &op).expect("the old cache").path;
        let feeds = path.moves.iter().filter(|m| m.kind == MoveKind::Feed);
        let off = |m: &camcraft_app::cl::Move| ((m.to.x - 40.0).hypot(m.to.y - 60.0) - 8.0).min((m.to.x - 120.0).hypot(m.to.y - 60.0) - 9.0);
        let far = feeds.map(off).fold(f64::NEG_INFINITY, f64::max);
        assert_eq!(far < 0.0, right, "{name}: the old cache goes {far} outside of the holes");
        assert_eq!(operation::status_of(&world, &op), OpStatus::Stale, "{name}");
        let text = operation::stale_reason(&world, &op).expect("a reason");
        assert!(text.contains(HOLES_OR_PARTS) && text.contains(answer), "{name}: {text}");
        let again = GenerateOperation::new(&world, "Cut").err().expect("it asks").to_string();
        assert!(again.ends_with(&text), "{name}: the reason is the text of the cut:\n{text}\n{again}");
        let post = posting::post_setup_unwritten(&world).map(|_| ()).expect_err("never posts");
        assert!(post.contains("Cut: inputs moved since generation - regenerate before posting: ") && post.contains(&text), "{name}: {post}");
    }
}

#[test]
fn an_outline_that_is_drawn_twice_asks() {
    let [x, y, u, v] = PLATE;
    for d in [0.05, 0.5, -0.05, -0.5] {
        let again = with(&sides("again", [x - d, y - d, u + d, v + d], 0.0));
        for contour in [true, false] {
            // Also when each contour is picked: two outlines are one more than the part has.
            for picks in [&ALL[..], &["cut", "holes", "stays", "again"]] {
                let tag = format!("twice {d} {contour} {picks:?}");
                let text = why(cut("turned-twice", &again, |_| (layers(picks), plain(contour, Side::Auto))), &tag);
                // A 2D Chamfer can refuse two contours in one place before it reads the side.
                if text.contains("2D Chamfer needs nonconflicting") {
                    continue;
                }
                asks(&tag, &text, contour, &["two contours lie on each other", "layer 'cut'", "layer 'again'", THIN, "If the outline is drawn twice, take one of the two out of the drawing."]);
            }
        }
    }
    // 1 mm apart are two contours: a wall of 1 mm is a part.
    let ring = drawing(&(sides("cut", [0.0, 0.0, 60.0, 40.0], 0.0) + &sides("holes", [1.0, 1.0, 59.0, 39.0], 0.0)));
    cut("turned-wall", &ring, |_| (layers(&["cut", "holes"]), plain(true, Side::Auto))).expect("a thin wall is cut");
}

/// The whole drawing states no contour. Three deep, the outermost one can be a frame, so it asks, and
/// with the layers picked it is cut. A plate with holes, two deep, is cut as before.
#[test]
fn the_whole_drawing_asks_only_where_a_frame_can_be_the_outermost_contour() {
    for contour in [true, false] {
        let made = |dxf: &str, src: SrcRef| cut("turned-whole", dxf, |_| (src, plain(contour, Side::Auto)));
        for (frame, layer) in [(true, "frame"), (false, "cut")] {
            let text = why(made(&mixed(false, frame), SrcRef::Entity("plate".into())), "whole");
            asks("whole", &text, contour, &["takes the whole drawing", &format!("on layer '{layer}'"), "pick the layers or the chains"]);
        }
        all_right("two deep", off(&made(&plate(false), SrcRef::Entity("plate".into())).expect("a plate with holes")), &[0, 1, 2, 4]);
    }
}

/// A page rectangle of an SVG is a frame like each other.
#[test]
fn an_svg_with_a_page_rectangle_asks_and_without_it_is_cut() {
    let made = |page: &str| {
        let dir = tmp_dir("10159-svg");
        let file = dir.join("plate.svg");
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="80mm" viewBox="0 0 100 80">{page}<g id="cut"><rect x="10" y="10" width="80" height="60"/></g><g id="holes"><circle cx="50" cy="40" r="10"/></g></svg>"#
        );
        std::fs::write(&file, svg).expect("svg");
        let world = new_world();
        let mut history = History::default();
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
        run(&world, &mut history, AddTool::new(&world, TOOL, tool), "add tool");
        run(&world, &mut history, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 80.0, dz: 10.0 }, Location::default()), "set stock");
        run(&world, &mut history, ImportSvg::new(&world, None, &file, &DxfOptions::default()), "import svg");
        let _ = std::fs::remove_dir_all(&dir);
        // The plate and its hole, not the page.
        let (_, sketch) = sketch::find(&world, "plate").expect("plate");
        let part = sketch.data.chains().closed.iter().filter(|c| c.area < 7000.0);
        let picks = part.map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(c.id) }).collect();
        run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), stock_contour_params()), "op");
        history.execute(&world, GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string())?);
        let path = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath").path;
        let from = |m: &camcraft_app::cl::Move| (m.to.x - 50.0).hypot(m.to.y - 40.0);
        Ok::<_, String>(path.moves.iter().filter(|m| m.kind == MoveKind::Feed && from(m) < 20.0).map(from).fold(0.0, f64::max))
    };
    let text = made(r#"<rect x="0" y="0" width="100" height="80"/>"#).expect_err("the page is a frame");
    asks_the_side("page", &text, true, &[]);
    let radius = made("").expect("the plate and its hole");
    assert!(radius < 10.0, "the hole is cut inside: {radius}");
}

/// The rows of the page show no Auto side where the job asks.
#[test]
fn the_chain_rows_show_a_side_only_where_the_job_does_not_ask() {
    let made = |frame: bool| {
        let world = new_world();
        SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 }, Location::default()).expect("stock").apply(&world);
        ImportDxf::from_bytes(&world, None, "plate.dxf", mixed(false, frame).as_bytes(), &DxfOptions::default()).expect("dxf").apply(&world);
        operation::sketch_chain_infos_fresh(&world, &layers(&ALL)).iter().map(|i| i.auto_side).collect::<Vec<_>>()
    };
    assert!(made(true).iter().all(Option::is_none), "the page shows no side");
    assert!(made(false).iter().all(Option::is_some), "the page shows each side");
}
