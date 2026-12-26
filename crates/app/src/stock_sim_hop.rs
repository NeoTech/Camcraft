//! The one answer to "how does the stock enter this setup from that one",
//! for the walk of the program sim and for each reader of the carried stock.
//! Provenance: our own design (#404, #8790).

use super::carry::{Entry, entry, one_machine};
use crate::stock_sim::CarryTurn;

/// The answer of [`hop`]: an [`Entry`] whose machines are checked.
pub(crate) enum Hop {
    /// The body moves through the transform.
    Carry(CarryTurn),
    /// One machine's clip to the new setup's stock.
    Clip,
    /// A new block (#320): the target starts from its own stock.
    NewBlock,
}

/// The answer the walk gives when the program enters setup `to` from
/// setup `from`: [`entry`]'s verdict, plus the machine check a clip
/// carries (#404). One function for the sim's walk and for every reader
/// of the carried stock (#8790), so a hop can never get two answers.
///
/// # Errors
/// As [`entry`], plus the machine change of a clip: the clip keeps what
/// the earlier setup left standing, so it hands material across and
/// refuses between two setups on different machines. A new block hands
/// nothing across and may start on another machine.
pub(crate) fn hop(
    world: &flecs_ecs::prelude::World,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Hop, String> {
    match entry(world, from, to)? {
        Entry::Carry(turn) => Ok(Hop::Carry(turn)),
        Entry::Clip => {
            // #404: material never crosses a machine change. The carry
            // refuses in `carry_turn`; the clip hands material across
            // too, so it refuses here.
            if let (Some(from), Some(to)) = (from, to) {
                one_machine(world, from, to)?;
            }
            Ok(Hop::Clip)
        }
        Entry::NewBlock => Ok(Hop::NewBlock),
    }
}
