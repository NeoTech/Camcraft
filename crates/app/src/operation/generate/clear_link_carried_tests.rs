//! #8650: a path that is held for carried stock outside the declared one too is not
//! planned again. `run_one` says that hold after the choice between the two paths.
//! Provenance: our own test; the job is one of the jobs beside this file.

use super::*;
use crate::operation::carried_stock::Overhang;
use crate::operation::{CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED};

#[test]
fn a_path_that_is_held_for_undeclared_carried_stock_too_is_not_planned_again() {
    for j in HELD {
        let (world, _) = world(&j);
        let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "P").expect("op")).expect("operation");
        // The carried body is the block. The setup declares all of it, or 1 mm less on one side.
        let ([hx, hy], top) = (j.boss.half, j.boss.top + j.over);
        let body = (Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, top));
        let run = |less: f64| {
            let mut job = collect_job(&world, &op, "P").expect("collect");
            stage(&world, &op, "P", &mut job);
            let over = || Some(Overhang::of_boxes((body.0, Point3::new(hx - less, hy, top)), body));
            job.carried_overhang = over();
            job.again.as_mut().expect("a second reading").carried_overhang = over();
            run_job(job).expect("a path")
        };
        let says = |p: &Toolpath, what: &str| p.notes.iter().any(|n| n.starts_with(what));
        let (all, less) = (run(0.0), run(1.0));
        assert!(says(&all.0, CARRIED_OUTSIDE_NOTED) && !held(&all.1), "control, {j:?}: the second path is taken: {:?}", all.1);
        let first = made(&world).0.expect("first");
        assert!(says(&less.0, CARRIED_OUTSIDE_DECLARED) && less.0.moves == first.0.moves && less.1 == first.1, "{j:?}: the first path and its holds stay");
    }
}
