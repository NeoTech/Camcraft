//! Outside of the open page no number of an existing operation goes up by itself, whoever
//! gave it: up only by a number that the call states, by a suggestion or by Undo. No mark
//! of the file changes that. What a tool states is held to the machine of each setup that
//! uses it, and the maximum chip load is judged by the feed that runs.
//!
//! Gate map: covers app::operation (landing, numbers, origins_file, chip_limit, feed_hold),
//! app::commands (follow, ChangeTool, SetStockMaterial, SetOperationSetup, PasteOperation,
//! ApplyCutRecipe), app::chip_pair, app::post_preview, app::mcp (edit_tool).
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{ActivateSetup, AddTool, ApplyCutRecipe, ApplyCuttingData, ChangeTool, CreateOperation, CreateSetup, EditOperationLinks, EditOperationParams, History, LoadMachine, PasteOperation, SetOperationSetup, SetSetupMachine, SetStock, SetStockMaterial, remember};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::drilling::CycleChoice;
use camcraft_app::machine::Machine;
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..shipped("EM-1000-4FL") }
}

fn row(material: Option<WorkMaterial>, rpm: f64, feed: f64) -> CuttingRow {
    CuttingRow::plain(material, rpm, feed)
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    /// Two setups, S1 active, each with a block.
    fn new(tools: &[(&str, Tool)]) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        for (n, t) in tools {
            d.h.execute(&d.w, AddTool::new(&d.w, n, t.clone()).expect("tool"));
        }
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
        d.stock();
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, Some("Setup1")).expect("setup"));
        d.on("Setup2");
        d.stock();
        d.on("Setup1");
        d
    }

    fn on(&mut self, setup: &str) {
        self.h.execute(&self.w, ActivateSetup::new(&self.w, Some(setup)).expect("active"));
    }

    fn stock(&mut self) {
        self.h.execute(&self.w, SetStock::new(&self.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    }

    fn add(&mut self, kind: &str, tool: &str) {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool(tool));
        self.h.execute(&self.w, CreateOperation::new(&self.w, "Op", tool, SrcRef::Stock, p).expect("operation"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }

    fn edit(&mut self, name: &str, edit: impl FnOnce(&mut Tool)) {
        let mut t = self.tool(name);
        edit(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, name, t).expect("tool edit"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn named(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    /// The speed that posts, the feed and the plunge feed.
    fn runs(&self, name: &str) -> (f64, f64, f64) {
        let op = self.named(name);
        let (OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. }) = op.params else { panic!("no feeds: {:?}", op.params) };
        (posting::posted_rpm_in(&self.w, &op, &self.tool(&op.tool)), feed, plunge_feed)
    }

    fn reopened(&self, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Self {
        let mut file: Value = serde_json::from_str(&project::save_text(&self.w).expect("save")).expect("json");
        let op = file["entities"].as_array_mut().expect("entities").iter_mut().find_map(|e| e.get_mut("operation").and_then(Value::as_object_mut)).expect("operation");
        edit(op);
        let w = new_world();
        project::open(&w, &file.to_string()).expect("open");
        Self { w, h: History::default() }
    }
}

fn slow(rpm: f64) -> Machine {
    Machine { model: format!("M{rpm}"), kind: Some("mill".into()), spindle_max: Some(rpm), ..Default::default() }
}

/// The tool gives more after each of these changes: a higher feed, a row that states more,
/// another material, a row that goes, another tool, another setup and a copy. The operation
/// keeps its speed and its feeds, and one that nobody typed does not follow up either.
#[test]
fn no_change_beside_an_operation_raises_a_number() {
    let slow_steel = Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) };
    let start = || {
        let mut d = Doc::new(&[("T", slow_steel.clone()), ("U", mill(10.0, 4, 9000.0, 6000.0))]);
        d.material(STEEL);
        d.add("2D Pocket", "T");
        assert_eq!((d.runs("Op"), d.named("Op").origins.of(Number::Feed)), ((1500.0, 120.0, 30.0), Origin::Given));
        d
    };
    let mut d = start();
    d.edit("T", |t| t.cutting[0].feed = 400.0);
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0), "a higher feed of the row");
    d.edit("T", |t| t.cutting[0] = row(STEEL, 3000.0, 800.0));
    assert_eq!(d.runs("Op"), (3000.0, 120.0, 30.0), "the speed of the row is stated in the edit, and nothing else rises");
    let mut d = start();
    d.material(None);
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0), "another material");
    d.h.undo(&d.w);
    assert_eq!((d.runs("Op"), d.named("Op").spindle_rpm), ((1500.0, 120.0, 30.0), None));
    d.edit("T", |t| t.cutting.clear());
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0), "the row goes");
    let mut d = start();
    d.h.execute(&d.w, EditOperationLinks::new(&d.w, "Op", Some("U"), None).expect("tool"));
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0), "another tool");
    let mut d = start();
    let copy = remember(&d.w, &d.named("Op"));
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op", Some("Setup2")).expect("move"));
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0), "a setup without a material");
    d.on("Setup2");
    d.h.execute(&d.w, PasteOperation::new(&d.w, "Copy", copy, Vec::new()).expect("paste"));
    assert_eq!(d.runs("Copy"), (1500.0, 120.0, 30.0), "a copy there");
    // Down it goes at once, and one step at a time.
    let mut d = start();
    d.edit("T", |t| t.cutting[0] = row(STEEL, 750.0, 60.0));
    assert_eq!(d.runs("Op"), (750.0, 60.0, 15.0));
    d.edit("T", |t| t.cutting[0] = row(STEEL, 1500.0, 120.0));
    assert_eq!(d.runs("Op"), (1500.0, 60.0, 15.0), "the feeds do not come back by themselves");
}

