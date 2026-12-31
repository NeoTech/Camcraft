//! What the sizes of two fixtures say of the steel that they share (#10176), split off by size.

use std::f64::consts::TAU;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::accessory::{Accessory, KINDS};
use camcraft_app::commands::UpdateModel;
use camcraft_app::geometry::{Point3, Triangle, cube, quat_from_axis_angle, quat_mul, quat_rotate_point, transform_point};
use camcraft_app::model;
use camcraft_app::schema::Location;

use super::{FAR, Job, at, bare, jaw, job, six_inch};

/// Each kind with known sizes on a plate: it touches, it is 0.1 mm over it, and it is 5 mm in it.
#[test]
fn each_kind_is_read_at_a_plate() {
    let kinds = ["parallels", "block", "step_block", "strap_clamp", "soft_jaw", "rotary_subplate", "three_jaw_chuck", "four_jaw_chuck", "collet_chuck"];
    for kind in kinds {
        for (up, held) in [(0.0, false), (0.1, false), (-0.01, false), (-5.0, true)] {
            let case = format!("{kind}, {up} over the plate");
            let mut j = job();
            let plate = j.plate(at(FAR, 0.0, 0.0, 17.0));
            let a = Accessory::default_of(kind).expect("kind");
            let low = a.mesh().expect("mesh").iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::INFINITY, f64::min);
            let on = transform_point(Point3::new(100.0, 150.0, up - low), Point3::new(FAR, 0.0, 0.0), quat_from_axis_angle(2, 17_f64.to_radians()));
            let name = j.put(&a, Location { pos: on, rot: quat_from_axis_angle(2, 1.0) });
            if held {
                // The finding is on what carries the other: a chuck comes before a plate.
                let f = j.found().pop().unwrap_or_else(|| panic!("{case}: no hold"));
                assert!(j.found().len() == 1 && f.what.contains(" 5.000 mm in it. "), "{case}: {f:?}");
                let text = f.text();
                assert!(text.contains(&format!("'{plate}'")) && text.contains(&format!("'{name}'")), "{case}: {text}");
            } else {
                j.clear(&case);
            }
        }
    }
}

/// Turned fixtures are read as they stand, not by the box round them. The depth is the way out:
/// moved so far, they touch.
#[test]
fn turned_fixtures_are_read_as_they_stand() {
    let mut j = job();
    let long = Accessory::Block { length: 100.0, width: 10.0, height: 30.0 };
    let a = j.put(&long, at(FAR, 0.0, 0.0, 45.0));
    // 14 mm over the diagonal: each box round them holds the other, and 14 - 10 mm are between them.
    let half = 14.0 / 2_f64.sqrt();
    let b = j.put(&long, at(FAR - half, half, 0.0, 45.0));
    j.clear("side by side on the diagonal");
    let half = 7.0 / 2_f64.sqrt();
    j.go(&b, at(FAR - half, half, 0.0, 45.0));
    j.held(&a, &format!("the block '{b}' stands 3.000 mm in it"), "3 mm in it on the diagonal");
    // Leaning by 30 degrees, its low edge is on the other block, or 2 mm in it.
    let lean = quat_mul(quat_from_axis_angle(2, 45_f64.to_radians()), quat_from_axis_angle(0, 30_f64.to_radians()));
    for (down, deep) in [(0.0, None), (2.0, Some("2.000"))] {
        // The edge at y = -5 of the block goes down by 5 x sin 30.
        j.go(&b, Location { pos: Point3::new(FAR, 0.0, 30.0 + 2.5 - down), rot: lean });
        match deep {
            None => j.clear("on its edge"),
            Some(deep) => drop(j.held(&a, &format!("the block '{b}' stands {deep} mm in it"), "its edge in it")),
        }
    }
}

/// Out of one part of a body the other can come into the next one: the depth is out of all of it.
#[test]
fn the_depth_is_out_of_all_of_the_steel() {
    let mut j = job();
    let steps = Accessory::StepBlock { steps: 3, rise: 10.0, run: 20.0, width: 100.0 };
    let a = j.put(&steps, at(FAR, 0.0, 0.0, 0.0));
    let clamp = Accessory::RotarySubplate { length: 60.0, width: 12.0, thickness: 4.0, bore_spacing: 20.0, bore_x: 20.0, bore_y: 6.0, bore_diameter: 6.0 };
    // 1 mm under the top of the first step and wholly before the second one: up is the way out.
    let b = j.put(&clamp, at(FAR, 10.0, 9.0, 0.0));
    j.held(&b, &format!("the step block '{a}' stands 1.000 mm in it"), "in the first step");
    // At Y22..34, 1 mm in the second step from above: again up.
    j.go(&b, at(FAR, 28.0, 19.0, 0.0));
    j.held(&b, &format!("the step block '{a}' stands 1.000 mm in it"), "in the second step");
    // Over the first step, 1 mm in the face of the second: back, not up through it.
    j.go(&b, at(FAR, 15.0, 10.0, 0.0));
    j.held(&b, &format!("the step block '{a}' stands 1.000 mm in it"), "in the face of a step");
    // 1 mm in the first step from above, 9 mm in the second from the side: 9 mm back it is still in
    // the first one, so the way is up, out of the two.
    j.go(&b, at(FAR, 23.0, 9.0, 0.0));
    j.held(&b, &format!("the step block '{a}' stands 11.000 mm in it"), "in two steps");
}

