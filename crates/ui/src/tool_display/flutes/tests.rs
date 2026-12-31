//! Gate map: covers ui::tool_display::flutes and ui::frame_cache.
//! Provenance: a synthetic drill and the native tool profile.
use super::*;

fn example() -> (Tool, JudgedOutline) {
    let (_, mut tool) =
        camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Drill).expect("catalog drill");
    tool.flutes = Some(2);
    tool.catalog.helix_deg = Some(30.0);
    tool.diameter = 12.0;
    tool.tip_angle = 118.0;
    tool.flute_len = 36.0;
    tool.shank_d = 12.0;
    tool.shank_len = 15.0;
    tool.holder_len = 0.0;
    let outline = JudgedOutline { cutter: tool.profile(), holder: Vec::new(), drawn: Vec::new() };
    (tool, outline)
}

#[test]
fn two_cutting_lips_and_a_web_fit_the_point_and_run_out_to_the_unchanged_shank() {
    let (tool, mut outline) = example();
    let (tris, colors) = mesh(&tool, &outline).expect("two-flute detail");
    outline.cutter.drain(..2);
    let shank = outline.mesh();
    assert!(tris.starts_with(&shank));
    assert_eq!(colors.len(), 3 * tris.len());
    assert!(colors[..3 * shank.len()].iter().all(|c| *c == TOOL_HOLDER_CLASS));
    assert!(colors.contains(&TOOL_INSERT_CLASS));
    let point = 6.0 / 59_f64.to_radians().tan();
    let mut lips = Vec::new();
    let mut web = false;
    for t in &tris[shank.len()..] {
        assert!(t.a != t.b && t.a != t.c && t.b != t.c);
        for v in [t.a, t.b, t.c] {
            assert!((0.0..=36.0).contains(&v.z));
            let r = v.x.hypot(v.y);
            assert!(r <= 6.0 * (v.z / point).min(1.0) + 1e-10);
            if v.z == 36.0 {
                assert!((r - 6.0).abs() < 1e-10);
            }
        }
        if t.a == Point3::ZERO {
            let r = t.c.x.hypot(t.c.y);
            web |= r < 3.0;
            if (r - 6.0).abs() < 1e-10 {
                assert!((t.c.z - point).abs() < 1e-10);
                lips.push(t.c);
            }
        }
    }
    assert!(web);
    assert_eq!(lips.len(), 2);
    assert!((lips[0].x + lips[1].x).hypot(lips[0].y + lips[1].y) < 1e-10);
}

#[test]
fn missing_or_incompatible_geometry_keeps_the_swept_solid() {
    let (mut tool, mut outline) = example();
    for helix in [None, Some(90.0), Some(f64::NAN), Some(89.99)] {
        tool.catalog.helix_deg = helix;
        assert!(mesh(&tool, &outline).is_none());
    }
    tool.catalog.helix_deg = Some(25.0);
    for flutes in [None, Some(1), Some(3)] {
        tool.flutes = flutes;
        assert!(mesh(&tool, &outline).is_none());
    }
    tool.flutes = Some(2);
    tool.tip_angle = 180.0;
    assert!(mesh(&tool, &outline).is_none());
    tool.tip_angle = 118.0;
    outline.cutter[2].1 *= 0.9;
    assert!(mesh(&tool, &outline).is_none());
}

#[test]
fn a_repose_reuses_the_mesh_and_a_new_helix_or_shank_rebuilds_it() {
    let (mut tool, mut outline) = example();
    let cache = Cache::default();
    let draw = |t: &Tool, o: &JudgedOutline, x, expected, poses| {
        let (out, costs) = crate::frame_cost::record(|| {
            cache.posed(Cutter::of(t).expect("drill"), o.clone(), [x, 0.0, 0.0], [1.0, 0.0, 0.0]).expect("mesh")
        });
        assert_eq!(costs.iter().find(|c| c.name == "tool/flute-mesh").map_or(0, |c| c.count), expected);
        assert_eq!(costs.iter().find(|c| c.name == "tool/flute-pose").map_or(0, |c| c.count), poses);
        assert!(out.0.iter().any(|f| f.a == Point3::new(x, 0.0, 0.0)));
        out
    };
    let first = draw(&tool, &outline, 2.0, 1, 1);
    let again = draw(&tool, &outline, 2.0, 0, 0);
    assert_eq!(first.0, again.0);
    assert!(Arc::ptr_eq(&first.1, &again.1));
    draw(&tool, &outline, 8.0, 0, 1);
    tool.catalog.helix_deg = Some(40.0);
    assert_ne!(first.0, draw(&tool, &outline, 2.0, 1, 1).0);
    tool.shank_len += 3.0;
    outline.cutter = tool.profile();
    draw(&tool, &outline, 2.0, 1, 1);
}

#[test]
fn four_flute_mill_has_a_flat_end_and_keeps_the_wider_shank() {
    let (mut tool, _) = example();
    tool.kind = ToolKind::EndMill;
    tool.diameter = 6.0;
    tool.shank_d = 8.0;
    tool.flute_len = 15.0;
    tool.corner_r = 0.0;
    tool.tip_angle = 0.0;
    tool.flutes = Some(4);
    let mut outline = JudgedOutline { cutter: tool.profile(), holder: Vec::new(), drawn: Vec::new() };
    let (tool_tris, classes) = mesh(&tool, &outline).expect("four flutes");
    tool.corner_r = 0.2;
    assert!(mesh(&tool, &outline).is_none(), "a rounded corner needs another profile");
    outline.cutter.drain(..2);
    let shank = outline.mesh();
    assert!(!shank.is_empty() && tool_tris.starts_with(&shank));
    assert_eq!(classes.len(), tool_tris.len() * 3);
    let mut lips = 0;
    let mut gullets = 0;
    for t in &tool_tris[shank.len()..] {
        for p in [t.a, t.b, t.c] {
            assert!((0.0..=15.0).contains(&p.z) && p.x.hypot(p.y) <= 3.0 + 1e-10);
        }
        if t.a == Point3::ZERO {
            assert_eq!([t.b.z, t.c.z], [0.0, 0.0]);
            let r = t.c.x.hypot(t.c.y);
            lips += usize::from((r - 3.0).abs() < 1e-10);
            gullets += usize::from(r < 2.0);
        }
    }
    assert_eq!(lips, 4);
    assert!(gullets >= 4);
}
