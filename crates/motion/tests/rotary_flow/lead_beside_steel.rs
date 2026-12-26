//! #8079 round 7: each tangent arc or line lead is judged by the caller's
//! workholding law (`LeadSteel`) before it is written, on Rotary Flow
//! (upright and leaned) and Rotary Guided (with a stock to leave).
//!
//! What the law reads must be what the program posts: every judged run of
//! moves stands in the finished program word for word when the law clears
//! it, from the plunge cylinder through the pass's first chord, or from
//! the pass end through the move that rises off it. A lead the law strikes
//! leaves lead-off's own moves, so a law that strikes them all leaves the
//! lead-off program bit for bit. The half circle and no lead ask nothing.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use std::sync::Mutex;

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::multiaxis::{rotary_flow, rotary_guided_leave, AxisControl, LeadSteel, RotaryLead};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::verify::{self, RotaryAxis, Workholding};
use camcraft_tools::holder_profile::HolderStack;

use crate::fixture::*;
use crate::rotary_guided::parts as guided;

const LEADS: [RotaryLead; 2] = [RotaryLead::TangentLine { length: 1.0 }, RotaryLead::TangentArc { radius: 0.5 }];

/// A law that keeps what it was asked and strikes every `nth` (0: none).
#[derive(Debug, Default)]
struct Asked {
    nth: usize,
    seen: Mutex<Vec<Toolpath>>,
}

impl LeadSteel for Asked {
    fn strikes(&self, path: &Toolpath) -> Option<String> {
        let mut seen = self.seen.lock().unwrap();
        seen.push(path.clone());
        (self.nth > 0 && seen.len().is_multiple_of(self.nth)).then(|| "the test's law strikes it".to_string())
    }
}

type Run<'a> = Box<dyn Fn(RotaryLead, Option<&dyn LeadSteel>) -> Toolpath + 'a>;

/// The programs: Rotary Flow upright and leaned on the helical groove,
/// Rotary Guided on a round bar with a stock to leave. (A stepdown takes
/// no lead: refused by name.)
fn programs() -> Vec<(&'static str, Run<'static>)> {
    let flow = |deg: f64| -> Run<'static> {
        Box::new(move |lead, steel| {
            let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
            let tool = ball(2.0);
            let mut q = params(&tool, Some(0.9));
            (q.pass_lead, q.steel) = (lead, steel);
            rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl { lead_deg: deg, lag_deg: 0.0, max_tilt_deg: None }).unwrap()
        })
    };
    let bar: Run<'static> = Box::new(|lead, steel| {
        let facets = guided::body(|_, _| 10.0, 0.0, 40.0, 40, 64);
        let tool = ball(4.0);
        let mut p = guided::params(&tool, Some(3.0));
        (p.pass_lead, p.steel, p.clearance) = (lead, steel, 22.0);
        rotary_guided_leave(&[guided::curve(10.0, |_| 0.0, 0.0, 40.0, 40)], &facets, &stated_axis(), &p, &AxisControl::default(), 0.4).unwrap()
    });
    vec![("flow", flow(0.0)), ("leaned flow", flow(10.0)), ("guided, stock to leave", bar)]
}

fn same(a: &Move, b: &Move) -> bool {
    let near = |p: Point3, q: Point3| (p.x - q.x).abs().max((p.y - q.y).abs()).max((p.z - q.z).abs()) < 1e-9;
    a.kind == b.kind && near(a.from, b.from) && near(a.to, b.to) && a.axis == b.axis && a.arc == b.arc && a.feed == b.feed
}

fn count(p: &Toolpath, words: &str) -> usize {
    p.notes.iter().filter(|n| n.contains(words)).count()
}

#[test]
fn the_law_reads_the_very_moves_the_program_posts_through_the_first_chord_and_the_rise() {
    for (name, run) in programs() {
        for lead in LEADS {
            let law = Asked::default();
            let on = run(lead, Some(&law));
            let free = run(lead, None);
            assert_eq!(on.moves, free.moves, "{name} {lead:?}: a law that clears every lead changes nothing");
            assert_eq!(on.notes, free.notes, "{name} {lead:?}: nor a word");
            let (mut into, mut out) = (0, 0);
            for t in law.seen.lock().unwrap().iter() {
                assert!(t.moves[0].from == t.moves[0].to && t.moves[0].axis.is_some(), "{name} {lead:?}: opened on the held pose");
                let run = &t.moves[1..];
                let at = on.moves.windows(run.len()).position(|w| w.iter().zip(run).all(|(a, b)| same(a, b)));
                let at = at.unwrap_or_else(|| panic!("{name} {lead:?}: judged but not posted: {run:?}"));
                // A lead-in: the plunge, the lead, the pass's first chord;
                // a lead-out: the lead and the feed that rises off it, so the
                // program goes on with a rapid.
                if let Some(plunge) = run.iter().position(|m| m.kind == MoveKind::Plunge) {
                    into += 1;
                    let feeds = if matches!(lead, RotaryLead::TangentLine { .. }) { 2 } else { 3 };
                    assert!(run.len() - plunge > feeds, "{name} {lead:?}: the first chord is read too: {run:?}");
                } else {
                    out += 1;
                    let next = on.moves.get(at + run.len());
                    assert!(next.is_none_or(|m| m.kind == MoveKind::Rapid), "{name} {lead:?}: the rise is read too, not {next:?}");
                }
            }
            let want = format!("{into} lead-ins and {out} lead-outs written");
            assert!(into > 0 && count(&on, &want) > 0, "{name} {lead:?}: every lead written was judged ({want}): {:?}", on.notes);
        }
    }
}

