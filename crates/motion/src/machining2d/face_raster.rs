//! The Face raster's order under the user's start and exit picks (#3326,
//! design #1448): which edge row is cut first, which way the first row
//! runs, and so where the last row ends. The rows themselves are the
//! facer's own band - a pick only orders them. An exit that the row count
//! cannot reach from the start corner takes one more row at a smaller
//! stepover (`reach`, #8124) and says so; where one more row cannot help it
//! is refused by name. A pick is never moved without a note. A pick is judged again on
//! the rows that are cut (`held`): a hole or a keep-out that takes its
//! row is refused by name, never answered at a different corner.
//!
//! Provenance: our own planning rule over the serpentine (boustrophedon)
//! raster of general machining practice - the row count's parity decides
//! the side where an alternating raster ends. No vendor material consulted.

use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::path_picks::{PathPicks, PickRole};
use crate::units::{self, Unit};

use super::blend::Turn;
use super::face::FaceParams;
use super::face_rows::{band, one_more_row};
use super::gen_error::GenError;

/// The start and exit of the automatic raster (no picks): low Y first, the
/// first row running the climb direction, the exit on the high Y edge at
/// the side that row count reaches. The band is the facer's own. `None`
/// when the numbers cannot build that band. A square tool passes
/// `edge_over` of zeros; a bull nose passes its own overrun, because that
/// changes the row count.
pub(super) fn automatic_corners(
    (lo, hi): (Point2, Point2),
    tool_diameter: f64,
    stepover: f64,
    edge_over: [f64; 2],
    climb: bool,
) -> Option<(Point2, Point2)> {
    let nums = [lo.x, lo.y, hi.x, hi.y, tool_diameter, stepover, edge_over[0], edge_over[1]];
    if !nums.into_iter().all(f64::is_finite) || tool_diameter <= 0.0 || hi.x < lo.x || hi.y < lo.y {
        return None;
    }
    let r = tool_diameter * 0.5;
    let over = if hi.y - lo.y + edge_over[0] + edge_over[1] > tool_diameter { edge_over } else { [0.0; 2] };
    let rows = band(lo.y - over[0], hi.y + over[1], r, stepover).ok()?.len();
    let odd = rows % 2 == 1;
    let start = Point2::new(if climb { lo.x } else { hi.x }, lo.y);
    let exit = Point2::new(if climb != odd { lo.x } else { hi.x }, hi.y);
    Some((start, exit))
}

/// The order of the rows: the facer's automatic raster is `up` with the
/// first row running the climb direction.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Raster {
    /// The rows step from the low Y edge to the high one.
    up: bool,
    /// The first row runs from low X to high X.
    first_forward: bool,
    /// What the plan must say on the path (an exit met on its side only, a
    /// stepover other than the typed one).
    pub notes: Vec<String>,
    /// The footprint's low and high X: the sides a pick names.
    xs: (f64, f64),
    /// The start pick and its X side (`true` is low X), for `held`.
    start: Option<(Point2, bool)>,
    /// The exit pick and the X side where the last row must end.
    exit: Option<(Point2, bool)>,
    /// The outer rows of a raster that took one more row for the exit: the
    /// rows between them stand where they do for the exit point only.
    moved: Option<(f64, f64)>,
}

