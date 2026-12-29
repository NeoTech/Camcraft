//! Where a body lies against a stock: in it, with a share of it, or away from
//! it (#8605, #8906, #8952). Provenance: our own fixture and setup frame laws.

use std::cell::RefCell;
use std::collections::HashMap;

use flecs_ecs::prelude::{Entity, World};

use super::bodies::carried_stock;
use super::tag::carried_turn;
use crate::commands::move_model::aligned_owner;
use crate::fixture_clash::{PENETRATION_MM, clash, place};
use crate::geometry::Triangle;
use crate::operation::SrcRef;
use crate::schema::{Location, Operation};
use crate::setup_align::{self, compose, inverse};
use crate::{model, setup};

/// What a command moves. It is not in the world yet.
#[derive(Clone, Copy)]
pub(super) enum Moved {
    Nothing,
    /// The body, to this place in the document.
    Body(Location),
    /// The block, by this step in the document. A setup that holds the part turned
    /// sees the step turned too (`MoveModel`, #326).
    Block(Location),
}

/// Whether the body lies in the block, where a setup of the block holds it.
pub(super) fn lies_in(world: &World, body: &Entity, name: &str, stock: &Entity) -> bool {
    is_at(world, body, name, stock, Moved::Nothing, within)
}

/// Whether the body has a share of the block ([`meets`]).
pub(super) fn has_share(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    is_at(world, body, name, stock, moved, meets)
}

/// Whether the solid of the body is in the block. The jaws of a vise stand round
/// the block and touch it: their boxes meet, and their solids do not.
pub(super) fn sinks_in(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    is_at(world, body, name, stock, moved, sinks)
}

/// The test of [`sinks_in`].
pub(super) fn sinks(body: &[Triangle], block: &[Triangle]) -> bool {
    within(body, block) || (meets(body, block) && clash(body, block).is_some())
}

/// Whether the move of `body` to `to` takes it out of the carried box that the
/// operation cuts. The box stays where it is, so the places that go along with
/// the body are not in it any more, and from then on the block of the setup says
/// nothing of what is cut: a later move does not bring them back.
pub(super) fn leaves(world: &World, op: &Operation, body: &str, to: Location, stock_moves: impl Fn(&str) -> bool) -> bool {
    let carried = || carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && !stock_moves(n));
    let Some((name, body)) = carried().zip(model::find_by_name(world, body)) else { return false };
    let Some(stock) = model::find_by_name(world, &name) else { return false };
    // One setup that still has the body in the block does not answer for another.
    let (was, is) = (is_placed(world, &body, &name, &stock, Moved::Nothing, meets), is_placed(world, &body, &name, &stock, Moved::Body(to), meets));
    was.into_iter().zip(is).any(|(was, is)| was && !is)
}

/// Whether the body has a share of the block in each setup that names the block.
pub(super) fn share_in_each(world: &World, body: &str, name: &str) -> bool {
    let Some((body, stock)) = model::find_by_name(world, body).zip(model::find_by_name(world, name)) else { return false };
    let held = is_placed(world, &body, name, &stock, Moved::Nothing, meets);
    !held.is_empty() && !held.contains(&false)
}

fn now(world: &World, body: &Entity) -> Location {
    model::transform_of(world, body).unwrap_or_default()
}

fn is_at(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved, test: fn(&[Triangle], &[Triangle]) -> bool) -> bool {
    is_placed(world, body, name, stock, moved, test).contains(&true)
}

/// The test for the body after the move, as each setup that names the block holds
/// it: a file can give one block to several setups. A turned setup turns each body
/// without a tag (`setup_align::pose_in`), so its place in the document says nothing
/// of the block there. A tagged body can be the part too, so it has that place also.
fn is_placed(world: &World, body: &Entity, name: &str, stock: &Entity, moved: Moved, test: fn(&[Triangle], &[Triangle]) -> bool) -> Vec<bool> {
    let holds = setup::names(world).into_iter().filter(|s| setup::stock_entity_name(world, Some(s)) == name);
    let mut turns: Vec<_> = holds.map(|s| setup_align::stored(world, &s)).collect();
    if turns.is_empty() || (model::is_fixture(world, body) && !turns.contains(&None)) {
        turns.push(None);
    }
    let (at, back) = after(world, body, name, moved);
    posed(world, body, turns.into_iter().map(|turn| compose(back, turn.map_or(at, |a| compose(a, at)))), stock, test)
}

