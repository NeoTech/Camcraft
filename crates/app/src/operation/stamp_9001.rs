//! The scoped salt of #9001 and #9049. The shank and the holder on a lateral rapid are
//! now read against the standing stock. A cache made before can hold such a
//! rapid with a clean verdict, so it reads Stale once and cannot post. The law
//! reads only a shank or a holder that is wider than the cutter. So an op whose
//! first such band is at or over the stock top at the lowest tip height never
//! had one in question, and it keeps its stamp. The lowest tip height is the lower plane of an upright
//! Drill's rapids, the bottom of each other kind, and the bottom of the stock
//! where a kind states none. A fine bore shifts off the wall by a rapid at the
//! bottom of its hole, so it is always salted. A 3+2 op is measured along its tool axis, as
//! generate measures it. The law reads the tip lower by the excess of a coarse
//! model, and so does this rule. A round stock is read to its true circle (#9258),
//! so an op on one reads Stale once more. An op whose heights, tool or stock can not be read is
//! salted. The modes that the law does not read keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::geometry::{Point3, Triangle};
use crate::verify::Mode;

/// Whether this op can hold a rapid that #9001 judges.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, round: Option<&[Triangle]>) -> bool {
    if matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let reach = first_wide(world, tool_name).zip(lowest_and_top(world, setup, src, params));
    // The true top of a round that does not stand upright is over its mesh.
    let along = params.tilt().and_then(|t| t.frame());
    let reach = reach.map(|(above, (low, top))| {
        let z = |p: Point3| along.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
        (above, (low, round.into_iter().flatten().flat_map(|t| [t.a, t.b, t.c]).map(z).fold(top, f64::max)))
    });
    // A number that is not finite proves nothing: salted.
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !reach.is_some_and(|(above, (low, top))| low - excess + above >= top)
}

/// How far over the tip the first shank or holder band starts that is wider
/// than the cutter, as the law reads it; infinite when the tool has none. A
/// tool with a drawn neck or body is read from the end of its flutes, under
/// which no band starts. `None`: a height that is no number.
fn first_wide(world: &World, tool_name: &str) -> Option<f64> {
    let entity = crate::model::find_by_name(world, tool_name)?;
    let tool = crate::model::tool_of(world, &entity)?;
    if !crate::tool_cutter::neck_of(world, &entity, &tool).is_empty() || crate::tool_body::body_of(world, &entity).is_some() {
        return Some(tool.flute_len);
    }
    let bands = crate::verify::wide_bands(&tool.geom(), None, 0.0);
    bands.iter().all(|(above, _)| above.is_finite()).then(|| bands.iter().map(|&(above, _)| above).fold(f64::INFINITY, f64::min))
}

