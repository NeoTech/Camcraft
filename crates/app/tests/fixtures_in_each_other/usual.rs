//! Usual set-ups that are drawn with steel in steel, and what the text of a hold says to do (#10176),
//! split off by size. A clamp is drawn with a heel, a block with no holes, and a vise with its plates.

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::seat_check::Level;
use camcraft_app::vise::{self, SelfCentering, ViseParams, ViseStyle};

use super::{FAR, Job, KIND, at, job, six_inch};

fn centring() -> ViseParams {
    vise::size("125 mm self-centering").expect("size").half_open()
}

/// The faces of the jaws of `p`, and which way is out of the part there.
fn faces(p: &ViseParams) -> [(f64, f64); 2] {
    match p.style {
        ViseStyle::Standard => [(0.0, 1.0), (-p.opening, -1.0)],
        ViseStyle::SelfCentering(_) => [(0.5 * p.opening, 1.0), (-0.5 * p.opening, -1.0)],
    }
}

/// A soft jaw 20 thick, plain or with a nest.
fn soft_jaw(nest: bool) -> Accessory {
    let cut = Nest { shape: NestShape::Circle { diameter: 30.0, centre: [0.0, 0.0] }, depth: 10.0, clearance: 0.0 };
    let spec = JawSpec { nest: nest.then_some(cut), ..JawSpec::default() };
    Accessory::SoftJaw { width: 100.0, height: 40.0, thickness: 20.0, spec }
}

/// A soft jaw 20 thick at the jaw `side` of vise `p`: its back is `deep` behind the face of that jaw,
/// and it is `down` in the bed.
fn soft_jaw_in(p: &ViseParams, side: usize, deep: f64, down: f64, nest: bool) -> (Job, String, String) {
    let mut j = job();
    let vise = j.vise(p, at(FAR, 0.0, 0.0, 0.0));
    let (face, out) = faces(p)[side];
    let soft = j.put(&soft_jaw(nest), at(FAR, face + out * (deep - 20.0), -down, if out > 0.0 { 0.0 } else { 180.0 }));
    (j, vise, soft)
}

/// Against the jaw, or 0.1 mm before it: nothing. In the place of the hard plate, up to its thickness:
/// it posts, and the post says it. Deeper it is held.
#[test]
fn a_soft_jaw_can_take_the_place_of_the_hard_plate() {
    for p in [six_inch(), centring()] {
        let plate = p.jaw_thickness;
        for side in [0, 1] {
            for nest in [false, true] {
                let case = |deep: f64| format!("{}, side {side}, nest {nest}, {deep} in the jaw", p.size);
                for deep in [0.0, -0.1] {
                    soft_jaw_in(&p, side, deep, 0.0, nest).0.posts(&case(deep));
                }
                for deep in [1.0, plate] {
                    let (mut j, vise, soft) = soft_jaw_in(&p, side, deep, 0.0, nest);
                    let found = j.found();
                    assert!(found.len() == 1 && found[0].level == Level::Unchecked && found[0].fixture == vise, "{}: {found:?}", case(deep));
                    let words = format!("the soft jaw '{soft}' is drawn {deep:.3} mm in a jaw of it. That is right only where it takes the place of the hard plate, which is {plate:.3} mm thick");
                    let posted = j.post().unwrap_or_else(|why| panic!("{}: refused: {why}", case(deep)));
                    assert!(posted.warnings.iter().any(|w| w.contains(&words)), "{}: {words}: {:?}", case(deep), posted.warnings);
                }
                let deep = plate + 0.1;
                let (j, vise, soft) = soft_jaw_in(&p, side, deep, 0.0, nest);
                j.held(&vise, &format!("the soft jaw '{soft}' stands {deep:.3} mm in it"), &case(deep));
            }
        }
    }
}

