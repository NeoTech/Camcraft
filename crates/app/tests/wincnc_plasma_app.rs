//! #9537: a plasma document on the ShopSabre SideKick 10 through the app's
//! post gate. The machine file selects the WinCNC post; no program is
//! written until the user confirms the torch settings of the table; then
//! the file is posted with CR LF. One file for each operation gets the
//! extension `tap`.
//! Provenance: our own fixture (the plate of `post_serves_plasma.rs`) over
//! our own commands; no vendor material.
//!
//! Gate map (#9537): covers app::posting (PLASMA_POSTS, post_setup),
//! app::posting_files, app::posting_offer, app::posting_per_op, the
//! wincnc-plasma.cps script, the shopsabre-sidekick-10.mch file.
//! Lane shape (M4.4): seconds.

use std::collections::BTreeMap;
use std::path::PathBuf;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetPostScriptOptions,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams, PlasmaComp, PlasmaOp, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::PostRef;
use camcraft_app::tools::torch_tool;
use camcraft_app::{posting, world::new_world};
use flecs_ecs::prelude::World;

const POST: &str = "WinCNC Plasma";

/// A 40 x 40 x 5 plate with a 10 x 10 hole, cut on the SideKick 10.
fn plate(feed: Option<f64>) -> (World, History) {
    let ring = |h: f64, z: f64| [Point3::new(-h, -h, z), Point3::new(h, -h, z), Point3::new(h, h, z), Point3::new(-h, h, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut f = Vec::new();
    for (z, up) in [(5.0, true), (0.0, false)] {
        let (o, i) = (ring(20.0, z), ring(5.0, z));
        for k in 0..4 {
            let (o0, o1, i0, i1) = (o[k], o[(k + 1) % 4], i[k], i[(k + 1) % 4]);
            f.extend(if up { quad(o0, o1, i1, i0) } else { quad(o0, i0, i1, o1) });
        }
    }
    for (r, out) in [(20.0, true), (5.0, false)] {
        let (lo, hi) = (ring(r, 0.0), ring(r, 5.0));
        for k in 0..4 {
            let (a, b, c, d) = (lo[k], lo[(k + 1) % 4], hi[(k + 1) % 4], hi[k]);
            f.extend(if out { quad(a, b, c, d) } else { quad(a, d, c, b) });
        }
    }
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "ShopSabre SideKick 10").expect("mounts"));
    h.execute(&world, AddTool::new(&world, "PT-KERF-150", torch_tool(1.5)).expect("torch"));
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    let op = PlasmaOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    };
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "Plasma1", "PT-KERF-150", src, OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Plasma1").expect("generates"));
    if posting::post_of(&world) != PostRef::Named(POST.into()) {
        // The mount offers the machine's own post; the user takes it.
        let offer = posting::post_offer(&world).expect("the SideKick 10 file names its post");
        assert_eq!(offer.post, PostRef::Named(POST.into()));
        h.execute(&world, SelectPost::new(&world, offer.post).expect("select"));
    }
    (world, h)
}

/// The confirmed settings of an invented table.
fn confirm(world: &World, h: &mut History) {
    let set = [
        ("torchOnCommand", "M71"),
        ("torchOffCommand", "M72"),
        ("touchOffBy", "program"),
        ("touchOffCommand", "M73"),
        ("heightControl", "control"),
        ("torchRaise", "control"),
        ("pierceDelay", "control"),
        ("metricHeights", "confirmed"),
    ];
    let values: BTreeMap<String, OptionValue> = set.iter().map(|(k, v)| ((*k).to_owned(), OptionValue::Str((*v).to_owned()))).collect();
    h.execute(world, SetPostScriptOptions::for_post(world, &PostRef::Named(POST.into()), values).expect("the options are declared"));
}

fn scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft_9537_{tag}_{}", std::process::id()))
}

#[test]
fn the_sidekick_10_posts_only_after_the_torch_settings_are_confirmed() {
    let (world, mut h) = plate(Some(2500.0));
    let file = scratch("one").with_extension("tap");
    let _ = std::fs::remove_file(&file);
    let why = posting::post_setup(&world, &file).expect_err("no torch setting is confirmed");
    for w in ["torchOnCommand", "torchOffCommand", "touchOffBy", "heightControl", "torchRaise", "pierceDelay", "CNC.MAC"] {
        assert!(why.contains(w), "{w:?} missing: {why}");
    }
    assert!(!file.exists(), "nothing written");

    confirm(&world, &mut h);
    let posted = posting::post_setup(&world, &file).expect("a confirmed table posts");
    let bytes = std::fs::read(&file).expect("the file");
    let _ = std::fs::remove_file(&file);
    let text = String::from_utf8(bytes).expect("text");
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count(), "CR LF on each line");
    assert_eq!(text.replace("\r\n", "\n"), posted.program.replace("\r\n", "\n"));
    let code = |w: &str| text.lines().filter(|l| *l == w).count();
    assert_eq!((code("M73"), code("M71"), code("M72")), (2, 2, 2), "the hole and the outline:\n{text}");
    assert!(text.contains("DRAFTED - NOT RUN ON A CONTROL"));
}

#[test]
fn one_file_for_each_operation_is_a_tap_file() {
    let (world, mut h) = plate(Some(2500.0));
    confirm(&world, &mut h);
    let dir = scratch("ops");
    std::fs::create_dir_all(&dir).expect("a folder");
    let posted = posting::post_per_op(&world, &dir, "plate");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .expect("the folder")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    posted.expect("posts");
    assert!(names.len() == 1 && names[0].ends_with(".tap"), "{names:?}");
}

#[test]
fn an_operation_that_leaves_the_feed_to_the_control_is_refused() {
    let (world, mut h) = plate(None);
    confirm(&world, &mut h);
    let file = scratch("feed").with_extension("tap");
    let why = posting::post_setup(&world, &file).expect_err("no feed is stated");
    assert!(why.contains("Plasma1") && why.contains("states no cutting feed"), "{why}");
    assert!(!file.exists(), "nothing written");
}
