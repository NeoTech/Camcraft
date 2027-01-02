//! #10514: V-Carve, Engrave and Trace in a slot with a holder wider than the
//! slot. A 40 mm holder starting 12 mm over the tip dives to Z12 (holder bottom
//! at Z24, 6 mm below the Z30 stock top) and cuts down to Z8 (holder bottom at
//! Z20, 10 mm below). On `main` before the fix, V-Carve posted with no finding
//! because `Mode::Carve` was skipped by laws (c), (c4) and (c5), and straight-
//! down rapids were skipped by law (d6) (`rapid_stack`) for every mode.
//!
//! Provenance: the job of issue #10514, our own synthetic fixture; no vendor material.
//!
//! Gate map (#10514): covers sim::verify (reach, kerf_reach, wide_reach, sample_batch,
//! rapid_stack, engine), app::operation (stamp_9000, stamp_9001, stamp_9921, stamp_10514),
//! app::posting (the gate).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupStockSource, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const STOCK_TOP: f64 = 30.0;
const SLOT_FLOOR: f64 = 10.0;
const CARVE_BOTTOM: f64 = 8.0;
const CLEARANCE: f64 = 40.0;
/// Face width 6 mm (Y-3..3) so both V-Carve and Engrave/Trace dive at Y=±3
/// (matching mkinney's repro on #10514); in a 20 mm slot (Y-10..10) a 10 mm
/// holder (radius 5 mm) clears both walls by 2 mm, while in a 12 mm slot
/// (Y-6..6) the 6 mm shank touches the wall and the 40 mm holder collides deeply.
const PART_HALF_X: f64 = 20.0;
const PART_HALF_Y: f64 = 3.0;

struct Job {
    two_setups: bool,
    slot_width: Option<f64>,
    retract_z: Option<f64>,
    holder_d: f64,
    kind: OpType,
    flat_top: bool,
}

struct Outcome {
    /// `(move_index, is_rapid_down)` for every `Warning::ShankHit`.
    shank_hits: Vec<(usize, bool)>,
    rapid_in_stock: Vec<usize>,
    post: Result<(), String>,
    /// Index of the first straight-down rapid whose end is below `STOCK_TOP`.
    first_dive: Option<usize>,
}

fn slot_params(width: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: Point2::new(-PART_HALF_X, 0.0),
        b: Point2::new(PART_HALF_X, 0.0),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(CLEARANCE),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(SLOT_FLOOR),
        stepdown: 5.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn op_params(kind: OpType, top: f64, bottom: f64, retract_z: Option<f64>) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    match &mut p {
        OpParams::VCarve { clearance_z, retract_z: r, top_z, bottom_z, stepdown, flat_clear, .. } => {
            *clearance_z = Height::fixed(CLEARANCE);
            *r = retract_z.map(Height::fixed);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bottom);
            *stepdown = 2.0;
            *flat_clear = false;
        }
        OpParams::Engrave { clearance_z, retract_z: r, top_z, bottom_z, stepdown, .. }
        | OpParams::Trace { clearance_z, retract_z: r, top_z, bottom_z, stepdown, .. } => {
            *clearance_z = Height::fixed(CLEARANCE);
            *r = retract_z.map(Height::fixed);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bottom);
            *stepdown = 2.0;
        }
        _ => panic!("unexpected op kind {kind:?}"),
    }
    p
}

fn top_face(world: &World, part: &str, z: f64) -> SrcRef {
    let e = model::find_by_name(world, part).expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|f| f.normal[2] > 0.999 && (f.offset - z).abs() < 1e-6)
        .expect("top face")
        .id;
    SrcRef::Selection(vec![GeoSel { entity: part.into(), feature: FeatureSel::Face(id) }])
}

