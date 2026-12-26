//! The scoped salt of #9073. A setup that takes the stock of an earlier one
//! and declares a taller block is now read against that block: the program
//! ahead starts at the declared top. A cache made before can hold a feed whose
//! holder goes through the declared material with a clean verdict, so each
//! operation of such a setup reads Stale once and cannot post. The declared
//! block is digested with it: the term of an operation on the Stock holds the
//! carried stock only, so a change of that block left it fresh. A declared
//! block at or under the carried top changes no stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use flecs_ecs::prelude::World;
use std::hash::Hasher;

/// Write the salt and the declared block into `h` where the setup of
/// `op_name` declares a block over the carried stock.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if crate::rest::declares_over_carried(world, op_name, setup) {
        h.write(b"declared-over-carried-9073");
        if let Some(b) = crate::model::stock_world_aabb_for(world, setup) {
            for v in [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z] {
                h.write_u64(v.to_bits());
            }
        }
    }
}
