//! A pair that stands clear behind the end of a wide soft jaw holds nothing (#10109), and the
//! rows of the review of #10088 that pin the answer of the bed and the deeper bar.

use super::*;

/// The soft jaw of the issue: 250 x 20 x 20, wider than the vise.
fn wide() -> Accessory {
    Accessory::SoftJaw { width: 250.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() }
}

/// Bars of 40 x 5 x 20 with 10 between them: 20 over both.
fn bars() -> Accessory {
    Accessory::Parallels { height: 20.0, thickness: 5.0, length: 40.0, spacing: 10.0 }
}

/// The vise with the wide soft jaws at Y22 and Y-22, and where its middle is along X. It holds
/// the stock, or it is the empty one beside the vise that holds it.
fn vise(holds_stock: bool) -> (Job, f64) {
    let (mut j, x) = if holds_stock { (Job::bare(60.0, 10.0), 0.0) } else { (Job::new(130.0), 128.5) };
    j.empty = j.vise(&sized(84.0), spot(x, 0.0, 0.0, 0.0));
    for (y, deg) in [(22.0, 0.0), (-22.0, 180.0)] {
        j.insert(&wide(), spot(x, y, 0.0, deg));
    }
    if holds_stock {
        // The pair that carries the stock, in the middle of the vise.
        j.insert(&Accessory::Parallels { height: 10.0, thickness: 10.0, length: 20.0, spacing: 24.0 }, Location::default());
    }
    (j, x)
}

/// The pair of the issue at `x` along the vise and `y` across it. At y = 55 its inner bar is
/// 3 mm behind the back of the soft jaw (Y42), and 7.5 mm past the end of the vise.
#[test]
fn a_pair_clear_behind_the_end_of_a_wide_soft_jaw_holds_nothing() {
    for holds_stock in [false, true] {
        for side in [1.0, -1.0] {
            let (mut j, x) = vise(holds_stock);
            j.insert(&bars(), spot(x + 90.0, side * 55.0, 0.0, 0.0));
            assert!(j.holds().is_empty(), "stock {holds_stock}, side {side}: {:?}", j.holds());
        }
    }
}

/// The same pair 5 mm nearer: its inner bar is in the steel of the soft jaw.
#[test]
fn the_same_pair_in_the_soft_jaw_is_held() {
    for holds_stock in [false, true] {
        for side in [1.0, -1.0] {
            let (mut j, x) = vise(holds_stock);
            let name = j.insert(&bars(), spot(x + 90.0, side * 50.0, 0.0, 0.0));
            let holds = j.holds();
            // The empty vise reads each bar: the inner one, 45 - 22. The vise that holds the stock
            // reads the pair over both bars: 60 - 22.
            let words = format!("the parallels '{name}' stand {:.3} mm in the soft jaw '", if holds_stock { 38.0 } else { 23.0 });
            assert!(holds.len() == 1 && holds[0].what.contains(&words), "stock {holds_stock}, side {side}: {holds:?}");
        }
    }
}

/// Review 8294660089 of #10498, BLOCKER 1: soft jaws drawn off the jaws of an empty vise. The
/// vise opens 114 (its jaws at Y57 and Y-57); the soft jaws, 180 x 25 x 20, have their faces at
/// Y22 and Y-22, so their backs are at Y42 and Y-42. A block 12 x 10 x 15 in the gap, Y44.5 to
/// Y54.5, stands where the soft jaw stands when it is bolted to the vise jaw: it is held as on
/// `main`, 54.5 - 22 deep, on both sides, and the post is refused.
#[test]
fn a_block_in_the_gap_behind_a_soft_jaw_drawn_off_the_vise_jaw_is_held() {
    for side in [1.0, -1.0] {
        let mut j = Job::new(130.0);
        j.empty = j.vise(&sized(114.0), spot(600.0, 0.0, 0.0, 0.0));
        for (y, deg) in [(22.0, 0.0), (-22.0, 180.0)] {
            j.insert(&Accessory::SoftJaw { width: 180.0, height: 25.0, thickness: 20.0, spec: JawSpec::default() }, spot(600.0, y, 0.0, deg));
        }
        let block = j.insert(&Accessory::Block { length: 12.0, width: 10.0, height: 15.0 }, spot(600.0, side * 49.5, 0.0, 0.0));
        let holds = j.holds();
        assert!(
            holds.iter().any(|f| f.what.contains(&format!("'{block}'")) && f.what.contains("32.500 mm in the soft jaw '")),
            "side {side}: {holds:?}"
        );
        let why = j.hole(AWAY).expect_err("the post went through");
        assert!(why.contains(&block), "side {side}: {why}");
    }
}

/// Two pairs in the steel of a soft jaw of the vise that holds the stock: the two are named.
#[test]
fn two_pairs_in_the_steel_of_a_jaw_are_named() {
    let (mut j, x) = vise(true);
    let a = j.insert(&bars(), spot(x + 40.0, 32.0, 0.0, 0.0));
    let b = j.insert(&bars(), spot(x - 40.0, 32.0, 0.0, 0.0));
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{holds:?}");
    for name in [a, b] {
        assert!(holds[0].what.contains(&format!("the parallels '{name}' stand")), "{name}: {holds:?}");
    }
}

/// A pair across the jaws that also reaches them: the text is pinned as it is.
#[test]
fn a_pair_across_the_jaws_that_reaches_them_says_so() {
    let (mut j, x) = vise(false);
    let long = Accessory::Parallels { height: 20.0, thickness: 5.0, length: 70.0, spacing: 10.0 };
    let name = j.insert(&long, spot(x, 0.0, 0.0, 90.0));
    let holds = j.holds();
    // The empty vise says how deep the bars stand in the steel, and not that the pair is across.
    let words = format!("the parallels '{name}' stand 13.000 mm in the soft jaw 'Soft jaw (2)'");
    assert!(holds.len() == 1 && holds[0].what == words, "{holds:?}");
    assert_eq!(holds[0].refusal.as_deref(), Some(ADVICE), "{holds:?}");
}

/// From the review of #10088: the pair that carries the stock is right, and a lower pair beside
/// it lies on its head in the bed: no seat is offered.
#[test]
fn a_pair_on_its_head_in_the_bed_is_offered_no_seat() {
    let mut j = Job::bare(60.0, 10.0);
    j.empty = j.vise(&sized(44.0), Location::default());
    let pair = |height: f64| Accessory::Parallels { height, thickness: 10.0, length: 20.0, spacing: 24.0 };
    j.insert(&pair(10.0), Location::default());
    let at = Location { pos: Point3::new(40.0, 0.0, 2.0), rot: quat_from_axis_angle(0, 180.0_f64.to_radians()) };
    let name = j.insert(&pair(5.0), at);
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].what.contains(&format!("the parallels '{name}' stand 3.000 mm in {BED}")), "{holds:?}");
    assert_eq!(holds[0].refusal.as_deref(), Some(BED_ADVICE), "{holds:?}");
}

/// From the review of #10088: a pair rolled 5 degrees about its length says the depth of the
/// deeper bar: 5 + 17 sin 5 degrees.
#[test]
fn a_pair_rolled_about_its_length_says_the_deeper_bar() {
    for deg in [5.0, -5.0] {
        let mut j = two_vises(false);
        let pair = Accessory::Parallels { height: 20.0, thickness: 10.0, length: 20.0, spacing: 14.0 };
        let at = Location { pos: Point3::new(110.0, 0.0, -5.0), rot: quat_from_axis_angle(0, f64::to_radians(deg)) };
        let name = j.insert(&pair, at);
        j.held(&name, 6.482, BED, &format!("rolled {deg}"));
    }
}
