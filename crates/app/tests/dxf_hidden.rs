//! #10291: a DXF profile holds only what the drawing shows, and the import summary says what
//! was left out; a project keeps the profile it was saved with.
//!
//! Gate map (M4.4): covers app::commands (ImportDxf), geometry::dxf (hidden).
//! Provenance: our own drawing of four squares; public ASCII DXF group codes.

use camcraft_app::commands::{DxfOptions, History, ImportDxf, SetStock};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

/// Four 20 x 20 squares: shown, on a layer that is off, on a frozen one, and marked invisible.
fn squares() -> String {
    let layer = |n: &str, flags: i32, colour: i32| format!("0\nLAYER\n2\n{n}\n70\n{flags}\n62\n{colour}\n");
    let square = |layer: &str, x: f64, more: &str| {
        let corners = [(x, -10.0), (x + 20.0, -10.0), (x + 20.0, 10.0), (x, 10.0)];
        (0..4)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                format!("0\nLINE\n8\n{layer}\n{more}10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
            })
            .collect::<String>()
    };
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n{}{}{}0\nENDTAB\n0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n{}{}{}{}0\nENDSEC\n0\nEOF\n",
        layer("SHOWN", 0, 7),
        layer("OFF", 0, -7),
        layer("FROZEN", 1, 7),
        square("SHOWN", -100.0, ""),
        square("OFF", -50.0, ""),
        square("FROZEN", 0.0, ""),
        square("SHOWN", 50.0, "60\n1\n"),
    )
}

#[test]
fn the_profile_has_the_one_shown_square_and_the_summary_names_the_rest() {
    let world = new_world();
    let stock = StockShape::Box { dx: 300.0, dy: 100.0, dz: 20.0 };
    History::default().execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let import = ImportDxf::from_bytes(&world, None, "squares.dxf", squares().as_bytes(), &DxfOptions::default()).expect("import");
    let data = import.data();
    assert_eq!((data.chains().closed.len(), data.chains().open.len(), data.primitives().len()), (1, 0, 4));
    assert_eq!(data.skipped_total(), 12);
    let skipped: Vec<(&str, usize)> = data.summary().skipped.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    assert_eq!(
        skipped,
        [("hidden: invisible on layer SHOWN", 4), ("hidden: layer FROZEN is frozen", 4), ("hidden: layer OFF is off", 4)]
    );
    // The layers stay listed; a hidden one has no chain to pick.
    assert_eq!(data.layers(), ["FROZEN", "OFF", "SHOWN"]);
    assert!(data.chains().by_layer("OFF").is_empty());
}