/// The raster of `rows` rows over the footprint box `lo..hi` at `cut_z`:
/// no pick is the automatic raster (`climb` sets the first row), to the
/// byte. A start pick takes the box corner nearest to it: its edge row is
/// cut first, away from that corner, and the rows step to the far edge.
/// An exit pick names the X side where the last row ends; with no start
/// pick the last row is also the edge row nearest the exit, so the tool
/// leaves at the exit's own corner. A pick at equal distance from two
/// sides takes the low one.
fn plan(
    picks: &PathPicks,
    (lo, hi): (Point2, Point2),
    rows: usize,
    climb: bool,
    cut_z: f64,
) -> Result<Raster, GenError> {
    if let Some(why) = picks.refusal() {
        return Err(GenError::Invalid(format!("Face: {why}")));
    }
    let low_x = |p: Point2| (p.x - lo.x).abs() <= (p.x - hi.x).abs();
    let low_y = |p: Point2| (p.y - lo.y).abs() <= (p.y - hi.y).abs();
    // An odd count ends its last row the way the first one ran.
    let odd = rows % 2 == 1;
    let start = picks.first(PickRole::Start).map(|p| p.xy);
    let exit = picks.first(PickRole::Exit).map(|p| p.xy);
    let (up, first_forward) = match (start, exit) {
        (None, None) => (true, climb),
        (Some(s), _) => (low_y(s), low_x(s)),
        // The last row runs toward the exit's side, on the exit's edge.
        (None, Some(e)) => (!low_y(e), low_x(e) != odd),
    };
    let mut notes = Vec::new();
    if let (Some(_), Some(e)) = (start, exit) {
        let ends_low_x = first_forward != odd;
        if low_x(e) != ends_low_x {
            let count = if rows == 1 { "1 row".to_owned() } else { format!("{rows} rows") };
            let side = if odd { "the side across from the start corner" } else { "the start corner's own side" };
            return Err(GenError::invalid_at(
                format!(
                    "Face: the exit point is nearest the other side - a raster of {count} from the start corner ends at {side}; clear the exit point, start at the other corner of the first row, or change the stepover (the row count)"
                ),
                Point3::new(e.x, e.y, cut_z),
            ));
        }
        if rows > 1 && low_y(e) == up {
            notes.push(
                "the exit point is nearest the first row: the raster ends on the exit point's side, at the last row".to_owned(),
            );
        }
    }
    let side = |p: Option<Point2>| p.map(|p| (p, low_x(p)));
    Ok(Raster { up, first_forward, notes, xs: (lo.x, hi.x), start: side(start), exit: side(exit), moved: None })
}

/// The lead of the note that states a stepover other than the typed one.
pub const EXIT_STEPOVER_NOTE: &str = "stepover for the exit point: ";

/// The note of a raster at the stepover `used` in place of the `typed` one
/// (mm): `rows` rows end on the other side, one more on the exit point's.
fn exit_stepover_note((typed, used): (f64, f64), rows: usize, unit: Unit) -> String {
    let ((typed, used), u) = (told_apart(typed, used, unit), unit.suffix());
    format!(
        "{EXIT_STEPOVER_NOTE}typed {typed} {u}, used {used} {u} - {rows} rows end on the other side, {} rows end on the exit point's side",
        rows + 1
    )
}

/// Two lengths (mm) as texts in `unit`: the usual three decimals of a mm, or
/// as many more as it takes to tell them apart and to give each within 1%.
fn told_apart(a: f64, b: f64, unit: Unit) -> (String, String) {
    let texts = |decimals| (units::len(a, unit, decimals), units::len(b, unit, decimals));
    let near = |text: &str, v: f64| text.parse().is_ok_and(|t| (units::from_display_unsnapped(t, unit) - v).abs() <= 0.01 * v);
    (3..9).map(texts).find(|(s, t)| s != t && near(s, a) && near(t, b)).unwrap_or_else(|| texts(9))
}

/// `note`, when it is the one about the stepover for the exit point, for a
/// page in `unit`. A path keeps the unit that its document had when it was
/// generated, and a change of the unit makes no path old: the lengths are
/// then given again in the unit of the page, from the `typed` stepover (mm).
#[must_use]
pub fn exit_stepover_in(note: &str, typed: f64, unit: Unit) -> Option<String> {
    let (_, used) = note.strip_prefix(EXIT_STEPOVER_NOTE)?.split_once(", used ")?;
    let mut words = used.split(' ');
    let (used, said, rows) = (words.next()?.parse().ok()?, words.next()?, words.nth(1)?.parse().ok()?);
    if said == unit.suffix() {
        return Some(note.to_owned());
    }
    let from = if unit == Unit::Inches { Unit::Millimeters } else { Unit::Inches };
    Some(exit_stepover_note((typed, units::from_display_unsnapped(used, from)), rows, unit))
}

