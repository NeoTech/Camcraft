//! #8908: the one home of the question "is this path one plain touch?". Only such a path
//! is raised over the stock beside its block, and only such a path is read as raised at
//! the post. Each other path of "Probe work offset" is the one of `main`: a touch of a
//! side (a face along X or Y, an edge, a corner, a bore, a boss, a rectangular boss or
//! pocket), and a path that goes down at more than one place.
//!
//! The answer comes from the path, so it is the same for the path that a generation is
//! about to make, for the one on record, and for the one in a file.
//!
//! Provenance: our own design over the moves of `probing::probe_cycle`.

use super::probe_way_down::Way;
use crate::cl::Toolpath;
use crate::geometry::Point3;

/// Two places that are less than this apart are one place, mm.
const SAME: f64 = 1e-6;

/// The way of `path`, when it is one plain touch: all of it stands over one place, and
/// each touch searches straight down there. `None` for each other path.
pub(super) fn way(path: &Toolpath) -> Option<Way> {
    let (start, first) = (path.start()?, path.probes.first()?);
    let over = |p: Point3| (p.x - start.x).abs() < SAME && (p.y - start.y).abs() < SAME;
    let down = path.probes.iter().all(|t| path.moves.get(t.index).is_some_and(|m| over(t.target) && t.target.z < m.to.z));
    let one_place = path.moves.iter().all(|m| over(m.from) && over(m.to));
    let touch = path.moves.get(first.index)?.to;
    (down && one_place).then_some(Way { touch, low: first.target.z, start: start.z })
}

/// `path` with its start, and each other point at that height, at `z`.
pub(super) fn starting_at(path: &Toolpath, z: f64) -> Toolpath {
    let mut path = path.clone();
    let Some(from) = path.start().map(|p| p.z) else { return path };
    for p in path.moves.iter_mut().flat_map(|m| [&mut m.from, &mut m.to]).filter(|p| p.z == from) {
        p.z = z;
    }
    path
}

/// Whether `path` is one plain touch.
pub(crate) fn is_plain(path: &Toolpath) -> bool {
    way(path).is_some()
}

#[cfg(test)]
#[path = "probe_plain_tests.rs"]
mod tests;