/// The lowest height that a rapid's tip can have, and the highest that the
/// stock or the part stands, both along the op's tool axis.
pub(super) fn lowest_and_top(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Option<(f64, f64)> {
    let frame = match params.tilt() {
        Some(t) => Some(t.frame()?),
        None => None,
    };
    let boxes = super::stamp_8959::judged_boxes(world, setup, src)?;
    // `resolve_params_folded` reads a height as `z_local + origin.z`.
    let along = |p: Point3| frame.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
    let corners = boxes.iter().flat_map(|(lo, hi)| {
        [lo.x, hi.x].into_iter().flat_map(move |x| [lo.y, hi.y].into_iter().flat_map(move |y| [lo.z, hi.z].map(|z| Point3::new(x, y, z))))
    });
    let (floor, top) = corners.map(along).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let hl = super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?;
    let low = match params {
        // Its shift off the wall is a rapid at the hole's bottom, whatever the
        // Retract is: no plane bounds it, so it is salted.
        OpParams::Drill { cycle: crate::drilling::CycleChoice::FineBore { .. }, .. } => return None,
        OpParams::Drill { cross, .. } if cross.is_empty() => hl.retract.map_or(hl.clearance, |r| r.min(hl.clearance)),
        _ => hl.bottom.unwrap_or(floor),
    };
    (low.is_finite() && top.is_finite()).then_some((low, top))
}

/// #9281, #9319: a member of a folder that is posted at more than its own place is read at each copy, on the stock that the program ahead
/// leaves there. Each other operation writes nothing here, so a project without a pattern folder keeps its stamps. `true` for a member.
fn write_copies(world: &World, op_name: &str, setup: Option<&str>, places: &[[f64; 3]], h: &mut std::hash::DefaultHasher) -> bool {
    let copies = places != [[0.0; 3]];
    if copies && !skip_salt() {
        h.write(b"each-rapid-at-each-copy-9281");
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        crate::rest::write_ahead(world, op_name, setup, h);
    }
    copies
}

/// #9280: the blocks that only another folder ahead shows. An operation in no folder is read beside them too, so it takes the program
/// ahead into its stamp as a member does (`copies`: [`write_copies`] did it). The law reads no path of a rotary or a lathe kind there.
fn write_shown(world: &World, op_name: &str, setup: Option<&str>, (params, others): (&OpParams, &Result<Vec<[f64; 3]>, String>), copies: bool, h: &mut std::hash::DefaultHasher) {
    if skip_salt() || *others == Ok(Vec::new()) || matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return;
    }
    h.write(b"blocks-of-other-folders-9280");
    others.iter().flatten().flatten().for_each(|v| h.write_u64(v.to_bits()));
    if !copies {
        crate::rest::write_ahead(world, op_name, setup, h);
    }
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    (op_name, tool_name): (&str, &str),
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    let places = crate::rest::places(world, op_name);
    let copies = write_copies(world, op_name, setup, &places, h);
    let others = crate::rest::places_of_others(world, op_name, setup);
    write_shown(world, op_name, setup, (params, &others), copies, h);
    // #9347: a feed straight down of a tool that does not cut at its centre. It is read at each copy, and beside a block of another folder.
    super::stamp_9347::write(world, tool_name, params, copies || others != Ok(Vec::new()), h);
    let round = super::round_cover::of(world, setup, src);
    if !skip_salt() && applies(world, tool_name, setup, src, params, round.as_deref()) {
        // #9049 changed the text: a verdict of the law before it can miss a
        // contact at the corner of a cell.
        h.write(b"rapid-stack-standing-stock-9049");
        // #9350: a verdict before it can miss metal between two slices.
        if !skip_shadow() && !super::prism_stock::along_the_tool(world, setup, params) {
            h.write(b"rapid-stack-each-facet-9350");
        }
        // #9258: a verdict on a round before it can miss metal past the mesh.
        if round.is_some() && !skip_round() {
            h.write(b"rapid-stack-true-round-9258");
        }
        // #9212: the stock is read as each copy of a pattern folder has it.
        if copies {
            places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RAPID_STACK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9258 alone.
    static SKIP_ROUND_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the word of #9350 alone.
    static SKIP_SHADOW_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAPID_STACK_SALT.with(std::cell::Cell::get)
}

#[cfg(test)]
fn skip_round() -> bool {
    SKIP_ROUND_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_round() -> bool {
    false
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_shadow() -> bool {
    SKIP_SHADOW_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_shadow() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// A 30 mm block and an 8 mm end mill with a flute of `flute` mm and a
    /// 10 mm shank.
    fn world(flute: f64) -> World {
        world_with(flute, 10.0, 40.0)
    }

    fn world_with(flute: f64, shank_d: f64, shank_len: f64) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", crate::tools::Tool { flute_len: flute, shank_d, shank_len, ..mill }).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        world
    }

    /// Whether the salt moves the stamp of `p` on the stock.
    fn salted(world: &World, p: &OpParams) -> bool {
        salted_on(world, &SrcRef::Stock, p)
    }

    fn salted_on(world: &World, src: &SrcRef, p: &OpParams) -> bool {
        let stamp = |before: bool| {
            SKIP_RAPID_STACK_SALT.with(|c| c.set(before));
            let s = current_stamp(world, "EM8", src, p, "Op", None).expect("digest");
            SKIP_RAPID_STACK_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    fn drill(clearance: f64, hop: Option<f64>) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), hop.map(Height::fixed), Height::fixed(5.0));
        }
        p
    }

    fn face(cut: f64, lean: Option<Tilt>) -> OpParams {
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
            (*cut_z, *clearance_z, *tilt) = (Height::fixed(cut), Height::fixed(50.0), lean);
        }
        p
    }

    #[test]
    fn only_an_op_whose_stack_can_ride_under_the_stock_top_reads_stale() {
        let w = world(19.0);
        assert!(salted(&w, &drill(50.0, Some(10.0))), "the shank starts at Z29: stale");
        assert!(!salted(&w, &drill(50.0, Some(11.0))), "the shank starts at the top: kept");
        assert!(!salted(&w, &drill(50.0, None)), "no hop: kept");
        assert!(salted(&w, &drill(10.0, None)), "a Clearance in the stock: stale");
        assert!(salted(&w, &face(10.0, None)), "a cut deeper than the flutes: stale");
        assert!(!salted(&w, &face(11.0, None)), "a cut as deep as the flutes: kept");
    }

    /// A shank no wider than the cutter is under the cutter's own reading: the
    /// holder over it decides, as in the law.
    #[test]
    fn a_shank_as_thin_as_the_cutter_leaves_the_holder_to_decide() {
        let thin = |shank_len: f64| world_with(5.0, 8.0, shank_len);
        assert!(salted(&thin(14.0), &face(10.0, None)), "the holder starts at Z29: stale");
        assert!(!salted(&thin(15.0), &face(10.0, None)), "the holder starts at the top: kept");
        assert!(salted(&world_with(5.0, 8.1, 40.0), &face(10.0, None)), "a wider shank at Z15: stale");
    }

    /// A fine bore's shift is a rapid at the bottom of the hole: a Retract over
    /// the stock, or none, says nothing about it.
    #[test]
    fn a_fine_bore_reads_stale_at_each_retract() {
        let w = world(19.0);
        for hop in [None, Some(10.0), Some(31.0)] {
            let mut p = drill(50.0, hop);
            if let OpParams::Drill { cycle, .. } = &mut p {
                *cycle = crate::drilling::CycleChoice::FineBore { shift_x_um: 0, shift_y_um: -300 };
            }
            assert!(salted(&w, &p), "Retract {hop:?}: stale");
        }
        assert!(!salted(&w, &drill(50.0, Some(31.0))), "a plain drill there: kept");
    }

    /// #9049: the law reads the tip lower by the excess of a coarse model, of
    /// the source or of the stock. A stack level with the top is then in
    /// question, and one that is over it by more than the excess is not.
    #[test]
    fn a_stack_level_with_the_top_of_a_coarse_model_reads_stale() {
        use crate::commands::ImportModel;
        use crate::geometry::cube;
        use crate::operation::material::{judged_excess, judged_material};
        use crate::operation::{FeatureSel, GeoSel};
        let w = world(19.0);
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
        let boss = SrcRef::Entity("boss".into());
        let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
        let coarse = |name: &str, chord: Option<f64>| {
            let entity = crate::model::find_by_name(&w, name).expect("entity");
            crate::model_fidelity::set(&w, &entity, chord);
            // Generation's own number, for each source.
            for src in [&SrcRef::Stock, &boss, &pick] {
                let judged = judged_material(&w, None, src).expect("material").excess;
                assert!((judged_excess(&w, None, src) - judged).abs() < 1e-12, "{src:?}");
            }
        };
        let stock = crate::setup::stock_entity_name(&w, None);
        let (level, over) = (face(11.0, None), face(11.02, None));
        assert!(!salted_on(&w, &boss, &level), "full fidelity: kept");
        coarse("boss", Some(0.015));
        assert!(judged_excess(&w, None, &pick) > 0.0, "a pick on a coarse model reads its excess");
        assert!(salted_on(&w, &boss, &level), "a coarse source: stale");
        assert!(!salted_on(&w, &boss, &over), "0.02 mm over the top: kept");
        assert!(!salted(&w, &level), "the stock is exact: kept");
        coarse("boss", None);
        coarse(&stock, Some(0.015));
        assert!(salted_on(&w, &boss, &level), "a coarse stock under an exact source: stale");
        assert!(salted(&w, &level), "a coarse stock: stale");
    }

    /// A vouch or a fresh import clears the mark of a model of unknown fidelity
    /// and moves no input of the path. So the mark must not move the stamp: not
    /// of the source, of a pick, or of the stock, and not beside a stock whose
    /// own chord is known.
    #[test]
    fn a_cleared_mark_of_unknown_fidelity_moves_no_stamp() {
        use crate::commands::ImportModel;
        use crate::geometry::cube;
        use crate::model_fidelity::{UNKNOWN_MM, set};
        use crate::operation::{FeatureSel, GeoSel};
        let w = world(19.0);
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
        let find = |name: &str| crate::model::find_by_name(&w, name).expect("entity");
        let (boss, stock) = (find("boss"), find(&crate::setup::stock_entity_name(&w, None)));
        let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
        for src in [SrcRef::Stock, SrcRef::Entity("boss".into()), pick] {
            for (marked, cleared) in [(None, None), (Some(0.015), Some(0.015)), (Some(UNKNOWN_MM), None)] {
                for (cut, stale) in [(10.0, true), (11.0, cleared.is_some()), (11.02, false)] {
                    let p = face(cut, None);
                    let stamp = || current_stamp(&w, "EM8", &src, &p, "Op", None).expect("digest");
                    set(&w, &boss, Some(UNKNOWN_MM));
                    set(&w, &stock, marked);
                    let before = stamp();
                    assert_eq!(salted_on(&w, &src, &p), stale, "marked: {src:?}, stock {marked:?}, cut {cut}");
                    set(&w, &boss, None);
                    set(&w, &stock, cleared);
                    assert_eq!(before, stamp(), "{src:?}, stock {marked:?}, cut {cut}");
                    assert_eq!(salted_on(&w, &src, &p), stale, "cleared: {src:?}, stock {marked:?}, cut {cut}");
                }
            }
        }
    }

    /// #9258: a path from before the law read the true round reads Stale one
    /// time on a round, and keeps its stamp on a box and over the top.
    #[test]
    fn a_round_reads_stale_once_more_and_a_box_does_not() {
        let round = world(19.0);
        let shape = StockShape::Cylinder { diameter: 80.0, height: 30.0 };
        History::default().execute(&round, SetStock::new(&round, shape, Location::default()).expect("stock"));
        let moved = |w: &World, p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_ROUND_SALT.with(|c| c.set(before));
                let s = current_stamp(w, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
                SKIP_ROUND_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        assert!(moved(&round, &face(10.0, None)), "a round: stale");
        assert!(!moved(&round, &face(11.0, None)), "the shank starts at the top of the round: kept");
        assert!(!moved(&world(19.0), &face(10.0, None)), "a box: kept");
    }

    /// #9281: an operation in no folder writes nothing for its copies, and one in a folder does.
    #[test]
    fn only_a_member_of_a_folder_with_copies_writes_them() {
        use crate::commands::{CreateOperation, CreatePatternFolder};
        use crate::schema::PatternKind;
        let w = world(19.0);
        let mut h = History::default();
        for name in ["In", "Out"] {
            h.execute(&w, CreateOperation::new(&w, name, "EM8", SrcRef::Stock, face(11.0, None)).expect("operation"));
        }
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 90.0 };
        h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["In".to_owned()]).expect("folder"));
        let wrote = |name: &str| {
            let mut d = std::hash::DefaultHasher::new();
            let copies = write_copies(&w, name, None, &crate::rest::places(&w, name), &mut d);
            assert_eq!(copies, d.finish() != std::hash::DefaultHasher::new().finish());
            copies
        };
        assert!(wrote("In") && !wrote("Out") && !wrote("no such operation"));
    }

    /// #9350: a path on a stock that leans to the tool reads Stale one time. An
    /// upright box or round keeps its stamp, and so does a path over the top.
    #[test]
    fn a_stock_that_leans_to_the_tool_reads_stale_once_more() {
        let moved = |w: &World, p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_SHADOW_SALT.with(|c| c.set(before));
                let s = current_stamp(w, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
                SKIP_SHADOW_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let with = |shape: StockShape, about_x: f64| {
            let w = world(19.0);
            let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
            let at = Location { rot: [s, 0.0, 0.0, c], ..Location::default() };
            History::default().execute(&w, SetStock::new(&w, shape, at).expect("stock"));
            w
        };
        let (cube, round) = (StockShape::Box { dx: 80.0, dy: 60.0, dz: 60.0 }, StockShape::Cylinder { diameter: 60.0, height: 60.0 });
        let lean = |a_deg: f64| Some(Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] });
        let low = |tilt| face(-10.0, tilt);
        assert!(moved(&with(cube.clone(), 45.0), &low(None)), "a block on its edge: stale");
        assert!(moved(&with(cube.clone(), 10.0), &low(None)), "a block that leans: stale");
        assert!(moved(&with(round.clone(), 90.0), &low(None)), "a round that lies: stale");
        assert!(moved(&with(cube.clone(), 0.0), &low(lean(45.0))), "an upright block in a leaning plane: stale");
        assert!(!moved(&with(cube.clone(), 0.0), &low(None)), "an upright block: kept");
        assert!(!moved(&with(cube.clone(), 0.0), &low(lean(90.0))), "seen square from its side: kept");
        assert!(!moved(&with(round, 0.0), &low(None)), "an upright round: kept");
        assert!(!moved(&with(cube, 45.0), &face(60.0, None)), "over the top: kept");
    }

    /// A side plane reads the block's own height along the tool: 50 mm of
    /// block over the plane at Y -25, whatever the world Z of the top.
    #[test]
    fn a_tilted_op_is_measured_along_its_tool() {
        let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
        assert!(salted(&world(19.0), &face(0.0, Some(lean))), "25 mm of block over the cut: stale");
        assert!(!salted(&world(26.0), &face(0.0, Some(lean))), "flutes longer than that: kept");
    }
}
