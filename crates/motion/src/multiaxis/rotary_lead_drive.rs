//! The lead driver of the rotary pass kinds (#6762): where a lead
//! applies, and what happens when one is not proven. A kernel calls it
//! in place of the emitter's own opening, Lift link, retract, exit and
//! pass calls; with the lead off every call is exactly the emitter call
//! it replaces, so the program is the same, bit for bit.
//!
//! A lead applies where a Lift hop joins a pass: the opening onto the
//! first pass, every index-and-plunge onto a pass, every retract and
//! exit off one. A link that stays in the cut (a spiral seam or ramp)
//! never calls the driver, so it takes no lead. A lead the emitter
//! cannot prove (`Emitter::plan_in` / `plan_out`) is not written: the
//! pass keeps today's plunge or lift, and a note names the pass and the
//! reason.
//!
//! Provenance: our own code (#6762).

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_emit::{Emitter, LeadPlan, LeadRead, Rise};
use super::rotary_lead::reach::Reach;
use super::rotary_lead::judge::LeadSteel;
use super::rotary_lead::{Body, RotaryLead, add, scale};
use super::axis::Axis;
use super::rotary_flow::RotaryFlowParams;
use super::rotary_flow_plan::PatternMemo;
use super::rotary_leave::lay_down;
use super::rotary_ladder::AirSpec;
use super::tilt::AxisControl;
use crate::cl::Toolpath;

/// One program's lead state: the read every lead plans against, the
/// pass the tool is on, and the notes of the leads not written.
pub(super) struct Leads<'m> {
    read: Option<LeadRead<'m>>,
    kind: &'static str,
    band: Option<usize>,
    pass: usize,
    /// The last two centres of the pass just cut: its end and travel.
    tail: Option<(Point3, Point3)>,
    written: (usize, usize),
    notes: Vec<String>,
    /// The workholding law a tangent arc or line is judged by (#8079),
    /// the stock to leave its tips are laid down by, and how many it held.
    judge: (Option<&'m dyn LeadSteel>, f64),
    held: usize,
}

impl<'m> Leads<'m> {
    /// The driver for `lead` on `model`, its leads fitting under `hop`
    /// and chorded within `tol`; `kind` names the notes.
    pub(super) fn new(
        lead: RotaryLead,
        model: (&'m [Triangle], &'m [[f64; 6]]),
        hop: f64,
        tol: f64,
        kind: &'static str,
    ) -> Self {
        let read = lead.size().map(|_| LeadRead { lead, hop, model, tol, column: None, reach: None, off: None });
        Leads { read, kind, band: None, pass: 0, tail: None, written: (0, 0), notes: Vec::new(), judge: (None, 0.0), held: 0 }
    }

    /// Band `k` (1-based) begins: the notes count its passes from 1.
    pub(super) fn band(&mut self, k: usize) {
        (self.band, self.pass) = (Some(k), 0);
    }

    /// The same driver, reading the whole tool `body` over each lead
    /// too, as the tool sweeps it (Rotary Guided and Rotary Flow,
    /// `rotary_lead_column`, #7985).
    pub(super) fn with_column(mut self, body: Body) -> Self {
        if let Some(read) = self.read.as_mut() {
            read.column = Some(body);
        }
        self
    }

    /// The same driver, its tangent arc or line leads held within the
    /// stated axial span `reach` (Rotary Guided: the window and the held
    /// ends, #8079). Unstated, the span is the model's own.
    pub(super) fn within(mut self, reach: Option<Reach>) -> Self {
        if let Some(read) = self.read.as_mut() {
            read.reach = reach;
        }
        self
    }

