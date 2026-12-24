//! The scoped salt of #7795: V2 plans a conventional 2D Pocket now. Before,
//! V2 refused it by a setting, so under DEBUGGING V2 PATHS its cache held a
//! path of the old planner. That path reads Stale once under V2, and is
//! planned by V2 when it is generated again. Under the old planner, and for
//! each other pocket, the stamp does not change.
//! Provenance: our own staleness design (`stamp`, the #3704 law; the #8369
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a conventional 2D Pocket.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket { climb: false, .. })
}

/// Write the #7795 salt into `h` where [`applies`] holds. The stamp calls it
/// only where the V2 planner plans the op.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"v2-pocket-conventional-7795");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn with_climb(kind: OpType, way: bool) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket { climb, .. } | OpParams::Contour { climb, .. } = &mut p {
            *climb = way;
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_conventional_pocket_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&with_climb(OpType::Pocket, false)), empty, "a conventional pocket reads stale once");
        assert_eq!(digest(&with_climb(OpType::Pocket, true)), empty, "a climb pocket keeps its stamp");
        assert_eq!(digest(&with_climb(OpType::Contour, false)), empty, "a conventional contour keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt_under_the_v2_choice_only() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        let v2 = src.find("h.write(b\"planner-v2-8181\");").expect("the #8181 digest");
        let salt = src.find("stamp_7795::write(params, &mut h)").expect("stamp_full calls the scoped salt");
        assert!(salt > v2 && !src[v2..salt].contains('}'), "the salt is written in the V2 branch only");
    }
}
