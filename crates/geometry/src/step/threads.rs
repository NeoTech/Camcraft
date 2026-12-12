//! The modeled-thread scan of a STEP import (#6374, slice S3): the detector
//! of `camcraft_kernel::thread_detect` runs once on the final meshes of the
//! file, after the budget retry loop, and its finds become the plain records
//! of [`crate::thread_scan`]. It only reads: the facets are those of the
//! kernel's machining meshes whether the scan runs or not, and a scan that
//! fails never refuses the import. A part of the file that could not be
//! scanned (an open mesh, a sheet, the face budget, a cancel) is named, so
//! it never reads as "no threads".
//!
//! Provenance: our own glue over the detector (ISO 68-1 thread profile) and
//! the plug's class rules (`thread_plug::from_find`); no HSMWorks material
//! consulted.

use camcraft_kernel::CancelToken;
use camcraft_kernel::machining_mesh::MachiningMesh;
use camcraft_kernel::solidcore_step::StepModel;
use camcraft_kernel::thread_detect::{self, DetectLimits, Detection, EndKind, Hand, NotChecked, ThreadCause, ThreadFind};

use super::StepMesh;
use crate::thread_scan::{FoundThread, ScanHand, ScanState, ThreadScan, ranges_of};

/// The scan of `read`'s file, stored on it, with one note when the scan did
/// not run to its end.
pub(super) fn attach(mut read: StepMesh, import: &StepModel, meshes: &[(String, MachiningMesh)], stop: &CancelToken) -> StepMesh {
    let scan = scan(import, meshes, DetectLimits::default(), stop);
    if let ScanState::NotChecked(why) = &scan.state {
        read.notes.push(format!("STEP: the modeled threads were not checked ({why})"));
    }
    read.threads = Some(scan);
    read
}

/// Scan every solid of the file. The facet index of a solid starts where the
/// facets of the solids before it end (the order of `finish`).
fn scan(import: &StepModel, meshes: &[(String, MachiningMesh)], limits: DetectLimits, stop: &CancelToken) -> ThreadScan {
    let mut finds = Vec::new();
    let mut unchecked: Vec<String> = Vec::new();
    if !import.sheets.is_empty() {
        unchecked.push("the file holds a sheet (an open surface), which is not scanned".to_owned());
    }
    let mut base = 0usize;
    for (i, (label, mesh)) in meshes.iter().enumerate() {
        let start = base;
        base = base.saturating_add(mesh.triangles.len());
        let Some(solid) = import.solids.get(i) else {
            continue; // a sheet: named above
        };
        match thread_detect::detect_step(solid, mesh, limits, stop) {
            Ok(Detection::Complete(list)) => finds.extend(list.iter().map(|f| found(i, start, f, mesh))),
            Ok(Detection::NotChecked(why)) => {
                let cancelled = why == NotChecked::Cancelled;
                unchecked.push(format!("{label}: {}", describe(&why)));
                if cancelled {
                    break;
                }
            }
            Err(e) => unchecked.push(format!("{label}: the detector refused the mesh ({e})")),
        }
    }
    let state = if unchecked.is_empty() { ScanState::Complete } else { ScanState::NotChecked(unchecked.join("; ")) };
    ThreadScan { state, assumed_mm: import.assumed_mm, finds }
}

fn describe(why: &NotChecked) -> String {
    match why {
        NotChecked::OpenMesh { open_sides } => format!("the mesh is open ({open_sides} sides are not shared by two facets)"),
        NotChecked::OverBudget { faces, budget } => format!("{faces} faces would enter the helix fit, over the budget of {budget}"),
        NotChecked::Cancelled => "the scan was cancelled".to_owned(),
    }
}

fn found(solid: usize, start: usize, f: &ThreadFind, mesh: &MachiningMesh) -> FoundThread {
    let (not_replaceable, unverified) = classify(f);
    let facets = |faces: &[u32]| {
        let hit: Vec<usize> =
            mesh.tri_face.iter().enumerate().filter(|(_, face)| faces.binary_search(face).is_ok()).map(|(t, _)| start.saturating_add(t)).collect();
        ranges_of(&hit)
    };
    FoundThread {
        solid,
        axis_origin: f.axis_origin,
        axis_dir: f.axis_dir,
        major_mm: f.major_mm,
        minor_mm: f.minor_mm,
        bottom: f.bottom,
        top: f.top,
        through: f.through,
        ends: [end_name(f.ends[0]).to_owned(), end_name(f.ends[1]).to_owned()],
        pitch_mm: f.helix.as_ref().map(|h| h.pitch_mm),
        starts: f.helix.as_ref().map_or(0, |h| h.starts),
        hand: f.helix.as_ref().map(|h| if h.hand == Hand::Left { ScanHand::Left } else { ScanHand::Right }),
        flank_deg: f.helix.as_ref().map(|h| h.flank_deg),
        turns: f.helix.as_ref().map(|h| h.turns),
        causes: f.causes.iter().map(|c| cause_name(*c).to_owned()).collect(),
        not_replaceable,
        unverified,
        thread_facets: facets(&f.thread_faces),
        end_facets: facets(&f.end_faces),
    }
}

