//! Does a strap clamp press on the stock (#8387, `seat_check`)? Its foot stands on the
//! table at a fixed height, so its strap does not follow a stock that changes: with air
//! under the strap the part is loose, and steel in the stock is not where it is drawn.
//!
//! - **The clamped face against the material under it**: the underside of the strap, from
//!   the toe to the heel block. The highest point of the stock there is the contact, so a
//!   face that slopes under the strap touches at its high end. That is quiet here.
//! - **Air holds the post when nothing else holds the stock**: no vise, chuck or mod vise
//!   that has it, no other clamp that presses on it, and no fixture with an unknown seat at
//!   it. Beside one of those it is a warning, as a lower carrier beside one that touches.
//! - **Stock in the strap holds the post**, with the depth. Material over the strap is no
//!   contact: a toe can stand in a slot.
//! - **A clamp beside the stock** can be there for a fixture. Pressed on one it is quiet,
//!   else it is a warning; a note where a vise, a chuck or a mod vise has the stock.
//! - **A touch is quiet**, within [`TOL`]. What a stock that is read to a grid cell
//!   leaves open is a warning with its number.
//!
//! Not judged here: if the strap is level, and if its foot stands on something (#8329).
//!
//! Provenance: our own geometry over `held_stock`; plain clamping practice
//! (machine-tool handbooks).

use camcraft_sim::fixture_mesh::FixtureMesh;

use super::{Finding, Level, Scene, Steel, beside, inside, is_plain};
use crate::accessory::Accessory;
use crate::fixture_carried::MESH_VISIT_BUDGET;
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::model;
use crate::schema::FixtureDef;

/// The kind of a clamp that does not press on the stock.
pub(super) const LOOSE: &str = "fixture_clamp_loose";
/// The points along each side of the contact.
const POINTS: usize = 33;

pub(super) fn is_clamp(d: &FixtureDef) -> bool {
    matches!(d.accessory, Some(Accessory::StrapClamp { .. }))
}

/// The strap as it stands: its outline from the toe to the heel block, and its
/// underside and top in Z.
struct Strap {
    plan: Plan,
    foot: Foot,
    z: Range,
    /// The clamp height of the document.
    height: f64,
}

/// How the strap stands to the stock.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Contact {
    Touches,
    /// Air under it, mm.
    Air(f64),
    /// Stock in it, mm.
    Inside(f64),
    /// No stock under it.
    Beside,
    /// The stock cannot be read there.
    Unread,
}

/// The strap of clamp `t`, or why its sizes do not give one.
fn strap(s: &Scene, t: &Steel) -> Result<Strap, &'static str> {
    let shape = "it has another shape than its sizes make";
    let Some(a @ Accessory::StrapClamp { strap_length, strap_width, strap_thickness, heel_length, clamp_height, .. }) = &t.def.accessory else {
        return Err(shape);
    };
    // An old project can keep the sizes of a clamp beside an import over it (#9682).
    let drawn = model::find_by_name(s.world, &t.name).and_then(|e| model::facets_of(s.world, &e));
    if !drawn.is_some_and(|d| a.is_drawn_as(&d)) {
        return Err(shape);
    }
    let (low, half) = (t.at.pos.z + clamp_height, 0.5 * strap_width);
    let foot = ((0.0, strap_length - heel_length), (-half, half));
    let plan = Plan::of(&t.at).ok_or("it is tilted")?;
    Ok(Strap { plan, foot, z: (low, low + strap_thickness), height: *clamp_height })
}

/// The part of `foot` that the outline of the stock is over; `None` when that is a
/// touch at most.
fn shared(s: &Scene, plan: &Plan, foot: Foot) -> Result<Option<Foot>, String> {
    let both = |a: Foot, b: Foot| {
        let cut = |r: Range, on: Range| (r.0.max(on.0), r.1.min(on.1));
        let (x, y) = (cut(a.0, b.0), cut(a.1, b.1));
        (x.1 - x.0 > 2.0 * TOL && y.1 - y.0 > 2.0 * TOL).then_some((x, y))
    };
    // First the outline of all the stock: a narrow overlap can be between two columns of
    // the grid, and only a narrow foot reads the ones next to it.
    let all = beside::outline(s, plan, (ALL, ALL))?;
    let Some(near) = all.and_then(|all| both(foot, all)) else { return Ok(None) };
    let there = match beside::outline(s, plan, near)? {
        Some(on) => both(near, on),
        None => Some(near),
    };
    Ok(there.map(|f| less(f, TOL)))
}

