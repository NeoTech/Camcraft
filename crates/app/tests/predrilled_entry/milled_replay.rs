//! LinuxCNC replay for #6483, using our own pocket fixture and posted program.
use super::*;

/// Replay the posted blocks, not the operation moves or the planner's stock.
/// Check each descent before applying it, so it cannot clear its own column.
#[test]
fn linuxcnc_rougher_descends_only_through_air_left_by_the_bore() {
    use camcraft_app::post::options::OptionValue;
    use camcraft_app::stock_sim::Dexel;
    use camcraft_gcode::{Dialect, ParseOptions, parse_with};

    let (world, _h) = roughing_job(true);
    let post = include_str!("../../../../assets/posts/linuxcnc.cps");
    let nc = std::env::temp_dir().join(format!("camcraft-milled-replay-{}.nc", std::process::id()));
    let options =
        std::collections::BTreeMap::from([("retractMode".into(), OptionValue::Str("g28".into()))]);
    let posted = posting::post_script_with_script_options(&world, &nc, post, Some(&options))
        .expect("LinuxCNC");
    let _ = std::fs::remove_file(nc);
    let mut opts = ParseOptions {
        dialect: Dialect::linuxcnc(),
        ..Default::default()
    };
    opts.dialect.initial_position = Point3::new(0.0, 0.0, 40.0);
    opts.references.g28 = Some(opts.dialect.initial_position);
    opts.references.g53_origin = Some(Point3::ZERO);
    let program = parse_with(&posted.program, &opts).expect("parse the posted program");
    let number = |name| camcraft_app::tool_numbers::number_of(&world, name).expect("tool number");
    let (pilot, opener, rougher) = (number(PILOT), number(OPENER), number(ROUGHER));
    let mut grid = Dexel::block(-20.0, -20.0, 20.0, 20.0, TOP, 0.1).expect("stock");
    let mut levels = Vec::new();
    let (mut drilled, mut bored) = (false, false);
    for s in &program.sections {
        for m in &s.toolpath.moves {
            if s.tool_number == Some(pilot) {
                drilled |= m.kind != MoveKind::Rapid && m.to.z <= FLOOR;
                grid.subtract_cone(m, 1.5, 1.0 / 59_f64.to_radians().tan(), 0.01);
            } else if s.tool_number == Some(opener) {
                assert!(drilled, "the pilot must run first");
                bored |= m.kind != MoveKind::Rapid && m.to.z <= FLOOR;
                grid.subtract(m, 3.0, 0.01);
            } else if s.tool_number == Some(rougher) {
                if m.to.z < m.from.z && m.to.z < TOP {
                    assert!(bored, "the bore must reach the floor before the rougher");
                    // Waterline can lift and re-enter a pass it just cleared.
                    // Check each such disc where it actually descends. The
                    // first feed down to each new level must use the bore.
                    assert!(
                        m.arc.is_none() && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6,
                        "{m:?}"
                    );
                    let in_bore = m.to.x.hypot(m.to.y) < 1e-6;
                    let radius = if in_bore { 4.1 } else { 4.0 };
                    for y in 0..grid.ny {
                        for x in 0..grid.nx {
                            let p = grid.center(x, y);
                            if (p.x - m.to.x).hypot(p.y - m.to.y) <= radius {
                                assert!(
                                    grid.top_at(y * grid.nx + x) <= m.to.z + 1e-6,
                                    "stock at {p:?} before {m:?}"
                                );
                            }
                        }
                    }
                    if m.kind != MoveKind::Rapid && m.to.z < levels.last().copied().unwrap_or(TOP) {
                        assert!(in_bore, "first entry down to a new level: {m:?}");
                        levels.push(m.to.z);
                    }
                }
                grid.subtract(m, 4.0, 0.01);
            } else {
                assert_eq!(m.kind, MoveKind::Rapid, "unexpected tool");
            }
        }
    }
    assert_eq!(levels, vec![16.0, FLOOR]);
}
