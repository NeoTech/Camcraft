//! #5312: on a non-RTCP AC trunnion, a 3+2 section posted by a script that
//! declares `trunnionIndexedAngles = true` (mach4) is judged on the A and C
//! that the script indexes to (`kinematics::indexed_angles`) and the X, Y
//! and Z that pose puts the machine at - not on the canonical `[A, B, 0]`
//! letters, which name a B this machine does not have. A script without
//! the declaration keeps the canonical judgment.
//!
//! Provenance: our own tests over the invented trunnion of
//! `ac_trunnion_swing` (round numbers, vendor "Camcraft").
//!
//! Gate map (#5312): covers app::machine (check_ops, trunnion_index), app::posting (post_setup).

use camcraft_app::commands::{History, SelectPost};
use camcraft_app::machine::{check_document, Machine};
use camcraft_app::schema::PostRef;
use flecs_ecs::prelude::*;

use crate::ac_trunnion_swing::machine;

/// The test trunnion with A's travel `a` and X's travel `x` (None keeps
/// the file's).
fn trunnion_machine(a: (f64, f64), x: Option<(f64, f64)>) -> Machine {
    let mut m: Machine = machine(300.0, Some([0.0, 0.0, -40.0]));
    for ax in &mut m.axes {
        match ax.name.as_str() {
            "A" => ax.travel = Some(a),
            "X" if x.is_some() => ax.travel = x,
            _ => {}
        }
    }
    m
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft_ac5312_{tag}_{}.nc", std::process::id()));
    let r = camcraft_app::posting::post_setup(world, &out).map(|_| std::fs::read_to_string(&out).expect("the program"));
    let _ = std::fs::remove_file(&out);
    r
}

#[test]
fn a_3plus2_section_mach4_indexes_passes_the_machine_check() {
    // The slot tilted 30 degrees toward +X: the canonical letters read
    // B 30. Mach4 indexes A and C instead (|A| 30, C a quarter turn; the
    // posted angles are pinned against the rule in camcraft-post's
    // `script_rotary/mach4_indexed.rs`), and the gate judges that pose:
    // it is inside every travel. The clearance clears the block along the
    // tilted axis. The post is not blocked for the machine; the slot's own
    // stock warning (its start lies in the block at this tilt) is the
    // verifier's, not this law's.
    let m = trunnion_machine((-120.0, 120.0), None);
    let world = crate::ac_trunnion_ops::doc_clear(m.clone(), Some((0.0, 30.0)), 150.0);
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    if let Err(e) = post(&world, "reach") {
        assert!(!e.contains("limit problem") && !e.contains("B axis"), "{e}");
    }
}

#[test]
fn the_indexed_pose_s_slides_are_judged_and_block_the_post() {
    // X travel ±5: the slot runs over 20 mm, so the indexed pose puts X
    // past the stroke.
    let m = trunnion_machine((-120.0, 120.0), Some((-5.0, 5.0)));
    let world = crate::ac_trunnion_ops::doc(m.clone(), Some((0.0, 30.0)));
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.contains("the indexed pose") && p.contains("puts X at") && p.contains("travel [-5, 5]")),
        "{:?}",
        c.problems
    );
    assert!(!c.problems.iter().any(|p| p.contains("B axis")), "{:?}", c.problems);
    let err = post(&world, "slides").expect_err("never silently posted");
    assert!(err.contains("puts X at"), "{err}");
}

#[test]
fn an_orientation_the_trunnion_cannot_index_is_named() {
    // A travel ±20: a 30 degree tilt needs |A| 30 on either branch.
    let m = trunnion_machine((-20.0, 20.0), None);
    let world = crate::ac_trunnion_ops::doc(m.clone(), Some((0.0, 30.0)));
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.iter().any(|p| p.contains("cannot index")), "{:?}", c.problems);
    assert!(!c.problems.iter().any(|p| p.contains("B axis")), "{:?}", c.problems);
    assert!(post(&world, "reachless").is_err(), "never silently posted");
}

#[test]
fn a_script_that_does_not_declare_the_rule_keeps_the_canonical_judgment() {
    // Mach4's own text without the declaration: nothing says which letters
    // it writes, so the canonical B 30 is judged, as before #5312.
    let m = trunnion_machine((-120.0, 120.0), None);
    let world = crate::ac_trunnion_ops::doc(m.clone(), Some((0.0, 30.0)));
    let text = camcraft_app::posting::builtin_post_text("Mach4").expect("mach4.cps");
    let plain: String = text.lines().filter(|l| !l.starts_with("trunnionIndexedAngles")).collect::<Vec<_>>().join("\n");
    assert_ne!(plain.len(), text.trim_end().len(), "mach4 declares the rule");
    let path = std::env::temp_dir().join(format!("camcraft_ac5312_plain_{}.cps", std::process::id()));
    std::fs::write(&path, plain).expect("write the user's post");
    let post_ref = PostRef::File(path.to_string_lossy().into_owned());
    History::default().execute(&world, SelectPost::new(&world, post_ref).expect("select"));
    let c = check_document(&world, &m).expect("checks");
    let _ = std::fs::remove_file(&path);
    assert!(c.problems.iter().any(|p| p.contains("B axis")), "{:?}", c.problems);
}
