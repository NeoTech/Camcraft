//! A fixture of another setup that stands where this setup cuts (#10170). The strike check of a
//! setup reads the fixtures of that setup only, and the gouge check reads no fixture. So a jaw
//! of Setup2 that is drawn in the stock of Setup1 is in the way of the tool, or it is not on the
//! machine yet: only a person knows. The post asks one question for the whole setup.
//!
//! Provenance: our own design (the decision on #10170), over our own overlap test
//! (`fixture_clash`) and our own workholding laws (`fixture_struck`). No vendor material.
//!
//! ## The laws here
//!
//! - **The state at the post, no command.** It does not matter which step brought the fixture,
//!   the stock or the operation there, or if the file came from an older version.
//! - **A pair** is a fixture of another setup that is in the stock as this setup holds it, and
//!   that a path of this setup meets (each copy of a pattern folder too). Contact is no overlap.
//! - **Each steel body counts**, a vise and a plate of CamCraft as well.
//! - **What cannot be judged counts**: a body that is no closed solid is read by its box, one with
//!   no shape always counts, and so does a path that the laws refuse. With no stock to read, the
//!   path alone decides.
//! - **An operation on the fixture itself**, or on a stock that is made from it, cuts it on purpose.
//! - **The answer is for one state** ([`Question::state`]): the named bodies with their shape and
//!   place, the stock, and the paths of the setup. A change of one of them asks again.

use std::slice;

use camcraft_geometry::solidcraft::Sha256;
use flecs_ecs::prelude::{Entity, World};

use crate::cl::{Toolpath as ClPath, lattice, transform::copies};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::fixture_struck::op_hits_by;
use crate::geometry::Triangle;
use crate::operation::SrcRef;
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{fixture, fixture_in_work, model, posting, setup, setup_stock};

/// What the post says after a question that nobody answered with yes.
pub const NO_ANSWER: &str = "there is no program before a person says yes (Issues: 'All are off'; MCP: confirm_fixtures_off)";

/// A fixture of another setup that a path of the setup meets in its stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stands {
    pub fixture: String,
    /// The setup that the fixture belongs to.
    pub setup: String,
}

/// The one question of a setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// The setup that cuts; `None` in a document with no setup.
    pub setup: Option<String>,
    pub fixtures: Vec<Stands>,
    /// The digest of the state that an answer is for.
    pub state: String,
    /// Did a person say yes for this state?
    pub answered: bool,
}

impl Question {
    #[must_use]
    pub fn text(&self) -> String {
        let here = self.setup.as_deref().unwrap_or("the program");
        let named: Vec<String> = self.fixtures.iter().map(|f| format!("'{}' ({})", f.fixture, f.setup)).collect();
        format!("These fixtures of other setups stand where {here} cuts: {}. Are they all off the machine while {here} runs?", named.join(", "))
    }
}

/// A fixture of the document.
struct Steel {
    name: String,
    entity: Entity,
    setup: Option<String>,
}

/// In the order of the setups, then by name.
fn fixtures(world: &World) -> Vec<Steel> {
    let all = model::named_entities(world).into_iter().filter(|(_, e)| model::is_fixture(world, e) && model::is_model(world, e));
    let mut steel: Vec<Steel> = all.map(|(name, entity)| {
        let tag = fixture::def_of(world, &entity).and_then(|d| d.setup);
        Steel { name, entity, setup: setup::effective(world, tag.as_deref()) }
    })
    .collect();
    let order = setup::names(world);
    steel.sort_by_key(|f| order.iter().position(|n| f.setup.as_ref() == Some(n)));
    steel
}

/// An operation of the program, with the shifts of the copies that it cuts.
struct Cut {
    entity: Entity,
    op: Operation,
    here: Option<String>,
    shifts: Vec<[f64; 3]>,
}

