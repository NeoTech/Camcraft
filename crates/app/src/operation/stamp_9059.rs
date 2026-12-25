//! The scoped salt of #9059. The rapid law of #9001 did not read a boring bar
//! with a nose radius on a mill. Now it does, so a path saved before can hold a
//! rapid with a clean verdict: it reads Stale once and cannot post. The salt is
//! for a mill's hole cycle with such a bar where #9001 can judge a rapid
//! ([`super::stamp_9001`]). A fine bore also steps off the wall at the bottom
//! of its hole, under each Retract, so with such a bar it is always salted. Each
//! other tool and a turned bore keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9001
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::drilling::CycleChoice;

/// Whether this op can hold a rapid that #9059 judges for the first time.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    let OpParams::Drill { cycle, .. } = params else { return false };
    // No tool, no path: the digest names that itself.
    let Some(tool) = crate::model::find_by_name(world, tool_name).and_then(|e| crate::model::tool_of(world, &e)) else { return false };
    let geom = tool.geom();
    if !(geom.nose_radius.is_finite() && geom.nose_radius > 0.0) {
        return false;
    }
    matches!(cycle, CycleChoice::FineBore { .. }) || super::stamp_9001::applies(world, tool_name, setup, src, params)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        h.write(b"rapid-stack-boring-bar-nose-9059");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_BAR_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_BAR_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::Tool;

    /// Whether the salt moves the stamp of a hole cycle with a hop at `hop`,
    /// for `tool` over a 30 mm block. The flutes are 19 mm long.
    fn salted(tool: &Tool, cycle: CycleChoice, hop: f64) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, AddTool::new(&world, "T", tool.clone()).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, cycle: c, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z, *c) = (Height::fixed(50.0), Some(Height::fixed(hop)), Height::fixed(5.0), cycle);
        }
        let stamp = |before: bool| {
            SKIP_BAR_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "T", &SrcRef::Stock, &p, "Op", None).expect("digest");
            SKIP_BAR_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    /// The catalog's 10 mm bar with a 12 mm shank and a 20 mm holder.
    fn bar() -> Tool {
        let bar = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BR-1000").map(|(_, t)| t).expect("bar");
        Tool { flute_len: 19.0, shank_d: 12.0, holder_d: 20.0, holder_len: 25.0, ..bar }
    }

    #[test]
    fn only_a_bar_with_a_nose_whose_stack_can_ride_under_the_stock_top_reads_stale() {
        let bore = CycleChoice::Bore;
        assert!(bar().nose_radius > 0.0, "the catalog's bar has a nose");
        assert!(salted(&bar(), bore, 10.0), "the shank starts at Z29: stale");
        assert!(!salted(&bar(), bore, 11.0), "the shank starts at the top: kept");
        let thin = |shank_len: f64| Tool { shank_d: 10.0, shank_len, ..bar() };
        assert!(salted(&thin(0.5), bore, 10.0), "a shank as thin as the bar, the holder starts at Z29.5: stale");
        assert!(!salted(&thin(1.0), bore, 10.0), "a shank as thin as the bar, the holder starts at the top: kept");
        assert!(!salted(&Tool { nose_radius: 0.0, ..bar() }, bore, 10.0), "no nose, #9001 read it: kept");
        let drill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
        assert!(!salted(&Tool { nose_radius: 0.4, holder_d: 20.0, holder_len: 25.0, ..drill }, CycleChoice::Drill, 1.0), "a drill has no nose: kept");
    }

    /// The step off the wall is a rapid at the bottom of the hole.
    #[test]
    fn a_fine_bore_reads_stale_whatever_its_retract() {
        let fine = CycleChoice::fine_bore(0.0, -0.3).expect("a shift");
        assert!(salted(&bar(), fine, 40.0));
        assert!(!salted(&Tool { nose_radius: 0.0, ..bar() }, fine, 40.0), "no nose: not of this salt");
    }
}
