//! #8510: an untabbed captured cut whose outline lies fully inside an
//! opening that an earlier cut already removed cuts air and must be
//! refused with NothingFreed instead of passing and posting.
//! Provenance: our own fixtures matching the #8510 repro.

use super::*;

#[test]
fn a_captured_cut_inside_an_earlier_opening_is_refused() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let setup = |dx: f64, dy: f64| {
        let (mut h, world) = wire_iso_world();
        let big = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
        let small = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
        h.execute(&world, ImportModel::from_mesh("big", big));
        h.execute(&world, ImportModel::from_mesh("small", small));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 12.0 }, Location::default()).expect("stock"));
        (h, world)
    };
    let captured = |side: WireSide, start: [f64; 2]| {
        let mut p = wire_op(side, Some(start), None);
        if let OpParams::WireContour(w) = &mut p {
            w.capture = true;
        }
        p
    };

    // Case 1: 10 x 10 captured punch inside an earlier 40 x 20 punch opening.
    let (mut h, world) = setup(80.0, 60.0);
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("gen1"));
    h.execute(&world, CreateOperation::new(&world, "Punch2", "EDM-W025", SrcRef::Entity("small".into()), captured(WireSide::Punch, [-8.0, 0.0])).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Punch2").expect("gen2"));
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")),
        "expected Punch2 NothingFreed refusal, got: {problems:?}"
    );
    let out = std::env::temp_dir().join(format!("camcraft-8510-inner-{}.nc", std::process::id()));
    let err = posting::post_script(&world, &out, cps).expect_err("air cut must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("the cut frees no material"), "{err}");

    // Case 2: a second copy of Punch1 in the exact same 40 x 20 opening,
    // both on the wide stock (80 x 60) and on a thin-rim stock (40.4 x 20.4)
    // where Punch1's kerf consumes the entire remaining plate, and for a
    // tabbed copy of Punch1 on that thin-rim stock.
    for (label, dx, dy, op2) in [
        ("wide-captured", 80.0, 60.0, captured(WireSide::Punch, [-23.0, 0.0])),
        ("thin-rim-captured", 40.4, 20.4, captured(WireSide::Punch, [-23.0, 0.0])),
        ("thin-rim-tabbed", 40.4, 20.4, wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))),
    ] {
        let (mut h2, world2) = setup(dx, dy);
        h2.execute(&world2, CreateOperation::new(&world2, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
        h2.execute(&world2, GenerateOperation::new(&world2, "Punch1").expect("gen1"));
        h2.execute(&world2, CreateOperation::new(&world2, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), op2).expect("op2"));
        h2.execute(&world2, GenerateOperation::new(&world2, "Punch2").expect("gen2"));
        let problems2 = posting::verification_gate(&world2);
        assert!(
            problems2.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")),
            "{label}: expected Punch2 NothingFreed refusal, got: {problems2:?}"
        );
        let out2 = std::env::temp_dir().join(format!("camcraft-8510-{label}-{}.nc", std::process::id()));
        let err2 = posting::post_script(&world2, &out2, cps).expect_err("air cut must not post");
        let _ = std::fs::remove_file(&out2);
        assert!(err2.contains("the cut frees no material"), "{label}: {err2}");
    }
}

