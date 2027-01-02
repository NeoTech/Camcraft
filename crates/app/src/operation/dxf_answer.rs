//! What a person can answer when Auto has no side for a contour, because a contour round it is not cut
//! (#10159): is it a hole or a part? The answer is a side, and one Side of an operation goes to each of its
//! contours. So the text names a side only when the answer can be the same for all of them. An outline
//! that Auto knows, beside the hole that asks, would be cut on its inside. When the contours can need
//! different sides, the text says which of them go into which operation.
//!
//! The law is the one of `geometry::sketch_chains::turned`, and it is not read again here: a contour that it
//! gives a side to stays on Auto, in an operation without those that ask. Each contour round such a one is picked
//! and sure too, so it stays sure there. The contours that ask are parted by their depth in the
//! drawing. In each group the nesting reads each contour the same, and the person says what it is.
//!
//! Provenance: our own words over our own refusals; no vendor material.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use crate::geometry::sketch_chains::{ChainId, SketchChainRef};

use super::dxf_sides::{Reason, first};
use super::dxf_way_out::{HOLES_OR_PARTS, KEEPS_CLEAR_PLASMA};

/// Where a chain of an operation gets its side from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gets {
    /// The person must say it. `odd`: an odd number of contours stands round it.
    Person { odd: bool },
    /// Auto: the side is sure, or it is a line, which takes no other Side than Auto.
    Auto,
    /// Its own row in Per-chain overrides. The Side of the operation does not change it.
    Row,
}

/// A chain that the operation cuts.
pub(super) struct Taken {
    entity: String,
    layer: String,
    chain: ChainId,
    from: Gets,
}

/// What an operation says to the question for a side, for all the chains that it cuts.
pub(super) type Answer = fn(&World, &[Taken]) -> String;

/// The chains that an operation cuts, and why Auto has no side for some of them.
#[derive(Default)]
pub(super) struct Asked {
    doubts: Vec<(Reason, String)>,
    taken: Vec<Taken>,
}

impl Asked {
    /// Adds `chain`. `auto`: Auto gives its side. `line`: it is open and has no side of its own. A fault of the
    /// drawing counts also for a chain with a stated side.
    pub(super) fn take(&mut self, entity: &str, chain: SketchChainRef<'_>, doubt: Option<(Reason, String)>, auto: bool, line: bool) {
        let from = match &doubt {
            Some((Reason::NotCut, _)) if auto => {
                Gets::Person { odd: chain.nesting().and_then(|n| n.as_ref().ok()).is_some_and(|n| n.depth % 2 == 1) }
            }
            _ if auto || line => Gets::Auto,
            _ => Gets::Row,
        };
        self.taken.push(Taken { entity: entity.to_owned(), layer: chain.layer().to_owned(), chain: chain.id(), from });
        self.doubts.extend(doubt.filter(|(reason, _)| auto || reason.of_the_drawing()));
    }

    /// The one text of the operation; `None` when each side is sure or stated.
    pub(super) fn text(self, world: &World, answer: Answer) -> Option<String> {
        let (reason, text) = first(self.doubts)?;
        Some(if reason == Reason::NotCut { format!("{text} {}", answer(world, &self.taken)) } else { text })
    }
}

