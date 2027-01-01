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
//! - **The program as it posts** (`posting::sections`): the sections in their order, each path with
//!   its pattern copies and the way between them, and the moves that the post script writes and no
//!   path has: the lift after a cut, each way down and across to the next one that a post of ours takes
//!   (`posting_way_in`), the first turn of a rotary operation, and the swing of the work before an index.
//! - **A pair** is a fixture of another setup that the program of this setup meets. It counts in the
//!   stock, against the stock and beside it: a cut that runs out into a jaw strikes it in each place.
//!   A fixture that nothing can meet is no pair, also when it stands in the stock.
//! - **The real way decides**, of the cutter, the shank and the holder. A clearance height under the
//!   top of a fixture that stands beside each move asks nothing.
//! - **A place that no document has**: the first rapid of a program, one after a trip home, one in a new
//!   work offset and one after a tool change come from there. A fixture over the height of that rapid
//!   asks when it stands in the stock, against it, or over the way from the stock to the first place
//!   ([`on_the_way`]). One that stands further out is named in the report and asks nothing.
//! - **The other setup does not say how the steel stands here**: it is read as steel that turns with the
//!   work and as steel that stands still on the table, whatever its own setup says.
//! - **Each steel body counts**, a vise and a plate of CamCraft as well.
//! - **What cannot be judged counts**: a body that is no closed solid is read by its box, and a flat
//!   one has no end on the axis where it is flat (#10199). One with no shape, or with a number that is
//!   not finite, always counts, and so does a path that the laws refuse, or one with no tool to read.
//!   Where the work or the head turns between two cuts, one that stands over the clearance height counts.
//! - **An operation on the fixture itself**, or on a stock that is made from it, cuts it on purpose.
//! - **The answer is for one state** ([`Question::state`]): the named bodies with their shape and
//!   place, the stock, and the program of the setup: its sections in their order, with the clearance
//!   height and the place that each one comes from. A change of one of them asks again.

use std::slice;

use camcraft_geometry::solidcraft::Sha256;
use flecs_ecs::prelude::{Entity, World};

