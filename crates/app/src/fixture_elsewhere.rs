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
//! - **A near fixture always asks**: one that stands in the stock of this setup, or nearer than the tools
//!   reach (`fixture_elsewhere_reach`). This is so for each kind of operation, machine, post and option.
//! - **There is no proof that a near fixture is clear.** A program has more in it than the document says: a
//!   stop that the post writes, an option of one run, a probe, a safe height under the top of the travel.
//!   Each way to read that was open at one of them. A yes of a person takes its place.
//! - **Further out** a fixture asks when a path, a turn of the work or the first turn of a rotary meets it,
//!   and when nobody can say how far the tools reach: no stock, a number that cannot be read, a setup with
//!   a mirrored work offset in the program. Else it asks nothing.
//! - **A place that no document has**: the first rapid of a program, one after a trip home, one in a new
//!   work offset and one after a tool change come from there. A fixture further out that stands over the
//!   height of that rapid is named in the report.
//! - **The other setup does not say how the steel stands here**: it is read as steel that turns with the
//!   work and as steel that stands still on the table, whatever its own setup says.
//! - **Each steel body counts**, a vise and a plate of CamCraft as well.
//! - **A body that is no closed solid** is read by its box, and a flat one has no end on the axis where
//!   it is flat (#10199).
//! - **An operation on the fixture itself**, or on a stock that is made from it, cuts it on purpose.
//! - **The answer is for the named fixtures** ([`Question::marks`], `fixture_elsewhere_answer`): each with its
//!   shape and its place, and for the place of the setup. Another cut, stock, machine or order asks again only
//!   when it names a fixture that the yes does not cover.

use flecs_ecs::prelude::{Entity, World};

use crate::operation::{SrcRef, rotary_first_law::FirstTurns};
use crate::posting::sections::{ScriptOf, Section, sections};
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::{fixture, model, posting, setup, setup_stock};

#[path = "fixture_elsewhere_reach.rs"]
mod reach;
use reach::{Body, Reach};
#[path = "fixture_elsewhere_answer.rs"]
mod answer;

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
    /// What a yes covers: one mark for each of `fixtures`, in the same order.
    pub marks: Vec<String>,
    /// Did a person say yes for each of them?
    pub answered: bool,
}

impl Question {
    #[must_use]
    pub fn text(&self) -> String {
        let here = self.setup.as_deref().unwrap_or("the program");
        let named: Vec<String> = self.fixtures.iter().map(|f| format!("'{}' ({})", f.fixture, f.setup)).collect();
        format!("These fixtures of other setups stand where {here} cuts, or close to it: {}. Are they all off the machine while {here} runs?", named.join(", "))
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
/// missing or old): that one speaks first, and nobody can say which fixtures the new path names.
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

/// The same for a post script that is given at the post: only where it names a fixture that the question of
/// the mounted posts does not name.
#[must_use]
pub(crate) fn script_problems(world: &World, script: &ScriptOf<'_>) -> Vec<String> {
    let mounted: Vec<String> = read(world, None).0.into_iter().flat_map(|q| q.marks).collect();
    let (asked, _) = read(world, Some(script));
    asked.iter().filter(|q| !q.answered && !q.marks.iter().all(|m| mounted.contains(m))).map(|q| format!("{} (select that post first)", held(q))).collect()
}

/// The question of a setup, and the fixtures far from its work that a move from an unknown place can meet.
///
/// Only a place so far away that the tools do not reach it ([`Reach`]) takes a fixture out of it.
fn question_of(world: &World, here: &Option<String>, steel: &[Steel], all: &[Section], turns: &FirstTurns) -> (Option<Question>, Vec<String>) {
    let declared = here.as_deref();
    let made_from = setup_stock::effective_stock_entity(world, declared).and_then(|e| model::stock_def_of(world, &e));
    let source = match &made_from {
        Some(StockShape::FromModel { source }) => Some(source.as_str()),
        _ => None,
    };
    let mine: Vec<&Section> = all.iter().filter(|s| s.here == *here).collect();
    let stock = setup_stock::effective_stock_facets(world, declared).filter(|tris| !tris.is_empty());
    // Each fixture that asks, and whether its shape can be read.
    let (mut met, mut open): (Vec<(&Steel, bool)>, Vec<String>) = (Vec::new(), Vec::new());
    let mut near: Option<Option<Reach>> = None;
    for f in steel.iter().filter(|f| f.setup != *here && source != Some(f.name.as_str())) {
        // An operation on the fixture itself cuts it on purpose.
        let cuts: Vec<&Section> = mine.iter().filter(|s| !is_on(&s.op, &f.name)).copied().collect();
        if cuts.is_empty() {
            continue;
        }
        let near = near.get_or_insert_with(|| Reach::of(world, declared, stock.as_deref(), &mine, all));
        let body = Body::of(world, f);
        let (Some(body), Some(near)) = (&body, near) else {
            met.push((f, body.is_some()));
            continue;
        };
        // Nobody says if it turns with the work here or stands still on the table.
        let swung = || [false, true].into_iter().any(|still| posting::guest_strikes(world, &posting::Guest { here: declared, name: &f.name, entity: f.entity, still }));
        if near.holds(&body.steel) || cuts.iter().any(|s| reach::struck(world, s, body, turns)) || swung() {
            met.push((f, true));
        } else if cuts.iter().any(|s| s.comes_from_nowhere(body.steel.max.z)) {
            open.push(format!("'{}' ({})", f.name, f.setup.as_deref().unwrap_or_default()));
        }
    }
    if met.is_empty() {
        return (None, open);
    }
    let marks = answer::marks(world, declared, &met, stock.as_deref(), &mine);
    let yes = declared.and_then(|s| setup::def_of(world, s)).and_then(|d| d.fixtures_off).unwrap_or_default();
    let answered = marks.iter().all(|m| yes.contains(m));
    let fixtures = met.into_iter().map(|(f, _)| Stands { fixture: f.name.clone(), setup: f.setup.clone().unwrap_or_default() }).collect();
    (Some(Question { setup: here.clone(), fixtures, marks, answered }), open)
}

/// Does each source of the operation name this body? Then the operation cuts it on purpose.
fn is_on(op: &Operation, body: &str) -> bool {
    match &op.src {
        SrcRef::Stock => false,
        SrcRef::Entity(name) => name == body,
        SrcRef::Selection(picks) => !picks.is_empty() && picks.iter().all(|p| p.entity == body),
    }
}
