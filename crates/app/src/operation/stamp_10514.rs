//! The scoped salt of #10514. The reach laws (c), (c4) and (c5) did not read a
//! V-Carve (`Mode::Carve`), and law (d6) (`rapid_stack`) did not read upright
//! straight-down rapids in `Mode::Carve` or `Mode::Engrave`. A cached V-Carve
//! whose shank, neck or holder can enter standing stock reads Stale once and
//! cannot post. A cached Engrave or Trace on stock whose wide band can dip
//! below the stock top also reads Stale once for the new straight-down rapid
//! check. Wide bands on V-Carve are also salted by `stamp_9000`, and lying
//! round bars by `stamp_9921`.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9814
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Write the salt into `h` where a V-Carve band (or an Engrave/Trace wide band
/// on stock) can enter standing stock.
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if skip_salt() {
        return;
    }
    let enters = match params {
        OpParams::VCarve { .. } => {
            if super::stamp_9814::on_a_carried_round(world, setup) {
                super::stamp_9000::has_band(world, tool_name, params)
            } else {
                super::stamp_9000::under_the_top(world, tool_name, setup, src, params, |_, _| true)
            }
        }
        OpParams::Engrave { .. } | OpParams::Trace { .. } if super::stamp_9814::judged_on_stock(world, setup, src) => {
            super::stamp_9000::under_the_top(world, tool_name, setup, src, params, |band, cutter| band > cutter)
        }
        _ => false,
    };
    if enters {
        h.write(b"vcarve-holder-shank-10514");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_VCARVE_REACH_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_VCARVE_REACH_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}