use crate::cl::{Toolpath as ClPath, is_vertical, lattice};
use crate::fixture::{FixtureBox, MAX_FIXTURE_DIM, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::fixture_struck::op_hits_by;
use crate::geometry::{Point3, Triangle};
use crate::operation::{SrcRef, rotary_first_law::FirstTurns};
use crate::posting::sections::{ScriptOf, Section, Start, sections};
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{fixture, model, posting, setup, setup_stock};

/// What the post says after a question that nobody answered with yes.
pub const NO_ANSWER: &str = "there is no program before a person says yes (Issues: 'All are off'; MCP: confirm_fixtures_off; command line: --fixtures-off <setup>)";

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

/// What the post gate says about these fixtures.
#[derive(Debug, Default)]
pub(crate) struct Judged {
    /// One for each question that has no yes.
    pub problems: Vec<String>,
    /// The fixtures that a move from an unknown place can meet.
    pub not_judged: Option<String>,
}

/// The questions of the program that posts, one for each setup with a pair, in program order. The
/// answered ones are there too. None while the program has a refusal of its own (a path that is
/// missing or old): that one speaks first, and an answer would not outlive the new path.
#[must_use]
pub fn questions(world: &World) -> Vec<Question> {
    read(world, None).0
}

/// The questions, and the names of the fixtures that a move from an unknown place can meet.
fn read(world: &World, script: Option<&ScriptOf<'_>>) -> (Vec<Question>, Vec<String>) {
    let steel = fixtures(world);
    let Some(ops) = (!steel.is_empty()).then(|| posting::program_ops(world).ok()).flatten() else { return Default::default() };
    let all = sections(world, &ops, script);
    let mut setups: Vec<&Option<String>> = Vec::new();
    for section in &all {
        if !setups.contains(&&section.here) {
            setups.push(&section.here);
        }
    }
    let turns = FirstTurns::read(world);
    let (mut asked, mut open) = (Vec::new(), Vec::new());
    for here in setups {
        let (question, from_nowhere) = question_of(world, here, &steel, &all, &turns);
        asked.extend(question);
        from_nowhere.into_iter().for_each(|f| if !open.contains(&f) { open.push(f) });
    }
    (asked, open)
}

fn held(q: &Question) -> String {
    format!("{} - {NO_ANSWER}", q.text())
}

/// What the post gate says, for the mounted posts.
#[must_use]
pub(crate) fn judge(world: &World) -> Judged {
    let (asked, open) = read(world, None);
    let not_judged = (!open.is_empty()).then(|| {
        format!(
            "the first rapid of a program, one after a trip home, one in a new work offset and one after a tool change come from a place that the document does not state: they are not judged against these fixtures of other setups, which stand over the clearance height and beside the stock: {}",
            open.join(", ")
        )
    });
    Judged { problems: asked.iter().filter(|q| !q.answered).map(held).collect(), not_judged }
}

/// The same for a post script that is given at the post: only what the mounted posts do not ask. An
/// answer is for the mounted posts.
#[must_use]
pub(crate) fn script_problems(world: &World, script: &ScriptOf<'_>) -> Vec<String> {
    let mounted: Vec<String> = read(world, None).0.into_iter().map(|q| q.state).collect();
    let (asked, _) = read(world, Some(script));
    asked.iter().filter(|q| !q.answered && !mounted.contains(&q.state)).map(|q| format!("{} (select that post first)", held(q))).collect()
}

/// The question of a setup, and the fixtures that no judged move meets and one from an unknown place can.
fn question_of(world: &World, here: &Option<String>, steel: &[Steel], all: &[Section], turns: &FirstTurns) -> (Option<Question>, Vec<String>) {
    let declared = here.as_deref();
    let made_from = setup_stock::effective_stock_entity(world, declared).and_then(|e| model::stock_def_of(world, &e));
    let source = match &made_from {
        Some(StockShape::FromModel { source }) => Some(source.as_str()),
        _ => None,
    };
    let mine: Vec<&Section> = all.iter().filter(|s| s.here == *here).collect();
    let swings = mine.iter().any(|s| s.path.as_ref().is_ok_and(|p| p.moves.iter().any(|m| m.axis.is_some_and(|a| !is_vertical(&a)))));
    let stock = setup_stock::effective_stock_facets(world, declared).filter(|tris| !tris.is_empty());
    let (mut met, mut open): (Vec<&Steel>, Vec<String>) = (Vec::new(), Vec::new());
    for f in steel.iter().filter(|f| f.setup != *here && source != Some(f.name.as_str())) {
        let body = Body::of(world, f);
        let strikes = |s: &&Section| !is_on(&s.op, &f.name) && body.as_ref().is_none_or(|b| struck(world, s, b, turns));
        // Nobody says if it turns with the work here or stands still on the table.
        let swung = || swings && [false, true].into_iter().any(|still| posting::guest_strikes(world, &posting::Guest { here: declared, name: &f.name, entity: f.entity, still }));
        let nowhere = |b: &Body| mine.iter().filter(|s| !is_on(&s.op, &f.name) && s.comes_from_nowhere(b.steel.max.z)).copied().collect::<Vec<_>>();
        if mine.iter().any(strikes) || swung() {
            met.push(f);
        } else if let Some(from) = body.as_ref().map(nowhere).filter(|from| !from.is_empty()) {
            if body.is_some_and(|b| from.iter().any(|s| on_the_way(world, s, &b.steel, stock.as_deref()))) {
                met.push(f);
            } else {
                open.push(format!("'{}' ({})", f.name, f.setup.as_deref().unwrap_or_default()));
            }
        }
    }
    if met.is_empty() {
        return (None, open);
    }
    let state = state_of(world, &met, stock.as_deref(), &mine);
    let answered = declared.and_then(|s| setup::def_of(world, s)).is_some_and(|d| d.fixtures_off.as_ref() == Some(&state));
    let fixtures = met.into_iter().map(|f| Stands { fixture: f.name.clone(), setup: f.setup.clone().unwrap_or_default() }).collect();
    (Some(Question { setup: here.clone(), fixtures, state, answered }), open)
}

/// The steel of a fixture as the laws read it.
struct Body {
    steel: FixtureBox,
    /// None: the box is the steel. The mesh of a body that is no closed solid acquits nothing.
    mesh: Option<MeshedFixture>,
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
            return Some(Self { steel: with_no_flat_side(steel), mesh: None });
        }
        Some(Self { steel, mesh: fixture::mesh_of(world, f.name.clone(), &f.entity) })
    }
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

/// A rapid comes into this section from a place that nobody stated, under the top of this steel. Is the
/// steel in the stock, against it, or over the way from there to the first place? The tool comes over
/// the work then. On a machine that does not go over the work only steel in the stock is.
fn on_the_way(world: &World, section: &Section, steel: &FixtureBox, stock: Option<&[Triangle]>) -> bool {
    let corners = stock.unwrap_or_default().iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = section.first_places();
    let over = section.over;
    let points: Vec<Point3> = corners.chain(first.into_iter().filter(|_| over)).collect();
    let apart = |of: fn(&Point3) -> f64, grow: f64| {
        let (lo, hi) = points.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        of(&steel.max) < lo - grow || of(&steel.min) > hi + grow
    };
    let grow = if over { tool_of(world, section).map_or(0.0, |t| t.diameter.max(t.shank_d).max(t.holder_d) / 2.0) } else { -PENETRATION_MM };
    !(apart(|p| p.x, grow) || apart(|p| p.y, grow) || (!over && apart(|p| p.z, grow)))
}

fn tool_of(world: &World, section: &Section) -> Option<crate::tools::Tool> {
    model::find_by_name(world, &section.op.tool).and_then(|t| model::tool_of(world, &t))
}

