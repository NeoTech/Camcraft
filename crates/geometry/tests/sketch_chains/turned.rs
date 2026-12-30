//! #10159: which loops have no sure side, by the loops that the cut takes.
//! Provenance: our own squares in each other, with the answers known from the drawing.

use camcraft_geometry::sketch_chains::{ChainId, ChainOptions, SketchChains, Taken, Turned, chain, turned};
use std::collections::HashSet;

use super::common::rect;

/// Squares with the centre (0, 0) and these half sides, from the outside in.
fn squares(halves: &[f64]) -> (SketchChains, Vec<ChainId>) {
    let all: Vec<_> = halves.iter().flat_map(|&h| rect("0", -h, -h, h, h)).collect();
    let chains = chain(&all, ChainOptions::default()).expect("squares");
    let mut loops: Vec<_> = chains.closed.iter().map(|c| (c.area, c.id)).collect();
    loops.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ids = loops.into_iter().map(|(_, id)| id).collect();
    (chains, ids)
}

fn picked(chains: &SketchChains, ids: &[ChainId], keep: &[usize]) -> Vec<Option<Turned>> {
    let taken: HashSet<_> = keep.iter().map(|&i| ids[i]).collect();
    let out = turned(chains, Taken::Picked(&taken));
    ids.iter().map(|id| out.get(id).copied()).collect()
}

#[test]
fn a_loop_is_sure_only_when_each_loop_round_it_is_picked() {
    let (chains, ids) = squares(&[100.0, 80.0, 40.0, 10.0]);
    assert_eq!(picked(&chains, &ids, &[0, 1, 2, 3]), [None; 4]);
    let outer = |i: usize, more| Some(Turned::NotTaken { outer: ids[i], more });
    // The first one is a frame that nobody picks.
    assert_eq!(picked(&chains, &ids, &[1, 2, 3]), [None, outer(0, 0), outer(0, 0), outer(0, 0)]);
    // The innermost one alone: three loops round it are not cut, and the outermost is named.
    assert_eq!(picked(&chains, &ids, &[3])[3], outer(0, 2));
    assert_eq!(picked(&chains, &ids, &[0, 1, 3]), [None, None, None, outer(2, 0)]);
}

/// Two squares lie on each other when the mean distance is at most 0.5 mm, also with each one picked.
#[test]
fn a_loop_that_lies_on_the_one_round_it_turns_each_loop_in_it() {
    for (d, twice) in [(0.01, true), (0.49, true), (0.52, false), (3.0, false)] {
        let (chains, ids) = squares(&[80.0, 80.0 - d, 10.0]);
        let why = twice.then_some(Turned::Twice { outer: ids[0], inner: ids[1] });
        assert_eq!(picked(&chains, &ids, &[0, 1, 2]), [None, why, why], "{d}");
    }
}

#[test]
fn the_whole_drawing_is_unsure_from_three_deep() {
    for (halves, unsure) in [(&[80.0][..], false), (&[80.0, 10.0], false), (&[80.0, 40.0, 10.0], true)] {
        let (chains, ids) = squares(halves);
        let out = turned(&chains, Taken::Whole);
        assert!(!out.contains_key(&ids[0]), "the outermost loop is an outline");
        for id in &ids[1..] {
            assert_eq!(out.get(id).copied(), unsure.then_some(Turned::Whole { outer: ids[0] }));
        }
    }
}