#[test]
fn a_struck_lead_leaves_lead_off_s_own_moves_and_is_named_and_counted() {
    for (name, run) in programs() {
        let off = run(RotaryLead::None, None);
        let law = Asked { nth: 1, ..Asked::default() };
        assert_eq!(run(RotaryLead::None, Some(&law)).moves, off.moves, "{name}");
        let half = RotaryLead::Tangential { radius: 1.0 };
        let (with, without) = (run(half, Some(&law)), run(half, None));
        assert_eq!((with.moves, with.notes), (without.moves, without.notes), "{name}: the half circle is main's");
        assert!(law.seen.lock().unwrap().is_empty(), "{name}: neither asks the law");
        for lead in LEADS {
            let law = Asked { nth: 1, ..Asked::default() };
            let on = run(lead, Some(&law));
            assert_eq!(on.moves, off.moves, "{name} {lead:?}: every lead struck is lead-off's program, bit for bit");
            assert_eq!(count(&on, "is not written: the test's law strikes it"), law.seen.lock().unwrap().len(), "{name} {lead:?}: each is named");
            let held = format!("{} {} lead(s) held, as they would strike the workholding", law.seen.lock().unwrap().len(), lead.name());
            assert_eq!(count(&on, &held), 1, "{name} {lead:?}: and counted: {:?}", on.notes);
            // One in two: the others stand.
            let some = Asked { nth: 2, ..Asked::default() };
            let on = run(lead, Some(&some));
            assert!(on.moves != off.moves && count(&on, "is not written: the test's law strikes it") > 0, "{name} {lead:?}");
        }
    }
}

/// The gate's own law (`verify::*_vs_workholding_held`) over one chuck
/// that turns with the part.
#[derive(Debug)]
struct Chuck(FixtureBox, HolderStack);

impl Chuck {
    fn hits(&self, path: &Toolpath) -> usize {
        let geom = ball(2.0).geom();
        let wh = Workholding { turning: &[self.0], fixed: &[], axis: Some(RotaryAxis { origin: p3(0.0, 0.0, 0.0), dir: [0.0, 0.0, 1.0] }), a_turn_short: false, chain: None };
        let spindle = Some((20.0, 60.0));
        verify::bands_vs_workholding_held(path, &geom, &self.1, &wh, spindle, 0.01).len() + verify::rapids_vs_workholding_held(path, &geom, &self.1, &wh, spindle).len()
    }
}

impl LeadSteel for Chuck {
    fn strikes(&self, path: &Toolpath) -> Option<String> {
        (self.hits(path) > 0).then(|| "it strikes the chuck".to_string())
    }
}

/// With the gate's law beside a chuck over the groove's end, no tangent
/// program strikes more than lead-off; without it, one does.
#[test]
fn no_program_strikes_a_chuck_more_than_lead_off_does_though_unjudged_leads_would() {
    let lo = groove(N_CIRC, TURNS, 0.0).iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::INFINITY, f64::min);
    let holder = HolderStack::cylinder(&ball(2.0).geom());
    let mut worse = 0;
    for (name, run) in programs().into_iter().take(2) {
        let off = run(RotaryLead::None, None);
        for k in 0..8 {
            let top = lo - 26.0 + 4.0 * f64::from(k);
            let law = Chuck(FixtureBox { min: p3(-60.0, -60.0, lo - 90.0), max: p3(60.0, 60.0, top) }, holder.clone());
            let was = law.hits(&off);
            for lead in LEADS {
                let on = law.hits(&run(lead, Some(&law)));
                assert!(on <= was, "{name} {lead:?} chuck to {top}: {on} strikes, lead-off {was}");
                worse += usize::from(law.hits(&run(lead, None)) > was);
            }
        }
    }
    assert!(worse > 0, "a lead nobody judged strikes a chuck lead-off clears");
}
