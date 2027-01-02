//! Do the jaws have a flat face of the stock between them (#9743, `seat_check`)? A
//! block that is not square to them touches each jaw on one edge. The two edges push
//! past each other, so the part turns or comes out under the cut.
//!
//! - **The contact decides, not the angle.** On each jaw it is the length along the
//!   jaws where the stock is within the contact of the seat check ([`Held::tol`]).
//! - **A turn must open the jaws.** To turn the stock one way presses the far end of
//!   one contact against the near end of the other. The distance between these ends
//!   is the lever ([`LEVER`]), and each way needs one. Two flat faces have it, and so
//!   does a flat face over a point, and a round: its two lines are opposite each other.
//!   Two edges that are apart along the jaws have it one way only, and two sharp
//!   edges that are opposite each other have none.
//! - **A turn that is very small does not count** ([`SETTLES`]): the closing jaws turn the
//!   stock until a side of it lies flat, and it stands. On two opposite corners it never does.
//! - **A round from a mesh has flats** that can miss each other. It is a round when
//!   its contacts are near opposite ([`APART`]) and no contact is a sharp edge ([`TURN`]).
//! - **A stock that ends in the jaws is no edge.** A flat side with its last 0.05 mm between
//!   the jaws has no lever there, but the small grip says that (#8587). So a contact at the
//!   end of a jaw is read a little past that end ([`PAST`]).
//! - **Only what is proved is a hold.** A stock that is known to a grid cell has the widest
//!   contact that it can have, and a casting whose faces are less even than they are out
//!   of square ([`uneven`]) stays as the other rules of the seat check have it.
//! - Not judged here: a nest, whose walls hold the part, and a stock that is tipped
//!   about the length of the jaws.
//!
//! Provenance: our own geometry over the faces of `held_stock`. A part that turns to
//! its narrowest width between flat jaws, and two contacts that hold when their line is
//! in both friction cones, are public knowledge of grasp mechanics (Goldberg 1993,
//! Nguyen 1988).

use crate::held_stock::{Held, Jaw, Outline, Plan, Range, TOL};

/// The least lever that keeps the stock from a turn, mm. Two edges of a hexagon bar that
/// are opposite each other have 0.07 mm, a round of 2 mm has 0.4 mm.
const LEVER: f64 = 10.0 * TOL;
/// The most that the two contacts of a round are apart along the jaws, for each mm
/// between the jaws: one side of a round with 12 flats (the tangent of 15 degrees).
const APART: f64 = 0.27;
/// How far under the contact the shape of a round is read, for each mm between the jaws.
const DEPTH: f64 = 0.02;
/// The most that the outline of a round turns at a contact, in degrees: 30 from flat to
/// flat of one with 12 flats. An octagon has 45 at its edge, and a block 90.
const TURN: f64 = 33.0;
/// A side is a casting's when it goes down by no more than this many times what its
/// middle point lies under it.
const UNEVEN: f64 = 4.0;
/// The most that the side of a casting leans to the jaw, in degrees. With points 5 to 50 mm
/// apart and up to 3 mm deep, a side of 100 mm needs up to 1.6. A side with a relief in its
/// middle looks as uneven at each angle, and it stands on its lands.
const LEANS: f64 = 3.0;

/// How far past the end of a jaw the stock is read, mm, when its contact is at that end.
const PAST: f64 = 1.0;

/// The most that the jaws turn a stock that they hold until it stands, in degrees. The high
/// points of a casting need 0.03 to 0.11; a block at 0.5 is on two edges (#9743).
const SETTLES: f64 = 0.12;

/// How the word on two edges starts.
pub(crate) const TWO: &str = "the jaws touch the stock on two ";

/// The face of one jaw: its heights, and its length along the frame of the vise.
#[derive(Clone, Copy)]
pub(super) struct Face {
    pub z: Range,
    pub wide: Range,
}

