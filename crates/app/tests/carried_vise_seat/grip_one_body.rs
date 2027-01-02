//! #9489, early read 8284216596 and review 6583535179: a stock that its columns read as more
//! pieces. Where a jaw stands, the piece with the part says, as on `main`; the small grip reads
//! a closed surface that is one body whole, so a rib that is thinner than a column is no scrap.
//! Provenance: our own fixtures; the holds are those that `main` gives for the same job.

use super::*;

/// A prism over `ring`, counter-clockwise: one closed surface, whose caps are cut by ears.
fn prism(ring: &[(f64, f64)]) -> Mesh {
    let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    let mut t = Vec::new();
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        t.extend([Triangle::new(p(a, 0.0), p(b, 0.0), p(b, TALL)), Triangle::new(p(a, 0.0), p(b, TALL), p(a, TALL))]);
    }
    let mut left = ring.to_vec();
    while left.len() > 2 {
        let n = left.len();
        let corners = |k: usize| (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
        let is_ear = |k: &usize| {
            let (a, b, c) = corners(*k);
            let out = |q: &(f64, f64)| [a, b, c].contains(q) || cross(a, b, *q) < 0.0 || cross(b, c, *q) < 0.0 || cross(c, a, *q) < 0.0;
            cross(a, b, c) > 0.0 && left.iter().all(out)
        };
        let ear = (0..n).find(is_ear).expect("an ear");
        let (a, b, c) = corners(ear);
        t.extend([Triangle::new(p(a, TALL), p(b, TALL), p(c, TALL)), Triangle::new(p(a, 0.0), p(c, 0.0), p(b, 0.0))]);
        left.remove(ear);
    }
    Mesh::from_facets(t)
}

/// A bar of 30 x 40 mm with a rib at its front, `tall`, for each of `ribs` (from, to along X).
fn ribbed(ribs: &[(f64, f64)], tall: f64) -> Mesh {
    let mut ring = vec![(-15.0, -20.0)];
    for &(lo, hi) in ribs {
        ring.extend([(lo, -20.0), (lo, -20.0 - tall), (hi, -20.0 - tall), (hi, -20.0)]);
    }
    ring.extend([(15.0, -20.0), (15.0, 20.0), (-15.0, 20.0)]);
    prism(&ring)
}

/// What the seat check says of `mesh` with a part of 20 mm in its middle, in a vise that is
/// closed on all of it. All of them are turned by `deg` about Z.
fn said(mesh: &Mesh, deg: f64) -> Vec<(Level, String)> {
    words(&job(mesh, deg))
}

fn words(world: &World) -> Vec<(Level, String)> {
    seat_check::findings(world).into_iter().map(|f| (f.level, f.what)).collect()
}

/// The job of [`said`].
fn job(mesh: &Mesh, deg: f64) -> World {
    let ys = || mesh.facets.iter().flat_map(|t| [t.a.y, t.b.y, t.c.y]);
    let (front, back) = (ys().fold(f64::INFINITY, f64::min), ys().fold(f64::NEG_INFINITY, f64::max));
    let (world, mut h) = (new_world(), History::default());
    let part = cube(Point3::new(-10.0, -10.0, 4.0), Point3::new(10.0, 10.0, 25.0));
    h.execute(&world, ImportModel::from_mesh("part", turned(&part, deg, 0.0)));
    h.execute(&world, ImportModel::from_mesh("billet", turned(mesh, deg, 0.0)));
    h.execute(&world, SetStock::new(&world, model_stock(), Location::default()).expect("stock"));
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(back - front);
    let (sin, cos) = deg.to_radians().sin_cos();
    let to = Location { pos: Point3::new(-back * sin, back * cos, 0.0), rot: quat_from_axis_angle(2, deg.to_radians()) };
    h.execute(&world, InsertVise::new(&world, &p, None, VisePlacement::At(to)).expect("vise"));
    world
}