/// Where the body is after the move. The block stays in the test: a step back of the
/// body gives the same result as the step of the block.
fn after(world: &World, body: &Entity, name: &str, moved: Moved) -> (Location, Location) {
    let at = if let Moved::Body(to) = moved { to } else { now(world, body) };
    let back = if let Moved::Block(step) = moved {
        let a = aligned_owner(world, name).unwrap_or_default();
        compose(a, compose(inverse(step), inverse(a)))
    } else {
        Location::default()
    };
    (at, back)
}

/// Whether the solid of a fixture is in the block that `setup` takes from another one.
/// That setup can hold the block turned, and the fixture stands still. It says nothing
/// of an operation in another setup: there the block stands in another way.
pub(super) fn sinks_as_carried(world: &World, setup: Option<&str>, body: &Entity, name: &str, stock: &Entity, moved: Moved) -> bool {
    carried_turn(world, setup, name).is_some_and(|turn| {
        let (at, back) = after(world, body, name, moved);
        posed(world, body, std::iter::once(compose(back, compose(turn, at))), stock, sinks).contains(&true)
    })
}

/// Whether the body passes the test against the block after one of `turns`.
pub(super) fn is_at_one_of(world: &World, body: &Entity, turns: Vec<Location>, stock: &Entity, test: fn(&[Triangle], &[Triangle]) -> bool) -> bool {
    let at = now(world, body);
    posed(world, body, turns.into_iter().map(|turn| compose(turn, at)), stock, test).contains(&true)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    body: u64,
    stock: u64,
    pos: [u64; 3],
    rot: [u64; 4],
    test: usize,
}

