//! #9883: when a shipped post declares `tiltedExitAlongTool = true` (matched
//! by its compile-time SHA-256 digest, as in `first_traverse_entry`), a head
//! past 90 degrees backs out along the tool axis first, then sends Z home,
//! then returns the head to zero.
//!
//! This module trusts the declaration only for exact shipped bytes and
//! computes the shortest tool-axis distance (within the work's own size) for
//! which BOTH the tool-axis move AND the straight-up move from its end clear
//! the part, standing stock, and fixtures. If none is found, the straight-up
//! hold of #9847 stays in force.
//!
//! Provenance: our own geometry over `verify::WayOut` and our own posts
//! (`assets/posts/fanuc.cps`, `assets/posts/doosan-dnm.cps`); no vendor
//! material consulted.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use flecs_ecs::prelude::World;

use super::super::first_traverse_entry::{compiled_post_digest, shipped_in, with_script};
use super::super::material::GOUGE_TOL;
use super::{cutter_of, finished_part, in_metal, moved, UP};
use super::super::Operation;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::verify::{Warning, WayOut};

/// Shipped posts that declare `tiltedExitAlongTool = true`, pinned by
/// registry name, byte length, and compile-time SHA-256 digest (#6078, #9883).
#[allow(long_running_const_eval)]
const SHIPPED_TILTED_EXIT_DIGESTS: &[(&str, usize, [u8; 32])] = &[
    compiled_post_digest("Fanuc", include_bytes!("../../../../assets/posts/fanuc.cps")),
    compiled_post_digest("Doosan DNM", include_bytes!("../../../../assets/posts/doosan-dnm.cps")),
];

const SEEN_MAX: usize = 8;
const MARGIN_MM: f64 = 1.0;

/// Whether the post writing `setup` is a shipped post that writes the
/// safe tool-axis exit order (#9883).
pub(super) fn exits_along_tool(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    with_script(world, setup, script, |text| shipped_in(text, SHIPPED_TILTED_EXIT_DIGESTS) && declares(text))
}

fn declares(text: &str) -> bool {
    static SEEN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(text).copied()) {
        return v;
    }
    let v = crate::post::dialect::exits_along_tool(text).unwrap_or(false);
    if let Ok(mut m) = seen.lock() {
        if m.len() >= SEEN_MAX {
            m.clear();
        }
        m.insert(text.to_owned(), v);
    }
    v
}

