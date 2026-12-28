//! Another tool on an operation (the owner's decision of 23 Dec): a typed
//! surface speed and the feed per tooth stay, the speed and the feeds are
//! calculated for the new diameter and flutes. A table: old tool, new tool,
//! what is typed, and the S, F and words that must come out on the open page. The
//! command gives the same, and no number above the one that stood there.
//!
//! Gate map: covers app::tool_change, app::commands (EditOperationLinks),
//! app::operation::face_step (the Face's stepover).
//! Provenance: our own tests; the numbers are Vc = pi D n and F = fz z n.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting, model};
use flecs_ecs::prelude::World;

/// A carbide end mill: diameter, flutes, its own S and F.
fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 20.0, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..base }
}

fn drill(d: f64, rpm: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, rpm, feed, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..base }
}

/// An operation `kind` with `old`, made as the app makes it, changed by
/// `typed`, then moved to `new` on its page or by the command. The operation after it, and
/// the words.
fn on_the_page(kind: &str, old: &Tool, new: &Tool, material: Option<WorkMaterial>, max_rpm: Option<f64>, typed: impl Fn(&mut Operation)) -> (Operation, Option<String>, World, History) {
    let (_, _, w, mut h) = change(kind, old, new, material, max_rpm, typed);
    h.undo(&w);
    let op = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
    let page = Operation { tool: "NEW".into(), ..op.clone() };
    let out = camcraft_app::tool_change::on_page(&w, &op, &Default::default(), &page);
    (Operation { params: out.params, spindle_rpm: out.spindle_rpm, origins: out.origins, ..page }, out.kept, w, h)
}

fn change(kind: &str, old: &Tool, new: &Tool, material: Option<WorkMaterial>, max_rpm: Option<f64>, typed: impl Fn(&mut Operation)) -> (Operation, Option<String>, World, History) {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, AddTool::new(&w, "OLD", old.clone()).expect("old"));
    h.execute(&w, AddTool::new(&w, "NEW", new.clone()).expect("new"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    if material.is_some() {
        h.execute(&w, SetStockMaterial::new(&w, material).expect("material"));
    }
    if let Some(max) = max_rpm {
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(max), ..Default::default() };
        h.execute(&w, LoadMachine::new(&w, "m.mch".into(), Some(m)).expect("machine"));
    }
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    seed_for_tool(&w, &mut p, old);
    h.execute(&w, CreateOperation::new(&w, "Op", "OLD", SrcRef::Stock, p).expect("op"));
    let entity = model::find_by_name(&w, "Op").expect("op");
    let mut op = model::operation_of(&w, &entity).expect("op");
    typed(&mut op);
    h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", op.params, op.spindle_rpm, false).expect("typed"));
    let cmd = EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("the tool change");
    let kept = cmd.kept().map(str::to_owned);
    h.execute(&w, cmd);
    (model::operation_of(&w, &entity).expect("op"), kept, w, h)
}

/// (S that posts, main feed, plunge feed).
fn numbers(w: &World, op: &Operation, new: &Tool) -> (f64, f64, f64) {
    let s = camcraft_app::posting::posted_rpm_in(w, op, new);
    match &op.params {
        OpParams::Drill { feed, plunge_feed, .. } | OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Face { feed, plunge_feed, .. } => (s, *feed, *plunge_feed),
        p => (s, cutting::feed_of(p).unwrap_or(f64::NAN), f64::NAN),
    }
}

fn set_feeds(op: &mut Operation, f: f64, plunge: Option<f64>) {
    if let OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } = &mut op.params {
        (*feed, *plunge_feed) = (f, plunge.unwrap_or(*plunge_feed));
    }
}

/// One row: the name, the kind, both tools, the typed S and (F, plunge), the
/// machine's maximum, and the S, F, plunge and words that come out.
struct Row {
    what: &'static str,
    kind: &'static str,
    old: Tool,
    new: Tool,
    speed: Option<f64>,
    feed: Option<(f64, Option<f64>)>,
    max: Option<f64>,
    out: (f64, f64, f64),
    says: Option<&'static str>,
}

