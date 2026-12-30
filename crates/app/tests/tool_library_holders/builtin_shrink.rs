//! #3919: the holder library's shrink-fit chucks as built-in components
//! (`component_library::builtins`). Pinned: each holder entry with a
//! taper is a built-in holder, a shrink-fit chuck's workpiece side is a
//! plain bore of its own size (no collet), a solid tool of that shank mounts in it and a
//! tool of another shank is refused by name, and its geometry is the
//! holder library's own outline at the library gauge length - never
//! smaller than the steel. The SK50 holders and ER50 chucks of slice 3
//! take the same conversion. Provenance: our own tests over our own
//! holder table and commands.

use camcraft_app::commands::{AddTool, History, SetToolAssembly, UpsertDocumentComponent};
use camcraft_app::component_library::{self as lib, LibraryComponent};
use camcraft_app::model;
use camcraft_app::tool_body::body_of;
use camcraft_tools::component::{ADAPTIVE_PORT, ComponentKind, CuttingItem};
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::holder_library::{self, Clamp};
use camcraft_tools::tool_assembly::Mount;

use super::assembly_cmds::{code, link};

const CHUCK: &str = "BT40 Shrink 12 mm";

fn builtin(id: &str) -> LibraryComponent {
    lib::builtins().into_iter().find(|c| c.component.id() == id).unwrap_or_else(|| panic!("no built-in '{id}'"))
}

/// A built-in solid tool whose shank is (or is not) Ø12.
fn solid(shank_12: bool) -> LibraryComponent {
    lib::builtins()
        .into_iter()
        .find(|c| {
            matches!(c.component.kind(), ComponentKind::CuttingItem(CuttingItem::Solid { mcs: ConnectionCode::Cylindrical { d }, .. })
                if ((*d - 12.0).abs() < 1e-9) == shank_12)
        })
        .expect("a built-in solid tool")
}

#[test]
fn every_holder_with_a_taper_is_a_built_in_and_a_shrink_fit_bore_is_plain() {
    let all = lib::builtins();
    let mut n = 0;
    for e in holder_library::library() {
        let Some(taper) = e.taper else { continue };
        let id = format!("builtin:holder:{}", e.name());
        // No entry with a taper drops out of the catalogue in silence;
        // a taper that is not a connection code fails here.
        assert!(ConnectionCode::parse(taper.name).is_ok(), "'{id}': its taper is not a connection code");
        let c = all.iter().find(|c| c.component.id() == id).unwrap_or_else(|| panic!("'{id}' is not a built-in"));
        let Clamp::Shrink { bore, .. } = e.clamp else { continue };
        let ComponentKind::AdaptiveItem { mcs, csw } = c.component.kind() else { panic!("'{id}' is not an adaptive item") };
        assert_eq!(*mcs, code(taper.name), "{id}");
        assert_eq!(*csw, ConnectionCode::Cylindrical { d: bore }, "{id}: a shrink-fit bore, no collet");
        n += 1;
    }
    assert!(n >= 10, "the library has shrink-fit chucks on tapers ({n})");
}

#[test]
fn a_built_in_shrink_fit_chuck_is_the_library_outline_at_the_library_gauge() {
    let entry = holder_library::find(CHUCK).expect("library entry");
    let Clamp::Shrink { nose_d, body_d, .. } = entry.clamp else { panic!("{CHUCK} is a shrink-fit chuck") };
    let c = builtin(&format!("builtin:holder:{CHUCK}"));
    let want = ComponentGeometry::holder(&entry, ADAPTIVE_PORT, entry.gauge_len).expect("library geometry");
    assert_eq!(c.geometry, want);
    let port = c.geometry.port(ADAPTIVE_PORT).expect("the one port");
    assert!((port.origin()[2] + entry.gauge_len).abs() < 1e-9, "the nose face is the gauge length below the gauge line");
    let body = c.geometry.body().expect("a body");
    assert!(body.profile().max_radius() >= body_d * 0.5 && body.profile().max_radius() >= nose_d * 0.5);
}

