//! Tests of `open_at`: a closed body hides the gap of a sheet whole (#9687).
//! Provenance: our own synthetic meshes.

use super::{TOL, block, posed, turned};
use crate::geometry::{Point3, Triangle};
use crate::pick::winding::open_at;

/// Straight, and in one turned pose. Each open mesh gives the place of the gap.
fn check(what: &str, facets: &[Triangle], is_open: bool) {
    assert_eq!(open_at(facets, TOL).is_some(), is_open, "{what}");
    assert_eq!(open_at(&posed(facets, 1.53), TOL).is_some(), is_open, "{what}, turned");
}

/// `middle` without its facets where `gone` is true for each corner, with two sides.
fn sheet(middle: &[Triangle], gone: fn(&Point3) -> bool) -> Vec<Triangle> {
    let open: Vec<Triangle> = middle.iter().filter(|t| ![t.a, t.b, t.c].iter().all(gone)).copied().collect();
    [open.clone(), turned(&open)].concat()
}

/// Four blocks of 20 mm about a gap of 20 x 20 mm.
fn ring(low: f64, top: f64) -> Vec<Triangle> {
    let one = |x: f64, y: f64| block([x, y, low], [x + 20.0, y + 20.0, top]);
    [one(-20.0, 0.0), one(20.0, 0.0), one(0.0, -20.0), one(0.0, 20.0)].concat()
}

fn gap(low: f64, top: f64) -> Vec<Triangle> {
    block([0.0, 0.0, low], [20.0, 20.0, top])
}

fn wide(low: f64, top: f64) -> Vec<Triangle> {
    block([-20.0, -20.0, low], [40.0, 40.0, top])
}

/// The rows of #9687 and their class: covers with a distance, covers that touch, more
/// covers, and a cover that goes into the blocks. Each also with a closed block. The
/// place is on the rim. The bar has edges in common with the blocks, so only the rim
/// shows the sheet under it.
#[test]
fn a_cover_over_the_whole_gap_does_not_hide_the_sheet() {
    let two_layers = || [wide(-5.0, 0.0), wide(-10.0, -5.0)].concat();
    let rows = [
        ("one plate, cover Z14 to Z16", [wide(-10.0, 0.0), wide(14.0, 16.0)].concat()),
        ("two layers, cover Z14 to Z16", [two_layers(), wide(14.0, 16.0)].concat()),
        ("two layers, cover Z12 to Z16", [two_layers(), wide(12.0, 16.0)].concat()),
        ("cover Z12 to Z16", wide(12.0, 16.0)),
        ("cover Z12.002 to Z16", wide(12.002, 16.0)),
        ("cover a little over the gap", block([-1.0, -1.0, 12.0], [21.0, 21.0, 16.0])),
        ("two covers that touch", [wide(12.0, 14.0), wide(14.0, 16.0)].concat()),
        ("a cover two times", [wide(12.0, 16.0), wide(12.0, 16.0)].concat()),
        ("cover down into the blocks", block([-1.0, -1.0, 8.0], [21.0, 21.0, 16.0])),
        ("bar Z12 to Z16, from end to end of the blocks", block([0.0, -20.0, 12.0], [20.0, 40.0, 16.0])),
        ("the same bar, on two layers", [two_layers(), block([0.0, -20.0, 12.0], [20.0, 40.0, 16.0])].concat()),
        ("all in one block", block([-30.0, -30.0, -30.0], [50.0, 50.0, 30.0])),
    ];
    std::thread::scope(|s| {
        for (what, more) in rows {
            s.spawn(move || {
                let middle = gap(0.0, 12.0);
                let open = [ring(0.0, 12.0), sheet(&middle, |p| p.z == 12.0), more.clone()].concat();
                check(what, &open, true);
                assert_eq!(open_at(&open, TOL), Some(Point3::new(0.0, 10.0, 12.0)), "{what}");
                check(&format!("{what}, closed block"), &[ring(0.0, 12.0), middle, more].concat(), false);
            });
        }
    });
}

