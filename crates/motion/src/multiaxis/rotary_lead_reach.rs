//! How far along the axis a tangent arc or tangent line lead may reach
//! (#8079, the pre-review's blocker): no point of the lead - its moves,
//! its plunge and rise, and its moves across in the air - stands past
//! the part's axial ends. Those ends are the model's own ends, clipped
//! by a stated axial window; at a model end the stated stock goes on
//! past (a held end), the note says so.
//!
//! Past an end there is nothing the proofs read: the stock held past it
//! and the chuck are not in the model, so a lead that ran there would be
//! unproven. A lead that would is not written; the pass keeps its plunge
//! or its lift and the note names the pass, the end and the reach.
//!
//! One end is let further (the user's ruling on #8652): at a FREE end of
//! Rotary Guided - the model's own end, with no stock stated past it -
//! a lead may reach past the end as far as the half circle that fits at its join already does, half the room
//! between the join and the hop: `0.5 * (hop - rho)`, where `rho` is the
//! join's radius as `cyl_of` reads it. With a lateral shift that is the
//! height along the shifted radial, a hair under the join's true
//! distance from the axis `hypot(rho, shift)`, so the reach read against
//! the true distance can run up to about 0.005 mm further (a 1 mm shift
//! at ball 4 and hop 18). A window's end and a held end stay strict, and
//! Rotary Flow states no free end (`Reach::model`). Workholding is not
//! read here: `rotary_lead_judge` hands each lead to the post gate's law.
//!
//! The half circle is not read here: its program is the one it posted
//! before #8079, bounded by the hop fit to about half the hop over the
//! pass, and it stays bit for bit as it was.
//!
//! The same holds inside the part, below the pass (round 2's blocker):
//! where a pass starts or ends on the rounded edge of an air gap, its
//! tangent points in toward the axis, and a tangent line run along it
//! goes as deep as its length allows, into stock that may stand in the
//! gap and that no proof reads; a tangent arc there dips by up to its
//! radius. So no move of a tangent arc or line may come nearer the axis
//! than its join with the pass ([`floor`]), read over each move, not only
//! at its ends: a straight move between two points that stand over the
//! join can still pass under it. Along a radial ring, groove or bar face
//! the tangent is level and every move of either shape stands at or over
//! the join. With a lateral shift it is not: the lead runs along the
//! flat's offset plane toward the flat's foot and comes under its join
//! (on a 12-flat ring with a 1 mm shift, 54 of 120 tangent leads, by
//! 0.001 to 0.097 mm), and a pass that slopes at its end (the groove's
//! passes 2 and 5) dives too. Those leads are refused by name and the
//! pass keeps its plunge or lift: lead-off's program there.
//!
//! Provenance: our own code (#8079); no vendor material consulted.

use super::RotaryLead;

#[cfg(test)]
#[path = "rotary_lead_reach_tests.rs"]
mod tests;

/// The float allowance of the reach, mm: a lead point on the end plane
/// stands at the end.
const EPS: f64 = 1e-6;

/// What stands at one axial end of the cut, for the note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::multiaxis) enum End {
    /// The model's own end, no stock stated past it.
    Model,
    /// The model's end, the stated stock going on past it.
    Held,
    /// The end of the stated axial window, inside the model.
    Window,
    /// Rotary Guided's model end with no stock stated past it: a lead
    /// may reach past it as far as the half circle at its join does.
    Free,
}

impl End {
    fn words(self) -> &'static str {
        match self {
            End::Model => "the model's end",
            End::Held => "the model's end, where the stock is held past it",
            End::Window => "the stated axial window's end",
            End::Free => "the model's free end",
        }
    }
}

/// The axial span a lead stays within: stations `lo` to `hi`, mm along
/// the axis, as `cyl_of` reads them, and what stands at each end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::multiaxis) struct Reach {
    pub lo: (f64, End),
    pub hi: (f64, End),
}

impl Reach {
    /// The model's own span, no window or stock stated (Rotary Flow).
    pub(in crate::multiaxis) fn model((lo, hi): (f64, f64)) -> Reach {
        Reach { lo: (lo, End::Model), hi: (hi, End::Model) }
    }

    /// The cut's span `cut` (the model's span `model` clipped by the
    /// stated window) and the stated stock's span, if any.
    pub(in crate::multiaxis) fn stated(model: (f64, f64), cut: (f64, f64), stock: Option<(f64, f64)>) -> Reach {
        let end = |at: f64, m: f64, past: bool| {
            if at != m {
                End::Window
            } else if past {
                End::Held
            } else {
                End::Free
            }
        };
        let (s_lo, s_hi) = stock.unwrap_or((model.0, model.1));
        Reach {
            lo: (cut.0, end(cut.0, model.0, s_lo < model.0 - EPS)),
            hi: (cut.1, end(cut.1, model.1, s_hi > model.1 + EPS)),
        }
    }