#[test]
fn a_built_in_shrink_fit_chuck_takes_its_own_shank_and_refuses_another() {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let chuck = builtin(&format!("builtin:holder:{CHUCK}"));
    let (fits, other) = (solid(true), solid(false));
    for c in [&chuck, &fits, &other] {
        h.execute(&w, UpsertDocumentComponent::new(&w, c.component.clone(), c.geometry.clone()).expect("upsert"));
    }
    let stickout = Some(Mount { parent: 0, port: None, z_rot_deg: 0.0, projection_mm: Some(40.0) });
    for (name, c) in [("Fits", &fits), ("Other", &other)] {
        let ComponentKind::CuttingItem(CuttingItem::Solid { tool, .. }) = c.component.kind() else { panic!("solid") };
        h.execute(&w, AddTool::new(&w, name, (**tool).clone()).expect("tool"));
    }
    let stack = |c: &LibraryComponent| vec![link(chuck.component.id(), None), link(c.component.id(), stickout.clone())];
    h.execute(&w, SetToolAssembly::new(&w, "Fits", stack(&fits)).expect("a Ø12 shank in a Ø12 shrink-fit bore"));
    let e = model::find_by_name(&w, "Fits").expect("tool");
    assert!(body_of(&w, &e).is_some(), "the chuck outline is the tool's body");
    let Err(err) = SetToolAssembly::new(&w, "Other", stack(&other)) else { panic!("another shank is refused") };
    assert!(err.to_string().contains("Other"), "refused by name: {err}");
}

/// #3919 slice 3: the SK50 entries (ER and Weldon, with the ER50 chucks)
/// take the same conversion: SK50 on the machine side, the collet or
/// the Weldon bore on the workpiece side.
#[test]
fn the_sk50_holders_and_the_er50_chucks_are_built_ins() {
    let sk50: Vec<LibraryComponent> =
        lib::builtins().into_iter().filter(|c| c.component.id().starts_with("builtin:holder:SK50 ")).collect();
    assert!(!sk50.is_empty(), "SK50 built-ins");
    let sides = |c: &LibraryComponent| match c.component.kind() {
        ComponentKind::AdaptiveItem { mcs, csw } => (mcs.clone(), csw.clone()),
        _ => panic!("'{}' is not an adaptive item", c.component.id()),
    };
    assert!(sk50.iter().all(|c| sides(c).0 == code("SK50")));
    assert!(sk50.iter().any(|c| sides(c).1 == code("ER50")), "an SK50 ER50 chuck");
    assert!(sk50.iter().any(|c| matches!(sides(c).1, ConnectionCode::Weldon { .. })), "an SK50 Weldon holder");
}

