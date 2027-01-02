//! Gate map: covers app::operation::probe_way_down. Provenance: our own numbers, and those of
//! the pre-read of `2dd3ffa914` (8293813050).

use super::*;
use crate::geometry::{Aabb, cube};
use crate::operation::standing_top::corners_of;

const TOUCH: f64 = 20.0;
/// The end of the search.
const LOW: f64 = TOUCH - 2.0;

/// The probe of the catalog, a ball of 4 on a stem of 30 and a shank of 20, in a holder of 40.
fn probe() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| Tool { holder_d: 40.0, holder_len: 30.0, ..t }).expect("the probe")
}

/// With a spindle of this radius, all of it stated.
fn parts(tool: &Tool, spindle: f64) -> Parts {
    Parts::of(tool, (Point3::new(0.0, 0.0, TOUCH), TOUCH + 0.002, LOW), (Some(spindle), |_| None))
}

fn block(x: (f64, f64), y: (f64, f64), top: f64) -> [Point3; 8] {
    corners_of(&Aabb { min: Point3::new(x.0, y.0, 0.0), max: Point3::new(x.1, y.1, top) })
}

fn hit(corners: &[Point3]) -> bool {
    parts(&probe(), 75.0).hit(corners, None)
}

#[test]
fn a_block_over_the_touch_is_in_the_way_and_the_touched_one_is_not() {
    let over = |top| block((-30.0, 30.0), (-30.0, 30.0), top);
    assert!(!hit(&over(TOUCH)) && !hit(&over(TOUCH - 5.0)) && !hit(&over(TOUCH + 0.001)));
    assert!(hit(&over(TOUCH + 0.01)) && hit(&over(75.0)));
}

/// Each part of the probe reaches as far as its radius, from its own height up.
#[test]
fn a_wall_is_in_the_way_of_the_part_of_the_probe_that_reaches_it() {
    let g = probe().geom();
    let (shank, holder) = (LOW + g.flute_len, LOW + g.flute_len + g.shank_len);
    assert!(g.radius < g.shank_radius && g.shank_radius < g.holder_radius, "{g:?}");
    for (r, up) in [(g.radius, TOUCH), (g.shank_radius, shank), (g.holder_radius, holder), (75.0, holder + g.holder_len)] {
        let wall = |x: f64, top: f64| block((x, x + 50.0), (-50.0, 50.0), top);
        assert!(hit(&wall(r - 0.2, up + 0.5)), "in the reach of {r}, over {up}");
        assert!(!hit(&wall(r * 1.01 + 0.01, up + 0.5)), "past the reach of {r}, over {up}");
        assert!(!hit(&wall(r - 0.2, up - 0.5)), "in the reach of {r}, under {up}");
        // The posted heights are rounded: a wall that ends a hair under the part is no air.
        assert!(up == TOUCH || hit(&wall(r - 0.2, up - 0.001)), "a hair under {up}");
    }
}

/// The thin blocks that stood between the places where a round was read before. Each one is
/// seen wherever it stands, also with a width of a hundredth.
#[test]
fn no_block_is_too_thin_to_be_seen() {
    for (spindle, x, y) in [
        (75.0, (73.2, 75.7), 3.0),
        (75.0, (73.2, 74.9), 10.0),
        (75.0, (50.7, 52.4), 2.5),
        (42.8625, (41.85, 42.80), 5.0),
        (42.8625, (30.10, 31.00), 1.5),
        (40.0, (39.05, 39.95), 5.0),
    ] {
        assert!(parts(&probe(), spindle).hit(&block(x, (-y, y), 150.0), None), "{spindle}: {x:?}");
    }
    for k in 0..700 {
        let x = 5.0 + 0.1 * f64::from(k);
        assert!(hit(&block((x, x + 0.01), (-0.005, 0.005), 150.0)), "at {x}");
    }
}

/// A part with a length and no diameter has no stated width: nothing may stand over its lower
/// end, wherever it is. A part with no length is not there.
#[test]
fn a_part_with_no_stated_width_is_never_read_as_clear() {
    let g = probe().geom();
    let (shank, holder) = (LOW + g.flute_len, LOW + g.flute_len + g.shank_len);
    for (case, tool, from) in [("holder", Tool { holder_d: 0.0, ..probe() }, holder), ("shank", Tool { shank_d: 0.0, ..probe() }, shank)] {
        let far = |top: f64| parts(&tool, 1.0).hit(&block((900.0, 950.0), (-9.0, 9.0), top), None);
        assert!(far(from + 0.01) && far(from) && !far(from - 0.01), "{case}");
    }
    let bare = parts(&Tool { holder_d: 0.0, holder_len: 0.0, ..probe() }, 1.0);
    assert!(!bare.hit(&block((900.0, 950.0), (-9.0, 9.0), 500.0), None), "no holder");
}

