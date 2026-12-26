//! #9219: Offset rings with Blend turns. A level-change drop must not
//! rapid through stock the fillets left standing. The rapid stops at the
//! plunge height over that stock, and the rest of the drop is a feed.
//! Blend off is the control: the same job posts with no rapid in stock.
//!
//! Gate map (#9219): covers camcraft_motion::machining2d (pocket,
//! pocket_emit, start_plane, descent, ladder_links, fillet).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const TOOL_D: f64 = 6.0;
const TOP: f64 = 25.0;
const BOTTOM: f64 = 15.0;
const CLEAR: f64 = 35.0;
const HOP: f64 = 27.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

/// The reported pocket: 30 x 22 with a 7 x 8 island, stock top Z25.
fn issue_pocket() -> Region {
    Region::new(vec![
        rect(-15.0, -11.0, 15.0, 11.0),
        rect(-3.5, -4.0, 3.5, 4.0),
    ])
    .unwrap()
}

fn params(blend: bool) -> PocketParams {
    let mut links = Links::PLANAR;
    links.level = Link::Retract;
    links.pass = Link::Retract;
    links.transition = Some(Entry3D::Arc);
    links.approach.plunge_height = 2.0;
    links.approach.center_cutting = true;
    PocketParams {
        links,
        tool_diameter: TOOL_D,
        stepover: TOOL_D * 0.4,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: Some(HOP),
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        optimal_load: 0.4,
        blend_turns: blend,
        blend_radius: None,
    }
}

fn plan(region: &Region, blend: bool) -> Toolpath {
    pocket(region, &params(blend)).unwrap_or_else(|e| panic!("blend={blend}: {e}"))
}

fn check(path: &Toolpath, region: &Region) -> Vec<Warning> {
    let r = TOOL_D * 0.5;
    let tool = ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: r,
        shank_len: 30.0,
        holder_radius: 20.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: TOP,
        clearance_z: CLEAR,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(path, &cx)
}

fn rapid_stock(path: &Toolpath, region: &Region) -> Vec<usize> {
    check(path, region)
        .into_iter()
        .filter_map(|w| match w {
            Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect()
}

fn vertical_downs(path: &Toolpath) -> Vec<(usize, MoveKind, f64, f64, f64, f64)> {
    path.moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            (m.from.x - m.to.x).abs() < 1e-6
                && (m.from.y - m.to.y).abs() < 1e-6
                && m.to.z < m.from.z - 1e-6
        })
        .map(|(i, m)| (i, m.kind, m.to.x, m.to.y, m.from.z, m.to.z))
        .collect()
}

#[test]
fn offset_rings_blend_level_drop_does_not_rapid_through_standing_stock() {
    let region = issue_pocket();
    let sharp = plan(&region, false);
    let sharp_hits = rapid_stock(&sharp, &region);
    assert!(
        sharp_hits.is_empty(),
        "blend off is the control: rapid in stock at {sharp_hits:?}, downs {:?}",
        vertical_downs(&sharp)
    );
    let blended = plan(&region, true);
    let hits = rapid_stock(&blended, &region);
    assert!(
        hits.is_empty(),
        "blend on rapids through stock the fillets left (#9219): moves {hits:?}, downs {:?}",
        vertical_downs(&blended)
    );
}