/// The name of an end, for the record.
fn end_name(end: EndKind) -> &'static str {
    match end {
        EndKind::Open => "open",
        EndKind::Chamfer => "chamfer",
        EndKind::Bore => "bore",
        EndKind::StepToBore => "step to bore",
        EndKind::DrillPoint => "drill point",
        EndKind::Floor => "floor",
        EndKind::General => "general face",
        EndKind::Missing => "missing",
    }
}

/// The name of a detector cause, for the record.
fn cause_name(c: ThreadCause) -> &'static str {
    match c {
        ThreadCause::Tapered => "tapered",
        ThreadCause::FlankAngle => "flank angle",
        ThreadCause::MultiStart => "multi-start",
        ThreadCause::Partial => "partial",
        ThreadCause::PitchNotConstant => "pitch not constant",
        ThreadCause::NotFullCircle => "not full circle",
        ThreadCause::EndNotBuildable => "end not buildable",
        ThreadCause::ProfileUnread => "profile unread",
    }
}

/// Plan 6.5: class B2 (no bore can be built; the first cause by this order)
/// and class B1 (a bore can be built, something cannot be checked). The
/// words equal the plug's own refusal of the same cause
/// (`thread_plug::PlugCause`); a test pins that.
fn classify(f: &ThreadFind) -> (Option<String>, Vec<String>) {
    let mut b1 = Vec::new();
    let mut b2: Option<&'static str> = None;
    let mut refuse = |why: &'static str| {
        b2.get_or_insert(why);
    };
    for c in &f.causes {
        match c {
            ThreadCause::NotFullCircle => refuse("cut by another feature"),
            ThreadCause::EndNotBuildable => refuse("thread end cannot be built"),
            ThreadCause::ProfileUnread => refuse("thread profile not measured"),
            ThreadCause::Tapered => b1.push("tapered thread".to_owned()),
            ThreadCause::FlankAngle => b1.push("not a 60 degree thread".to_owned()),
            ThreadCause::MultiStart => b1.push("multi-start thread".to_owned()),
            ThreadCause::Partial => b1.push("partial thread".to_owned()),
            ThreadCause::PitchNotConstant => b1.push("pitch is not constant".to_owned()),
        }
    }
    for end in f.ends {
        match end {
            EndKind::Open => {}
            EndKind::Chamfer => refuse("cone entry, not built yet"),
            EndKind::Bore | EndKind::StepToBore | EndKind::DrillPoint | EndKind::Floor => refuse("blind thread, not built yet"),
            EndKind::General | EndKind::Missing => refuse("thread end cannot be built"),
        }
    }
    if !f.through {
        refuse("blind thread, not built yet");
    }
    if f.helix.is_none() {
        refuse("thread profile not measured");
    }
    (b2.map(str::to_owned), b1)
}

#[cfg(test)]
mod tests {
    use camcraft_kernel::thread_detect::HelixFit;

    use super::*;
    use crate::thread_plug::{PlugCause, from_find};

    fn clean() -> ThreadFind {
        ThreadFind {
            axis_origin: [0.0; 3],
            axis_dir: [0.0, 0.0, 1.0],
            major_mm: 8.0,
            minor_mm: 6.8,
            bottom: 0.0,
            top: 10.0,
            ends: [EndKind::Open, EndKind::Open],
            through: true,
            helix: Some(HelixFit {
                lead_mm: 1.25,
                pitch_mm: 1.25,
                starts: 1,
                hand: Hand::Right,
                flank_deg: 60.0,
                root_width_mm: 0.16,
                crest_width_mm: 0.3,
                turns: 8.0,
                max_residual_mm: 0.001,
                chains: 4,
            }),
            causes: Vec::new(),
            thread_faces: vec![1],
            end_faces: vec![2],
        }
    }

    /// What the plug says of a find, as a class and a text.
    fn plug_says(f: &ThreadFind) -> Option<PlugCause> {
        from_find(0, f, 3.4, vec![0], vec![1]).err().map(|e| e.cause)
    }

    #[test]
    fn a_clean_open_through_thread_is_replaceable_and_verified() {
        assert_eq!(classify(&clean()), (None, Vec::new()));
        assert_eq!(plug_says(&clean()), None);
    }

    #[test]
    fn each_cause_reads_as_the_plug_reads_it() {
        use ThreadCause::*;
        for c in [NotFullCircle, EndNotBuildable, ProfileUnread, Tapered, FlankAngle, MultiStart, Partial, PitchNotConstant] {
            let mut f = clean();
            f.causes = vec![c];
            let (b2, b1) = classify(&f);
            match plug_says(&f).expect("the plug refuses each cause") {
                PlugCause::NotVerified(why) => assert_eq!((b2, b1), (None, vec![why.to_owned()]), "{c:?}"),
                other => assert_eq!((b2, b1), (Some(other.to_string()), Vec::new()), "{c:?}"),
            }
        }
    }