/// #9796: `ChangeTool` refuses a shank edit when a shrink chuck or built-in
/// ER collet in the tool's assembly cannot take the new size, while leaving
/// other edits (e.g. flute length) and legacy mismatched projects editable.
#[test]
fn change_tool_refuses_shank_edit_that_does_not_fit_shrink_or_collet() {
    use camcraft_app::commands::ChangeTool;
    use camcraft_app::schema::ToolDef;
    use camcraft_app::tools::Tool;
    use camcraft_app::{project, world::new_world};

    let w = new_world();
    let mut h = History::default();
    let chuck = builtin(&format!("builtin:holder:{CHUCK}"));
    let em12 = solid(true);
    for c in [&chuck, &em12] {
        h.execute(&w, UpsertDocumentComponent::new(&w, c.component.clone(), c.geometry.clone()).expect("upsert"));
    }
    let ComponentKind::CuttingItem(CuttingItem::Solid { tool: raw, .. }) = em12.component.kind() else { panic!("solid") };
    let base: Tool = (**raw).clone();
    h.execute(&w, AddTool::new(&w, "EM12", base.clone()).expect("tool"));
    let stickout = Some(Mount { parent: 0, port: None, z_rot_deg: 0.0, projection_mm: Some(40.0) });
    let stack = vec![link(chuck.component.id(), None), link(em12.component.id(), stickout.clone())];
    h.execute(&w, SetToolAssembly::new(&w, "EM12", stack).expect("mount"));

    // 12 mm tool in BT40 Shrink 12 mm: shank edit to 14 mm refused, doc unchanged.
    let err = ChangeTool::new(&w, "EM12", Tool { shank_d: 14.0, ..base.clone() })
        .err()
        .expect("shank 14 mm must be refused")
        .to_string();
    assert!(err.contains(CHUCK) && err.contains("12"), "expected holder and 12 mm: {err}");
    let e = model::find_by_name(&w, "EM12").expect("EM12");
    assert_eq!(model::tool_of(&w, &e).expect("tool").shank_d, 12.0, "tool unchanged after refusal");

    // Non-shank edit (flute length) still succeeds.
    let longer = Tool { flute_len: base.flute_len + 2.0, ..base.clone() };
    h.execute(&w, ChangeTool::new(&w, "EM12", longer.clone()).expect("flute edit allowed"));
    assert_eq!(model::tool_of(&w, &e).expect("tool").flute_len, longer.flute_len);

    // Collet chuck with a stated built-in ER collet: out-of-range shank refused, in-range accepted.
    let er_chuck = lib::builtins()
        .into_iter()
        .find(|c| c.component.id() == "builtin:holder:BT40 ER32")
        .expect("BT40 ER32");
    let er_collet = lib::builtins()
        .into_iter()
        .find(|c| {
            c.component.id().starts_with("builtin:collet:")
                && matches!(c.component.kind(), ComponentKind::AdaptiveItem { mcs: ConnectionCode::Er { size: 32 }, csw: ConnectionCode::Cylindrical { d } } if (*d - 12.0).abs() < 1e-9)
        })
        .expect("ER32 12 mm collet");
    for c in [&er_chuck, &er_collet] {
        h.execute(&w, UpsertDocumentComponent::new(&w, c.component.clone(), c.geometry.clone()).expect("upsert"));
    }
    h.execute(&w, AddTool::new(&w, "EMC", base.clone()).expect("EMC"));
    let collet_stack = vec![
        link(er_chuck.component.id(), None),
        link(er_collet.component.id(), Some(Mount { parent: 0, port: None, z_rot_deg: 0.0, projection_mm: None })),
        link(em12.component.id(), Some(Mount { parent: 1, port: None, z_rot_deg: 0.0, projection_mm: Some(40.0) })),
    ];
    h.execute(&w, SetToolAssembly::new(&w, "EMC", collet_stack).expect("mount in ER32 12 mm collet"));
    let bad_collet = ChangeTool::new(&w, "EMC", Tool { shank_d: 14.0, ..base.clone() })
        .err()
        .expect("14 mm outside ER32 12 mm collet")
        .to_string();
    assert!(bad_collet.contains("12") && bad_collet.contains(er_collet.component.name()), "{bad_collet}");
    let too_small = ChangeTool::new(&w, "EMC", Tool { shank_d: 10.0, ..base.clone() })
        .err()
        .expect("10 mm below ER32 12 mm collapse band")
        .to_string();
    assert!(too_small.contains("12") && too_small.contains(er_collet.component.name()), "{too_small}");
    h.execute(&w, ChangeTool::new(&w, "EMC", Tool { shank_d: 11.5, ..base.clone() }).expect("11.5 mm inside band"));

    // Legacy project with a mismatched shank still opens, and a non-shank edit is accepted.
    e.entity_view(&w).set(ToolDef { tool: Tool { shank_d: 14.0, ..longer.clone() }, number: None });
    let saved = project::save_text(&w).expect("save");
    let reopened = new_world();
    project::open(&reopened, &saved).expect("legacy project opens");
    let e2 = model::find_by_name(&reopened, "EM12").expect("EM12");
    let cur = model::tool_of(&reopened, &e2).expect("cur");
    ChangeTool::new(&reopened, "EM12", Tool { flute_len: cur.flute_len + 1.0, ..cur }).expect("non-shank edit on legacy tool");
}