/// The grip step, or the dovetail lip, is cut in the plate: with the plate it is gone.
#[test]
fn the_step_in_the_plate_goes_with_the_plate() {
    let with = |set: fn(&mut SelfCentering)| {
        let mut p = centring();
        let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("self-centering") };
        set(sc);
        p
    };
    let step = with(|sc| (sc.grip_depth, sc.grip_width) = (6.0, 3.0));
    let lip = with(|sc| (sc.lip_height, sc.lip_depth) = (2.0, 2.0));
    for (p, ledge) in [(step, 3.0), (lip, 0.0)] {
        let plate = p.jaw_thickness;
        for side in [0, 1] {
            // It stands on the floor of the vise, so the step is before its back too.
            let on_floor = |deep: f64| soft_jaw_in(&p, side, deep, p.seat_height(), false);
            let case = format!("{:?}, side {side}", p.style);
            on_floor(-ledge).0.posts(&case);
            let (mut j, vise, soft) = on_floor(plate);
            let found = j.found();
            assert!(found.len() == 1 && found[0].level == Level::Unchecked && found[0].fixture == vise, "{case}: {found:?}");
            let words = format!("the soft jaw '{soft}' is drawn {:.3} mm in a jaw of it", plate + ledge);
            assert!(found[0].text().contains(&words), "{case}: {words}: {found:?}");
            j.post().unwrap_or_else(|why| panic!("{case}: refused: {why}"));
            let (j, vise, soft) = on_floor(plate + 0.1);
            j.held(&vise, &format!("the soft jaw '{soft}' stands {:.3} mm in it", plate + ledge + 0.1), &case);
        }
    }
}

/// Only a soft jaw with its back to the jaw stands in for the plate: not one with its nest there, or
/// one that is turned a little.
#[test]
fn a_soft_jaw_that_faces_the_jaw_is_held() {
    let p = six_inch();
    for (y, turn, nest) in [(5.0, 180.0, true), (-15.0, 1.0, true), (-15.0, 1.0, false)] {
        let mut j = job();
        let vise = j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
        j.put(&soft_jaw(nest), at(FAR, y, 0.0, turn));
        let found = j.found();
        assert!(found.len() == 1 && found[0].level == Level::Hold && found[0].fixture == vise, "turned {turn}, nest {nest}: {found:?}");
    }
}

/// With no nest the two sides of a soft jaw are the same steel. One that the user did not turn round
/// has the answer of the one that is: a warning in the plate, a hold behind it.
#[test]
fn a_plain_soft_jaw_can_be_drawn_either_way_round() {
    for p in [six_inch(), centring()] {
        for (face, out) in faces(&p) {
            for (deep, level) in [(0.0, None), (5.0, Some(Level::Unchecked)), (p.jaw_thickness, Some(Level::Unchecked)), (p.jaw_thickness + 0.1, Some(Level::Hold))] {
                // Its back is to the part, so its frame is at the other side of the same steel.
                let mut j = job();
                j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
                j.put(&soft_jaw(false), at(FAR, face + out * deep, 0.0, if out > 0.0 { 180.0 } else { 0.0 }));
                let case = format!("{}, the jaw at {face}, {deep} in it", p.size);
                let found = j.found();
                assert_eq!(found.iter().map(|f| f.level).collect::<Vec<_>>(), Vec::from_iter(level), "{case}: {found:?}");
                assert_eq!(j.post().is_ok(), level != Some(Level::Hold), "{case}");
            }
        }
    }
}