/// #8510 follow-up (PR #8585 review): a part taller than its untouched
/// stock keeps `main`'s `part.union(stock)` verdict at heights above the
/// stock, both alone and with an earlier cut elsewhere; an earlier cut
/// that empties thin-rim stock still refuses a second cut in the opening
/// even when the part stands taller than the stock.
#[test]
fn a_part_taller_than_its_stock_keeps_main_refusal_and_prior_emptying() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let setup = |dx: f64, dy: f64, dz: f64| {
        let (mut h, world) = wire_iso_world();
        let big = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
        let small = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
        h.execute(&world, ImportModel::from_mesh("big", big));
        h.execute(&world, ImportModel::from_mesh("small", small));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, Location::default()).expect("stock"));
        (h, world)
    };
    let captured = |side: WireSide, start: [f64; 2]| {
        let mut p = wire_op(side, Some(start), None);
        if let OpParams::WireContour(w) = &mut p {
            w.capture = true;
        }
        p
    };

    // Row 1: no earlier cut, tabbed punch on 40 x 20 x 12 model.
    // H = 12 posts; H = 11, 10, 6 are refused with "the tabs do not hold it".
    let (mut h12, w12) = setup(80.0, 60.0, 12.0);
    h12.execute(&w12, CreateOperation::new(&w12, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op"));
    h12.execute(&w12, GenerateOperation::new(&w12, "Punch1").expect("gen"));
    assert!(posting::verification_gate(&w12).is_empty(), "H=12 must pass");
    let out12 = std::env::temp_dir().join(format!("camcraft-8510-h12-{}.nc", std::process::id()));
    posting::post_script(&w12, &out12, cps).expect("H=12 must post");
    let _ = std::fs::remove_file(&out12);

    for dz in [11.0, 10.0, 6.0] {
        let (mut h, w) = setup(80.0, 60.0, dz);
        h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op"));
        h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("gen"));
        let problems = posting::verification_gate(&w);
        assert!(
            problems.iter().any(|p| p.contains("the tabs do not hold it")),
            "H={dz}: expected TabsDoNotHold refusal, got: {problems:?}"
        );
        let out = std::env::temp_dir().join(format!("camcraft-8510-h{dz}-{}.nc", std::process::id()));
        let err = posting::post_script(&w, &out, cps).expect_err("taller part must not post");
        let _ = std::fs::remove_file(&out);
        assert!(err.contains("the tabs do not hold it"), "H={dz}: {err}");
    }

    // Row 2a: earlier cut elsewhere (10 x 10 captured) + taller tabbed 40 x 20 punch on 80 x 60 x 10.
    // The earlier cut did not empty stock, so Z > 10 keeps `part.union(stock)` and still refuses.
    let (mut hp, wp) = setup(80.0, 60.0, 10.0);
    hp.execute(&wp, CreateOperation::new(&wp, "Punch1", "EDM-W025", SrcRef::Entity("small".into()), captured(WireSide::Punch, [-8.0, 0.0])).expect("op1"));
    hp.execute(&wp, GenerateOperation::new(&wp, "Punch1").expect("gen1"));
    hp.execute(&wp, CreateOperation::new(&wp, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op2"));
    hp.execute(&wp, GenerateOperation::new(&wp, "Punch2").expect("gen2"));
    let problems = posting::verification_gate(&wp);
    assert!(problems.iter().any(|p| p.contains("the tabs do not hold it")), "prior+taller: {problems:?}");
    let outp = std::env::temp_dir().join(format!("camcraft-8510-prior-taller-{}.nc", std::process::id()));
    let errp = posting::post_script(&wp, &outp, cps).expect_err("prior+taller must not post");
    let _ = std::fs::remove_file(&outp);
    assert!(errp.contains("the tabs do not hold it"), "{errp}");

    // Row 2b: earlier cut empties thin-rim 40.4 x 20.4 x 10 stock under a 12 mm part.
    // Upper empty height inside the prior cut's z_span is marked cut, so Punch2 still refuses.
    let (mut ht, wt) = setup(40.4, 20.4, 10.0);
    ht.execute(&wt, CreateOperation::new(&wt, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
    ht.execute(&wt, GenerateOperation::new(&wt, "Punch1").expect("gen1"));
    ht.execute(&wt, CreateOperation::new(&wt, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op2"));
    ht.execute(&wt, GenerateOperation::new(&wt, "Punch2").expect("gen2"));
    let problemst = posting::verification_gate(&wt);
    assert!(problemst.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")), "thin+taller: {problemst:?}");
    let outt = std::env::temp_dir().join(format!("camcraft-8510-thin-taller-{}.nc", std::process::id()));
    let errt = posting::post_script(&wt, &outt, cps).expect_err("thin+taller air cut must not post");
    let _ = std::fs::remove_file(&outt);
    assert!(errt.contains("the cut frees no material"), "{errt}");
}

/// Review 6509971314 BLOCKER (first row of worker-1's table): on a
/// stepped model stock (base 80 x 60 from Z0 to Z2, boss 10.4 x 10.4 up
/// to Z12 at X0) with 10 x 10 x 12 bodies at X0 and X25, a captured cut
/// at X0 removes only the boss at X0; a tabbed cut on the untouched body
/// at X25 must still refuse with `TabsDoNotHold` and not post.
#[test]
fn stepped_stock_prior_cut_at_x0_keeps_tabbed_refusal_at_x25() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let (mut h, world) = wire_iso_world();
    let body_x0 = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
    let body_x25 = camcraft_app::geometry::cube(Point3::new(20.0, -5.0, 0.0), Point3::new(30.0, 5.0, 12.0));
    let base = camcraft_app::geometry::cube(Point3::new(-40.0, -30.0, 0.0), Point3::new(40.0, 30.0, 2.0));
    let boss = camcraft_app::geometry::cube(Point3::new(-5.2, -5.2, 2.0), Point3::new(5.2, 5.2, 12.0));
    let n_base = base.facets.len();
    let n_boss = boss.facets.len();
    let mut facets = Vec::with_capacity(n_base + n_boss);
    facets.extend_from_slice(&base.facets);
    facets.extend_from_slice(&boss.facets);
    let stepped = camcraft_app::geometry::Mesh {
        facets: facets.into(),
        solids: [0..n_base, n_base..n_base + n_boss].into(),
    };
    h.execute(&world, ImportModel::from_mesh("body_x0", body_x0));
    h.execute(&world, ImportModel::from_mesh("body_x25", body_x25));
    h.execute(&world, ImportModel::from_mesh("stepped_stock", stepped));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "stepped_stock".into() }, Location::default()).expect("stock"));

    let mut op1 = wire_op(WireSide::Punch, Some([-8.0, 0.0]), None);
    if let OpParams::WireContour(w) = &mut op1 {
        w.capture = true;
    }
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("body_x0".into()), op1).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("gen1"));

    let op2 = wire_op(WireSide::Punch, Some([17.0, 0.0]), Some([25.0, -5.0]));
    h.execute(&world, CreateOperation::new(&world, "Punch2", "EDM-W025", SrcRef::Entity("body_x25".into()), op2).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Punch2").expect("gen2"));

    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.contains("the tabs do not hold it")),
        "expected Punch2 TabsDoNotHold refusal on stepped stock, got: {problems:?}"
    );
    let out = std::env::temp_dir().join(format!("camcraft-8510-stepped-{}.nc", std::process::id()));
    let err = posting::post_script(&world, &out, cps).expect_err("stepped stock tabbed punch must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("the tabs do not hold it"), "{err}");
}