#[test]
fn the_table_of_a_tool_change() {
    let d6 = mill(6.0, 2, 8000.0, 800.0);
    let row = |what, new: &Tool, speed, feed, max, out, says| Row { what, kind: "2D Pocket", old: mill(10.0, 4, 5000.0, 1000.0), new: new.clone(), speed, feed, max, out, says };
    let rows = [
        // Nothing typed: the new tool's own numbers, and nothing to say.
        row("nothing typed", &d6, None, None, None, (8000.0, 800.0, 200.0), None),
        // S3820 on 10 mm is Vc 120; F764 is 0.05 per tooth.
        row("speed and feed typed", &d6, Some(3820.0), Some((764.0, Some(191.0))), None, (3820.0, 382.0, 95.0), Some("S3820 kept, not raised to 6366 (Vc 120) · 0.050 mm/tooth kept: F382")),
        // Nobody typed the feed: the new tool's 800 / (8000 x 2) at the speed that stays.
        row("speed typed", &d6, Some(3820.0), None, None, (3820.0, 382.0, 95.0), Some("S3820 kept, not raised to 6366 (Vc 120) · 0.050 mm/tooth of NEW: F382")),
        // Twice the diameter and more per tooth: the small tool does not get it.
        Row { old: mill(10.0, 4, 5800.0, 3000.0), ..row("speed typed, a small tool", &mill(6.0, 4, 9500.0, 1800.0), Some(4000.0), None, None, (4000.0, 757.0, 189.0), Some("S4000 kept, not raised to 6666 (Vc 126) · 0.047 mm/tooth of NEW: F757")) },
        Row { old: mill(10.0, 4, 5800.0, 3000.0), ..row("speed typed, the plunge feed too", &mill(6.0, 4, 9500.0, 1800.0), Some(4000.0), Some((3000.0, Some(400.0))), None, (4000.0, 757.0, 400.0), Some("S4000 kept, not raised to 6666 (Vc 126) · 0.047 mm/tooth of NEW: F757")) },
        // The tool's own S8000; the typed F600 at S5000 is 0.03; the plunge is the new tool's.
        row("feed typed", &d6, None, Some((600.0, None)), None, (8000.0, 480.0, 200.0), Some("0.030 mm/tooth kept: F480")),
        // The machine is faster than the typed speed: it holds nothing.
        row("over the spindle", &d6, Some(3820.0), Some((764.0, Some(191.0))), Some(5000.0), (3820.0, 382.0, 95.0), Some("S3820 kept, not raised to 6366 (Vc 120) · 0.050 mm/tooth kept: F382")),
        // The same diameter: the speed stays without a word, the flutes count.
        row("more flutes", &mill(10.0, 6, 5000.0, 1500.0), Some(3820.0), Some((764.0, Some(191.0))), None, (3820.0, 764.0, 191.0), Some("F764 kept, not raised to F1146 (0.050 mm/tooth)")),
        row("the same size", &mill(10.0, 4, 4000.0, 900.0), Some(3820.0), Some((764.0, Some(191.0))), None, (3820.0, 764.0, 191.0), None),
        // A tool that states no flutes: per revolution.
        row("no flutes stated", &Tool { flutes: None, ..d6.clone() }, None, Some((600.0, None)), None, (8000.0, 600.0, 200.0), Some("F600 kept, not raised to F960 (0.120 mm/rev)")),
        // Drills: per revolution, and the feed that posts is the plunge feed.
        Row { what: "drill", kind: "Drill", old: drill(6.0, 3000.0, 450.0), new: drill(10.0, 2000.0, 400.0), speed: Some(2650.0), feed: Some((318.0, Some(318.0))), max: None, out: (1590.0, 190.0, 190.0), says: Some("Vc 50 kept: 1590 rpm · 0.120 mm/rev kept: F190") },
        Row { what: "drill, nothing typed", kind: "Drill", old: drill(6.0, 3000.0, 450.0), new: drill(10.0, 2000.0, 400.0), speed: None, feed: None, max: None, out: (2000.0, 400.0, 400.0), says: None },
    ];
    for r in rows {
        let typed = |op: &mut Operation| {
            op.spindle_rpm = r.speed;
            if let Some((f, plunge)) = r.feed {
                set_feeds(op, f, plunge);
            }
        };
        let (op, kept, w, _) = on_the_page(r.kind, &r.old, &r.new, None, r.max, typed);
        let got = numbers(&w, &op, &r.new);
        eprintln!("{}: {got:?} {kept:?}", r.what);
        assert_eq!(got, r.out, "{}", r.what);
        let kept = kept.as_deref().map(|k| k.split(" \u{b7} ").filter(|w| !w.starts_with("the tool gives")).collect::<Vec<_>>().join(" \u{b7} "));
        assert_eq!(kept.as_deref().filter(|k| !k.is_empty()), r.says, "{}", r.what);
        assert_eq!(op.spindle_rpm.is_some(), r.speed.is_some(), "{}: a speed is stated only when one was typed", r.what);
        // The command: the lower of these numbers and of those that stood there, at a speed
        // that is no higher.
        let (op, words, w, mut h) = change(r.kind, &r.old, &r.new, None, r.max, typed);
        let by_command = numbers(&w, &op, &r.new);
        h.undo(&w);
        let back = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let stood = numbers(&w, &back, &r.old);
        assert_eq!(by_command.0, got.0.min(stood.0), "{}, the command", r.what);
        assert!(by_command.1 <= got.1.min(stood.1) && by_command.2 <= got.2.min(stood.2), "{}, the command: {by_command:?}, the page {got:?}, before {stood:?}", r.what);
        if by_command.0 == got.0 {
            assert_eq!((by_command.1, by_command.2), (got.1.min(stood.1), got.2.min(stood.2)), "{}, the command", r.what);
        } else {
            assert!(words.is_some_and(|w| w.contains(&format!("the tool gives {:.0} rpm", got.0))), "{}", r.what);
        }
        assert_eq!((back.tool.as_str(), back.spindle_rpm), ("OLD", r.speed), "{}: one undo step", r.what);
    }
}

