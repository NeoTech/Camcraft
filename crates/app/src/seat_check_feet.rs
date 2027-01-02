//! What a top has of the stock (#8587), over each of its feet.
//! Provenance: our own design over the contact of `seat_check_grip`.

use super::{Contact, ENOUGH, Grip, region, round, scan};
use crate::held_stock::{Foot, Plan, TOL};
use crate::seat_check::Scene;

/// What a top at the height `z`, with the feet `feet`, has of the stock: the best of its
/// feet that touch.
pub(in crate::seat_check) fn of_feet(s: &Scene, plan: &Plan, z: f64, feet: &[Foot]) -> Grip {
    let seen = |f: &&Foot| s.held.heights(plan, **f).is_some_and(|h| (h.0 - z).abs() <= s.held.tol);
    best(feet.iter().filter(seen).map(|f| at_foot(s, plan, z, *f))).unwrap_or(Grip::Held)
}

/// What feet that the columns see no stock over have of it (#9505): a stock that is read in
/// columns can lose a sliver there, and its own material still stands. `None`: none of the
/// stock touches them.
pub(in crate::seat_check) fn of_unseen_feet(s: &Scene, plan: &Plan, z: f64, feet: &[Foot]) -> Option<Grip> {
    let touches = |f: &&Foot| [0, 1].into_iter().any(|of| !contact(s, plan, z, **f).pieces(of, ENOUGH).is_empty());
    best(feet.iter().filter(touches).map(|f| at_foot(s, plan, z, *f)))
}

/// The grip of the best of `all`: one foot that holds is enough.
fn best(all: impl Iterator<Item = Grip>) -> Option<Grip> {
    all.reduce(|a, b| match (a, b) {
        (Grip::Held, _) | (_, Grip::Held) => Grip::Held,
        (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.max(b)),
        (g @ Grip::Small(_), _) | (_, g) => g,
    })
}

/// The contact of a foot on a top at the height `z`.
fn contact<'a>(s: &'a Scene<'a>, plan: &'a Plan, z: f64, foot: Foot) -> Contact<'a> {
    let film = s.held.tol;
    Contact { s, plan, foot, z: (z - film, z + film), band: (z - film, z + film + 4.0 * TOL), top: Some(z) }
}

/// What one foot `f` that touches has of the stock.
fn at_foot(s: &Scene, plan: &Plan, z: f64, f: Foot) -> Grip {
    // A round that lies along this foot touches it in the line of its side (#9505).
    if round::lies_along(&s.held, plan, z, f) {
        return Grip::Held;
    }
    let c = contact(s, plan, z, f);
    // The contact of the stock itself, along and across. The section at `u` is read where
    // the stock touches over the other way, never at fixed places of the foot: a short
    // contact on a wide plate is between those.
    let on = [c.pieces(0, ENOUGH), c.pieces(1, ENOUGH)];
    // Is there material `d` mm over the top, over the contact in the section at `u`?
    let deep = |of: usize, u: f64, d: f64| {
        on[1 - of].iter().flat_map(|r| (0..17).map(move |k| r.0 + (r.1 - r.0) * (f64::from(k) + 0.5) / 17.0)).any(|v| {
            let (x, y) = if of == 0 { plan.world(u, v) } else { plan.world(v, u) };
            s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(|p| p.0 <= z + d && z + d <= p.1))
        })
    };
    // A foot that is itself narrow says its own width: that is all the stock stands on.
    let shadows = Grip::worst([0, 1].into_iter().map(|of| c.grip(&on[of], |u, d| deep(of, u, d))));
    // Where a shadow is narrow, its own reading has said what the contact is.
    let wide = on.iter().all(|p| scan::sum(p) > ENOUGH);
    if shadows == Grip::Held && wide { region::of_region(&c, [f.0, f.1]) } else { shadows }
}
