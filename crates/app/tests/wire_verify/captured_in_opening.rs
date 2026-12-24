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