/// The moves of the section beside its path, for steel that ends at Z `top`.
fn beside(world: &World, section: &Section, top: f64) -> Vec<ClPath> {
    let parts = tool_of(world, section).map_or([1.0; 3], |t| [t.flute_len, t.shank_len, t.holder_len]);
    section.beside(top, parts.into_iter().filter(|l| *l > 0.0).fold(f64::INFINITY, f64::min))
}

/// Does the section meet the fixture: with its path, or with a move that the post writes beside it?
fn struck(world: &World, section: &Section, body: &Body, turns: &FirstTurns) -> bool {
    // A copy that cannot be made counts, and so does a clearance height that cannot be read.
    let (Ok(path), true) = (&section.path, section.clearance.is_finite()) else { return true };
    let top = body.steel.max.z;
    (section.turned && top > section.clearance)
        || meets(world, section, path, body)
        || beside(world, section, top).iter().any(|way| meets(world, section, way, body))
        || turns.meet(world, &section.name, &body.steel, body.mesh.as_ref())
}

/// Does the path meet the fixture, by the laws that read the tool of a setup against its own fixtures?
fn meets(world: &World, cut: &Section, path: &ClPath, body: &Body) -> bool {
    // Those laws find no hit for a tool that is not there.
    if tool_of(world, cut).is_none() {
        return true;
    }
    let (meshes, one) = (body.mesh.as_slice(), slice::from_ref(&body.steel));
    // The post can write the joints of the solver or not, and the steel can turn with the work or stand
    // still: a hit in one of the readings counts.
    let turns = path.moves.iter().any(|m| m.rotary.is_some() || m.axis.is_some_and(|a| !is_vertical(&a)));
    let frames: &[_] = if turns { &[(&[][..], one), (one, &[][..])] } else { &[(one, &[][..])] };
    let joints: &[bool] = if path.moves.iter().any(|m| m.axis.is_some()) { &[true, false] } else { &[true] };
    let hits = |steel, joints| op_hits_by(world, Some(&cut.entity), &cut.op, path, steel, meshes, joints).map_or(true, |hits| !hits.is_empty());
    frames.iter().any(|steel| joints.iter().any(|j| hits(*steel, *j)))
}

/// The digest of what an answer is for. No name is in it, so a new name asks nothing. The numbers
/// are on the lattice of the paths, so a saved and opened document has the same digest.
fn state_of(world: &World, met: &[&Steel], stock: Option<&[Triangle]>, mine: &[&Section]) -> String {
    let mut bodies: Vec<String> = met.iter().map(|f| shape(model::world_facets(world, &f.entity).as_deref())).collect();
    bodies.sort_unstable();
    let mut all = Sha256::new();
    all.update(b"camcraft-fixtures-off-v2");
    all.update(&(bodies.len() as u64).to_le_bytes());
    bodies.iter().for_each(|b| all.update(b.as_bytes()));
    all.update(shape(stock).as_bytes());
    for section in mine {
        // The sections are in the order of the program.
        let tp = model::toolpath_of(world, &section.entity);
        all.update(&tp.as_ref().map_or(0, crate::schema::Toolpath::path_sig).to_le_bytes());
        all.update(&tp.as_ref().map_or(0, crate::schema::Toolpath::pose_sig).to_le_bytes());
        all.update(&(section.offsets.len() as u64).to_le_bytes());
        section.offsets.iter().flatten().for_each(|v| put(&mut all, *v));
        put(&mut all, section.clearance);
        all.update(&[u8::from(section.new_tool), u8::from(section.over)]);
        if let Start::At(p) = section.start {
            all.update(&[1, u8::from(section.at_top)]);
            [p.x, p.y, p.z].into_iter().for_each(|v| put(&mut all, v));
        } else {
            all.update(&[0, u8::from(section.at_top)]);
        }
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

/// What the check reads of one section of the program, for the test that holds it against the posted
/// text of each mill post.
#[doc(hidden)]
pub struct Believed {
    pub operation: String,
    pub tool: String,
    /// The path and the moves beside it, each from a place to a place.
    pub moves: Vec<[Point3; 2]>,
    /// A rapid can come in from a place that nobody stated, under `top`.
    pub from_nowhere: bool,
    /// The lowest height of such a rapid.
    pub lowest: f64,
}

/// The program for steel of any setup that ends at Z `top`.
#[doc(hidden)]
#[must_use]
pub fn believed(world: &World, top: f64) -> Vec<Believed> {
    let read = |s: Section| {
        let paths = s.path.iter().cloned().chain(beside(world, &s, top));
        let moves = paths.flat_map(|p| p.moves).map(|m| [m.from, m.to]).collect();
        Believed { operation: s.name.clone(), tool: s.op.tool.clone(), moves, from_nowhere: s.comes_from_nowhere(top), lowest: s.low() }
    };
    sections(world, &posting::program_ops(world).unwrap_or_default(), None).into_iter().map(read).collect()
}
