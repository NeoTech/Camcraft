//! #5556: pallet change between setups in the LinuxCNC post (M60).
//!
//! Provenance: our own fixtures over our own commands; LinuxCNC M60
//! semantics from the public LinuxCNC G-code/M-code reference.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SetPostOptions, SetSetupPallet,
    SetStock,
};
use camcraft_app::machine::{parse_mch, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{posting, project, setup};

const TOOL: &str = "EM-0400-2FL";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn cps(name: &str) -> &'static str {
    posting::builtin_post_text(name).expect("built-in post")
}

fn mill_machine(pallet_changer: Option<bool>) -> Machine {
    let mut m = parse_mch(r#"{"general":{"kind":"mill"}}"#).expect("blank mill");
    m.safe_retract_z = Some(0.0);
    m.pallet_changer = pallet_changer;
    m
}

fn doc(pallet_changer: Option<bool>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::new(&world, "hmc.mch".into(), Some(mill_machine(pallet_changer))).expect("mount machine"),
    );
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    for i in 1..=2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        if i > 1 {
            let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
            h.execute(&world, stock.expect("setup 2 stock"));
        }
        let op_name = format!("F{i}");
        h.execute(&world, CreateOperation::new(&world, &op_name, TOOL, SrcRef::Stock, face()).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, &op_name).expect("gen"));
    }
    (world, h)
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-5556-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn machine_file_parses_controller_pallet_changer() {
    let m = parse_mch(r#"{"general":{"kind":"mill"},"controller":{"pallet_changer":true}}"#)
        .expect("valid pallet_changer");
    assert_eq!(m.pallet_changer, Some(true));

    let err = parse_mch(r#"{"general":{"kind":"mill"},"controller":{"pallet_changer":"yes"}}"#)
        .expect_err("non-bool pallet_changer must be refused");
    assert!(err.contains("controller.pallet_changer"), "{err}");
}

#[test]
fn linuxcnc_writes_m60_between_setups_on_different_pallets() {
    let (world, mut h) = doc(Some(true));
    h.execute(&world, SetSetupPallet::new(&world, "Setup1", Some("1")).expect("pallet 1"));
    h.execute(&world, SetSetupPallet::new(&world, "Setup2", Some("2")).expect("pallet 2"));

    let dir = tmp("m60");
    let nc = dir.join("prog.nc");
    posting::post_script(&world, &nc, cps("LinuxCNC")).expect("post with pallet changer");
    let text = std::fs::read_to_string(&nc).expect("read nc");

    let m5 = text.find("M5").expect("spindle off before pallet change");
    let m60 = text.find("M60").expect("M60 pallet change between setups");
    let g53 = text[m5..m60].find("G53 G0 Z0").expect("safe retract before M60");
    assert!(m5 < m5 + g53 && m5 + g53 < m60, "{text}");
    assert!(text.contains("(MSG, PALLET CHANGE - NEXT: Setup2 (pallet 2))"), "{text}");

    // BetweenSetups::Continue still writes M60 when pallets differ.
    let cont = PostOptions { between_setups: BetweenSetups::Continue, ..posting::post_options(&world) };
    h.execute(&world, SetPostOptions::new(&world, cont).expect("continue"));
    posting::post_script(&world, &nc, cps("LinuxCNC")).expect("post continue with pallet changer");
    let text_cont = std::fs::read_to_string(&nc).expect("read nc continue");
    assert!(text_cont.contains("M60"), "{text_cont}");

    // Same pallet writes no M60.
    h.execute(&world, SetSetupPallet::new(&world, "Setup2", Some("1")).expect("same pallet 1"));
    posting::post_script(&world, &nc, cps("LinuxCNC")).expect("post same pallet");
    let text_same = std::fs::read_to_string(&nc).expect("read nc same pallet");
    assert!(!text_same.contains("M60"), "same pallet must not emit M60:\n{text_same}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn linuxcnc_refuses_pallet_change_without_pallet_changer() {
    for flag in [None, Some(false)] {
        let (world, mut h) = doc(flag);
        h.execute(&world, SetSetupPallet::new(&world, "Setup1", Some("1")).expect("pallet 1"));
        h.execute(&world, SetSetupPallet::new(&world, "Setup2", Some("2")).expect("pallet 2"));

        let dir = tmp(if flag.is_none() { "refuse-none" } else { "refuse-false" });
        let nc = dir.join("prog.nc");
        let err = posting::post_script(&world, &nc, cps("LinuxCNC"))
            .expect_err("machine without pallet_changer must refuse pallet change");
        assert!(err.contains("controller.pallet_changer"), "{err}");
        assert!(!nc.exists(), "refused post must write no file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn pallet_persists_through_project_round_trip_and_undo() {
    let (world, mut h) = doc(Some(true));
    h.execute(&world, SetSetupPallet::new(&world, "Setup1", Some("A")).expect("pallet A"));
    assert_eq!(setup::pallet(&world, "Setup1").as_deref(), Some("A"));

    h.undo(&world);
    assert_eq!(setup::pallet(&world, "Setup1"), None);
    h.redo(&world);
    assert_eq!(setup::pallet(&world, "Setup1").as_deref(), Some("A"));

    let dir = tmp("roundtrip");
    let path = dir.join("pallets.camproj");
    project::save(&world, &path).expect("save");
    let loaded = new_world();
    project::load(&loaded, &path).expect("load");
    assert_eq!(setup::pallet(&loaded, "Setup1").as_deref(), Some("A"));
    let _ = std::fs::remove_dir_all(&dir);
}
