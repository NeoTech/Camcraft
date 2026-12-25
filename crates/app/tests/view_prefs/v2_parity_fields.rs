//! The fields of each kind that has a V2 parity table (#8186): the macro stops
//! the compile when a field is added to a kind and not here.
//! Provenance: our own test data, read from `OpParams`.

use camcraft_app::operation::{OpParams, OpType};

/// The field names of one `OpParams` variant. The pattern has no `..`: a
/// new field of the variant does not compile until its author names it
/// here, and then the test reads the table for it.
macro_rules! fields {
    ($kind:ident { $($f:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn named(p: &OpParams) {
            if let OpParams::$kind { $($f: _),* } = p {}
        }
        &[$(stringify!($f)),*][..]
    }};
}

/// The kinds whose table has one row for each field.
pub(super) fn field_kinds() -> [(OpType, &'static [&'static str]); 8] {
    [
        (OpType::Circular, fields!(Circular { center, radius, vault, pass_start, stepover, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, entry, helix_radius, links, tilt, picks })),
        (OpType::Face, fields!(Face { floor_stock, stepover, clearance_z, cut_z, top_z, stepdown, feed, plunge_feed, climb, blend_turns, blend_radius, holes, tilt, picks })),
        (
            OpType::Contour,
            fields!(Contour {
                floor_stock,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                side,
                lead,
                tolerance,
                tab_count,
                tab_width,
                tab_height,
                entry,
                helix_radius,
                blend_turns,
                blend_radius,
                links,
                tilt,
                chain_overrides,
                finish,
                finish_feed,
                picks,
            }),
        ),
        (
            OpType::Pocket,
            fields!(Pocket {
                floor_stock,
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                strategy,
                entry,
                helix_radius,
                links,
                optimal_load,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::Adaptive2D,
            fields!(Adaptive2D {
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                entry,
                helix_radius,
                links,
                optimal_load,
                method,
                troch,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::Offset2D,
            fields!(Offset2D {
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                entry,
                helix_radius,
                links,
                blend_turns,
                blend_radius,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::TrochoidalSlot,
            fields!(TrochoidalSlot {
                a,
                b,
                width,
                loop_width,
                step,
                max_engagement,
                ret,
                smoothing,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                return_feed,
                plunge_feed,
                climb,
                picks,
            }),
        ),
        (
            OpType::Thread,
            fields!(Thread {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                infeed,
                feed,
                plunge_feed,
                climb,
                holes,
                pitch,
                hand,
                external,
                passes,
                break_through,
                insert,
                picks,
            }),
        ),
    ]
}