fn cuts(world: &World, ops: &[(String, Entity)]) -> Vec<Cut> {
    let mut out: Vec<Cut> = Vec::new();
    for (_, entity, shifts) in posting::pattern::placed_sections(world, ops) {
        // A folder that goes part by part has the operation one time for each part.
        if let Some(cut) = out.iter_mut().find(|c| c.entity == entity) {
            cut.shifts.extend(shifts);
        } else if let Some(op) = model::operation_of(world, &entity) {
            let here = setup::effective(world, op.setup.as_deref());
            out.push(Cut { entity, op, here, shifts });
        }
    }
    out
}

/// The questions of the program that posts, one for each setup with a pair, in program order. The
/// answered ones are there too. None while the program has a refusal of its own (a path that is
/// missing or old): that one speaks first, and an answer would not outlive the new path.
#[must_use]
pub fn questions(world: &World) -> Vec<Question> {
    let steel = fixtures(world);
    if steel.is_empty() {
        return Vec::new();
    }
    let Ok(ops) = posting::program_ops(world) else { return Vec::new() };
    let cuts = cuts(world, &ops);
    let mut setups: Vec<&Option<String>> = Vec::new();
    for cut in &cuts {
        if !setups.contains(&&cut.here) {
            setups.push(&cut.here);
        }
    }
    setups.into_iter().filter_map(|here| question_of(world, here, &steel, &cuts)).collect()
}

/// What the post gate says: one problem for each question that has no yes.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    questions(world).iter().filter(|q| !q.answered).map(|q| format!("{} - {NO_ANSWER}", q.text())).collect()
}

fn question_of(world: &World, here: &Option<String>, steel: &[Steel], cuts: &[Cut]) -> Option<Question> {
    let declared = here.as_deref();
    let others: Vec<&Steel> = steel.iter().filter(|f| f.setup != *here).collect();
    if others.is_empty() {
        return None;
    }
    let stock = setup_stock::effective_stock_facets(world, declared).filter(|tris| !tris.is_empty());
    let block = stock.as_deref().map(Solid::new);
    let near: Vec<(&Steel, bool)> = others.into_iter().filter_map(|f| in_stock(world, f, block.as_ref()).map(|closed| (f, closed))).collect();
    if near.is_empty() {
        return None;
    }
    let made_from = setup_stock::effective_stock_entity(world, declared).and_then(|e| model::stock_def_of(world, &e));
    let source = match &made_from {
        Some(StockShape::FromModel { source }) => Some(source.as_str()),
        _ => None,
    };
    let mine: Vec<(&Cut, crate::schema::Toolpath)> =
        cuts.iter().filter(|c| c.here == *here).filter_map(|c| model::toolpath_of(world, &c.entity).map(|t| (c, t))).collect();
    // Each path at each of its places. A copy that cannot be made is not judged.
    let placed: Vec<(&Cut, Option<ClPath>)> = mine
        .iter()
        .flat_map(|(cut, tp)| {
            cut.shifts.iter().map(move |shift| (*cut, if *shift == [0.0; 3] { Some(tp.path.clone()) } else { copies(&tp.path, &[*shift], 0.0).ok() }))
        })
        .collect();
    let met: Vec<&Steel> = near
        .into_iter()
        .filter(|(f, closed)| {
            source != Some(f.name.as_str())
                && placed.iter().any(|(cut, path)| !is_on(&cut.op, &f.name) && path.as_ref().is_none_or(|p| meets(world, cut, p, f, *closed)))
        })
        .map(|(f, _)| f)
        .collect();
    if met.is_empty() {
        return None;
    }
    let state = state_of(world, &met, stock.as_deref(), &mine);
    let answered = declared.and_then(|s| setup::def_of(world, s)).is_some_and(|d| d.fixtures_off.as_ref() == Some(&state));
    let fixtures = met.into_iter().map(|f| Stands { fixture: f.name.clone(), setup: f.setup.clone().unwrap_or_default() }).collect();
    Some(Question { setup: here.clone(), fixtures, state, answered })
}