    #[test]
    fn each_end_kind_and_a_blind_thread_read_as_the_plug_reads_them() {
        use EndKind::*;
        for e in [Open, Chamfer, Bore, StepToBore, DrillPoint, Floor, General, Missing] {
            for at in 0..2 {
                let mut f = clean();
                f.ends[at] = e;
                let want = plug_says(&f).map(|c| c.to_string());
                assert_eq!(classify(&f).0, want, "{e:?} at {at}");
            }
        }
        let mut blind = clean();
        blind.through = false;
        assert_eq!(classify(&blind).0, plug_says(&blind).map(|c| c.to_string()));
        assert_eq!(classify(&blind).0.as_deref(), Some("blind thread, not built yet"));
    }

    #[test]
    fn a_find_without_a_helix_is_not_measured() {
        let mut f = clean();
        f.helix = None;
        assert_eq!(classify(&f).0, plug_says(&f).map(|c| c.to_string()));
        assert_eq!(classify(&f).0.as_deref(), Some("thread profile not measured"));
    }

    #[test]
    fn a_cut_thread_with_a_tapered_cause_keeps_both_classes() {
        let mut f = clean();
        f.causes = vec![ThreadCause::Tapered, ThreadCause::NotFullCircle];
        let (b2, b1) = classify(&f);
        assert_eq!(b2.as_deref(), Some("cut by another feature"));
        assert_eq!(b1, vec!["tapered thread".to_owned()]);
    }
}

#[cfg(test)]
mod scan_tests {
    use camcraft_kernel::machining_mesh::machining_mesh;
    use camcraft_kernel::solidcore_impl::SolidcoreKernel;
    use camcraft_kernel::solidcore_step::import_step_model_assuming;

    use super::*;

    /// The public plate model, read and meshed by the kernel.
    fn plate() -> (StepModel, Vec<(String, MachiningMesh)>) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/plate/interface_plate_y.step");
        let data = std::fs::read(path).expect("the plate model");
        let stop = CancelToken::new();
        let import = import_step_model_assuming(&mut SolidcoreKernel::default(), &data, &stop, None).expect("the kernel reads it");
        let meshes = import.solids.iter().map(|s| ("solid #1".to_owned(), machining_mesh(s, 0.02, &stop).expect("the kernel meshes it"))).collect();
        (import, meshes)
    }

    fn two_plates() -> (StepModel, Vec<(String, MachiningMesh)>) {
        let (mut first, mut meshes) = plate();
        let (mut second, mut second_meshes) = plate();
        first.solids.append(&mut second.solids);
        second_meshes[0].0 = "solid #2".to_owned();
        meshes.append(&mut second_meshes);
        (first, meshes)
    }

    fn not_checked(scan: &ThreadScan) -> &str {
        match &scan.state {
            ScanState::NotChecked(why) => why,
            ScanState::Complete => panic!("expected a scan that did not run to its end: {scan:?}"),
        }
    }

    #[test]
    fn the_plate_scan_is_complete_with_the_two_threads() {
        let (import, meshes) = plate();
        let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
        assert_eq!(scan.state, ScanState::Complete);
        assert_eq!(scan.finds.len(), 2);
    }

    #[test]
    fn a_cancelled_scan_says_so_and_never_reads_as_no_threads() {
        let (import, meshes) = two_plates();
        let stop = CancelToken::new();
        stop.cancel();
        let scan = scan(&import, &meshes, DetectLimits::default(), &stop);
        assert_eq!(not_checked(&scan), "solid #1: the scan was cancelled");
        assert!(scan.finds.is_empty());
    }

    #[test]
    fn an_open_mesh_is_not_checked_and_earlier_finds_are_kept() {
        let (import, mut meshes) = two_plates();
        meshes[1].1.triangles.pop();
        meshes[1].1.tri_face.pop();
        let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
        let why = not_checked(&scan);
        assert!(why.starts_with("solid #2: the mesh is open"), "{why}");
        assert_eq!(scan.finds.len(), 2);
        assert!(scan.finds.iter().all(|find| find.solid == 0));
    }

    #[test]
    fn a_scan_over_the_face_budget_is_not_checked() {
        let (import, meshes) = plate();
        let limits = DetectLimits { max_fit_faces: 0 };
        let scan = scan(&import, &meshes, limits, &CancelToken::new());
        let why = not_checked(&scan);
        assert!(why.ends_with("faces would enter the helix fit, over the budget of 0"), "{why}");
        assert!(scan.finds.is_empty());
    }

    #[test]
    fn a_mesh_that_the_detector_refuses_is_named_and_never_refuses_the_import() {
        let (import, mut meshes) = plate();
        meshes[0].1.tri_face.pop();
        let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
        let why = not_checked(&scan);
        assert!(why.starts_with("solid #1: the detector refused the mesh"), "{why}");
        assert!(scan.finds.is_empty());
    }

    #[test]
    fn the_unit_that_was_assumed_is_kept_with_the_scan() {
        let (mut import, meshes) = plate();
        import.assumed_mm = Some(25.4);
        let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
        assert_eq!(scan.assumed_mm, Some(25.4));
    }
}