/// What to say when the stock touches the two jaws `faces` (on the side of -y of `plan`,
/// and of +y) on edges only; `None` when they hold it, or do not both reach it.
///
/// # Errors
/// The exact stock cannot be read.
pub(super) fn on_edges(held: &Held, plan: &Plan, faces: [Face; 2]) -> Result<Option<String>, String> {
    #[cfg(test)]
    if tests::UNREAD.get() {
        return Err("no body".into());
    }
    let jaws = [(-1.0, faces[0]), (1.0, faces[1])].map(|(side, f)| Jaw { held, plan, side, z: f.z, wide: f.wide });
    if held.exact() && held.cut() && flat(held, plan, jaws)? {
        return Ok(None);
    }
    let (Some(low), Some(high)) = (jaws[0].outline(DEPTH)?, jaws[1].outline(DEPTH)?) else { return Ok(None) };
    let (a, b) = (low.along(held.tol), high.along(held.tol));
    if holds(a, b) {
        return Ok(None);
    }
    let (wide, middle) = (low.top + high.top, |r: Range| 0.5 * (r.0 + r.1));
    let apart = (middle(a) - middle(b)).abs();
    let depth = (DEPTH * wide).max(2.0 * held.tol);
    // A round whose contact is near the end of the jaws goes on past them.
    let blunt = |jaw: &Jaw, o: &Outline, on: Range| -> Result<bool, String> {
        let round = o.along(depth);
        let round = past_the_end(jaw, o, round, APART * wide)?.map_or(round, |w| w.along(w.top - o.top + depth));
        let slope = |run: f64| depth.atan2(run).to_degrees();
        Ok(slope(middle(on) - round.0) + slope(round.1 - middle(on)) <= TURN)
    };
    if apart <= APART * wide && blunt(&jaws[0], &low, a)? && blunt(&jaws[1], &high, b)? {
        return Ok(None);
    }
    let turn = settles(&low, &high);
    if turn.is_some_and(|t| t.abs() <= SETTLES) {
        return Ok(None);
    }
    for (jaw, o) in jaws.iter().zip([&low, &high]) {
        if uneven(jaw, o, -1.0)? || uneven(jaw, o, 1.0)? {
            return Ok(None);
        }
    }
    let on_it = |jaw: &Jaw, o: &Outline, on: Range| -> Result<Range, String> {
        let wider = past_the_end(jaw, o, on, PAST + 2.0 * held.tol)?;
        Ok(wider.map_or(on, |w| w.along(w.top - o.top + held.tol)))
    };
    if holds(on_it(&jaws[0], &low, a)?, on_it(&jaws[1], &high, b)?) {
        return Ok(None);
    }
    let off = turn.map_or_else(String::new, |t| {
        let way = if t < 0.0 { "clockwise" } else { "counterclockwise" };
        format!(" ({:.2} degrees {way} to a flat face, seen from above)", t.abs())
    });
    Ok(Some(if apart < LEVER {
        format!("{TWO}sharp edges only, opposite each other, so it can turn between them{off}")
    } else {
        format!("{TWO}edges only, {apart:.3} mm apart along the jaws, so it can turn between them{off}")
    }))
}

/// Do the contacts `a` and `b` have a lever each way?
fn holds(a: Range, b: Range) -> bool {
    (a.1 - b.0).min(b.1 - a.0) >= LEVER
}

/// The outline read `more` past each end of the jaw that `on` reaches, when the stock is
/// no higher there: what ends at the jaw can go on past it. `None`: `on` ends in the jaw,
/// or the stock past it is higher.
///
/// # Errors
/// The exact stock cannot be read.
fn past_the_end(jaw: &Jaw, o: &Outline, on: Range, more: f64) -> Result<Option<Outline>, String> {
    let near = TOL + if jaw.held.exact() { 0.0 } else { jaw.held.cell() };
    let at = |it: bool| if it { more } else { 0.0 };
    let (low, high) = (at(on.0 <= jaw.wide.0 + near), at(on.1 >= jaw.wide.1 - near));
    if low + high == 0.0 {
        return Ok(None);
    }
    let wider = Jaw { wide: (jaw.wide.0 - low, jaw.wide.1 + high), ..*jaw }.outline(DEPTH)?;
    Ok(wider.filter(|w| w.top - o.top <= jaw.held.tol))
}