fn run(job: &Job) -> Outcome {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let part_top = if job.flat_top { STOCK_TOP } else { SLOT_FLOOR };
    let mesh = cube(
        Point3::new(-PART_HALF_X, -PART_HALF_Y, 0.0),
        Point3::new(PART_HALF_X, PART_HALF_Y, part_top),
    );
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup1"));
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));

    let of = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    let mill = Tool { flute_len: 25.0, shank_d: 6.0, shank_len: 20.0, ..of("EM-0600-4FL") };
    // Holder starts 12 mm above the tip (8 mm flute + 4 mm shank).
    let vbit = Tool {
        flute_len: 8.0,
        shank_d: 6.0,
        shank_len: 4.0,
        holder_d: job.holder_d,
        holder_len: 25.0,
        ..of("CM-0600-90")
    };
    h.execute(&world, AddTool::new(&world, "SlotMill", mill).expect("slot mill"));
    h.execute(&world, AddTool::new(&world, "VBit", vbit).expect("vbit"));

    if let Some(width) = job.slot_width {
        h.execute(
            &world,
            CreateOperation::new(&world, "Slot1", "SlotMill", SrcRef::Stock, slot_params(width)).expect("create slot"),
        );
        h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate slot"));
    }

    if job.two_setups {
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    }

    let src = top_face(&world, "part", part_top);
    let bottom = if job.flat_top { STOCK_TOP - 2.0 } else { CARVE_BOTTOM };
    let params = op_params(job.kind, part_top, bottom, job.retract_z);
    h.execute(&world, CreateOperation::new(&world, "Op2", "VBit", src, params).expect("create op2"));
    h.execute(&world, GenerateOperation::new(&world, "Op2").expect("generate op2"));

    let e = model::find_by_name(&world, "Op2").expect("op2");
    let tp = model::toolpath_of(&world, &e).expect("path");
    let is_dive = |i: usize| {
        tp.path.moves.get(i).is_some_and(|m| {
            let dx = m.to.x - m.from.x;
            let dy = m.to.y - m.from.y;
            m.kind == MoveKind::Rapid && dx * dx + dy * dy <= 1e-6 && m.to.z < m.from.z - 1e-6 && m.to.z < STOCK_TOP
        })
    };
    let shank_hits: Vec<(usize, bool)> = tp
        .warnings
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } => Some((at, is_dive(at))),
            _ => None,
        })
        .collect();
    let rapid_in_stock: Vec<usize> = tp
        .warnings
        .iter()
        .filter_map(|w| match *w {
            Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect();
    let first_dive = (0..tp.path.moves.len()).find(|&i| is_dive(i));
    let post = posting::post_setup_unwritten(&world).map(|_| ());
    Outcome { shank_hits, rapid_in_stock, post, first_dive }
}

/// The exact issue job: 12 mm slot, 40 mm holder starting 12 mm over tip.
/// Both the straight-down rapid (holder bottom Z24) and the feeds (holder
/// bottom Z20) must emit `ShankHit`, and posting must be refused.
#[test]
fn vcarve_40mm_holder_in_12mm_slot_is_refused_at_rapid_and_feed() {
    for retract_z in [None, Some(35.0)] {
        let out = run(&Job {
            two_setups: false,
            slot_width: Some(12.0),
            retract_z,
            holder_d: 40.0,
            kind: OpType::VCarve,
            flat_top: false,
        });
        assert!(out.post.is_err(), "retract={retract_z:?}: post must be refused");
        let dive = out.first_dive.expect("vcarve has a straight-down rapid below Z30");
        assert!(
            out.shank_hits.iter().any(|&(at, is_r)| at == dive && is_r),
            "retract={retract_z:?}: expected ShankHit at rapid down {dive}, got {:?}",
            out.shank_hits
        );
        assert!(
            out.shank_hits.iter().any(|&(_, is_r)| !is_r),
            "retract={retract_z:?}: expected ShankHit on feed moves, got {:?}",
            out.shank_hits
        );
    }
}

/// In a 20 mm slot the 6 mm shank clears the walls by 4 mm and a 10 mm holder
/// (radius 5 mm) clears them too, so only the 40 mm holder is refused.
#[test]
fn vcarve_10mm_holder_in_20mm_slot_posts_and_40mm_holder_is_refused() {
    let wide_holder = run(&Job {
        two_setups: false,
        slot_width: Some(20.0),
        retract_z: None,
        holder_d: 40.0,
        kind: OpType::VCarve,
        flat_top: false,
    });
    assert!(wide_holder.post.is_err(), "40 mm holder in 20 mm slot must be refused");
    assert!(wide_holder.shank_hits.iter().any(|&(_, is_r)| is_r), "expected ShankHit at rapid down: {:?}", wide_holder.shank_hits);
    assert!(wide_holder.shank_hits.iter().any(|&(_, is_r)| !is_r), "expected ShankHit at feed: {:?}", wide_holder.shank_hits);

    let fit = run(&Job {
        two_setups: false,
        slot_width: Some(20.0),
        retract_z: None,
        holder_d: 10.0,
        kind: OpType::VCarve,
        flat_top: false,
    });
    assert!(
        fit.post.is_ok(),
        "10 mm holder in 20 mm slot must post: post={:?}, shank={:?}, rapid={:?}",
        fit.post, fit.shank_hits, fit.rapid_in_stock
    );
    assert!(fit.shank_hits.is_empty(), "expected no ShankHit: {:?}", fit.shank_hits);
}

/// Two setups: 40 mm holder is held with `ShankHit` at rapid down and feeds;
/// 10 mm holder in 20 mm slot has no `ShankHit` (it is only held by the
/// existing two-setup `RapidInStock` behavior noted in #10514).
#[test]
fn vcarve_two_setups_holds_40mm_holder_and_keeps_10mm_free_of_shank_hit() {
    let big = run(&Job {
        two_setups: true,
        slot_width: Some(20.0),
        retract_z: None,
        holder_d: 40.0,
        kind: OpType::VCarve,
        flat_top: false,
    });
    assert!(big.post.is_err(), "two setups, 40 mm holder must be refused");
    assert!(big.shank_hits.iter().any(|&(_, is_r)| !is_r), "expected feed ShankHit: {:?}", big.shank_hits);
    assert!(
        big.shank_hits.iter().any(|&(_, is_r)| is_r) || big.rapid_in_stock.iter().any(|&i| big.first_dive == Some(i)),
        "expected rapid finding: shank={:?}, rapid={:?}, dive={:?}",
        big.shank_hits, big.rapid_in_stock, big.first_dive
    );

    let fit = run(&Job {
        two_setups: true,
        slot_width: Some(20.0),
        retract_z: None,
        holder_d: 10.0,
        kind: OpType::VCarve,
        flat_top: false,
    });
    assert!(fit.shank_hits.is_empty(), "fitting 10 mm holder must have no ShankHit: {:?}", fit.shank_hits);
    // Record the existing two-setup RapidInStock behavior honestly (row 7 of mkinney's table).
    assert!(
        fit.post.is_ok() || !fit.rapid_in_stock.is_empty(),
        "two setups, 10 mm holder: post={:?}, rapid={:?}",
        fit.post, fit.rapid_in_stock
    );
}

/// A V-Carve on a flat top with a usual 40 mm holder posts with no new finding.
#[test]
fn vcarve_on_flat_top_with_usual_holder_posts_cleanly() {
    let out = run(&Job {
        two_setups: false,
        slot_width: None,
        retract_z: None,
        holder_d: 40.0,
        kind: OpType::VCarve,
        flat_top: true,
    });
    assert!(
        out.post.is_ok(),
        "flat-top V-Carve must post: {:?}, shank={:?}, rapid={:?}",
        out.post, out.shank_hits, out.rapid_in_stock
    );
    assert!(out.shank_hits.is_empty(), "no ShankHit on flat top: {:?}", out.shank_hits);
    assert!(out.rapid_in_stock.is_empty(), "no RapidInStock on flat top: {:?}", out.rapid_in_stock);
}

/// Engrave and Trace in the same slot were already held on feeds (#9814, #9822);
/// they now also report `ShankHit` at the straight-down rapid into stock, while
/// a fitting 10 mm holder in the 20 mm slot still posts cleanly.
#[test]
fn engrave_and_trace_in_slot_are_held_at_rapid_and_feed() {
    for kind in [OpType::Engrave, OpType::Trace] {
        let bad = run(&Job {
            two_setups: false,
            slot_width: Some(20.0),
            retract_z: None,
            holder_d: 40.0,
            kind,
            flat_top: false,
        });
        assert!(bad.post.is_err(), "{kind:?}: 40 mm holder must be refused");
        assert!(bad.shank_hits.iter().any(|&(_, is_r)| is_r), "{kind:?}: expected ShankHit at rapid down: {:?}", bad.shank_hits);
        assert!(bad.shank_hits.iter().any(|&(_, is_r)| !is_r), "{kind:?}: expected ShankHit at feed: {:?}", bad.shank_hits);

        let fit = run(&Job {
            two_setups: false,
            slot_width: Some(20.0),
            retract_z: None,
            holder_d: 10.0,
            kind,
            flat_top: false,
        });
        assert!(
            fit.post.is_ok(),
            "{kind:?}: 10 mm holder in 20 mm slot must post: {:?}, shank={:?}, rapid={:?}",
            fit.post, fit.shank_hits, fit.rapid_in_stock
        );
        assert!(fit.shank_hits.is_empty(), "{kind:?}: no ShankHit for fitting holder: {:?}", fit.shank_hits);
    }
}
