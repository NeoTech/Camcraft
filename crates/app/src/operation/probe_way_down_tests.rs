//! Gate map: covers app::operation::probe_way_down. Provenance: our own numbers.

use super::*;

/// Setup2 takes the stock of Setup1, with the part turned by `turn`.
fn taken(turn: [f64; 3]) -> World {
    use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
    let (w, mut h) = (crate::world::new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("part", crate::geometry::cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 3.0))));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 24.0, dy: 12.0, dz: 20.0 }, Default::default()).expect("its stock"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    // Setup2 had an own block, and does not use it any more.
    if setup_stock::effective(&w, "Setup2") != Some(StockSource::Own) {
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("its own"));
    }
    h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 8.0, dy: 8.0, dz: 20.0 }, Default::default()).expect("an own block"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("takes it"));
    if turn != [0.0; 3] {
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", turn).expect("turned"));
    }
    w
}

/// The outline of the stock that the user declared for Setup1 counts in Setup2 as long
/// as the stock is upright there. Tilted, or turned over, it proves nothing: what it
/// took away is not over it any more.
#[test]
fn only_an_upright_stock_proves_an_outline() {
    for (turn, proves) in [([0.0; 3], true), ([0.0, 0.0, 90.0], true), ([10.0, 0.0, 0.0], false), ([180.0, 0.0, 0.0], false)] {
        let w = taken(turn);
        assert!(setup_stock::has_declared_stock(&w, Some("Setup2")) && setup_stock::uses_carried_stock(&w, Some("Setup2")));
        assert_eq!(declared(&w, "Setup2").as_deref(), Some("Setup1"), "{turn:?}");
        let mesh = facets(&w, "Setup1", "Setup2");
        assert_eq!(mesh.is_some(), proves, "{turn:?}");
        // As it stands there: the long side goes with the turn.
        let half = mesh.map(|m| m.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).fold(0.0, |w, x| f64::max(w, x.abs())));
        assert!(half.is_none_or(|w| (w - if turn[2] == 0.0 { 12.0 } else { 6.0 }).abs() < 1e-3), "{turn:?}: {half:?}");
    }
}
