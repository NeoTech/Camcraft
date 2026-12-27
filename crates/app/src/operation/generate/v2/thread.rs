//! Thread under the V2 path planner (#4890): the job settings that V2 does not
//! honour refused by name, the path of `machining2d::thread_v2`, and the mark
//! that holds the post. The parameters come from `thread_op::kernel_params`,
//! and the Thread arm of `generate` judges the path (R plane, open hole, wall)
//! as it judges a path of the old planner.
//! Provenance: our own design record `docs/decisions/4890-v2-thread.md`.

use crate::cl::Toolpath;
use crate::machining2d::{self, GenError, ThreadParams, V2_THREAD};
use crate::operation::planner_choice::V2_EXPERIMENTAL;

use super::contour::common_refusal;

/// The V2 path of one Thread job. V2 refuses no setting of the operation by
/// itself, so the stamp (#8181) counts each Thread as planned by V2.
pub(in crate::operation::generate) fn plan_job(p: &ThreadParams, tilted: bool, sketch: bool, boundary: bool, avoid: bool) -> Result<Toolpath, GenError> {
    // The tool is a thread mill: the door of the operation has judged it.
    if let Some(what) = common_refusal(0.0, tilted, sketch, boundary, avoid, true) {
        return Err(GenError::Invalid(format!("{V2_THREAD} {what} (turn DEBUGGING V2 PATHS off for the old planner)")));
    }
    let mut path = machining2d::thread_v2(p)?;
    path.notes.push(format!("{V2_EXPERIMENTAL} the path kernel planned this Thread; it can be shown and simulated, and it cannot be posted"));
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ThreadHand;
    use crate::machining2d::{ThreadForm, ThreadPasses};

    /// Each job setting is refused by its own name: two of the four flags in
    /// the wrong order would name a setting that the user did not set.
    #[test]
    fn each_job_setting_is_refused_by_its_own_name() {
        let p = ThreadParams {
            holes: Vec::new(),
            pitch: 1.25,
            form: ThreadForm::Iso60,
            tool_diameter: 6.0,
            rows: 1,
            infeed: 0.3,
            external: false,
            hand: ThreadHand::Right,
            climb: true,
            passes: ThreadPasses::default(),
            clearance_z: 10.0,
            r_z: None,
            retract_z: None,
            feed: 300.0,
            plunge_feed: 150.0,
            through_run: None,
        };
        let e = |t, s, b, a| plan_job(&p, t, s, b, a).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e(true, false, false, false).contains("a 3+2 tilt"));
        assert!(e(false, true, false, false).contains("a DXF sketch source"));
        assert!(e(false, false, true, false).contains("Boundary settings"));
        assert!(e(false, false, false, true).contains("'Do not touch' items"));
    }
}