/// The speed of a tool that stands as the operation's own, because the tool gives a higher one
/// now, ends where the tool is slower again, and with a suggestion: then the operation runs its
/// tool.
#[test]
fn a_speed_that_stands_for_a_tool_ends_with_a_slower_tool_and_with_a_suggestion() {
    let start = || {
        let mut d = Doc::new(&[("T", Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) })]);
        d.material(STEEL);
        d.add("2D Pocket", "T");
        d.material(None);
        assert_eq!((d.named("Op").spindle_rpm, d.runs("Op")), (Some(1500.0), (1500.0, 120.0, 30.0)));
        d
    };
    let mut d = start();
    d.edit("T", |t| (t.rpm, t.feed) = (1000.0, 40.0));
    assert_eq!((d.named("Op").spindle_rpm, d.runs("Op")), (None, (1000.0, 40.0, 10.0)), "the tool is slower");
    // The file knows whose speed it is.
    let mut d = start().reopened(|_| {});
    d.edit("T", |t| (t.rpm, t.feed) = (1000.0, 40.0));
    assert_eq!(d.named("Op").spindle_rpm, None);
    let mut d = start();
    d.material(Some(WorkMaterial::Aluminium6061));
    let suggest = ApplyCuttingData::new(&d.w, "Op").expect("suggestion");
    let s = suggest.suggestion().clone();
    d.h.execute(&d.w, suggest);
    assert_eq!((d.named("Op").spindle_rpm, d.runs("Op").0, d.runs("Op").1), (None, s.rpm, s.feed), "the row of the tool has it, and the operation runs it");
    assert!(ApplyCuttingData::new(&d.w, "Op").is_err(), "it runs the suggestion already");
}

/// A speed that a patch states raises no feed with it.
#[test]
fn a_stated_speed_takes_the_feeds_down_and_never_up() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "spindle_rpm": 8000.0 }));
    assert_eq!(d.runs("Op"), (8000.0, 1200.0, 300.0));
    d.patch(json!({ "spindle_rpm": 2000.0 }));
    assert_eq!(d.runs("Op"), (2000.0, 600.0, 150.0));
    d.patch(json!({ "spindle_rpm": 4000.0, "feed": 1000.0 }));
    assert_eq!(d.runs("Op"), (4000.0, 1000.0, 150.0), "what the patch states, and nothing else");
    d.patch(json!({ "spindle_rpm": null }));
    assert_eq!(d.runs("Op"), (4000.0, 1000.0, 150.0));
}