thread_local! {
    static MESH_CACHE: RefCell<Option<HashMap<CacheKey, bool>>> = const { RefCell::new(None) };
    #[cfg(test)]
    static MESH_TEST_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// #9768 (3): memoise mesh overlap tests for the duration of one command so
/// the count does not grow with the number of operations. Nested calls reuse
/// the outer cache; an RAII guard clears it on exit or panic.
pub(super) fn with_cache<R>(f: impl FnOnce() -> R) -> R {
    struct Guard(bool);
    impl Drop for Guard {
        fn drop(&mut self) {
            if self.0 {
                MESH_CACHE.with(|c| *c.borrow_mut() = None);
            }
        }
    }
    let owner = MESH_CACHE.with(|c| {
        let mut slot = c.borrow_mut();
        if slot.is_none() {
            *slot = Some(HashMap::new());
            true
        } else {
            false
        }
    });
    let _guard = Guard(owner);
    f()
}

fn cache_key(body: &Entity, stock: &Entity, pose: Location, test: fn(&[Triangle], &[Triangle]) -> bool) -> CacheKey {
    let norm = |v: f64| if v == 0.0 { 0.0_f64.to_bits() } else { v.to_bits() };
    CacheKey {
        body: body.0,
        stock: stock.0,
        pos: [norm(pose.pos.x), norm(pose.pos.y), norm(pose.pos.z)],
        rot: pose.rot.map(norm),
        test: test as usize,
    }
}

/// The test for the body at each of `poses`.
fn posed(world: &World, body: &Entity, poses: impl Iterator<Item = Location>, stock: &Entity, test: fn(&[Triangle], &[Triangle]) -> bool) -> Vec<bool> {
    let entries: Vec<(Location, CacheKey)> = poses.map(|pose| (pose, cache_key(body, stock, pose, test))).collect();
    if entries.is_empty() {
        return Vec::new();
    }
    let mut cached: Vec<Option<bool>> = MESH_CACHE.with(|c| {
        let borrow = c.borrow();
        entries.iter().map(|(_, key)| borrow.as_ref().and_then(|m| m.get(key).copied())).collect()
    });
    if cached.iter().all(Option::is_some) {
        return cached.into_iter().flatten().collect();
    }
    let (Some(raw), Some(block)) = (model::facets_of(world, body), model::world_facets(world, stock)) else { return Vec::new() };
    for ((pose, key), slot) in entries.into_iter().zip(&mut cached) {
        if slot.is_some() {
            continue;
        }
        #[cfg(test)]
        MESH_TEST_COUNT.with(|n| n.set(n.get() + 1));
        let hit = test(&raw.iter().map(|t| place(*t, pose)).collect::<Vec<_>>(), &block);
        MESH_CACHE.with(|c| {
            if let Some(m) = c.borrow_mut().as_mut() {
                m.insert(key, hit);
            }
        });
        *slot = Some(hit);
    }
    cached.into_iter().flatten().collect()
}

/// The range of the facets along each axis.
fn spans(tris: &[Triangle]) -> [(f64, f64); 3] {
    let axes: [fn(&crate::geometry::Point3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    axes.map(|axis| {
        tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| axis(&p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    })
}

/// Whether the box of `inner` lies in the box of `outer`: a part as large as
/// its stock touches it on each side and sinks nowhere.
fn within(inner: &[Triangle], outer: &[Triangle]) -> bool {
    !inner.is_empty() && spans(inner).into_iter().zip(spans(outer)).all(|(a, b)| a.0 >= b.0 - PENETRATION_MM && a.1 <= b.1 + PENETRATION_MM)
}

/// Whether the body has a share of the block: it lies in it, or it stands out of
/// it. A body that only touches the block has none.
pub(super) fn meets(body: &[Triangle], block: &[Triangle]) -> bool {
    within(body, block) || spans(body).into_iter().zip(spans(block)).all(|(a, b)| a.0 < b.1 - PENETRATION_MM && a.1 > b.0 + PENETRATION_MM)
}

#[cfg(test)]
pub(super) fn reset_mesh_test_count() {
    MESH_TEST_COUNT.with(|n| n.set(0));
}

#[cfg(test)]
pub(super) fn mesh_test_count() -> usize {
    MESH_TEST_COUNT.with(|n| n.get())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{CreateOperation, CreateSetup, History, ImportModel, SetStock, TagFixture};
    use crate::geometry::{Mesh, Point3, cube};
    use crate::operation::{Height, OpParams};
    use crate::stock::StockShape;

    #[test]
    fn mesh_tests_per_command_do_not_grow_with_operation_count() {
        let count_for = |n_ops: usize| {
            let world = crate::world::new_world();
            let mut h = History::default();
            let block = cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 20.0)).facets.to_vec();
            h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(block.clone())));
            let vise_tris = cube(Point3::new(-58.0, -30.0, 0.0), Point3::new(-52.0, 30.0, 20.0)).facets.to_vec();
            h.execute(&world, ImportModel::from_mesh("vise", Mesh::from_facets(vise_tris)));
            h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
            h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
            h.execute(&world, TagFixture::new(&world, "vise", Some("Setup1")).expect("tag"));
            let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("tool");
            h.execute(&world, crate::commands::AddTool::new(&world, "T1", tool).expect("add tool"));
            for i in 0..n_ops {
                let params = OpParams::Slot {
                    links: crate::links::Links::PLANAR,
                    a: crate::geo2d::Point2::new(-10.0, 0.0),
                    b: crate::geo2d::Point2::new(10.0, 0.0),
                    width: 6.0,
                    stock_to_leave: 0.0,
                    clearance_z: Height::fixed(30.0),
                    retract_z: None,
                    top_z: Height::fixed(20.0),
                    bottom_z: Height::fixed(10.0),
                    stepdown: 2.0,
                    stepover: 2.0,
                    feed: 600.0,
                    plunge_feed: 200.0,
                    climb: true,
                    entry: crate::machining3d::Entry3D::Plunge,
                    helix_radius: 1.0,
                    blend_turns: false,
                    blend_radius: None,
                    tilt: None,
                    extend_start: 0.0,
                    extend_end: 0.0,
                    floor_radius: 0.0,
                    picks: Default::default(),
                };
                h.execute(&world, CreateOperation::new(&world, &format!("Slot{i}"), "T1", SrcRef::Stock, params).expect("op"));
            }
            let to = Location { pos: Point3::new(0.0, 2.0, 0.0), rot: [0.0, 0.0, 0.0, 1.0] };
            reset_mesh_test_count();
            let _ = crate::commands::turn_places::Changes::model(&world, "vise", Location::default(), to, |_| None).expect("model");
            mesh_test_count()
        };
        let one = count_for(1);
        let twenty = count_for(20);
        assert!(one > 0, "expected at least one mesh test");
        assert_eq!(one, twenty, "mesh tests grew with operation count: 1 op -> {one}, 20 ops -> {twenty}");
    }
}