/// The raster of the rows `ys` (ascending) under the picks. Where only the
/// row count keeps the last row off the exit's side (#8124), `ys` takes one
/// more row at an even, smaller stepover (`one_more_row`), and a note gives
/// the typed stepover, the used one (in `unit`) and the reason. Where one more row
/// cannot help (a face of one row, a stepover under the posting lattice, a
/// pick no planner can read), the refusal of the typed rows stands.
pub(super) fn reach(
    picks: &PathPicks,
    bounds: (Point2, Point2),
    ys: &mut Vec<f64>,
    p: &FaceParams,
    unit: Unit,
) -> Result<Raster, GenError> {
    let refused = match plan(picks, bounds, ys.len(), p.climb, p.cut_z) {
        Ok(raster) => return Ok(raster),
        Err(e) => e,
    };
    let Some((more, used)) = one_more_row(ys) else { return Err(refused) };
    let Ok(mut raster) = plan(picks, bounds, more.len(), p.climb, p.cut_z) else { return Err(refused) };
    raster.notes.insert(0, exit_stepover_note((p.stepover, used), ys.len(), unit));
    raster.moved = more.first().copied().zip(more.last().copied());
    *ys = more;
    Ok(raster)
}

impl Raster {
    /// The end of a refusal about the row `y`: another way out, where that
    /// row stands there for the exit point only (#8124).
    pub fn way_out(&self, y: f64) -> &'static str {
        if self.moved.is_some_and(|(first, last)| first < y && y < last) {
            ", or clear the exit point: it put this row here, with one more row at a smaller stepover"
        } else {
            ""
        }
    }

    /// Put the band's ascending rows and their reversal plan in cut order.
    pub fn order(&self, ys: &mut [f64], turns: &mut [Option<Turn>]) {
        if !self.up {
            ys.reverse();
            turns.reverse();
        }
    }

    /// Does row `i` (in cut order) run from low X to high X?
    pub fn forward(&self, i: usize) -> bool {
        self.first_forward == i.is_multiple_of(2)
    }

    /// Is the reversal after row `i` a left (counter-clockwise) turn? It
    /// bulges away from the footprint: left off a +X row that steps up.
    pub fn ccw(&self, i: usize) -> bool {
        self.forward(i) == self.up
    }

    /// `rho` along the step direction: where a corner arc's centre stands.
    pub fn step(&self, rho: f64) -> f64 {
        if self.up { rho } else { -rho }
    }

    /// The picks judged on the rows that level `z` cuts (#3326 review):
    /// `pieces` are the rows in cut order after the holes and the keep-out
    /// cut them short. The first piece of the first row must start on the
    /// start pick's side, and the last piece of the last row must end on
    /// the exit pick's side. A row that is taken, or cut short past its
    /// middle, would move the entry or the exit to a place that the pick
    /// did not name: refused by name, with the pick marked. No pick:
    /// nothing is judged.
    pub fn held(&self, pieces: &[Vec<(f64, f64)>], z: f64) -> Result<(), GenError> {
        let low_x = |x: f64| (x - self.xs.0).abs() <= (x - self.xs.1).abs();
        let blocked = |what: &str, row: &str, at: Point2| {
            GenError::invalid_at(
                format!(
                    "Face: the {what} point is blocked at Z {z:.3} - a hole or a protected 'Do not touch' item takes the {row} row beside it, so the raster cannot {what} at that corner; clear or move the {what} point, or free the row"
                ),
                Point3::new(at.x, at.y, z),
            )
        };
        if let Some((at, low)) = self.start
            && !pieces.first().and_then(|row| row.first()).is_some_and(|&(x0, _)| low_x(x0) == low)
        {
            return Err(blocked("start", "first", at));
        }
        if let Some((at, low)) = self.exit
            && !pieces.last().and_then(|row| row.last()).is_some_and(|&(_, x1)| low_x(x1) == low)
        {
            return Err(blocked("exit", "last", at));
        }
        Ok(())
    }

    /// Each row as (y, from, to) in cut order: the serpentine between
    /// `x_in` (low) and `x_out` (high), the first row entered `lead`
    /// farther out along its own direction.
    pub fn rows(&self, ys: &[f64], x_in: f64, x_out: f64, lead: f64) -> Vec<(f64, f64, f64)> {
        ys.iter()
            .enumerate()
            .map(|(i, &y)| {
                let (from, to) = if self.forward(i) { (x_in, x_out) } else { (x_out, x_in) };
                let led = if self.forward(i) { x_in - lead } else { x_out + lead };
                (y, if i == 0 { led } else { from }, to)
            })
            .collect()
    }
}