/// The chip law of #8151: a typed 0.11 mm per tooth of a 16 mm cutter is too much for
/// one of 3 mm in steel, which takes its own; then nothing is over the table.
#[test]
fn a_feed_per_tooth_that_the_new_tool_cannot_take_gives_way_to_its_own() {
    let steel = Some(WorkMaterial::MildSteel);
    let row = CuttingRow::plain(steel, 12000.0, 240.0);
    let small = Tool { cutting: vec![row], ..mill(3.0, 2, 12000.0, 600.0) };
    let (op, kept, w, _) = change("2D Pocket", &mill(16.0, 4, 2400.0, 800.0), &small, steel, None, |op| {
        op.spindle_rpm = Some(2000.0);
        set_feeds(op, 880.0, Some(220.0));
    });
    // S2000 does not go up to the Vc 101 of 16 mm; the tool's own 0.010 mm per tooth is F40.
    let got = numbers(&w, &op, &small);
    assert_eq!((got.0, got.1), (2000.0, 40.0), "{kept:?}");
    assert_eq!(kept.as_deref(), Some("S2000 kept, not raised to 10666 (Vc 101) · 0.110 mm/tooth is too much for NEW: 0.010 mm/tooth taken, F40 · the tool gives 12000 rpm, feed 240, plunge feed 60 mm/min (type it or use the suggestion)"));
    assert!(got.2 <= got.1, "the plunge feed gives way too: {}", got.2);
    assert_eq!(camcraft_app::chip_pair::problem(&w, "Op", &op, &small, got.0), None);
}