/// What the text says to do ends the finding: the soft jaw, or the vise, is moved by the depth until
/// the two only touch. In a jaw that is out of it, in the bed it is up.
#[test]
fn a_move_by_the_depth_frees_the_job() {
    for p in [six_inch(), centring()] {
        let too_deep = p.jaw_thickness + 2.0;
        for side in [0, 1] {
            let (face, out) = faces(&p)[side];
            for (deep, down) in [(too_deep, 0.0), (5.0, 0.0), (0.0, 4.0)] {
                for vise_goes in [false, true] {
                    let case = format!("{}, side {side}, {deep} in the jaw, {down} in the bed, the vise goes {vise_goes}", p.size);
                    let (mut j, vise, soft) = soft_jaw_in(&p, side, deep, down, false);
                    let found = j.found();
                    assert!(found.len() == 1, "{case}: {found:?}");
                    let text = found[0].text();
                    let (way, by) = if down > 0.0 { ("until they only touch", down) } else { (if deep > 5.0 { "until they only touch" } else { "until it touches that jaw" }, deep) };
                    assert!(text.contains(way) && text.contains(&format!(" {by:.3} mm in ")), "{case}: {text}");
                    if vise_goes {
                        j.go(&vise, at(FAR, out * deep, -down, 0.0));
                    } else {
                        j.go(&soft, at(FAR, face - out * 20.0, 0.0, if out > 0.0 { 0.0 } else { 180.0 }));
                    }
                    j.posts(&case);
                }
            }
        }
    }
}

/// The default clamp: its tail is on a heel of 25.4, from X120.65 to X152.4.
fn clamp() -> Accessory {
    Accessory::default_of("strap_clamp").expect("clamp")
}

/// A clamp is drawn with a heel. The step block, the 1-2-3 block that the user puts there is that heel.
#[test]
fn steel_under_the_tail_of_a_clamp_posts() {
    let Accessory::StrapClamp { strap_length, heel_length, clamp_height, .. } = clamp() else { panic!("a clamp") };
    let step = Accessory::StepBlock { steps: 1, rise: clamp_height, run: 40.0, width: 30.0 };
    let steps = Accessory::StepBlock { steps: 4, rise: 0.5 * clamp_height, run: 12.0, width: 30.0 };
    let block = Accessory::Block { length: 50.0, width: 50.0, height: clamp_height };
    let tail = strap_length - 0.5 * heel_length;
    // The tail lies on the second step, before the riser of the third one.
    let second = strap_length - 24.0;
    for (what, x, turn) in [(step, tail - 20.0, -90.0), (steps, second, -90.0), (block, tail, 0.0)] {
        for raised in [0.0, 0.1] {
            let mut j = job();
            j.plate(at(FAR, 0.0, 0.0, 0.0));
            j.put(&clamp(), at(FAR + 80.0, 100.0, raised, 0.0));
            j.put(&what, at(FAR + 80.0 + x, 100.0, 0.0, turn));
            j.posts(&format!("{what:?}, the clamp {raised} up"));
        }
        // The tail can be higher than the toe, and the strap is drawn level.
        let mut j = job();
        j.put(&clamp(), at(FAR, 0.0, 0.0, 0.0));
        j.put(&what, at(FAR + x, 0.0, 5.0, turn));
        j.posts(&format!("{what:?}, the tail is 5 higher"));
    }
}

/// A part 20 high: the first step, 12.7, is too low for the tail, so it lies on the second, 25.4.
#[test]
fn a_tail_step_higher_than_the_toe_posts() {
    let Accessory::StrapClamp { strap_length, strap_width, strap_thickness, stud_diameter, stud_height, stud_offset, heel_length, .. } = clamp() else {
        panic!("a clamp")
    };
    let low = Accessory::StrapClamp { strap_length, strap_width, strap_thickness, stud_diameter, stud_height, stud_offset, heel_length, clamp_height: 20.0 };
    let steps = Accessory::default_of("step_block").expect("step block");
    let Accessory::StepBlock { rise, run, .. } = steps else { panic!("a step block") };
    assert!((rise - 12.7).abs() < 1e-9, "the second step is at 25.4");
    let mut j = job();
    j.plate(at(FAR, 0.0, 0.0, 0.0));
    j.put(&low, at(FAR + 80.0, 100.0, 0.0, 0.0));
    j.put(&steps, at(FAR + 80.0 + strap_length - 2.0 * run, 100.0, 0.0, -90.0));
    j.posts("the tail on the second step");
}