/// A thin plate that is half in the jaw and half in the bed of a vise is in one solid.
#[test]
fn the_seam_of_a_jaw_and_the_bed_is_no_gap() {
    let (mut j, p) = (job(), six_inch());
    let vise = j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    let thin = Accessory::soft_jaw(40.0, 0.03, 20.0);
    let shim = j.put(&thin, at(FAR, 10.0, -0.015, 0.0));
    let found = j.found();
    assert!(found.len() == 1 && found[0].fixture == vise && found[0].what.contains(&format!("'{shim}'")), "{found:?}");
}

/// What the sizes do not tell asks nothing: a clamp in the ledge of a vise or of a chuck, its stud
/// in the hole of a plate, steel beside a jaw that is narrower than its vise, steel in a nest.
#[test]
fn steel_that_the_sizes_do_not_tell_asks_nothing() {
    let clamp = |height: f64| Accessory::StrapClamp {
        strap_length: 100.0,
        strap_width: 20.0,
        strap_thickness: 12.0,
        stud_diameter: 12.0,
        stud_height: 20.0,
        stud_offset: 50.0,
        heel_length: 25.0,
        clamp_height: height,
    };
    let p = six_inch();
    let mut j = job();
    let vise = j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    let toe = j.put(&clamp(20.0), at(FAR + 0.5 * p.width - 10.0, -60.0, -p.base_height, 0.0));
    j.posts("a toe in the ledge of the vise");
    // The same clamp in a jaw is steel in steel.
    j.go(&toe, at(FAR + 0.5 * p.jaw_width - 5.0, 20.0, -10.0, 0.0));
    j.held(&vise, &format!("the strap clamp '{toe}' stands 5.000 mm in it"), "a toe in a jaw");

    let mut j = job();
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    let Accessory::ThreeJawChuck(c) = &chuck else { panic!("a chuck") };
    j.put(&chuck, at(FAR, 0.0, 0.0, 0.0));
    j.put(&clamp(20.0), at(FAR + 0.5 * c.body_diameter - 10.0, 0.0, -c.body_length, 0.0));
    j.clear("a toe in the ledge of a chuck");

    let mut j = job();
    let plate = j.plate(at(FAR, 0.0, 0.0, 0.0));
    // The heel stands beside the plate, on what the plate lies on, and the stud goes through it.
    let through = j.put(&clamp(40.0), at(FAR + 75.0, 100.0, -20.0, 180.0));
    j.clear("a stud through a plate, the heel at its side");
    j.go(&through, at(FAR + 80.0, 100.0, -20.0, 180.0));
    j.held(&plate, &format!("the strap clamp '{through}' stands 5.000 mm in it"), "the heel in the plate");

    let mut j = job();
    j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    let step = Accessory::StepBlock { steps: 1, rise: 20.0, run: 15.0, width: 15.0 };
    j.put(&step, at(FAR + 0.5 * p.jaw_width + 7.5, 5.0, 0.0, 0.0));
    j.clear("on the bed, beside the end of the jaw");

    let mut j = job();
    let nest = Nest { shape: NestShape::Circle { diameter: 40.0, centre: [0.0, 0.0] }, depth: 15.0, clearance: 0.0 };
    let jaw = Accessory::SoftJaw { width: 100.0, height: 40.0, thickness: 30.0, spec: JawSpec { nest: Some(nest), ..JawSpec::default() } };
    let soft = j.put(&jaw, at(FAR, 0.0, 0.0, 0.0));
    let step = Accessory::StepBlock { steps: 1, rise: 30.0, run: 10.0, width: 20.0 };
    let block = j.put(&step, at(FAR, 0.0, 25.0, 0.0));
    j.clear("on the floor of the nest");
    j.go(&block, at(FAR, 0.0, 23.0, 0.0));
    j.held(&soft, &format!("the step block '{block}' stands 2.000 mm in it"), "under the floor of the nest");
}

