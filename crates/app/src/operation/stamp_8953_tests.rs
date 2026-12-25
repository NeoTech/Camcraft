//! #8953: an inside 2D Contour with a "Do not touch" item and a vertical
//! lead-in height is stamped with the #8953 salt, so a path whose lead-in
//! height hid a rapid into stock reads Stale after load and never posts. No
//! other operation's stamp moves.
//! Provenance: our own staleness design (see `stamp`), the #8529 salt
//! pattern and the #8397 scene (`stamp_8397_tests`).

use flecs_ecs::prelude::World;

use super::SKIP_8953;
use super::contour_items_8397_tests::{beside_item, scene};
use crate::commands::{GenerateOperation, History};
use crate::geometry::sketch_chains::ChainId;
use crate::machining2d::Side;
use crate::model;
use crate::operation::{
    AreaControls, ChainOverride, ChainSide, GenStamp, OpParams, OpStatus, OpType, op_stamp, seed_params, status_of,
};
use crate::schema::Operation;

fn before_8953(world: &World, op: &Operation) -> Option<GenStamp> {
    SKIP_8953.with(|c| c.set(true));
    let s = op_stamp(world, op, "C");
    SKIP_8953.with(|c| c.set(false));
    s
}

/// The contour `params` on the side `to` with a lead-in height, and with a
/// chain row set to Inside or not.
fn with(params: &OpParams, to: Side, height: f64, inside_row: bool) -> OpParams {
    let mut p = params.clone();
    if let OpParams::Contour { side, links, chain_overrides, .. } = &mut p {
        *side = to;
        links.approach.lead_height = height;
        if inside_row {
            let side = Some(ChainSide::Inside);
            chain_overrides.push(ChainOverride { entity: "sketch".into(), chain: ChainId(1), side, reverse: false });
        }
    }
    p
}

#[test]
fn only_a_bore_side_contour_with_an_item_and_a_lead_height_takes_the_8953_salt() {
    let (world, _) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    let contour = op.params.clone();
    let mut moves = |params: OpParams, area: AreaControls| {
        (op.params, op.area) = (params, area);
        let (old, now) = (before_8953(&world, &op), op_stamp(&world, &op, "C"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        old != now
    };
    let item = || beside_item(&world);
    assert!(moves(with(&contour, Side::Inside, 4.0, false), item()), "the cache of the bad rapid reads stale");
    assert!(moves(with(&contour, Side::Auto, 4.0, false), item()), "Auto can resolve to Inside");
    assert!(moves(with(&contour, Side::Outside, 4.0, true), item()), "a chain row set to Inside");
    assert!(!moves(with(&contour, Side::Outside, 4.0, false), item()), "the wall side keeps its stamp");
    assert!(!moves(with(&contour, Side::Inside, 0.0, false), item()), "no lead height: the stamp is the one it had");
    assert!(!moves(with(&contour, Side::Inside, 4.0, false), AreaControls::default()), "no item: the same");
    assert!(!moves(seed_params(OpType::Pocket.ordinal()), item()), "a 2D Pocket keeps its stamp");
}

#[test]
fn a_project_saved_before_8953_reads_stale_never_posts_and_generates_again() {
    let (world, mut h) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area = beside_item(&world);
    op.params = with(&op.params, Side::Auto, 1.0, false);
    e.entity_view(&world).set(op);
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh path is current");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.stamp = before_8953(&world, &op);
    e.entity_view(&world).set(op);

    let path = std::env::temp_dir().join(format!("camcraft-8953-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("the project opens");
    let _ = std::fs::remove_file(&path);
    let e = model::find_by_name(&back, "C").expect("the op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the old cache reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("C: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "C").expect("it generates again"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
}