/// The points of a footprint in the world, its edges included.
fn points(plan: &Plan, foot: Foot) -> impl Iterator<Item = (f64, f64)> + '_ {
    let on = |r: Range, i: usize| r.0 + (r.1 - r.0) * i as f64 / (POINTS - 1) as f64;
    (0..POINTS * POINTS).map(move |k| plan.world(on(foot.0, k % POINTS), on(foot.1, k / POINTS)))
}

/// The contact of the strap within `foot`. Less than `tol` is a touch.
fn contact(s: &Scene, strap: &Strap, foot: Foot, tol: f64) -> Contact {
    let foot = match shared(s, &strap.plan, foot) {
        Ok(Some(foot)) => foot,
        Ok(None) => return Contact::Beside,
        Err(_) => return Contact::Unread,
    };
    let (low, top) = strap.z;
    let known = |high: f64| match low - high {
        gap if gap > tol => Contact::Air(gap),
        gap if gap < -tol => Contact::Inside(-gap),
        gap if gap.is_finite() => Contact::Touches,
        _ => Contact::Unread,
    };
    // The crest of the stock under the strap. Columns widen a foot that is narrower than
    // the grid, so there only a stock that is read from its own surface has one.
    let wide = |r: Range| r.1 - r.0 >= 2.0 * s.held.cell();
    let surface = !s.held.exact() && s.held.tol <= TOL;
    let crest = (surface || (wide(foot.0) && wide(foot.1))).then(|| s.held.heights(&strap.plan, foot)).flatten().map(|z| z.1);
    // With no material over the clamped face, the crest is the answer.
    if let Some(crest) = crest.filter(|z| *z <= low + tol) {
        return known(crest);
    }
    let (mut high, mut deep, mut over): (Option<f64>, f64, bool) = (None, 0.0, false);
    for (x, y) in points(&strap.plan, foot) {
        let Ok(spans) = s.held.spans_at(x, y) else { return Contact::Unread };
        for (lo, hi) in spans {
            if hi <= low + tol {
                high = Some(high.map_or(hi, |h| h.max(hi)));
            } else if lo < top - tol {
                // The shorter way out of the strap: down past it, or up past it.
                deep = deep.max((hi - low).min(top - lo));
            } else {
                over = true;
            }
        }
    }
    if deep > tol {
        return Contact::Inside(deep);
    }
    // A crest over the clamped face that no point is on.
    if let Some(crest) = crest.filter(|_| !over) {
        return known(crest);
    }
    high.map_or(Contact::Beside, known)
}

/// `foot`, less `by` on each side.
fn less(foot: Foot, by: f64) -> Foot {
    let cut = |r: Range| (r.0 + by, r.1 - by);
    (cut(foot.0), cut(foot.1))
}

/// The contact, and if the grid of the stock leaves it open.
fn read(s: &Scene, strap: &Strap) -> (Contact, bool) {
    let whole = contact(s, strap, strap.foot, TOL);
    if s.held.tol <= TOL {
        return (whole, false);
    }
    // The faces are known to a cell: the answer must be the same without the last cell
    // under the strap, and past a cell of height.
    let sure = contact(s, strap, less(strap.foot, s.held.cell()), s.held.tol);
    (whole, std::mem::discriminant(&whole) != std::mem::discriminant(&sure))
}

/// The fixture that the strap presses on: steel under it that ends at its underside.
fn pressed<'a>(s: &'a Scene, t: &Steel, strap: &Strap) -> Option<&'a Steel> {
    let low = strap.z.0;
    s.tagged.iter().filter(|o| o.name != t.name).find(|o| {
        let near = o.solid.is_some_and(|b| b.min.z < low && b.max.z >= low - TOL);
        let over = || o.footprint().is_some_and(|(plan, foot)| crate::held_stock::overlap((&strap.plan, strap.foot), (&plan, foot)));
        if !near || !over() {
            return false;
        }
        let facets = model::find_by_name(s.world, &o.name).and_then(|e| model::world_facets(s.world, &e));
        let Some(mesh) = facets.and_then(|f| FixtureMesh::build(&f).ok()) else { return false };
        let mut budget = MESH_VISIT_BUDGET;
        points(&strap.plan, less(strap.foot, TOL))
            .map_while(|(x, y)| mesh.steel_on_line(x, y, &mut budget))
            .any(|steel| steel.iter().any(|z| (z.1 - low).abs() <= TOL))
    })
}

/// A clamp and what was read of it, or why nothing was.
struct Seen<'a> {
    steel: &'a Steel,
    /// With the contact, and if the grid of the stock leaves it open.
    read: Result<(Strap, Contact, bool), &'static str>,
}