/// A model that is imported over a fixture has no known sizes, and neither has an imported fixture.
#[test]
fn an_imported_shape_is_not_read_by_the_old_sizes() {
    let mut j = job();
    let a = j.put(&Accessory::Block { length: 40.0, width: 20.0, height: 30.0 }, at(FAR, 0.0, 0.0, 0.0));
    let b = j.put(&Accessory::Block { length: 40.0, width: 20.0, height: 30.0 }, at(FAR + 30.0, 0.0, 0.0, 0.0));
    j.held(&a, &format!("the block '{b}' stands 10.000 mm in it"), "by their sizes");
    // The new shape is short, and clear of the first block.
    let short = cube(Point3::new(0.0, -10.0, 0.0), Point3::new(20.0, 10.0, 30.0));
    let cmd = UpdateModel::new(&j.world, &b, short).expect("import over it");
    j.h.execute(&j.world, cmd);
    j.clear("the new shape");
}

/// A repeatable sequence of numbers from 0 to 1 (a golden ratio sequence).
struct Seq(f64);

impl Seq {
    fn next(&mut self) -> f64 {
        self.0 = (self.0 + 0.618_033_988_749_895).fract();
        self.0
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// How far the mesh of fixture `name` reaches along `d`.
fn reach(j: &Job, name: &str, d: Point3) -> f64 {
    let e = model::find_by_name(&j.world, name).expect("fixture");
    let l = model::transform_of(&j.world, &e).expect("place");
    let far = |t: &Triangle| [t.a, t.b, t.c].map(|p| transform_point(p, l.pos, l.rot)).map(|p| p.x * d.x + p.y * d.y + p.z * d.z);
    model::facets_of(&j.world, &e).expect("mesh").iter().flat_map(far).fold(f64::MIN, f64::max)
}

fn minus(d: Point3) -> Point3 {
    Point3::new(-d.x, -d.y, -d.z)
}

/// Each kind beside each kind, turned and leaning at will: where a plane goes between the two, a
/// touch and 0.1 mm of air ask nothing. 1 mm nearer, many of them are held, so the trial can fail.
#[test]
fn fixtures_on_two_sides_of_a_plane_ask_nothing() {
    let add = |j: &mut Job, k: usize| match k {
        0 => j.vise(&six_inch(), at(0.0, 0.0, 0.0, 0.0)),
        1 => j.plate(at(0.0, 0.0, 0.0, 0.0)),
        2 => j.jaw(&jaw(), at(0.0, 0.0, 0.0, 0.0)),
        k => j.put(&Accessory::default_of(KINDS[k - 3]).expect("kind"), at(0.0, 0.0, 0.0, 0.0)),
    };
    let (mut s, mut held, mut pairs) = (Seq(0.1), 0, 0);
    let kinds = KINDS.len() + 3;
    for ka in 0..kinds {
        for kb in ka..kinds {
            let leaning = (ka + kb) % 2 == 1;
            let mut j = bare();
            let (a, b) = (add(&mut j, ka), add(&mut j, kb));
            let mut turn = || {
                let q = quat_from_axis_angle(2, s.within(0.0, TAU));
                if leaning { quat_mul(quat_from_axis_angle(0, s.within(-0.7, 0.7)), q) } else { q }
            };
            let (qa, qb) = (turn(), turn());
            j.go(&a, Location { pos: Point3::new(FAR, 50.0, -20.0), rot: qa });
            let sides = [Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 1.0)];
            let d = quat_rotate_point(if s.next() < 0.5 { qa } else { qb }, sides[(3.0 * s.next()) as usize]);
            // The middles in line, but for a shift.
            j.go(&b, Location { pos: Point3::ZERO, rot: qb });
            let mid = |d: Point3| 0.5 * (reach(&j, &a, d) - reach(&j, &a, minus(d)) - reach(&j, &b, d) + reach(&j, &b, minus(d)));
            let [x, y, z] = sides.map(mid);
            let from = Point3::new(x + s.within(-30.0, 30.0), y + s.within(-30.0, 30.0), z + s.within(-10.0, 10.0));
            j.go(&b, Location { pos: from, rot: qb });
            let touch = reach(&j, &a, d) + reach(&j, &b, minus(d));
            let to = |off: f64| Location { pos: Point3::new(from.x + off * d.x, from.y + off * d.y, from.z + off * d.z), rot: qb };
            for gap in [0.0, 0.1] {
                j.go(&b, to(touch + gap));
                j.clear(&format!("'{b}' {gap} mm from '{a}', leaning {leaning}"));
            }
            j.go(&b, to(touch - 1.0));
            held += usize::from(!j.found().is_empty());
            pairs += 1;
        }
    }
    assert!(pairs == 78 && held > pairs / 3, "1 mm nearer, {held} of {pairs} are held");
}
