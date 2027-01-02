//! The scoped salt of #9437: Entry Arc now caps steep descending moves
//! (splitting true G18/G19 arcs and capping oblique chords) at `plunge_feed`.
//! Saved operations with an Entry Arc whose descent feed exceeds `plunge_feed`
//! can carry the old full-speed entry under `OpStatus::Ok`, so they read
//! `Stale` once and refuse to post until regenerated.
//! Provenance: our own staleness design (`stamp`, `#3704`); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Links;
use crate::machining3d::Entry3D;

fn has_arc(entry: Entry3D, links: &Links, feed: f64, plunge_feed: f64) -> bool {
    let uses_arc = entry == Entry3D::Arc || links.transition == Some(Entry3D::Arc);
    let pf = links.approach.plunge(plunge_feed);
    let df = links.approach.descent_feed(feed);
    uses_arc && pf.is_finite() && pf > 0.0 && df > pf
}

/// Whether a Contour stay-down arc can change its sweep-capped vertical drop
/// feed because `links.approach.plunge_feed` is below the op's `plunge_feed`
/// (even when cut/ramp feed is at or below `entry_pf`; #9437 review SHOULD-FIX 1).
fn stay_down_slower_plunge(entry: Entry3D, links: &Links, plunge_feed: f64) -> bool {
    let uses_stay_down = matches!(links.level, crate::links::Link::KeepDown | crate::links::Link::Auto);
    let uses_arc = links.transition.unwrap_or(entry) == Entry3D::Arc;
    let entry_pf = links.approach.plunge(plunge_feed);
    uses_stay_down
        && uses_arc
        && plunge_feed.is_finite()
        && entry_pf.is_finite()
        && entry_pf > 0.0
        && entry_pf < plunge_feed
}

/// Whether this op can emit an Entry Arc capped by #9437.
pub(super) fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Contour { entry, links, feed, plunge_feed, finish, finish_feed, .. } => {
            has_arc(*entry, links, *feed, *plunge_feed)
                || (finish.is_some() && has_arc(*entry, links, finish_feed.unwrap_or(*feed), *plunge_feed))
                || stay_down_slower_plunge(*entry, links, *plunge_feed)
        }
        OpParams::Pocket { entry, links, feed, plunge_feed, .. }
        | OpParams::Adaptive2D { entry, links, feed, plunge_feed, .. }
        | OpParams::Offset2D { entry, links, feed, plunge_feed, .. }
        | OpParams::Circular { entry, links, feed, plunge_feed, .. }
        | OpParams::Slot { entry, links, feed, plunge_feed, .. }
        | OpParams::Pocket3D { entry, links, feed, plunge_feed, .. }
        | OpParams::RotaryOffset { entry, links, feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { entry, links, feed, plunge_feed, .. } => {
            has_arc(*entry, links, *feed, *plunge_feed)
        }
        _ => false,
    }
}

/// Write the #9437 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"entry-arc-down-feed-cap-9437");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn hash_with(params: &OpParams, skip: bool) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        SKIP_SALT.with(|s| s.set(skip));
        write(params, &mut h);
        SKIP_SALT.with(|s| s.set(false));
        h.finish()
    }

    #[test]
    fn salts_only_arc_entries_faster_than_plunge() {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, feed, plunge_feed, .. } = &mut p {
            *entry = Entry3D::Arc;
            *feed = 800.0;
            *plunge_feed = 200.0;
        }
        assert_ne!(hash_with(&p, false), hash_with(&p, true), "steep arc entry must be salted");

        if let OpParams::Contour { plunge_feed, .. } = &mut p {
            *plunge_feed = 800.0;
        }
        assert_eq!(hash_with(&p, false), hash_with(&p, true), "plunge >= feed must not be salted");

        if let OpParams::Contour { entry, plunge_feed, .. } = &mut p {
            *entry = Entry3D::Helix;
            *plunge_feed = 200.0;
        }
        assert_eq!(hash_with(&p, false), hash_with(&p, true), "helix entry must not be salted");
    }

    #[test]
    fn saved_contour_with_fast_finish_feed_reads_stale_via_current_stamp() {
        use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
        use crate::geometry::{Point3, cube};
        use crate::machining2d::ContourFinish;
        use crate::operation::{OpStatus, SrcRef, status_of};
        use crate::stock::StockShape;
        use crate::tools::catalog;

        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
        let stock = StockShape::Box { dx: 32.0, dy: 32.0, dz: 22.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool_name = "EM-1000-4FL";
        let tool = catalog().into_iter().find(|(n, _)| *n == tool_name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool_name, tool).expect("tool"));

        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, feed, plunge_feed, finish, finish_feed, .. } = &mut p {
            *entry = Entry3D::Arc;
            *feed = 200.0;
            *plunge_feed = 200.0;
            *finish = Some(ContourFinish::DEFAULT);
            *finish_feed = Some(2000.0);
        }
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "Contour1", tool_name, src.clone(), p.clone()).expect("create"));
        let current = super::super::stamp::current_stamp(&world, tool_name, &src, &p, "Contour1", None).expect("stamp");
        SKIP_SALT.with(|s| s.set(true));
        let pre_salt = super::super::stamp::current_stamp(&world, tool_name, &src, &p, "Contour1", None).expect("pre-salt stamp");
        SKIP_SALT.with(|s| s.set(false));

        assert_ne!(current, pre_salt, "fast finish_feed must move the full current_stamp (stamp.rs:277)");

        h.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
        let e = crate::model::find_by_name(&world, "Contour1").expect("op entity");
        let cur = crate::model::operation_of(&world, &e)
            .expect("op")
            .stamp
            .expect("generated contour must have a stamp")
            .0;
        assert_eq!(cur, current.0);
        let path = std::env::temp_dir().join(format!("camcraft-9437-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let from = format!("\"stamp\": {cur}");
        assert_eq!(text.matches(&from).count(), 1);
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {}", pre_salt.0))).expect("rewrite");
        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let e_back = crate::model::find_by_name(&back, "Contour1").expect("loaded op");
        assert_eq!(status_of(&back, &e_back), OpStatus::Stale);

        // With ramp_feed <= plunge_feed and no fast finish_feed, the arc is not capped so the stamp must stay unchanged.
        if let OpParams::Contour { links, feed, plunge_feed, finish, finish_feed, .. } = &mut p {
            *feed = 800.0;
            *plunge_feed = 200.0;
            links.approach.ramp_feed = 150.0;
            *finish = None;
            *finish_feed = None;
        }
        assert_eq!(hash_with(&p, false), hash_with(&p, true), "ramp_feed <= plunge_feed must not be salted");
    }

    #[test]
    fn salts_stay_down_arc_when_entry_plunge_feed_is_below_op_plunge_feed() {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, links, feed, plunge_feed, .. } = &mut p {
            *entry = Entry3D::Arc;
            *feed = 800.0;
            *plunge_feed = 2000.0;
            links.level = crate::links::Link::KeepDown;
            links.transition = Some(Entry3D::Arc);
            links.approach.plunge_feed = 900.0;
        }
        assert_ne!(
            hash_with(&p, false),
            hash_with(&p, true),
            "stay-down arc with entry plunge_feed 900 < op plunge_feed 2000 must be salted even when cut feed 800 <= 900"
        );
        if let OpParams::Contour { links, .. } = &mut p {
            links.approach.plunge_feed = 2000.0;
        }
        assert_eq!(
            hash_with(&p, false),
            hash_with(&p, true),
            "equal entry and op plunge_feed with feed <= plunge_feed must not be salted"
        );
    }
}