/// From the toe to the stud the strap is read. The depth is the way out of all of the strap: a move
/// from the toe into the tail is none.
#[test]
fn a_block_in_the_toe_half_of_a_strap_is_held() {
    let Accessory::StrapClamp { stud_offset, clamp_height, .. } = clamp() else { panic!("a clamp") };
    let block = Accessory::Block { length: 40.0, width: 50.0, height: clamp_height };
    let step = Accessory::StepBlock { steps: 1, rise: clamp_height, run: 40.0, width: 30.0 };
    // Two of them go 2 mm past the stud to the toe. The step block is beside the stud, and the user
    // can add it before the clamp or after it.
    let near = stud_offset - 2.0;
    for (what, x, y, up, turn, first) in
        [(&block, 25.0, 0.0, 5.0, 0.0, false), (&block, near + 20.0, 0.0, 8.0, 0.0, false), (&step, near, 25.0, 3.0, -90.0, false), (&step, near, 25.0, 3.0, -90.0, true)]
    {
        let mut j = job();
        let before = first.then(|| j.put(what, at(FAR + x, y, up, turn)));
        let strap = j.put(&clamp(), at(FAR, 0.0, 0.0, 0.0));
        let under = before.unwrap_or_else(|| j.put(what, at(FAR + x, y, up, turn)));
        let found = j.found();
        let said = |n: &str| found.iter().all(|f| f.text().contains(n));
        assert!(found.len() == 1 && found[0].kind == KIND && found[0].level == Level::Hold, "{what:?} at {x}: {found:?}");
        assert!(said(&format!("'{strap}'")) && said(&format!("'{under}'")) && said(&format!(" {up:.3} mm in ")), "{what:?} at {x}: {found:?}");
        j.go(&under, at(FAR + x, y, 0.0, turn));
        j.posts(&format!("{what:?} at {x}, down by the depth"));
    }
}

/// Behind the stud only a step block and a block are let through: other steel in the tail is held.
#[test]
fn other_steel_in_the_tail_of_a_strap_is_held() {
    let Accessory::StrapClamp { strap_length, stud_offset, heel_length, .. } = clamp() else { panic!("a clamp") };
    // Between the stud and the heel, 5 mm in the side of the strap.
    let x = 0.5 * (stud_offset + strap_length - heel_length);
    let side = 15.875 - 5.0;
    let bar = Accessory::soft_jaw(20.0, 60.0, 20.0);
    let pair = Accessory::Parallels { height: 60.0, thickness: 6.0, length: 20.0, spacing: 40.0 };
    for (what, y) in [(&bar, side), (&pair, side + 26.0), (&clamp(), side)] {
        let mut j = job();
        let strap = j.put(&clamp(), at(FAR, 0.0, 0.0, 0.0));
        let turn = if matches!(what, Accessory::StrapClamp { .. }) { 90.0 } else { 0.0 };
        let other = j.put(what, at(FAR + x, y, 0.0, turn));
        let found = j.found();
        let named = |n: &str| found.iter().all(|f| f.text().contains(&format!("'{n}'")));
        assert!(found.len() == 1 && found[0].kind == KIND && found[0].level == Level::Hold && named(&strap) && named(&other), "{what:?}: {found:?}");
        assert!(j.post().is_err(), "{what:?}: it posts");
    }
}

/// A 1-2-3 block has holes, and it is drawn with none. The stud of a clamp goes through it.
#[test]
fn a_stud_goes_through_a_block() {
    let Accessory::StrapClamp { stud_offset, .. } = clamp() else { panic!("a clamp") };
    // Under the strap, and 5 mm up in it.
    for (up, posts) in [(0.0, true), (10.4, false)] {
        let mut j = job();
        j.put(&clamp(), at(FAR, 0.0, 0.0, 0.0));
        let block = j.put(&Accessory::Block { length: 50.0, width: 50.0, height: 20.0 }, at(FAR + stud_offset, 0.0, up, 0.0));
        if posts {
            j.posts("the stud in a block under the strap");
        } else {
            let found = j.found();
            assert!(found.len() == 1 && found[0].text().contains(&format!("'{block}'")) && found[0].text().contains("5.000 mm"), "{found:?}");
        }
    }
}
