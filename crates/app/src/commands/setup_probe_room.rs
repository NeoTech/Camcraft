//! #8908: how high the setup probe can go on its machine, and the clearance that
//! it gets where stock stands higher beside the block that it touches.
//!
//! The law of the first rapid decides (#9164, #9272, #9330): where it does not
//! hold the path that starts at the clearance of the user, that path is made, and
//! nothing is read here. Where it holds the path under stock that stands, the
//! clearance goes 25 over the top that the law names, when the Z travel and the Z
//! stroke of the machine have room for that ([`room`]). With no room it stays as
//! the user set it, and the post refuses the probe, as it does with no raise.
//!
//! Provenance: our own design; the room is read by the two laws of
//! `machine::check_ops`.

use flecs_ecs::prelude::World;

use crate::model;

/// Two heights that are less than this apart are one height, mm: a program in
/// inches states 0.0001 in, so it is wrong by up to 0.00127 mm.
pub(crate) const TOUCHES: f64 = 2e-3;

/// How high the path of a setup can go on its machine.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Room {
    /// No machine states an end of the Z stroke.
    Free,
    /// The end of the Z stroke, as the path states Z.
    Upto(f64),
    /// The machine judges Z in a way that is not read here: nothing is raised.
    Unknown,
}

impl Room {
    pub(crate) fn has(self, z: f64) -> bool {
        match self {
            Room::Free => true,
            Room::Upto(end) => z <= end,
            Room::Unknown => false,
        }
    }
}

/// The length of the tool `name` from the spindle nose to its tip, as
/// `machine::check_ops` measures it; `None` when nothing measures it.
fn gauge_length(world: &World, name: &str) -> Option<f64> {
    let e = model::find_by_name(world, name)?;
    let tool = crate::tool_body::judged(world, &e, model::tool_of(world, &e)?).ok()?.0;
    Some(tool.flute_len + tool.shank_len + tool.holder_len).filter(|l| l.is_finite() && *l > 0.0)
}

/// The [`Room`] of the path of the setup probe `name` in `setup`, by the two laws
/// of `machine::check_ops`: the Z travel of each position, and the Z stroke of the
/// span of the setup, which is the one of the gauge line (#5903). `low` is the
/// lowest point of the probe. The span is the one of the paths that are made now.
pub(crate) fn room(world: &World, name: &str, setup: Option<&str>, low: f64) -> Room {
    let (_, Some(machine)) = crate::machine::of_setup(world, setup) else { return Room::Free };
    let Some(z) = machine.axis(2) else { return Room::Free };
    if z.travel.is_none() && z.stroke.is_none() {
        return Room::Free;
    }
    if !z.direction.is_standard() || crate::setup_wcs_flip::of_setup(world, setup)[2] {
        return Room::Unknown;
    }
    let mut end = z.travel.map_or(f64::INFINITY, |(_, hi)| hi + crate::posting::wcs_context(world, setup).1[2]);
    if let Some(stroke) = z.stroke {
        let probe = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e));
        let Some(length) = probe.and_then(|op| gauge_length(world, &op.tool)) else { return Room::Unknown };
        let here = crate::setup::effective(world, setup);
        let mut lowest = low + length;
        for (other, e) in crate::active_program::membership(world).active {
            let Some(op) = model::operation_of(world, &e).filter(|op| other != name && crate::setup::effective(world, op.setup.as_deref()) == here) else { continue };
            let Some(cache) = model::toolpath_of(world, &e) else { continue };
            let Some(length) = gauge_length(world, &op.tool) else { return Room::Unknown };
            lowest = cache.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(lowest, |low, z| low.min(z + length));
        }
        end = end.min(lowest + stroke - length);
    }
    if end.is_finite() { Room::Upto(end) } else { Room::Unknown }
}

/// The clearance of the setup probe: `asked`, which is at least its margin over the
/// stock that it touches, where no stock holds its first rapid. Where the law of
/// the first rapid holds it under the stock that stands to `held`, the margin over
/// that stock when `room` has it. With no room, `asked` again: the post then
/// refuses that path, as it does with no raise.
pub(crate) fn clear_of(asked: f64, held: Option<f64>, room: impl FnOnce() -> Room) -> f64 {
    use super::OVER_STOCK;
    match held {
        Some(top) if room().has(top + OVER_STOCK) => top + OVER_STOCK,
        _ => asked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clearance that no stock holds stays, with no look at the room. One that
    /// the law holds under a stock goes 25 over the top that the law names.
    #[test]
    fn a_clearance_that_no_stock_holds_stays_and_one_that_is_held_goes_over_the_stock() {
        assert_eq!(clear_of(79.0, None, || unreachable!("the room is not read")), 79.0);
        for asked in [80.0, 79.999, 79.0, 5.0] {
            assert_eq!(clear_of(asked, Some(80.0), || Room::Free), 105.0, "asked {asked}");
            assert_eq!(clear_of(asked, Some(80.0), || Room::Upto(105.0)), 105.0, "asked {asked}, a stroke to 105");
        }
    }

    /// With no room for 25 over the stock, the clearance is the one that was asked
    /// for: the end of the stroke is not taken in its place.
    #[test]
    fn with_no_room_the_clearance_is_the_one_that_was_asked_for() {
        for room in [Room::Upto(104.999), Room::Upto(100.0), Room::Upto(80.0), Room::Unknown] {
            assert_eq!(clear_of(79.0, Some(80.0), || room), 79.0);
            assert_eq!(clear_of(5.0, Some(80.0), || room), 5.0);
        }
    }

    #[test]
    fn the_room_ends_at_the_end_of_the_stroke() {
        assert!(Room::Free.has(1e9) && Room::Upto(100.0).has(100.0) && !Room::Upto(100.0).has(100.001) && !Room::Unknown.has(0.0));
    }
}