/// A typed stepover of a Face is a share of the cutter and keeps it. One that
/// nobody typed is the start value of the kind, the same with each cutter.
#[test]
fn the_stepover_of_a_face_keeps_its_share_of_the_diameter() {
    for (typed, want) in [(None, 3.0), (Some(4.0), 20.0)] {
        let edit = |op: &mut Operation| {
            if let (OpParams::Face { stepover, .. }, Some(v)) = (&mut op.params, typed) {
                *stepover = v;
            }
        };
        let (old, new) = (mill(10.0, 4, 5000.0, 1000.0), mill(50.0, 5, 1200.0, 900.0));
        for op in [on_the_page("Face", &old, &new, None, None, edit).0, change("Face", &old, &new, None, None, edit).0] {
            let OpParams::Face { stepover, .. } = op.params else { panic!("a Face") };
            assert_eq!(stepover, want, "{typed:?}");
        }
    }
}

/// Each stated feed is judged by itself: the typed plunge feed is over the
/// table of the small tool, the typed feed is not, so only the plunge gives way.
#[test]
fn a_typed_feed_does_not_give_way_for_the_plunge_feed() {
    let steel = Some(WorkMaterial::MildSteel);
    let small = Tool { cutting: vec![CuttingRow::plain(steel, 12000.0, 240.0)], ..mill(3.0, 2, 12000.0, 600.0) };
    let (op, kept, w, _) = on_the_page("2D Pocket", &mill(16.0, 4, 2400.0, 800.0), &small, steel, None, |op| set_feeds(op, 96.0, Some(960.0)));
    // 96 / (2400 x 4) is 0.010; at S12000 with two flutes F240, over the typed 96.
    let (_, feed, plunge) = numbers(&w, &op, &small);
    assert_eq!(feed, 96.0, "{kept:?}");
    assert!(plunge < 960.0, "the plunge gives way: {plunge}");
    assert_eq!(kept, Some(format!("F96 kept, not raised to F240 (0.010 mm/tooth) · plunge feed too much for NEW: F{plunge:.0} taken")));
}

/// The other cutting feeds that the operation states go with the feed; an
/// "Auto" entry feed stays Auto. An inch document reads SFM and inches.
#[test]
fn the_finish_and_the_ramp_feed_go_the_same_way_and_inches_read_as_inches() {
    let (old, new) = (mill(10.0, 4, 5000.0, 1000.0), mill(5.0, 2, 8000.0, 800.0));
    let (op, ..) = change("2D Contour", &old, &new, None, None, |op| {
        op.spindle_rpm = Some(4000.0);
        if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
            (*feed, *finish_feed) = (800.0, Some(400.0));
        }
        let links = op.params.links_mut().expect("links");
        (links.approach.ramp_feed, links.approach.plunge_feed) = (200.0, 0.0);
    });
    // The same speed on half the flutes: half of each feed.
    let OpParams::Contour { feed, finish_feed, .. } = &op.params else { panic!("a contour") };
    assert_eq!((op.spindle_rpm, *feed, *finish_feed), (Some(4000.0), 400.0, Some(200.0)));
    let mut p = op.params.clone();
    let links = p.links_mut().expect("links");
    assert_eq!((links.approach.ramp_feed, links.approach.plunge_feed), (100.0, 0.0));

    let (op, _, w, _) = change("2D Pocket", &old, &old, None, None, |op| {
        op.spindle_rpm = Some(3820.0);
        set_feeds(op, 764.0, Some(191.0));
    });
    camcraft_app::units::set(&w, camcraft_app::units::Unit::Inches);
    let changed = camcraft_app::tool_change::on_tool_change(&w, &op, Some(&old), "NEW", &mill(6.0, 2, 8000.0, 800.0));
    let words = changed.kept.expect("words");
    assert!(words.starts_with("S3820 kept, not raised to 6366 (394 SFM)") && words.contains("0.00197 in/tooth kept: F15.04"), "{words}");
}