/// Is the fixture in the stock, or can nobody say so? Then: is it a closed solid? A chuck is read
/// with the bar of its own setup, as `fixture_in_work` reads it.
fn in_stock(world: &World, f: &Steel, block: Option<&Solid<'_>>) -> Option<bool> {
    let bar = fixture_in_work::bar_of(world, f.setup.as_deref());
    let tris = fixture_in_work::steel_of(world, &f.entity, bar).unwrap_or_default();
    let solid = Solid::new(&tris);
    let is_in = tris.is_empty() || block.is_none_or(|b| b.unread(&solid, PENETRATION_MM) || b.clash(&solid, PENETRATION_MM).is_some());
    is_in.then(|| solid.sure())
}

/// Does each source of the operation name this body? Then the operation cuts it on purpose.
fn is_on(op: &Operation, body: &str) -> bool {
    match &op.src {
        SrcRef::Stock => false,
        SrcRef::Entity(name) => name == body,
        SrcRef::Selection(picks) => !picks.is_empty() && picks.iter().all(|p| p.entity == body),
    }
}

/// Does the path meet the fixture, by the laws that a setup has for its own fixtures? The mesh of
/// a body that is no closed solid acquits nothing: its box is the steel.
fn meets(world: &World, cut: &Cut, path: &ClPath, f: &Steel, closed: bool) -> bool {
    let Some(b) = fixture::steel_box(world, &f.entity) else { return true };
    let mesh = Some(()).filter(|()| closed).and_then(|()| fixture::mesh_of(world, f.name.clone(), &f.entity));
    let meshes = mesh.as_ref().map_or(&[][..], slice::from_ref);
    let one = slice::from_ref(&b);
    // The mark "stands still" is about the own setup of the fixture, and the post can write the
    // joints of the solver or not: a hit in one of the readings counts.
    let still = fixture::def_of(world, &f.entity).is_some_and(|d| d.fixed);
    let frames: &[_] = if still { &[(&[][..], one), (one, &[][..])] } else { &[(one, &[][..])] };
    let joints: &[bool] = if path.moves.iter().any(|m| m.axis.is_some()) { &[true, false] } else { &[true] };
    let hits = |steel, joints| op_hits_by(world, Some(&cut.entity), &cut.op, path, steel, meshes, joints).map_or(true, |hits| !hits.is_empty());
    frames.iter().any(|steel| joints.iter().any(|j| hits(*steel, *j)))
}

/// The digest of what an answer is for. No name is in it, so a new name asks nothing. The numbers
/// are on the lattice of the paths, so a saved and opened document has the same digest.
fn state_of(world: &World, met: &[&Steel], stock: Option<&[Triangle]>, mine: &[(&Cut, crate::schema::Toolpath)]) -> String {
    let mut bodies: Vec<String> = met.iter().map(|f| shape(model::world_facets(world, &f.entity).as_deref())).collect();
    bodies.sort_unstable();
    let mut all = Sha256::new();
    all.update(b"camcraft-fixtures-off-v1");
    all.update(&(bodies.len() as u64).to_le_bytes());
    bodies.iter().for_each(|b| all.update(b.as_bytes()));
    all.update(shape(stock).as_bytes());
    for (cut, tp) in mine {
        all.update(&tp.path_sig().to_le_bytes());
        all.update(&tp.pose_sig().to_le_bytes());
        all.update(&(cut.shifts.len() as u64).to_le_bytes());
        cut.shifts.iter().flatten().for_each(|v| put(&mut all, *v));
    }
    all.finish_hex()
}

/// The digest of a solid where it stands.
fn shape(tris: Option<&[Triangle]>) -> String {
    let mut h = Sha256::new();
    for p in tris.unwrap_or_default().iter().flat_map(|t| [t.a, t.b, t.c]) {
        [p.x, p.y, p.z].into_iter().for_each(|v| put(&mut h, v));
    }
    h.finish_hex()
}

/// One number on the lattice; a zero has no sign.
fn put(h: &mut Sha256, v: f64) {
    h.update(&(lattice(v) + 0.0).to_bits().to_le_bytes());
}
