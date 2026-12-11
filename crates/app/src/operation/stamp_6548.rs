//! The scoped salt of #6548: a 2D Contour with the level link `Auto` steps
//! its closed rings down in place where the stay-down law proves it. The
//! link word is in the digest, so the stamp of a stated Clearance, Retract
//! or Keep down link never moves; the salt marks the Auto output, so a cache
//! made by a build that read Auto as Clearance reads Stale once. An Auto op
//! with tabs, an overlap, control-side compensation or a picked exit keeps
//! its old stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// Whether the op's level link is kept down by default (the same test as
/// `machining2d::contour_stay_default`, without the ring-by-ring proof).
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { links, tab_count, picks, .. } = params else {
        return false;
    };
    links.level == Link::Auto
        && *tab_count == 0
        && links.approach.overlap <= 0.0
        && !links.approach.compensation.in_control()
        && picks.exit.is_empty()
}

/// Write the #6548 salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-stay-down-closed-6548");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour() -> OpParams {
        seed_params(OpType::Contour.ordinal())
    }

    #[test]
    fn only_a_default_link_contour_without_the_refusing_choices_moves() {
        assert!(applies(&contour()), "the seeded Contour keeps down by default");
        for (what, edit) in [
            ("stated clearance link", (|l: &mut crate::links::Links, _: &mut u32| l.level = Link::Clearance) as fn(&mut _, &mut _)),
            ("retract link", |l, _| l.level = Link::Retract),
            ("keep-down link", |l, _| l.level = Link::KeepDown),
            ("overlap", |l, _| l.approach.overlap = 1.0),
            ("control comp", |l, _| l.approach.compensation = crate::links::Compensation::Control),
            ("tabs", |_, t| *t = 3),
        ] {
            let mut p = contour();
            if let OpParams::Contour { links, tab_count, .. } = &mut p {
                edit(links, tab_count);
            }
            assert!(!applies(&p), "{what} keeps its stamp");
        }
        assert!(!applies(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_salt_moves_the_digest_only_where_it_applies() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&contour()), empty);
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty);
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_6548::write(params, &mut h)"), "stamp_at must call the scoped salt");
    }
}