/// What stays and what follows, for the four ways that a speed and a feed can
/// be typed, with another tool and with another material. The table of the
/// decision records #8143 and #8151.
#[test]
fn what_was_typed_stays_and_the_rest_follows() {
    let steel = Some(WorkMaterial::MildSteel);
    let large = Tool { cutting: vec![CuttingRow::plain(steel, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) };
    let small = mill(6.0, 4, 9500.0, 1800.0);
    // The typed S and F; then (S, F) with the small tool, and in steel.
    let rows = [
        (None, None, (9500.0, 1800.0), (1500.0, 120.0)),
        // F120 of the steel row at S1500 is F320 at S4000, under the F2068 that stood there.
        (Some(4000.0), None, (4000.0, 757.0), (4000.0, 320.0)),
        (None, Some(2900.0), (9500.0, 2900.0), (1500.0, 750.0)),
        (Some(4000.0), Some(2900.0), (4000.0, 2900.0), (4000.0, 2900.0)),
    ];
    for (speed, feed, with_tool, in_steel) in rows {
        let typed = |op: &mut Operation| {
            op.spindle_rpm = speed;
            if let Some(f) = feed {
                set_feeds(op, f, None);
            }
        };
        let (op, _, w, _) = on_the_page("2D Pocket", &large, &small, None, None, typed);
        let (s, f, _) = numbers(&w, &op, &small);
        assert_eq!((s, f), with_tool, "S {speed:?} F {feed:?}, the small tool");
        // The first tool, and then the material.
        let (_, _, w, mut h) = change("2D Pocket", &large, &small, None, None, typed);
        h.undo(&w);
        h.execute(&w, SetStockMaterial::new(&w, steel).expect("steel"));
        let op = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let (s, f, _) = numbers(&w, &op, &large);
        assert_eq!((s, f), in_steel, "S {speed:?} F {feed:?}, steel");
    }
}

/// The limit on the owner's rule: a typed feed goes down with a larger, slower
/// tool, and never goes up by itself. Several tools after each other: each step
/// counts from what was typed, so it does not shrink from step to step.
#[test]
fn a_typed_feed_never_goes_up_by_itself() {
    let tools = [(10.0, 5800.0, 3000.0), (16.0, 3000.0, 1500.0), (6.0, 9500.0, 1800.0), (3.0, 12000.0, 900.0)];
    let tool = |d: f64| tools.iter().find(|t| t.0 == d).map(|(d, s, f)| mill(*d, 4, *s, *f)).expect("a tool of the table");
    let run = |speed: Option<f64>, typed: f64, plunge: f64, way: &[f64], inches: bool| {
        let (w, mut h) = (new_world(), History::default());
        for (d, ..) in tools {
            h.execute(&w, AddTool::new(&w, &format!("D{d}"), tool(d)).expect("tool"));
        }
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if inches {
            camcraft_app::units::set(&w, camcraft_app::units::Unit::Inches);
        }
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
        seed_for_tool(&w, &mut p, &tool(way[0]));
        h.execute(&w, CreateOperation::new(&w, "Op", &format!("D{}", way[0]), SrcRef::Stock, p).expect("op"));
        let op = || model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let mut first = op();
        set_feeds(&mut first, typed, Some(plunge));
        h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", first.params, speed, false).expect("typed"));
        let mut kept = None;
        for d in &way[1..] {
            let cmd = EditOperationLinks::new(&w, "Op", Some(&format!("D{d}")), None).expect("the tool change");
            kept = cmd.kept().map(str::to_owned);
            h.execute(&w, cmd);
        }
        (numbers(&w, &op(), &tool(way[way.len() - 1])), kept.unwrap_or_default())
    };
    // The smaller, faster tool: both typed feeds stay, and the speed.
    let (got, words) = run(None, 2900.0, 700.0, &[10.0, 6.0], false);
    assert_eq!(got, (5800.0, 2900.0, 700.0), "{words}");
    assert_eq!(words, "the tool gives 9500 rpm (type it or use the suggestion)");
    // The larger, slower one: down, with the feed per tooth.
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 16.0], false).0, (3000.0, 1500.0, 362.0));
    assert_eq!(run(None, 500.0, 100.0, &[10.0, 6.0], false).0, (5800.0, 500.0, 100.0));
    assert_eq!(run(None, 500.0, 100.0, &[10.0, 6.0, 10.0], false).0, (5800.0, 500.0, 100.0));
    // F1500 on the 16 mm tool between them stays, at its S3000.
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 16.0, 6.0], false).0, (3000.0, 1500.0, 362.0));
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 16.0, 6.0, 16.0, 6.0, 16.0], false).0, (3000.0, 1500.0, 362.0));
    // A faster tool between them takes nothing.
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 6.0, 10.0], false).0, (5800.0, 2900.0, 700.0));
    // An inch document has the same numbers, in its own words.
    let (got, words) = run(None, 2900.0, 700.0, &[10.0, 16.0], true);
    assert_eq!(got, (3000.0, 1500.0, 362.0));
    assert!(words.contains("in/tooth kept: F59.06"), "{words}");
    // No way back to the first tool ends over what was typed.
    let ways: [&[f64]; 6] = [&[10.0, 16.0, 6.0, 10.0], &[10.0, 6.0, 16.0, 10.0], &[10.0, 3.0, 10.0], &[16.0, 3.0, 6.0, 16.0], &[6.0, 10.0, 16.0, 3.0, 6.0], &[3.0, 16.0, 3.0]];
    for way in ways {
        for speed in [None, Some(4000.0)] {
            for (feed, plunge) in [(300.0, 60.0), (1700.0, 500.0), (2900.0, 700.0), (4800.0, 3000.0)] {
                let ((s, f, p), _) = run(speed, feed, plunge, way, false);
                assert!(f <= feed && p <= plunge, "{way:?} S{speed:?}: S{s} F{f}");
                assert!(speed.is_none_or(|typed| s <= typed), "{way:?} S{speed:?}: S{s}");
            }
        }
    }
}