    /// Every station `vs` of a tangent arc or tangent line lead within
    /// the span - past a free end, within `free` mm of it - or the reason
    /// (the point farthest past what is let) it is not. The half circle
    /// and no lead pass unread.
    pub(in crate::multiaxis) fn holds(&self, lead: RotaryLead, free: f64, vs: impl IntoIterator<Item = f64>) -> Result<(), String> {
        if !matches!(lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
            return Ok(());
        }
        let let_past = |end: End| if end == End::Free { free.max(0.0) } else { 0.0 };
        let (mut worst, mut at) = (EPS, None);
        for v in vs {
            if v.is_nan() {
                return Err(format!("the {} lead does not read an axial station", lead.name()));
            }
            for (past, end) in [(self.lo.0 - v, self.lo), (v - self.hi.0, self.hi)] {
                if past - let_past(end.1) > worst {
                    (worst, at) = (past - let_past(end.1), Some((v, past, end)));
                }
            }
        }
        let Some((v, past, (e, what))) = at else { return Ok(()) };
        let law = if what == End::Free {
            format!("a lead reaches past a free end no farther than the half circle at its join, {:.3} mm", let_past(what))
        } else {
            "a lead stays within the part's axial ends".to_string()
        };
        Err(format!(
            "the {:.3} mm {} lead reaches axial station {v:.3} mm, {past:.3} mm past {} at {e:.3} mm - {law}",
            lead.size().unwrap_or(0.0),
            lead.name(),
            what.words()
        ))
    }

    /// #8079 round 4 (S2): under a lean the tool's body stands along the
    /// axis past its ball centre by more than its radius, so a lead whose
    /// centres keep within a strict end can still carry the body past it.
    /// Each read is `(v, lo, hi)`: a ball centre's station, and how far
    /// the body stands past it toward the low and the high end at its
    /// pose (`Body::ahead`). Past a strict end the lead's body may stand
    /// no farther than lead-off's body does - `off`, the lowest and the
    /// highest station it reaches; within the end it may stand anywhere.
    /// A free end is read by [`Self::holds`] alone. The reason names the
    /// end and both reaches.
    pub(in crate::multiaxis) fn body_holds(&self, lead: RotaryLead, reads: impl IntoIterator<Item = (f64, f64, f64)>, off: (f64, f64)) -> Result<(), String> {
        if !matches!(lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
            return Ok(());
        }
        // A reach that does not read poisons its end (`f64::max` would drop it).
        let top = |a: f64, b: f64| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) };
        let got = reads
            .into_iter()
            .map(|(v, lo, hi)| (self.lo.0 - (v - lo), v + hi - self.hi.0))
            .fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |(a, b), (l, h)| (top(a, l), top(b, h)));
        let was = (self.lo.0 - off.0, off.1 - self.hi.0);
        for (g, w, (e, what)) in [(got.0, was.0, self.lo), (got.1, was.1, self.hi)] {
            if what == End::Free {
                continue;
            }
            if g.is_nan() || w.is_nan() {
                return Err(format!("the {} lead's tool body does not read an axial reach", lead.name()));
            }
            if g > w.max(0.0) + EPS {
                return Err(format!(
                    "under the lean the {:.3} mm {} lead's tool body reaches {g:.3} mm past {} at {e:.3} mm, {:.3} mm farther than lead-off's body - \
                     a lead's body stays within lead-off's reach past a strict end",
                    lead.size().unwrap_or(0.0),
                    lead.name(),
                    what.words(),
                    g - w.max(0.0)
                ));
            }
        }
        Ok(())
    }
}

/// #8079 (round 2's blocker): every move of a tangent arc or line lead,
/// at its least distance `rs` from the axis, stands at or over its join's
/// distance `join`; or the reason (the deepest move) it does not. The
/// half circle and no lead pass unread.
pub(in crate::multiaxis) fn floor(lead: RotaryLead, join: f64, rs: impl IntoIterator<Item = f64>) -> Result<(), String> {
    if !matches!(lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
        return Ok(());
    }
    let mut low = join;
    for r in rs {
        if r.is_nan() || join.is_nan() {
            return Err(format!("the {} lead does not read a radius", lead.name()));
        }
        low = low.min(r);
    }
    if join - low <= EPS {
        return Ok(());
    }
    Err(format!(
        "the {:.3} mm {} lead dives to R {low:.3} mm, {} nearer the axis than its join with the pass at R {join:.3} mm - \
         a lead stays at or over its join's radius, as stock no proof reads may stand under it",
        lead.size().unwrap_or(0.0),
        lead.name(),
        depth(join - low)
    ))
}

/// A dive's depth for the note: three decimals, or "less than 0.001 mm"
/// for a dive the three decimals would print as nothing (round 3's N2).
fn depth(d: f64) -> String {
    if d < 0.0005 { "less than 0.001 mm".to_string() } else { format!("{d:.3} mm") }
}