/// Can `o`, which is no strap clamp, hold the stock where the document does not know its
/// seat?
fn can_hold(s: &Scene, o: &Steel) -> bool {
    is_plain(&o.def) && beside::meets(s, o)
}

/// Judge each strap clamp. `holders`: the vises, chucks and mod vises that have the stock.
pub(super) fn judge(s: &Scene, holders: &[String], out: &mut Vec<Finding>) {
    let clamps: Vec<Seen> = s
        .tagged
        .iter()
        .filter(|t| is_clamp(&t.def))
        .map(|steel| {
            let read = strap(s, steel).map(|p| {
                let (contact, open) = read(s, &p);
                (p, contact, open)
            });
            Seen { steel, read }
        })
        .collect();
    let presses = clamps.iter().any(|c| matches!(c.read, Ok((_, Contact::Touches, false))));
    let held = !holders.is_empty() || presses || s.tagged.iter().any(|o| can_hold(s, o));
    for Seen { steel: t, read } in clamps {
        let (strap, contact, open) = match read {
            Ok(read) => read,
            Err(why) => {
                out.push(loose(s, t, format!("{why}: if it presses on the stock is not checked")));
                continue;
            }
        };
        let stock = s.held.words();
        if open && contact != Contact::Unread {
            let what = match contact {
                Contact::Air(gap) => format!("{stock} is {gap:.3} mm under its strap"),
                Contact::Inside(deep) => format!("{stock} stands {deep:.3} mm in its strap"),
                Contact::Touches => "its strap touches".into(),
                Contact::Beside | Contact::Unread => "no stock is under its strap".into(),
            };
            let read = format!("the side faces of that stock are read to {:.3} mm only. Measured: {what}", s.held.cell());
            out.push(loose(s, t, format!("if it presses on the stock is not known: {read}")));
            continue;
        }
        match contact {
            Contact::Touches => {}
            Contact::Unread => out.push(loose(s, t, format!("if it presses on the stock is not checked: {stock} cannot be read there"))),
            Contact::Inside(deep) => {
                let what = format!("{stock} stands {deep:.3} mm in its strap");
                // An uncut stock has its hold already (`inside`): one line, with the depth.
                if let Some(f) = out.iter_mut().find(|f| f.fixture == t.name && f.setup == s.setup && f.kind == inside::IN_THE_STOCK) {
                    f.what.push_str(&format!(". Measured: {what}"));
                    continue;
                }
                let mut f = s.hold(&t.name);
                (f.kind, f.what) = (inside::IN_THE_STOCK, what);
                f.refusal = Some("correct its clamp height, or move it to where its strap lies on the stock".into());
                out.push(f);
            }
            Contact::Air(gap) => out.push(air(s, t, &strap, gap, held)),
            Contact::Beside => {
                if pressed(s, t, &strap).is_some() {
                    continue;
                }
                let what = "it does not press on the stock: no stock is under its strap";
                if !holders.is_empty() {
                    out.push(super::note(s, t, what));
                    continue;
                }
                let far = beside::beside(s, t);
                let far = if far > TOL { format!(", and the stock is {far:.3} mm beside it") } else { String::new() };
                out.push(loose(s, t, format!("{what}{far}. Check what holds the stock")));
            }
        }
    }
}

/// The finding on clamp `t` with `gap` mm of air under its strap. `held`: something else
/// has the stock.
fn air(s: &Scene, t: &Steel, strap: &Strap, gap: f64, held: bool) -> Finding {
    let what = format!("its strap is {gap:.3} mm over {}, so it does not press on it", s.held.words());
    let height = strap.height - gap;
    let mut cure = "move it to where its strap lies on the stock".to_owned();
    if height > TOL {
        cure = format!("set its clamp height to {height:.3} mm, or {cure}");
    }
    if let Some(o) = pressed(s, t, strap) {
        return loose(s, t, format!("{what}: it presses on '{}'. Check what holds the stock", o.name));
    }
    if held {
        return loose(s, t, format!("{what}. To clamp there, {cure}"));
    }
    let mut f = s.hold(&t.name);
    (f.kind, f.what) = (LOOSE, format!("{what}, and nothing else is shown to hold the stock"));
    f.refusal = Some(cure);
    f
}

/// A warning on clamp `t`.
fn loose(s: &Scene, t: &Steel, what: String) -> Finding {
    let mut f = s.unchecked(&t.name, what);
    (f.level, f.kind) = (Level::Unchecked, LOOSE);
    f
}