/// The shortest verified tool-axis exit distance (mm) in `(0, size]` for a
/// head tilted past 90 degrees, or `None` when none clears both the exit move
/// and the straight-up move from its end.
pub(super) fn safe_distance(
    world: &World,
    op_name: &str,
    op: &Operation,
    path: &Toolpath,
    way: &WayOut,
    said: &dyn Fn() -> bool,
    in_fixture: &dyn Fn(&WayOut) -> Result<bool, String>,
) -> Option<f64> {
    if way.tilt_deg() <= 90.0 + 1e-6 {
        return None;
    }
    let d_up = dot(way.axis, way.up);
    let horiz = [way.axis[0] - d_up * way.up[0], way.axis[1] - d_up * way.up[1], way.axis[2] - d_up * way.up[2]];
    let horiz_len = dot(horiz, horiz).sqrt();
    if !(horiz_len >= 1e-6 && horiz_len.is_finite()) {
        return None;
    }
    let hdir = [horiz[0] / horiz_len, horiz[1] / horiz_len, horiz[2] / horiz_len];

    let setup = op.setup.as_deref();
    let cutter = cutter_of(world, op).ok()?;
    let allow = (GOUGE_TOL - super::super::material::judged_excess(world, setup, &op.src)).max(0.0);
    let part = finished_part(world, op).ok()?;
    let stock = crate::setup_stock::effective_stock_facets(world, setup).unwrap_or_default();
    let standing = super::super::standing_top::corners(world, op_name, setup);
    // Exclude the derived machine table from `size` and clear-edge candidates
    // (its height is MAX_FIXTURE_DIM and its span is the full axis travel),
    // while `fixture_along_clear` and `in_fixture` still check it.
    let user_fixtures: Vec<_> = crate::fixture::named_boxes_for(world, setup)
        .into_iter()
        .filter(|(name, _)| name != crate::fixture::MACHINE_TABLE)
        .map(|(_, b)| b)
        .collect();

    let pts = stock
        .iter()
        .chain(&part)
        .flat_map(|t| [t.a, t.b, t.c])
        .chain(standing.iter().copied())
        .chain(user_fixtures.iter().flat_map(|b| [b.min, b.max]));
    let b = crate::setup_align::bounds(pts)?;
    let size = (b.max.x - b.min.x).hypot(b.max.y - b.min.y).hypot(b.max.z - b.min.z);
    if !(size > 0.0 && size.is_finite()) {
        return None;
    }

    let along = WayOut { tip: way.tip, axis: way.axis, up: way.axis, nose: way.nose };
    let tip_h = dot([way.tip.x, way.tip.y, way.tip.z], hdir);
    let max_r = [cutter.radius, cutter.shank_radius, cutter.holder_radius, way.nose.map_or(0.0, |(r, _)| r)]
        .into_iter()
        .fold(0.0_f64, f64::max);

    let mut cands: Vec<f64> = [0.1, 0.2, 0.3, 0.4, 0.5, 0.65, 0.8, 1.0].into_iter().map(|k| k * size).collect();
    for (lo, hi) in std::iter::once((b.min, b.max)).chain(user_fixtures.iter().map(|f| (f.min, f.max))) {
        let max_p = (0..8)
            .map(|i| {
                let p = [
                    if (i & 1) == 0 { lo.x } else { hi.x },
                    if (i & 2) == 0 { lo.y } else { hi.y },
                    if (i & 4) == 0 { lo.z } else { hi.z },
                ];
                dot(p, hdir)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let d_clear = (max_p - tip_h + max_r + MARGIN_MM) / horiz_len;
        if d_clear > 0.0 && d_clear <= size && d_clear.is_finite() {
            cands.push(d_clear);
        }
    }
    cands.sort_by(f64::total_cmp);
    cands.dedup_by(|a, b| (*a - *b).abs() < 0.25);

    let clear = |d: f64| -> bool {
        if !(d > 0.0 && d.is_finite()) {
            return false;
        }
        // Step 1: backing out along the tool axis hits no part and no fixture.
        if !part.is_empty() && along.meets_at(d, &part, &cutter, allow) != Some(false) {
            return false;
        }
        if !fixture_along_clear(world, op_name, op, path, way, d) {
            return false;
        }
        // Step 2: straight up from the exit point clears part, stock, and fixtures.
        let from = WayOut { tip: moved(way.tip, way.axis.map(|a| a * d)), ..*way };
        in_metal(world, op_name, op, &from, said) == Ok(None) && in_fixture(&from) == Ok(false)
    };

    let (mut prev, mut found) = (0.0_f64, None);
    for d in cands {
        if clear(d) {
            found = Some((prev, d));
            break;
        }
        prev = d;
    }
    let (mut lo, mut hi) = found?;
    for _ in 0..6 {
        if hi - lo <= 0.5 {
            break;
        }
        let mid = 0.5 * (lo + hi);
        if clear(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let padded = (hi + MARGIN_MM).ceil().min(size);
    if padded > hi && clear(padded) {
        Some(padded)
    } else {
        Some(hi.ceil().min(size).max(hi))
    }
}

/// Does moving out along `way.axis` by `d` mm hit any fixture?
fn fixture_along_clear(world: &World, op_name: &str, op: &Operation, path: &Toolpath, way: &WayOut, d: f64) -> bool {
    let setup = op.setup.as_deref();
    let (turning, fixed) = crate::fixture::workholding_for(world, setup);
    if turning.is_empty() && fixed.is_empty() {
        return true;
    }
    let to = moved(way.tip, way.axis.map(|a| a * d));
    let mut exit = Toolpath::new(vec![Move { axis: Some(way.axis), ..Move::new(MoveKind::Rapid, way.tip, to, None) }]);
    if way.up != UP {
        exit = Toolpath::new(path.moves.iter().chain(&exit.moves).copied().collect());
    }
    let last = exit.len().saturating_sub(1);
    let meshes = crate::fixture::meshes_for(world, setup);
    for p in crate::rest::places(world, op_name) {
        let mut there = exit.clone();
        for m in &mut there.moves {
            (m.from, m.to) = (moved(m.from, p), moved(m.to, p));
        }
        let b_table = || crate::machine::of_setup(world, setup).1.is_some_and(|m| crate::fixture_table_head::a_head_over_b_table(&m));
        let joints = crate::pole_swing::mounted(world, setup) || (way.up != UP && b_table());
        let Ok(hits) = crate::fixture_struck::op_hits_by(world, None, op, &there, (&turning, &fixed), &meshes, joints) else {
            return false;
        };
        if hits.iter().any(|w| matches!(w, Warning::FixtureHit { at, .. } if *at == last)) {
            return false;
        }
    }
    true
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::{shipped_in, SHIPPED_TILTED_EXIT_DIGESTS};
    use std::collections::HashSet;
    use std::path::Path;

    #[test]
    fn every_shipped_tilted_exit_post_matches_its_compiled_digest() {
        let posts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
        let names: Vec<&str> = SHIPPED_TILTED_EXIT_DIGESTS.iter().map(|(n, _, _)| *n).collect();
        let unique: HashSet<&str> = names.iter().copied().collect();
        assert_eq!(unique.len(), names.len(), "duplicate entries in SHIPPED_TILTED_EXIT_DIGESTS");

        for (name, file) in crate::posting::BUILTINS {
            let disk = std::fs::read_to_string(posts_dir.join(file.0)).unwrap_or_else(|e| panic!("read {}: {e}", file.0));
            let declares = crate::post::dialect::exits_along_tool(&disk).unwrap_or_else(|e| panic!("parse {}: {e}", file.0));
            let listed = unique.contains(name);
            assert_eq!(listed, declares, "{name} ({}): exits_along_tool={declares} but listed={listed}", file.0);
            if listed {
                assert!(shipped_in(&disk, SHIPPED_TILTED_EXIT_DIGESTS), "{name}: exact shipped text must match digest");
                assert!(!shipped_in(&format!("{disk}\n"), SHIPPED_TILTED_EXIT_DIGESTS), "{name}: edited copy must not match");
                let mut same_len = disk.into_bytes();
                let last = same_len.len().saturating_sub(1);
                same_len[last] = if same_len[last] == b' ' { b'\n' } else { b' ' };
                let same_len = String::from_utf8(same_len).expect("valid ASCII tail flip");
                assert!(!shipped_in(&same_len, SHIPPED_TILTED_EXIT_DIGESTS), "{name}: same-length edit must not match");
            }
        }
        for name in unique {
            assert!(crate::posting::BUILTINS.iter().any(|(b, _)| *b == name), "{name} is not in BUILTINS");
        }
    }
}