/// The gap is below, at a side, not a rectangle, or one of two.
#[test]
fn a_covered_sheet_of_another_form_is_open() {
    let middle = gap(0.0, 12.0);
    let below = [ring(0.0, 12.0), wide(-4.0, 0.0)].concat();
    check("no bottom", &[below.clone(), sheet(&middle, |p| p.z == 0.0)].concat(), true);
    check("no bottom, closed block", &[below, middle.clone()].concat(), false);
    // The jaw is larger than the open side. Three blocks are at the others.
    let jaw = block([-40.0, -9.0, -9.0], [0.0, 33.0, 23.0]);
    let beside = [ring(0.0, 12.0).split_off(12), jaw].concat();
    check("no side at X0", &[beside.clone(), sheet(&middle, |p| p.x == 0.0)].concat(), true);
    check("no side at X0, closed block", &[beside, middle].concat(), false);

    // An L of 30 mm with arms of 12 mm, between five blocks.
    let at = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let outline = [(0.0, 0.0), (30.0, 0.0), (30.0, 12.0), (12.0, 12.0), (12.0, 30.0), (0.0, 30.0)];
    let mut l = Vec::new();
    for (i, (x, y)) in outline.into_iter().enumerate() {
        let (u, v) = outline[(i + 1) % 6];
        l.extend([Triangle::new(at(x, y, 0.0), at(u, v, 0.0), at(u, v, 12.0)), Triangle::new(at(x, y, 0.0), at(u, v, 12.0), at(x, y, 12.0))]);
    }
    for (z, i) in [0.0, 12.0].into_iter().flat_map(|z| (1..5).map(move |i| (z, i))) {
        let [a, b, c] = [outline[0], outline[i], outline[i + 1]].map(|(x, y)| at(x, y, z));
        l.push(Triangle::new(a, b, c));
    }
    let about = [([-9.0, 0.0], [0.0, 30.0]), ([0.0, -9.0], [30.0, 0.0]), ([30.0, 0.0], [40.0, 12.0]), ([0.0, 30.0], [12.0, 40.0]), ([12.0, 12.0], [30.0, 30.0])]
        .iter()
        .flat_map(|(lo, hi)| block([lo[0], lo[1], 0.0], [hi[0], hi[1], 12.0]));
    let blocks: Vec<Triangle> = about.chain(block([-9.0, -9.0, 12.0], [90.0, 40.0, 16.0])).collect();
    check("L", &[blocks.clone(), sheet(&l, |p| p.z == 12.0)].concat(), true);
    check("L, closed", &[blocks.clone(), l.clone()].concat(), false);

    // A second gap, X60..80. Only that one is a sheet.
    let far = |facets: Vec<Triangle>| -> Vec<Triangle> {
        let put = |p: Point3| at(p.x + 60.0, p.y, p.z);
        facets.iter().map(|t| Triangle::new(put(t.a), put(t.b), put(t.c))).collect()
    };
    let second = sheet(&gap(0.0, 12.0), |p| p.z == 12.0);
    let two = [blocks, l, far(ring(0.0, 12.0)), far(second)].concat();
    check("the second of two gaps", &two, true);
    let rim = open_at(&two, TOL).expect("open");
    assert_eq!((rim.x, rim.y, rim.z), (60.0, 10.0, 12.0));
}

/// More blocks stand on the first ones, so half of the facets at the rim are on other
/// sides. The cover has no edge in common with the blocks, so they are read without it.
#[test]
fn a_cover_over_two_storeys_does_not_hide_the_sheet() {
    for (what, cover) in [("2 mm over them", block([-22.0, -23.0, 22.0], [44.0, 45.0, 24.0])), ("on them", block([-22.0, -23.0, 20.0], [44.0, 45.0, 24.0]))] {
        let more = [ring(0.0, 12.0), ring(12.0, 20.0), cover].concat();
        let middle = gap(0.0, 12.0);
        check(what, &[more.clone(), sheet(&middle, |p| p.z == 12.0)].concat(), true);
        check(&format!("{what}, closed block"), &[more, middle].concat(), false);
    }
}

/// The limit: a cover with the outline of the gap, on its rim. These are the facets of
/// two closed blocks, one Z0 to Z12 and one Z0 to Z16. No law on facets without their
/// direction can tell them apart, and two blocks that overlap are a right stock.
#[test]
fn a_cover_with_the_outline_of_the_gap_is_two_closed_blocks() {
    let cup = |top: f64| -> Vec<Triangle> { gap(0.0, top).into_iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z != top)).collect() };
    let cover = gap(12.0, 16.0);
    let is_low = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| p.z == 12.0);
    let (face, rest): (Vec<Triangle>, Vec<Triangle>) = cover.iter().partition(|t| is_low(t));
    let (low, high) = ([cup(12.0), face].concat(), [cup(12.0), rest].concat());
    for (what, one) in [("the block to Z12", &low), ("the block to Z16", &high)] {
        check(what, one, false);
    }
    let of_a_sheet = [cup(12.0), cup(12.0), cover].concat();
    let of_blocks = [low, high].concat();
    assert_eq!(of_a_sheet.len(), of_blocks.len());
    assert!(of_a_sheet.iter().all(|t| of_blocks.contains(t)));
    check("the two in a ring", &[ring(0.0, 12.0), of_blocks].concat(), false);
}