/// A tilted block is read over the height only where its slanted face is over it.
#[test]
fn a_tilted_block_counts_from_where_its_face_is_high_enough() {
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    // Its upper face goes up with Y, through Z50 at Y0: the shank begins at 48.
    let tilted = |x: f64| block((x, x + 5.0), (-40.0, 40.0), 10.0).map(|p| Point3::new(p.x, p.y * c - p.z * s, 50.0 - 10.0 * c + p.y * s + p.z * c));
    let shank = probe().geom().shank_radius * 1.01;
    let only = Parts::of(&Tool { holder_d: 0.0, holder_len: 0.0, ..probe() }, (Point3::new(0.0, 0.0, TOUCH), TOUCH + 0.002, LOW), (None, |_| None));
    assert!(only.hit(&tilted(shank - 0.01), None) && !only.hit(&tilted(shank + 0.01), None));
    let low = tilted(0.0).map(|p| Point3::new(p.x, p.y - 60.0, p.z));
    assert!(!only.hit(&low, None), "its high side is past the shank");
}

/// The outline of a declared stock takes the block away only where it has all of it that a part
/// reaches. A slot in the outline, a narrow strip past it, and an outline that only meets the
/// block leave something.
#[test]
fn an_outline_covers_a_block_only_where_it_has_all_of_it() {
    let solid = |x: (f64, f64), y: (f64, f64)| cube(Point3::new(x.0, y.0, 0.0), Point3::new(x.1, y.1, 15.0)).facets.to_vec();
    let body = block((-30.0, 30.0), (-30.0, 30.0), 150.0);
    let two = |a: Vec<Triangle>, b: Vec<Triangle>| a.into_iter().chain(b).collect::<Vec<_>>();
    let wide = (-30.0, 30.0);
    for (case, mesh, covers) in [
        ("the same outline", solid(wide, wide), true),
        ("a wider one", solid((-40.0, 40.0), (-40.0, 40.0)), true),
        ("one that ends past the holder", solid((-20.3, 20.3), wide), true),
        ("one that ends in the reach of the holder", solid((-20.1, 20.1), wide), false),
        ("a slot of 0.01", two(solid((-30.0, 5.0), wide), solid((5.01, 30.0), wide)), false),
        ("one beside the block", solid((30.0, 60.0), wide), false),
        ("one that is not there", Vec::new(), false),
    ] {
        let taken = Outline::of(mesh);
        // No spindle, so that the holder is the widest part.
        let only = Parts::of(&probe(), (Point3::new(0.0, 0.0, TOUCH), TOUCH + 0.002, LOW), (None, |_| None));
        assert_eq!(only.hit(&body, Some(&taken)), !covers, "{case}");
    }
}

/// The distance against a fine walk over blocks that are turned and moved by turns.
#[test]
fn the_distance_is_that_of_a_fine_walk() {
    let mut seed = 7_u64;
    let mut next = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * (seed >> 40) as f64 / (1_u64 << 24) as f64
    };
    for k in 0..300 {
        let (w, l, turn, x, y) = (next(0.1, 30.0), next(0.1, 30.0), next(0.0, 3.0), next(-25.0, 25.0), next(-25.0, 25.0));
        let (s, c) = turn.sin_cos();
        let at = |u: f64, v: f64| (x + u * w * c - v * l * s, y + u * w * s + v * l * c);
        let flat = hull(vec![at(0.0, 0.0), at(1.0, 0.0), at(0.5, 0.0), at(0.4, 0.6), at(1.0, 1.0), at(0.0, 1.0)]);
        let walk = (0..=200).flat_map(|i| (0..=200).map(move |j| (f64::from(i) / 200.0, f64::from(j) / 200.0))).map(|(u, v)| at(u, v)).map(|p| p.0.hypot(p.1)).fold(f64::INFINITY, f64::min);
        let far = distance(&flat);
        assert!(far <= walk + 1e-9 && walk - far < 0.25, "{k}: {far} {walk}");
    }
}
