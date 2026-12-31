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
//! - **A pair** is a fixture of another setup that a path of this setup meets (each copy of a
//!   pattern folder and the first turn of a rotary operation too). It counts in the stock, against
//!   the stock and beside it: a cut that runs out into a jaw strikes it in each place. A fixture that
//!   no path meets is no pair, also when it stands in the stock.
//! - **Each steel body counts**, a vise and a plate of CamCraft as well.
//! - **What cannot be judged counts**: a body that is no closed solid is read by its box, and a flat
//!   one has no end on the axis where it is flat (#10199). One with no shape, or with a number that is
//!   not finite, always counts, and so does a path that the laws refuse, or one with no tool to read.
//! - **An operation on the fixture itself**, or on a stock that is made from it, cuts it on purpose.
//! - **The answer is for one state** ([`Question::state`]): the named bodies with their shape and
//!   place, the stock, and the paths of the setup. A change of one of them asks again.

use std::slice;

use camcraft_geometry::solidcraft::Sha256;
use flecs_ecs::prelude::{Entity, World};

use crate::cl::{Toolpath as ClPath, lattice, transform::copies};
use crate::fixture::{FixtureBox, MAX_FIXTURE_DIM, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::fixture_struck::op_hits_by;
use crate::geometry::Triangle;
use crate::operation::{SrcRef, rotary_first_law::FirstTurns};
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{fixture, model, posting, setup, setup_stock};

/// What the post says after a question that nobody answered with yes.
pub const NO_ANSWER: &str = "there is no program before a person says yes (Issues: 'All are off'; MCP: confirm_fixtures_off)";

/// A fixture of another setup that a path of the setup meets.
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
    name: String,
    entity: Entity,
    op: Operation,
    here: Option<String>,
    shifts: Vec<[f64; 3]>,
}

fn cuts(world: &World, ops: &[(String, Entity)]) -> Vec<Cut> {
    let mut out: Vec<Cut> = Vec::new();
    for (name, entity, shifts) in posting::pattern::placed_sections(world, ops) {
        // A folder that goes part by part has the operation one time for each part.
        if let Some(cut) = out.iter_mut().find(|c| c.entity == entity) {
            cut.shifts.extend(shifts);
        } else if let Some(op) = model::operation_of(world, &entity) {
            let here = setup::effective(world, op.setup.as_deref());
            out.push(Cut { name, entity, op, here, shifts });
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
    let turns = FirstTurns::read(world);
    setups.into_iter().filter_map(|here| question_of(world, here, &steel, &cuts, &turns)).collect()
}

/// What the post gate says: one problem for each question that has no yes.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    questions(world).iter().filter(|q| !q.answered).map(|q| format!("{} - {NO_ANSWER}", q.text())).collect()
}

fn question_of(world: &World, here: &Option<String>, steel: &[Steel], cuts: &[Cut], turns: &FirstTurns) -> Option<Question> {
    let declared = here.as_deref();
    let others: Vec<&Steel> = steel.iter().filter(|f| f.setup != *here).collect();
    if others.is_empty() {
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
    let met: Vec<&Steel> = others
        .into_iter()
        .filter(|f| source != Some(f.name.as_str()))
        .filter(|f| {
            let body = Body::of(world, f);
            let struck = |cut: &Cut, path: &ClPath| body.as_ref().is_none_or(|b| meets(world, cut, path, b, turns));
            placed.iter().any(|(cut, path)| !is_on(&cut.op, &f.name) && path.as_ref().is_none_or(|p| struck(cut, p)))
        })
        .collect();
    if met.is_empty() {
        return None;
    }
    let stock = setup_stock::effective_stock_facets(world, declared).filter(|tris| !tris.is_empty());
    let state = state_of(world, &met, stock.as_deref(), &mine);
    let answered = declared.and_then(|s| setup::def_of(world, s)).is_some_and(|d| d.fixtures_off.as_ref() == Some(&state));
    let fixtures = met.into_iter().map(|f| Stands { fixture: f.name.clone(), setup: f.setup.clone().unwrap_or_default() }).collect();
    Some(Question { setup: here.clone(), fixtures, state, answered })
}

/// The steel of a fixture as the laws read it.
struct Body {
    steel: FixtureBox,
    /// None: the box is the steel. The mesh of a body that is no closed solid acquits nothing.
    mesh: Option<MeshedFixture>,
    /// The mark "stands still" of its own setup.
    still: bool,
}

impl Body {
    /// None: the fixture has no shape that can be read.
    fn of(world: &World, f: &Steel) -> Option<Self> {
        let tris = model::world_facets(world, &f.entity)?;
        if tris.is_empty() || !tris.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
            return None;
        }
        let steel = fixture::steel_box(world, &f.entity)?;
        if !Solid::new(&tris).sure() {
            return Some(Self { steel: with_no_flat_side(steel), mesh: None, still: is_still(world, f) });
        }
        Some(Self { steel, mesh: fixture::mesh_of(world, f.name.clone(), &f.entity), still: is_still(world, f) })
    }
}

fn is_still(world: &World, f: &Steel) -> bool {
    fixture::def_of(world, &f.entity).is_some_and(|d| d.fixed)
}

/// The box of an open shape. A flat one does not say how thick the steel is on that axis.
fn with_no_flat_side(mut b: FixtureBox) -> FixtureBox {
    let open = |lo: &mut f64, hi: &mut f64| {
        if *hi - *lo <= PENETRATION_MM {
            (*lo, *hi) = (*lo - MAX_FIXTURE_DIM, *hi + MAX_FIXTURE_DIM);
        }
    };
    open(&mut b.min.x, &mut b.max.x);
    open(&mut b.min.y, &mut b.max.y);
    open(&mut b.min.z, &mut b.max.z);
    b
}

/// Does each source of the operation name this body? Then the operation cuts it on purpose.
fn is_on(op: &Operation, body: &str) -> bool {
    match &op.src {
        SrcRef::Stock => false,
        SrcRef::Entity(name) => name == body,
        SrcRef::Selection(picks) => !picks.is_empty() && picks.iter().all(|p| p.entity == body),
    }
}

/// Does the path meet the fixture, by the laws that a setup has for its own fixtures?
fn meets(world: &World, cut: &Cut, path: &ClPath, body: &Body, turns: &FirstTurns) -> bool {
    // Those laws find no hit for a tool that is not there.
    if model::find_by_name(world, &cut.op.tool).and_then(|t| model::tool_of(world, &t)).is_none() {
        return true;
    }
    let (meshes, one) = (body.mesh.as_slice(), slice::from_ref(&body.steel));
    // The mark "stands still" is about the own setup of the fixture, and the post can write the
    // joints of the solver or not: a hit in one of the readings counts.
    let frames: &[_] = if body.still { &[(&[][..], one), (one, &[][..])] } else { &[(one, &[][..])] };
    let joints: &[bool] = if path.moves.iter().any(|m| m.axis.is_some()) { &[true, false] } else { &[true] };
    let hits = |steel, joints| op_hits_by(world, Some(&cut.entity), &cut.op, path, steel, meshes, joints).map_or(true, |hits| !hits.is_empty());
    frames.iter().any(|steel| joints.iter().any(|j| hits(*steel, *j))) || turns.meet(world, &cut.name, &body.steel, body.mesh.as_ref(), body.still)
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