    /// #8079: the same driver, each tangent arc or line lead judged by the
    /// caller's workholding law before it is written ([`LeadSteel`]);
    /// `leave` is the stock to leave the planned ball is grown by, which
    /// the finished program's tips are laid down by (`rotary_leave`).
    pub(super) fn judged(mut self, judge: (Option<&'m dyn LeadSteel>, f64)) -> Self {
        self.judge = judge;
        self
    }

    /// Whether the moves `run` writes from where the tool stands are clear
    /// of the workholding, or the reason a lead of them is not written.
    fn clear(&mut self, emit: &Emitter<'_>, run: impl FnOnce(&mut Emitter<'_>) -> Result<(), GenError>) -> Result<(), String> {
        let tangent = self.read.is_some_and(|r| matches!(r.lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }));
        let (Some(steel), leave) = self.judge else { return Ok(()) };
        if !tangent {
            return Ok(());
        }
        let judged = emit.trial(run).and_then(|mut path| {
            if leave != 0.0 {
                lay_down(self.kind, &mut path, leave)?;
            }
            Ok(steel.strikes(&path))
        });
        let why = match judged {
            Ok(None) => return Ok(()),
            Ok(Some(why)) => why,
            Err(e) => format!("its moves could not be judged ({e})"),
        };
        self.held += 1;
        Err(why)
    }

    /// #8079 round 4 (S2): the same driver, a leaned tangent arc or line's
    /// body read against the body of `off` - the program with the lead off
    /// ([`flow_lead_off`]) - about `ax`, ball radius `r`: the lowest and
    /// the highest station that body reaches along the axis.
    pub(super) fn against(mut self, ax: &Axis, r: f64, off: Option<&Toolpath>) -> Self {
        if let (Some(read), Some(off)) = (self.read.as_mut(), off) {
            let ahead = |u: [f64; 3], s: f64| read.column.map_or(r, |b| b.ahead(r, u, scale(ax.dir, s)));
            let span = off.moves.iter().filter_map(|m| Some((m.to, m.axis?))).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (to, u)| {
                let v = (add(to, scale(Point3::new(u[0], u[1], u[2]), r)) - ax.origin).dot(ax.dir);
                (a.min(v - ahead(u, -1.0)), b.max(v + ahead(u, 1.0)))
            });
            read.off = (span.0.is_finite() && span.1.is_finite()).then_some(span);
        }
        self
    }

    /// The read a lead plans against: a tangent arc or line's reach is
    /// the model's own span until a kind states one (#8079).
    fn bound(&mut self, emit: &Emitter<'_>) -> Option<LeadRead<'m>> {
        let read = self.read.as_mut()?;
        if read.reach.is_none() && matches!(read.lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
            read.reach = emit.span_of(read.model.0).map(Reach::model);
        }
        Some(*read)
    }

    /// Pass `k` (1-based) of the family is cut next: the notes name its
    /// every stretch (an air split, a band re-entry) "pass k", however
    /// many stretches came before (Rotary Guided).
    pub(super) fn at_pass(&mut self, k: usize) {
        self.pass = k.saturating_sub(1);
    }

    fn name(&self, pass: usize) -> String {
        match self.band {
            Some(b) => format!("pass {pass} of band {b}"),
            None => format!("pass {pass}"),
        }
    }

    /// The program's opening onto the pass `centres`.
    pub(super) fn open(&mut self, emit: &mut Emitter<'_>, centres: &[Point3]) -> Result<(), GenError> {
        let first = first_of(centres, self.kind)?;
        emit.aim(centres)?; // #7342: the plunge arrives under the first cut pose
        let Some(read) = self.bound(emit) else {
            return emit.open(first);
        };
        match emit.plan_in(read, centres, emit.clearance()) {
            Ok(plan) => {
                emit.open_above(first)?;
                let from = emit.clearance();
                self.lead_in(emit, &plan, centres, from)
            }
            Err(why) => {
                self.refused(self.pass + 1, "in", "plunge", &why);
                emit.open(first)
            }
        }
    }

    /// The Lift link from `last` onto the pass `centres` over the `cyl`
    /// cylinder.
    pub(super) fn link(&mut self, emit: &mut Emitter<'_>, last: Point3, centres: &[Point3], cyl: f64) -> Result<(), GenError> {
        let first = first_of(centres, self.kind)?;
        emit.aim(centres)?; // #7342: the plunge arrives under the first cut pose
        let Some(read) = self.bound(emit) else {
            return emit.link(last, first, cyl);
        };
        match emit.plan_in(read, centres, cyl) {
            Ok(plan) => {
                emit.index(last, first, cyl)?;
                self.lead_in(emit, &plan, centres, cyl)
            }
            Err(why) => {
                self.refused(self.pass + 1, "in", "plunge", &why);
                emit.link(last, first, cyl)
            }
        }
    }

    /// The planned lead-in onto `centres`, the tool standing over its
    /// start on the `cyl` cylinder: judged with the pass's first chord,
    /// and where it strikes, lead-off's plunge from there.
    fn lead_in(&mut self, emit: &mut Emitter<'_>, plan: &LeadPlan, centres: &[Point3], cyl: f64) -> Result<(), GenError> {
        let judged = self.clear(emit, |e| {
            e.lead(plan)?;
            e.chords(&centres[..centres.len().min(2)])
        });
        match judged {
            Ok(()) => {
                self.written.0 += 1;
                emit.lead(plan)
            }
            Err(why) => {
                self.refused(self.pass + 1, "in", "plunge", &why);
                emit.plunge_from(cyl, first_of(centres, self.kind)?)
            }
        }
    }

    /// The retract off the pass just cut (ending at `last`) onto `cyl`.
    pub(super) fn retract(&mut self, emit: &mut Emitter<'_>, last: Point3, cyl: f64) -> Result<(), GenError> {
        self.leave(emit, Rise::Hop(cyl))?;
        emit.retract(last, cyl)
    }

    /// The exit off the pass just cut (ending at `last`).
    pub(super) fn exit(&mut self, emit: &mut Emitter<'_>, last: Point3) -> Result<(), GenError> {
        self.leave(emit, Rise::Exit)?;
        emit.exit(last)
    }

    fn leave(&mut self, emit: &mut Emitter<'_>, rise: Rise) -> Result<(), GenError> {
        let (Some(read), Some((prev, last))) = (self.bound(emit), self.tail) else {
            return Ok(());
        };
        let planned = emit.plan_out(read, prev, last, rise).and_then(|plan| {
            self.clear(emit, |e| {
                e.lead(&plan)?;
                match rise {
                    Rise::Hop(cyl) => e.retract(last, cyl),
                    Rise::Exit => e.exit(last),
                }
            })?;
            Ok(plan)
        });
        match planned {
            Ok(plan) => {
                self.written.1 += 1;
                emit.lead(&plan)
            }
            Err(why) => {
                self.refused(self.pass, "out", "lift", &why);
                Ok(())
            }
        }
    }

    /// One pass's cut moves, as the emitter's `pass`.
    pub(super) fn pass(&mut self, emit: &mut Emitter<'_>, centres: &[Point3]) -> Result<(), GenError> {
        emit.pass(centres)?;
        self.track(centres);
        Ok(())
    }

    /// The continuous spiral's cut moves, as the emitter's `pass_helix`.
    pub(super) fn helix(&mut self, emit: &mut Emitter<'_>, centres: &[Point3], tol: f64) -> Result<(), GenError> {
        emit.pass_helix(centres, tol)?;
        self.track(centres);
        Ok(())
    }

    fn track(&mut self, centres: &[Point3]) {
        self.pass += 1;
        self.tail = match centres {
            [.., a, b] => Some((*a, *b)),
            _ => None,
        };
    }

    fn refused(&mut self, pass: usize, end: &str, keeps: &str, why: &str) {
        let name = self.name(pass);
        let shape = self.read.map_or("tangential", |r| r.lead.name());
        self.notes.push(format!(
            "{}: {name} keeps its {keeps} - the {shape} lead-{end} is not written: {why}",
            self.kind
        ));
    }

    /// The notes of the leads: each one not written, then the count of
    /// those written. Nothing with the lead off.
    pub(super) fn notes(self) -> Vec<String> {
        let mut notes = self.notes;
        if let Some(read) = self.read {
            let size = read.lead.size().unwrap_or(0.0);
            let (shape, unit) = match read.lead {
                RotaryLead::TangentLine { .. } => ("tangent line", "length"),
                lead => (lead.name(), "radius"),
            };
            if self.held > 0 {
                notes.push(format!(
                    "{}: {} {} lead(s) held, as they would strike the workholding or the machine cannot hold them - those passes keep lead-off's plunge or lift",
                    self.kind,
                    self.held,
                    read.lead.name()
                ));
            }
            notes.push(format!(
                "{}: {shape} leads of {size:.3} mm {unit} - {} lead-ins and {} lead-outs written",
                self.kind, self.written.0, self.written.1
            ));
        }
        notes
    }
}

