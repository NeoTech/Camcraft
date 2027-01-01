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
//! - **The default is the question.** A fixture of another setup that stands in the stock of this setup,
//!   or nearer than the tools reach, is in the question: for each kind of operation and of machine.
//! - **Only a proof takes it out** (`fixture_elsewhere_proof`): no move of the program that posts
//!   (`posting::sections`) meets it. There is a proof only for what somebody read (`posting_way_read`):
//!   milling with an upright tool, on a machine with no rotary, through a mill post of ours, and not
//!   after a stop. A lathe, a wire, a stop, a rotary, a missing stock, a number that nobody can read:
//!   no proof. A new kind of operation or of post option asks by itself.
//! - **The real way decides**, of the cutter, the shank, the holder with its body, and the spindle. A
//!   clearance height under the top of a fixture that stands beside each move asks nothing.
//! - **A place that no document has**: the first rapid of a program, one after a trip home, one in a new
//!   work offset and one after a tool change come from there. There is no proof for a fixture over the
//!   height of that rapid. One that stands further out than the tools reach is named in the report.
//! - **The other setup does not say how the steel stands here**: it is read as steel that turns with the
//!   work and as steel that stands still on the table, whatever its own setup says.
//! - **Each steel body counts**, a vise and a plate of CamCraft as well.
//! - **A body that is no closed solid** is read by its box, and a flat one has no end on the axis where
//!   it is flat (#10199).
//! - **An operation on the fixture itself**, or on a stock that is made from it, cuts it on purpose.
//! - **The answer is for one state** ([`Question::state`]): the named bodies with their shape and
//!   place, the stock, and the program of the setup: its sections in their order, with the clearance
//!   height and the place that each one comes from. A change of one of them asks again.

use camcraft_geometry::solidcraft::Sha256;
use flecs_ecs::prelude::{Entity, World};

use crate::cl::lattice;
use crate::geometry::{Point3, Triangle};
use crate::operation::{SrcRef, rotary_first_law::FirstTurns};
use crate::posting::sections::{ScriptOf, Section, Start, sections};
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{fixture, model, posting, setup, setup_stock};

#[path = "fixture_elsewhere_proof.rs"]
mod proof;
use proof::{Body, Reach};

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
            "the first rapid of a program, one after a trip home, one after a stop, one in a new work offset and one after a tool change come from a place that the document does not state: they are not judged against these fixtures of other setups, which stand over the clearance height and further from the work than the tools reach: {}",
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

/// The question of a setup, and the fixtures far from its work that a move from an unknown place can meet.
///
/// The question is the default. Only a proof ([`proof::clear`]) takes a fixture out of it, or a place so
/// far away that the tools do not reach it ([`Reach`]).
fn question_of(world: &World, here: &Option<String>, steel: &[Steel], all: &[Section], turns: &FirstTurns) -> (Option<Question>, Vec<String>) {
    let declared = here.as_deref();
    let made_from = setup_stock::effective_stock_entity(world, declared).and_then(|e| model::stock_def_of(world, &e));
    let source = match &made_from {
        Some(StockShape::FromModel { source }) => Some(source.as_str()),
        _ => None,
    };
    let mine: Vec<&Section> = all.iter().filter(|s| s.here == *here).collect();
    let stock = setup_stock::effective_stock_facets(world, declared).filter(|tris| !tris.is_empty());
    let (mut met, mut open): (Vec<&Steel>, Vec<String>) = (Vec::new(), Vec::new());
    let mut reach: Option<Option<Reach>> = None;
    for f in steel.iter().filter(|f| f.setup != *here && source != Some(f.name.as_str())) {
        // An operation on the fixture itself cuts it on purpose.
        let cuts: Vec<&Section> = mine.iter().filter(|s| !is_on(&s.op, &f.name)).copied().collect();
        let body = Body::of(world, f);
        if cuts.is_empty() || proof::clear(world, stock.as_deref(), &cuts, body.as_ref(), turns).is_some() {
            continue;
        }
        let reach = reach.get_or_insert_with(|| Reach::of(world, declared, stock.as_deref(), &mine));
        let (Some(body), Some(reach)) = (body, reach) else {
            met.push(f);
            continue;
        };
        // Nobody says if it turns with the work here or stands still on the table.
        let swung = || [false, true].into_iter().any(|still| posting::guest_strikes(world, &posting::Guest { here: declared, name: &f.name, entity: f.entity, still }));
        if reach.holds(&body.steel) || cuts.iter().any(|s| proof::struck(world, s, &body, turns)) || swung() {
            met.push(f);
        } else if cuts.iter().any(|s| s.comes_from_nowhere(body.steel.max.z)) {
            open.push(format!("'{}' ({})", f.name, f.setup.as_deref().unwrap_or_default()));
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

/// Does each source of the operation name this body? Then the operation cuts it on purpose.
fn is_on(op: &Operation, body: &str) -> bool {
    match &op.src {
        SrcRef::Stock => false,
        SrcRef::Entity(name) => name == body,
        SrcRef::Selection(picks) => !picks.is_empty() && picks.iter().all(|p| p.entity == body),
    }
}

/// The digest of what an answer is for. No name is in it, so a new name asks nothing. The numbers
/// are on the lattice of the paths, so a saved and opened document has the same digest.
fn state_of(world: &World, met: &[&Steel], stock: Option<&[Triangle]>, mine: &[&Section]) -> String {
    let mut bodies: Vec<String> = met.iter().map(|f| shape(model::world_facets(world, &f.entity).as_deref())).collect();
    bodies.sort_unstable();
    let mut all = Sha256::new();
    all.update(b"camcraft-fixtures-off-v3");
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
        all.update(&[section.new_tool, section.over, section.at_top, section.read].map(u8::from));
        match section.start {
            Start::At(p) => {
                all.update(&[1]);
                [p.x, p.y, p.z].into_iter().for_each(|v| put(&mut all, v));
            }
            Start::Unknown => all.update(&[0]),
            Start::AfterStop => all.update(&[2]),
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
    /// The lowest height of such a rapid; no end below where nobody can say.
    pub lowest: f64,
}

/// The program for steel of any setup that ends at Z `top`.
#[doc(hidden)]
#[must_use]
pub fn believed(world: &World, top: f64) -> Vec<Believed> {
    let read = |s: Section| {
        let paths = s.path.iter().cloned().chain(proof::beside(world, &s, top));
        let moves = paths.flat_map(|p| p.moves).map(|m| [m.from, m.to]).collect();
        Believed { operation: s.name.clone(), tool: s.op.tool.clone(), moves, from_nowhere: s.comes_from_nowhere(top), lowest: Some(s.low()).filter(|z| !z.is_nan()).unwrap_or(f64::NEG_INFINITY) }
    };
    sections(world, &posting::program_ops(world).unwrap_or_default(), None).into_iter().map(read).collect()
}