/// A stored `Unknown` row, and an edit of the running pair to S8000 F100 on two machines:
/// the pair is held for the setup that runs it, and no feed comes from the row of before.
#[test]
fn a_stated_pair_is_held_to_the_machine_of_each_setup() {
    let t = Tool { cutting: vec![row(None, 4000.0, 1600.0)], ..mill(10.0, 4, 4500.0, 1700.0) };
    let mut d = Doc::new(&[("T", t)]);
    for (setup, rpm) in [("Setup1", 6000.0), ("Setup2", 10_000.0)] {
        d.h.execute(&d.w, SetSetupMachine::new(&d.w, setup, Some((format!("{rpm}.mch"), Some(slow(rpm))))).expect("machine"));
    }
    d.add("2D Pocket", "T");
    d.on("Setup2");
    assert_eq!(d.runs("Op").0, 4000.0);
    d.edit("T", |t| (t.rpm, t.feed) = (8000.0, 100.0));
    let (rpm, feed, _) = d.runs("Op");
    assert!(rpm <= 6000.0 && feed <= 100.0, "S{rpm} F{feed}");
    let r = camcraft_app::cutting_rows::row_in(&d.tool("T"), None).expect("row");
    assert_eq!((r.rpm, r.feed), (6000.0, 75.0), "0.003 mm for each tooth, as stated");
}

/// The pair S6004 F1200 is held to S6000 as a pair, also where F1200 is what the feed of
/// before gives at that speed.
#[test]
fn a_held_pair_counts_from_what_was_stated() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 800.0))]);
    d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(slow(6000.0))).expect("machine"));
    d.edit("T", |t| (t.rpm, t.feed) = (6004.0, 1200.0));
    assert_eq!((d.tool("T").rpm, d.tool("T").feed), (6000.0, 1199.0));
}

/// A mark of the file raises nothing: `tool` beside a number that somebody changed, both
/// words, none, and those of an earlier build.
#[test]
fn no_mark_of_a_file_raises_a_number() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    let old = json!({ "typed": 4000.0, "per": 1.0, "top": 9000.0 });
    for origins in [json!({ "tool": ["feed"] }), json!({ "tool": ["feed"], "typed": ["feed"] }), json!({}), json!({ "tool": ["feed", "speed"], "gave": { "feed": 300.0 }, "intent": { "speed": old, "feed": old } })] {
        let mut e = d.reopened(|op| {
            op["params"]["pocket"]["feed"] = json!(300.0);
            op.insert("origins".into(), origins.clone());
        });
        assert_eq!(e.runs("Op"), (4000.0, 300.0, 300.0), "{origins}");
        e.material(STEEL);
        e.edit("T", |t| t.feed = 2000.0);
        e.edit("T", |t| t.diameter = 5.0);
        assert_eq!(e.runs("Op").1, 300.0, "{origins}");
    }
}

/// A maximum chip load that cannot be judged gives no more than the start values, and only
/// a lathe tool is exempt, by its kind.
#[test]
fn a_maximum_that_cannot_be_judged_gives_no_higher_feed() {
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), flutes: None, ..mill(10.0, 4, 1000.0, 3000.0) })]);
    d.add("2D Pocket", "T");
    let (_, feed, plunge) = d.runs("Op");
    assert!(feed <= 1200.0 && plunge <= 300.0, "F{feed}, plunge F{plunge}");
    let data = camcraft_app::tools::TurningData { vc: 200.0, feed_per_rev: 0.1, max_rpm: None };
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), turning: Some(data), ..mill(10.0, 4, 10_000.0, 4000.0) })]);
    d.add("2D Pocket", "T");
    assert_eq!(d.runs("Op").1, 1600.0, "0.040 mm for each of four teeth");
    d.patch(json!({ "feed": 4000.0 }));
    assert_eq!(chip_pair::problems(&d.w).len(), 1, "2.5 times the maximum");
}