/// The answer for an operation with one Side for all its chains: 2D Contour and 2D Chamfer.
pub(super) fn by_side(world: &World, all: &[Taken]) -> String {
    let has = |from: Gets| all.iter().any(|t| t.from == from);
    let groups: Vec<Gets> = [false, true].map(|odd| Gets::Person { odd }).into_iter().filter(|g| has(*g)).collect();
    if groups.len() < 2 && !has(Gets::Auto) {
        let which = if has(Gets::Row) { "contour that has no side of its own in Per-chain overrides" } else { "contour that the operation cuts" };
        return format!(
            "{HOLES_OR_PARTS}One Side goes to each {which}. If all of them are holes, set Side to Inside. If all of them are parts or \
             islands, set Side to Outside. If there are both, use two operations, one for each Side."
        );
    }
    let mut text = format!(
        "{HOLES_OR_PARTS}One Side goes to each contour of an operation, and the contours of this one can need different sides. So do not \
         set one Side for all of them: make an operation for each of these groups."
    );
    for (i, group) in groups.iter().enumerate() {
        text += &format!(" Operation {}: {}.", i + 1, names(world, all, *group));
    }
    text += if groups.len() == 1 { " For operation 1" } else { " For each of these two" };
    text += ", if all of its contours are holes, set Side to Inside. If all of them are parts or islands, set Side to Outside. If there are both, \
             make two operations of it, one for each Side.";
    if has(Gets::Auto) || has(Gets::Row) {
        text += &format!(" Operation {}: all the rest of this operation, with Side on Auto.", groups.len() + 1);
    }
    text
}

/// The answer for a Plasma Profile: it has a side for each chain, and no Side for all.
pub(super) fn by_rows(world: &World, all: &[Taken]) -> String {
    let asks = |t: &&Taken| matches!(t.from, Gets::Person { .. });
    let groups = [false, true].map(|odd| Gets::Person { odd });
    let list: Vec<String> = groups.into_iter().filter(|g| all.iter().any(|t| t.from == *g)).map(|g| names(world, all, g)).collect();
    let others = if all.iter().filter(asks).count() < all.len() { "Leave the side of each other contour as it is. " } else { "" };
    format!(
        "{HOLES_OR_PARTS}In Per-chain overrides, set the side of {}: Inside for each one that is a hole, and Outside for each one that is \
         a part or an island. {others}{KEEPS_CLEAR_PLASMA}",
        list.join("; ")
    )
}

/// The chains of `all` in `group`, by drawing and layer: the layer where the group has each pick of it, else the
/// numbers that the rows of the page show.
fn names(world: &World, all: &[Taken], group: Gets) -> String {
    let mut layers: Vec<(&str, &str)> = Vec::new();
    for t in all.iter().filter(|t| t.from == group) {
        let at = (t.entity.as_str(), t.layer.as_str());
        if !layers.contains(&at) {
            layers.push(at);
        }
    }
    let of = |(entity, layer): (&str, &str)| {
        let here: Vec<&Taken> = all.iter().filter(|t| t.entity == entity && t.layer == layer).collect();
        let mine: Vec<&&Taken> = here.iter().filter(|t| t.from == group).collect();
        if mine.len() > 1 && mine.len() == here.len() {
            return format!("each picked contour on layer '{layer}' of '{entity}'");
        }
        let number: HashMap<ChainId, usize> = crate::sketch::find(world, entity)
            .map(|(_, s)| s.data.chains().all().enumerate().map(|(i, c)| (c.id(), i + 1)).collect())
            .unwrap_or_default();
        let mut numbers: Vec<usize> = mine.iter().filter_map(|t| number.get(&t.chain).copied()).collect();
        numbers.sort_unstable();
        let word = if numbers.len() == 1 { "Closed loop" } else { "Closed loops" };
        format!("{word} {} ({layer}) of '{entity}'", ranges(&numbers))
    };
    layers.into_iter().map(of).collect::<Vec<_>>().join("; ")
}

/// Sorted numbers as "3, 5 to 9".
fn ranges(numbers: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &n in numbers {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == n => *last = n,
            _ => runs.push((n, n)),
        }
    }
    let text = runs.into_iter().map(|(a, b)| match b - a {
        0 => a.to_string(),
        1 => format!("{a}, {b}"),
        _ => format!("{a} to {b}"),
    });
    text.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::ranges;

    #[test]
    fn numbers_that_follow_each_other_are_one_range() {
        assert_eq!(ranges(&[3]), "3");
        assert_eq!(ranges(&[1, 2, 4, 6, 7, 8, 12]), "1, 2, 4, 6 to 8, 12");
    }
}