/// Rotary Flow's lead driver: the tool column (#7985), and for a tangent
/// arc or line (#8079) the workholding law `p.steel` and, under a lean, the body of the same program with
/// the lead off ([`flow_lead_off`]). `(r, hop, tol)`: the ball's radius,
/// the link cylinder and the chord budget.
#[allow(clippy::too_many_arguments)] // `flow_core`'s own reads
pub(super) fn flow_leads<'m>(
    chains: &[Vec<Point3>],
    (facets, boxes): (&'m [Triangle], &'m [[f64; 6]]),
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'m>,
    c: &AxisControl,
    air: Option<AirSpec<'_>>,
    (memo, leave): (Option<&PatternMemo>, f64),
    (r, hop, tol): (f64, f64, f64),
) -> Leads<'m> {
    let ld = Leads::new(p.pass_lead, (facets, boxes), hop, tol, "Rotary Flow").with_column(Body::of(p.tool).leaving(leave)).judged((p.steel, leave));
    if !matches!(p.pass_lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
        return ld;
    }
    // A refused lead-off program is `None`: the leads are then held to
    // lead-off's body at their own join, the stricter read.
    let off = flow_lead_off(chains, facets, stock, ax, p, c, air, (memo, leave));
    ld.against(ax, r, off.as_ref())
}

/// #8079 round 4 (S2): Rotary Flow's program with the lead off, to read
/// its body's axial reach ([`Leads::against`]), when it is planned under
/// a lean; else, or where it is refused, nothing.
#[allow(clippy::too_many_arguments)] // `flow_core`'s own reads
fn flow_lead_off(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    air: Option<AirSpec<'_>>,
    (memo, leave): (Option<&PatternMemo>, f64),
) -> Option<Toolpath> {
    if c.lead_deg == 0.0 && c.lag_deg == 0.0 {
        return None;
    }
    let q = RotaryFlowParams { pass_lead: RotaryLead::None, ..*p };
    super::rotary_flow::flow_core(chains, facets, stock, ax, &q, c, air, (memo, leave)).ok().flatten()
}

fn first_of(centres: &[Point3], kind: &str) -> Result<Point3, GenError> {
    centres
        .first()
        .copied()
        .ok_or_else(|| GenError::Invalid(format!("{kind}: a pass holds no station")))
}

#[cfg(test)]
#[path = "rotary_lead_drive_tests.rs"]
mod tests;