/// What was typed is remembered until the user types again: another number for
/// that feed, or another speed. The next tool then counts from that.
#[test]
fn what_was_typed_before_ends_with_the_next_typed_number() {
    let (small, large) = (mill(10.0, 2, 3000.0, 600.0), mill(20.0, 2, 1500.0, 400.0));
    let retyped = |edit: fn(&mut Operation)| {
        let (op, _, w, mut h) = change("2D Contour", &small, &large, None, None, |op| {
            if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
                (*feed, *finish_feed) = (500.0, Some(300.0));
            }
        });
        let mut next = op.clone();
        edit(&mut next);
        h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", next.params, next.spindle_rpm, false).expect("typed again"));
        h.execute(&w, EditOperationLinks::new(&w, "Op", Some("OLD"), None).expect("back"));
        let op = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let OpParams::Contour { feed, finish_feed, .. } = op.params else { panic!("a contour") };
        (op.spindle_rpm, feed, finish_feed)
    };
    assert_eq!(retyped(|_| {}), (Some(1500.0), 250.0, Some(150.0)), "F250 and F150 on the large tool, and back");
    // Typed on the large tool: they do not go up on the faster one.
    let feeds = |op: &mut Operation| {
        if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
            (*feed, *finish_feed) = (100.0, Some(80.0));
        }
    };
    assert_eq!(retyped(feeds), (Some(1500.0), 100.0, Some(80.0)));
    // Half the speed takes half of each feed, and the smaller tool raises none.
    assert_eq!(retyped(|op| op.spindle_rpm = Some(750.0)), (Some(750.0), 125.0, Some(75.0)));
}