/// A tap runs its pitch at each turn, also where the cycle is Auto: no feed that the
/// operation states is judged in its place.
#[test]
fn a_tap_is_judged_by_the_feed_that_it_runs() {
    let tap = |most: f64| Tool { pitch: 1.0, flutes: Some(4), rpm: 600.0, max_chip_load: Some(most), cutting: Vec::new(), ..shipped("TAP-M6") };
    for cycle in [CycleChoice::Auto, CycleChoice::Tap] {
        for (most, stated, over) in [(0.25, 1800.0, false), (0.10, 200.0, true)] {
            let mut d = Doc::new(&[("T", tap(most))]);
            let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("kind"));
            if let OpParams::Drill { cycle: c, feed, plunge_feed, .. } = &mut p {
                (*c, *feed, *plunge_feed) = (cycle, stated, stated);
            }
            d.h.execute(&d.w, CreateOperation::new(&d.w, "Op", "T", SrcRef::Stock, p).expect("tap"));
            let found = chip_pair::of_entity(&d.w, &model::find_by_name(&d.w, "Op").expect("op")).map(|f| (f.factor * 100.0).round() / 100.0);
            assert_eq!(found, over.then_some(2.5), "{cycle:?}, maximum {most}, stated F{stated}");
        }
    }
}

/// Each number of a recipe was saved by somebody: it is typed, also where the tool gives the
/// same.
#[test]
fn the_numbers_of_a_recipe_are_typed() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    let recipe = CutRecipe::capture(&d.w, "Op", "R").expect("recipe");
    d.h.execute(&d.w, ApplyCutRecipe::new(&d.w, &recipe, "Made", SrcRef::Stock).expect("made"));
    let made = d.named("Made").origins;
    assert_eq!((made.of(Number::Feed), made.of(Number::Plunge), made.of(Number::Stepover)), (Origin::Typed, Origin::Typed, Origin::Typed));
}

struct Client(camcraft_app::mcp::Server, i64);

impl Client {
    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        self.1 += 1;
        let reply = self.0.handle(&json!({ "jsonrpc": "2.0", "id": self.1, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("a response");
        if reply["result"]["isError"] == json!(true) { Err(reply["result"].to_string()) } else { Ok(reply["result"]["structuredContent"].clone()) }
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        self.call(name, args).unwrap_or_else(|why| panic!("{name}: {why}"))
    }
}

/// An agent hears which operations stay under what the tool gives, gets no feed under
/// 1 mm/min from a speed alone, and reads the warnings of the post in its preview.
#[test]
fn an_agent_gets_the_words_and_the_warnings() {
    let mut c = Client(camcraft_app::mcp::Server::new(), 0);
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 10_000.0, "feed": 1600.0, "max_chip_load": 0.04 } }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    let heights = json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -5.0 }, "feed": 2400.0 });
    c.ok("add_operation", json!({ "kind": "2D Pocket", "name": "Op", "tool": "EM-1000-4FL", "params": heights }));
    c.ok("generate", json!({ "name": "Op" }));
    let post = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/posts/fanuc.cps");
    let preview = c.ok("preview_post", json!({ "path": post }));
    assert!(preview["warnings"].to_string().contains("x1.50"), "{}", preview["warnings"]);
    let more = c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "feed": 3000.0, "max_chip_load": 0.1 } }));
    assert!(more["kept"].to_string().contains("Op: the tool gives feed 3000"), "{more}");
    c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 60_000.0, "feed": 5.0 } }));
    let why = c.call("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 3000.0 } })).expect_err("F0.25");
    assert!(why.contains("no feed under 1 mm/min"), "{why}");
}