/// The least turn after which the stock stands between the jaws, in degrees, counterclockwise
/// from above when it is positive. The width
/// between them is least where a side lies flat on a jaw, so closing jaws bring it there.
/// `None` when the outlines do not show such a turn: they are read near the jaws only.
fn settles(low: &Outline, high: &Outline) -> Option<f64> {
    let flat = low.turns().map(|t| -t).chain(high.turns());
    let there = flat.filter(|t| holds(low.turned(-t), high.turned(*t)));
    there.map(f64::to_degrees).min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// Do the lines of the grid already show two contacts of a cut stock that hold it? Most
/// jobs do, and this asks one read a line. A summit between two lines can be missed, so
/// the lever is one cell longer here: two edges do not have it.
fn flat(held: &Held, plan: &Plan, jaws: [Jaw; 2]) -> Result<bool, String> {
    let cell = held.cell();
    let mut on = [(0.0, 0.0); 2];
    for (jaw, on) in jaws.iter().zip(&mut on) {
        let Some(faces) = held.faces(plan, jaw.z, jaw.wide)? else { return Ok(false) };
        let top = if jaw.side < 0.0 { -faces.0 } else { faces.1 };
        match jaw.lines_at(top - held.tol)? {
            Some(r) => *on = r,
            None => return Ok(false),
        }
    }
    let [a, b] = on;
    Ok((a.1 - b.0).min(b.1 - a.0) >= LEVER + cell)
}

/// Is the side of the stock that goes from its contact toward `way` less even than it is
/// out of square? The high points of a casting are two edges too, but the jaws find others
/// after a turn of less than its unevenness.
fn uneven(jaw: &Jaw, o: &Outline, way: f64) -> Result<bool, String> {
    let Some([p, q]) = o.side(way) else { return Ok(false) };
    if (p.1 - q.1).atan2((q.0 - p.0).abs()).to_degrees() > LEANS {
        return Ok(false);
    }
    let parts = || (1..8).map(|k| f64::from(k) / 8.0);
    let reads = jaw.reads(parts().map(|s| p.0 + s * (q.0 - p.0)))?;
    let line = parts().map(|s| p.1 + s * (q.1 - p.1));
    let mut under: Vec<f64> = line.zip(reads).map(|(line, out)| out.map_or(f64::INFINITY, |out| line - out)).collect();
    under.sort_by(f64::total_cmp);
    // Two places on the line are the lands of a face with a slot in it.
    Ok(under[1] > TOL && p.1 - q.1 <= UNEVEN * under[3])
}

/// The words on the grip `read` by [`on_edges`], and what the user can do about it.
pub(super) fn said(read: Result<Option<String>, String>) -> Option<(String, &'static str)> {
    match read {
        Ok(why) => why.map(|why| (why, SQUARE)),
        // A turn does not help here.
        Err(why) => Some((format!("its grip cannot be judged: {why}"), "the stock at the jaws must be read first")),
    }
}

/// What the user can do about it.
pub(super) const SQUARE: &str = "turn the part or the vise until the jaws lie on a flat face of the stock, or opposite each other on a round one";

#[cfg(test)]
mod tests {
    use super::{SQUARE, said};
    use crate::commands::{History, InsertVise, SetStock, VisePlacement};
    use crate::seat_check::{Level, findings};

    thread_local! {
        /// The edge read fails, as when a line of the model costs too many reads.
        pub(super) static UNREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// #9743: an own block in a vise that stands `under` it. The findings with an edge read
    /// that fails.
    fn unread_at(under: f64) -> Vec<(Level, String)> {
        let (world, mut h) = (crate::world::new_world(), History::default());
        let shape = crate::stock::StockShape::Box { dx: 100.0, dy: 60.0, dz: 50.0 };
        h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
        let p = crate::vise::size("125 mm").expect("125 mm").half_open().with_opening(60.0);
        let pos = crate::geometry::Point3::new(0.0, 30.0, -under);
        let at = crate::schema::Location { pos, ..Default::default() };
        h.execute(&world, InsertVise::new(&world, &p, None, VisePlacement::At(at)).expect("vise"));
        UNREAD.set(true);
        let all = findings(&world).into_iter().map(|f| (f.level, f.what)).collect();
        UNREAD.set(false);
        all
    }

    /// Early read 8293418363: the error came back before the older holds were written, and a
    /// vise at a wrong height was "not checked" only.
    #[test]
    fn a_grip_that_cannot_be_read_hides_no_other_hold() {
        let all = unread_at(5.0);
        assert!(all.len() == 1 && all[0].0 == Level::Hold && all[0].1.contains("5.000 mm over"), "{all:?}");
        let all = unread_at(0.0);
        assert!(all.len() == 1 && all[0].1.contains("no body"), "{all:?}");
    }

    /// A stock that cannot be read is not turned to a flat face.
    #[test]
    fn a_grip_that_cannot_be_read_has_its_own_advice() {
        assert_eq!(said(Ok(None)), None);
        assert_eq!(said(Ok(Some("two edges".into()))), Some(("two edges".into(), SQUARE)));
        let (what, advice) = said(Err("no body".into())).expect("said");
        assert!(what.contains("cannot be judged: no body") && advice != SQUARE, "{what}: {advice}");
    }
}