/// Each row: the stock, the turn, and how far off it `main` says that a jaw stands.
fn held_as_on_main(rows: &[(String, Mesh, f64, &str)]) {
    let mut wrong = Vec::new();
    for (case, mesh, deg, off) in rows {
        let all = said(mesh, *deg);
        if all != [(Level::Hold, format!("a jaw stands {off} mm off the stock"))] {
            wrong.push(format!("{case} at {deg}: {all:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_jaw_on_a_block_that_shares_only_an_edge_holds_the_post() {
    // 3A. No steel joins the two, and the facets share corners. The part is in the other one.
    let p = Point3::new;
    let mut all = cube(p(-15.0, -20.0, 0.0), p(15.0, 20.0, TALL)).facets.to_vec();
    all.extend(cube(p(15.0, -26.0, 0.0), p(20.0, -20.0, 6.0)).facets.iter().copied());
    let pinch = Mesh::from_facets(all);
    held_as_on_main(&[0.0, 30.0].map(|deg| ("edge".into(), pinch.clone(), deg, "6.000")));
}

#[test]
fn a_jaw_on_a_lug_that_hangs_on_a_foil_holds_the_post() {
    // 3B. One closed surface: the lug is 2 mm off the block, on a foil.
    let lug = |foil: f64| {
        prism(&[
            (-30.0, -20.0), (0.0, -20.0), (0.0, -22.0), (-2.5, -22.0), (-2.5, -26.0), (2.5, -26.0),
            (2.5, -22.0), (foil, -22.0), (foil, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0),
        ])
    };
    let rows = [(0.005, 0.0, "6.000"), (0.005, 45.0, "5.533"), (0.05, 30.0, "6.000"), (0.1, 30.0, "5.406"), (0.3, 30.0, "4.587")];
    held_as_on_main(&rows.map(|(foil, deg, off)| (format!("foil {foil}"), lug(foil), deg, off)));
}

#[test]
fn a_jaw_on_thin_ribs_that_no_column_joins_holds_the_post() {
    // 3C.
    let two = || ribbed(&[(-4.0, -3.7), (5.0, 5.3)], 6.0);
    held_as_on_main(&[(30.0, "5.427"), (45.0, "5.256"), (73.0, "5.073")].map(|(deg, off)| ("two ribs".into(), two(), deg, off)));
}

#[test]
fn a_thin_rib_of_one_body_is_no_scrap_for_the_small_grip_at_any_turn() {
    // Review 6583535179. Ribs of 0.38 mm, 12 of them: 4.56 mm of steel contact. Two lands of
    // 0.798 and 0.45 mm: 1.248 mm. Each is over the limit of 1.0 mm, and no small grip. Where
    // the columns join the wider land only, the other one counts too.
    let twelve: Vec<(f64, f64)> = (0..12).map(|k| -12.0 + 2.1 * f64::from(k)).map(|x| (x, x + 0.38)).collect();
    let (mut wrong, mut free) = (Vec::new(), 0);
    for deg in [0.0, 11.4, 30.0, 45.0, 73.0, 210.4] {
        for tall in [2.0, 6.0] {
            for (case, ribs) in [("12 ribs of 0.38", &twelve[..]), ("two lands", &[(-4.0, -3.202), (5.0, 5.45)])] {
                let all = said(&ribbed(ribs, tall), deg);
                free += usize::from(all.is_empty());
                if all.iter().any(|(_, w)| w.contains("to hold the part")) {
                    wrong.push(format!("{case}, {tall} tall, turned {deg}: {all:?}"));
                }
            }
            // Two of 0.3 mm are a small grip of 0.6 mm, or held where no column has them.
            let all = said(&ribbed(&[(-4.0, -3.7), (5.0, 5.3)], tall), deg);
            let right = |(level, w): &(Level, String)| match level {
                Level::Hold => w.starts_with("a jaw stands ") && w.ends_with(" mm off the stock"),
                _ => w.contains("only 0.600 mm"),
            };
            if all.len() != 1 || !right(&all[0]) {
                wrong.push(format!("two ribs of 0.3, {tall} tall, turned {deg}: {all:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(free >= 8, "only {free} jobs have no word: the rows say nothing of the small grip");
}

/// `mesh` with a loose block from `a` to `b`, which is no part of its body.
fn with_loose(mesh: Mesh, a: (f64, f64), b: (f64, f64)) -> Mesh {
    let mut all = mesh.facets.to_vec();
    all.extend(cube(Point3::new(a.0, a.1, 0.0), Point3::new(b.0, b.1, 10.0)).facets.iter().copied());
    Mesh::from_facets(all)
}

/// `mesh` with a loose block of 3 x 3 x 10 mm from X and Y `at`. It is its own piece, and
/// under 1 % of the billet: with more, the part is not found and no seat is judged.
fn with_a_crumb(mesh: Mesh, at: (f64, f64)) -> Mesh {
    with_loose(mesh, at, (at.0 + 3.0, at.1 + 3.0))
}

/// Beside the billet, and at the front jaw.
const BESIDE: (f64, f64) = (20.0, -1.5);
const AT_THE_JAW: (f64, f64) = (8.0, -26.0);

/// What the seat check says of the grip of `mesh`, whose seat is judged as 2 pieces.
fn grip_of_two_pieces(mesh: &Mesh, case: &str) -> Vec<String> {
    let world = job(mesh, 0.0);
    let held = camcraft_app::held_stock::standing(&world, None).expect(case).expect("a stock");
    assert_eq!(held.pieces, 2, "{case}");
    let all = words(&world);
    assert!(!all.iter().any(|(_, w)| w.contains("its seat cannot be judged")), "{case}: {all:?}");
    assert!(all.iter().all(|(level, _)| *level == Level::Unchecked), "{case}: {all:?}");
    all.into_iter().map(|(_, w)| w).filter(|w| w.contains("to hold the part")).collect()
}

#[test]
fn a_loose_piece_takes_no_rib_from_the_small_grip() {
    // Row E. A rib of 0.8 and 12 ribs of 0.05 are 1.4 mm of steel contact. Beside a loose
    // piece the columns have the wide rib and few or none of the thin ones: a needless word.
    let thin = [-10.0, -8.3, -6.1, -4.7, -2.2, -0.9, 1.6, 3.3, 4.9, 7.4, 9.1, 11.8];
    let ribs: Vec<(f64, f64)> = std::iter::once((-14.0, -13.2)).chain(thin.map(|x| (x, x + 0.05))).collect();
    let words = grip_of_two_pieces(&with_a_crumb(ribbed(&ribs, 6.0), BESIDE), "13 ribs");
    assert!(words.is_empty(), "{words:?}");
}

#[test]
fn a_thin_rib_with_a_loose_block_beside_or_in_its_contact_keeps_its_word() {
    // A rib of 0.5: the loose block carries none of it, far off or at the front jaw.
    for (case, at) in [("beside", BESIDE), ("at the jaw", AT_THE_JAW)] {
        let words = grip_of_two_pieces(&with_a_crumb(ribbed(&[(-0.25, 0.25)], 6.0), at), case);
        assert!(words.len() == 1 && words[0].contains("only 0.500 mm"), "{case}: {words:?}");
    }
}

#[test]
fn a_loose_piece_changes_no_length() {
    // A rib of 0.9 and one of 0.02 that no column joins. As one body they are 0.92 mm.
    // With a loose block beside it the columns say the wide one, and the body read by
    // itself would say both: the word stays as it was.
    let two = || ribbed(&[(-4.0, -3.1), (5.0, 5.02)], 6.0);
    let all = said(&two(), 0.0);
    assert!(all.len() == 1 && all[0].1.contains("only 0.920 mm"), "one body: {all:?}");
    let words = grip_of_two_pieces(&with_a_crumb(two(), BESIDE), "a loose block");
    assert!(words.len() == 1 && words[0].contains("only 0.900 mm"), "{words:?}");
}

/// `facets` with each of them turned the other way.
fn reversed(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

#[test]
fn a_model_inside_out_says_the_grip_that_it_has() {
    // Row F. A full block is silent, and a rib of 0.5 says its width.
    let full = Mesh::from_facets(reversed(&ribbed(&[], 6.0).facets));
    let thin = Mesh::from_facets(reversed(&ribbed(&[(-0.25, 0.25)], 6.0).facets));
    let all = said(&full, 0.0);
    assert!(all.is_empty(), "{all:?}");
    let all = said(&thin, 0.0);
    assert!(all.len() == 1 && all[0].1.contains("only 0.500 mm"), "{all:?}");
    // Turned, the holds read the model as it is (they are not turned), and only the word
    // on the grip is gone.
    let all = said(&full, 30.0);
    assert!(!all.iter().any(|(_, w)| w.contains("to hold the part")), "{all:?}");
}

#[test]
fn a_block_with_a_hollow_is_read_as_it_is() {
    let p = Point3::new;
    let mut all = cube(p(-15.0, -20.0, 0.0), p(15.0, 20.0, TALL)).facets.to_vec();
    all.extend(reversed(&cube(p(-5.0, -5.0, 5.0), p(5.0, 5.0, 20.0)).facets));
    let hollow = Mesh::from_facets(all);
    let right = said(&hollow, 0.0);
    assert!(right.is_empty(), "{right:?}");
    // Inside out it is two shells: no proof turns them, and the word stays.
    let inward = said(&Mesh::from_facets(reversed(&hollow.facets)), 0.0);
    assert!(inward.iter().any(|(_, w)| w.contains("to hold the part")), "{inward:?}");
}
