//! #4154 (K7a of the path kernel, #4027): the law measures of
//! `common/law_measure/`, their unit tests on hand-made toolpaths, and the
//! readings of the OLD planners of the phase-1 kinds on the disc of #3934
//! and the dog bone of #3741, pinned as they are today. A reading that
//! breaks a law is not a failure here: the table marks it, and the kernel
//! must improve it.
//!
//! Gate map: covers the test helpers `common/law_measure` and the old
//! planners of camcraft_motion::machining2d and machining3d (read only),
//! and the order and link stages of the kernel (camcraft_pathkernel::order,
//! camcraft_pathkernel::link; #4177) and the load stage
//! (camcraft_pathkernel::load; #4026) on the same fixtures, and the
//! converter from a kernel plan to a toolpath (camcraft_motion::kernel_emit;
//! #4269), and the 2D Pocket recipe on the kernel (machining2d::kernel_pocket,
//! machining2d::kernel_level; #3752), and the old-against-new move
//! comparison of the 2D Pocket (#4634, with the pathkernel laws' `kit_geo`),
//! and the start side law of the kernel 2D Pocket (#4652: the first ring
//! and the uncut side of each ring, camcraft_pathkernel::order::side), and the
//! ring set of each start side of a pocket with an island (#4648,
//! camcraft_pathkernel::guide::rings), and rest machining of the 2D Pocket on
//! the kernel (#3753: machining2d::kernel_rest, machining2d::rest2d).
//! Provenance: our own design record (#4024, "the laws as checks" and the
//! switch-over proof); no vendor material consulted.

mod common;
#[path = "kernel_laws/measure_units.rs"]
mod measure_units;
#[path = "kernel_laws/fixture.rs"]
mod fixture;
#[path = "kernel_laws/laws_pockets.rs"]
mod laws_pockets;
#[path = "kernel_laws/laws_profiles.rs"]
mod laws_profiles;
#[path = "kernel_laws/laws_holes.rs"]
mod laws_holes;
#[path = "kernel_laws/laws_slots.rs"]
mod laws_slots;
#[path = "kernel_laws/k4_order_link.rs"]
mod k4_order_link;
#[path = "kernel_laws/k6a_plan_emit.rs"]
mod k6a_plan_emit;
#[path = "kernel_laws/k3_load.rs"]
mod k3_load;
#[path = "kernel_laws/k6_pocket.rs"]
mod k6_pocket;
#[path = "kernel_laws/k6_rest.rs"]
mod k6_rest;
#[path = "kernel_laws/k3_spiral_break.rs"]
mod k3_spiral_break;
// The move comparison of the pathkernel laws (#4558), shared, not copied.
#[allow(dead_code)]
#[path = "../../pathkernel/tests/laws/kit_geo.rs"]
mod kit_geo;
#[path = "kernel_laws/move_compare.rs"]
mod move_compare;
#[path = "kernel_laws/place_gap.rs"]
mod place_gap;
#[path = "kernel_laws/start_side.rs"]
mod start_side;
#[path = "kernel_laws/ring_set.rs"]
mod ring_set;
#[path = "kernel_laws/k3_spiral_shapes.rs"]
mod k3_spiral_shapes;
#[path = "kernel_laws/k3_lobe_join.rs"]
mod k3_lobe_join;
