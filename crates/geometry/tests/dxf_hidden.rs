//! #10291: what a drawing program does not show is left out and counted by layer and reason:
//! layers that are off or frozen, invisible entities, also through blocks.
//!
//! Gate map (M4.4): covers camcraft_geometry::dxf (hidden, reader, insert),
//! camcraft_geometry::dxf_profile and camcraft_geometry::sketch_data.
//! Provenance: hand-built records from Autodesk's public ASCII DXF group conventions.

use camcraft_geometry::drawing::{Drawing, ImportLimits};
use camcraft_geometry::dxf::{hidden_content, is_hidden, parse, parse_with_limits};
use camcraft_geometry::dxf_profile::extruded_from_dxf;
use camcraft_geometry::sketch_data::{SketchData, SketchError};

/// `name`, group 70 flags, group 62 colour.
const LAYERS: [(&str, i32, i32); 7] =
    [("0", 0, 7), ("SHOWN", 0, 7), ("OFF", 0, -7), ("FROZEN", 1, 7), ("LOCKED", 4, 7), ("NEWVP", 2, 7), ("Both", 1, -7)];

fn file(layers: &[(&str, i32, i32)], blocks: &str, entities: &str) -> String {
    let table: String = layers.iter().map(|(n, f, c)| format!("0\nLAYER\n2\n{n}\n70\n{f}\n62\n{c}\n6\nCONTINUOUS\n")).collect();
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n{table}0\nENDTAB\n0\nENDSEC\n\
         0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
    )
}

fn drawing(entities: &str) -> String {
    file(&LAYERS, "", entities)
}

fn read(text: &str) -> Drawing {
    parse(text.as_bytes()).unwrap_or_else(|e| panic!("{e}"))
}

/// A line of length 1 from (x, 0).
fn line(layer: &str, x: i32, more: &str) -> String {
    format!("0\nLINE\n8\n{layer}\n{more}10\n{x}\n20\n0\n11\n{}\n21\n0\n", x + 1)
}

fn shown(doc: &Drawing) -> Vec<String> {
    doc.primitives.iter().map(|p| p.layer.clone()).collect()
}

fn counts(doc: &Drawing) -> Vec<(&str, usize)> {
    doc.summary.skipped.iter().map(|(k, n)| (k.as_str(), *n)).collect()
}

#[test]
fn layers_off_or_frozen_and_invisible_entities_are_left_out_and_counted() {
    let list = [
        line("SHOWN", 0, ""),
        line("OFF", 2, ""),
        line("off", 4, ""),
        line("FROZEN", 6, ""),
        line("SHOWN", 8, "60\n1\n"),
        line("SHOWN", 10, "60\n0\n"),
        line("LOCKED", 12, ""),
        line("NEWVP", 14, ""),
        line("BOTH", 16, ""),
    ]
    .concat();
    let doc = read(&drawing(&list));
    assert_eq!(shown(&doc), ["SHOWN", "SHOWN", "LOCKED", "NEWVP"]);
    assert_eq!(
        counts(&doc),
        [
            ("hidden: invisible on layer SHOWN", 1),
            ("hidden: layer BOTH is frozen", 1),
            ("hidden: layer FROZEN is frozen", 1),
            ("hidden: layer OFF is off", 1),
            ("hidden: layer off is off", 1),
        ]
    );
    assert!(counts(&doc).iter().all(|(k, _)| is_hidden(k)));
    assert!(hidden_content(&doc).expect("some").contains("layer FROZEN is frozen"));
    assert!(hidden_content(&read(&drawing(&line("SHOWN", 0, "")))).is_none());
}

#[test]
fn every_kind_of_geometry_is_left_out_and_sets_no_plane() {
    let hidden = [
        "0\nARC\n8\nOFF\n10\n0\n20\n0\n30\n5\n40\n1\n50\n0\n51\n90\n",
        "0\nCIRCLE\n8\nOFF\n10\n0\n20\n0\n30\n5\n40\n1\n",
        "0\nLWPOLYLINE\n8\nOFF\n38\n5\n90\n2\n10\n0\n20\n0\n10\n1\n20\n0\n",
        "0\nPOLYLINE\n8\nOFF\n30\n5\n0\nVERTEX\n8\nOFF\n10\n0\n20\n0\n0\nVERTEX\n8\nOFF\n10\n1\n20\n0\n0\nSEQEND\n",
        "0\nELLIPSE\n8\nOFF\n10\n0\n20\n0\n30\n5\n11\n2\n21\n0\n40\n0.5\n",
        "0\nSPLINE\n8\nOFF\n71\n1\n72\n4\n73\n2\n40\n0\n40\n0\n40\n1\n40\n1\n10\n0\n20\n0\n30\n5\n10\n1\n20\n0\n30\n5\n",
    ];
    for entity in hidden {
        for list in [format!("{entity}{}", line("SHOWN", 0, "")), format!("{}{entity}", line("SHOWN", 0, ""))] {
            let doc = read(&drawing(&list));
            assert_eq!(doc.primitives.len(), 1, "{entity}");
            assert_eq!(doc.elevation, Some(0.0), "{entity}");
            assert_eq!(counts(&doc), [("hidden: layer OFF is off", 1)], "{entity}");
        }
    }
}

fn block(name: &str, body: &str) -> String {
    format!("0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0\n20\n0\n{body}0\nENDBLK\n")
}

fn insert(name: &str, layer: &str, more: &str) -> String {
    format!("0\nINSERT\n8\n{layer}\n2\n{name}\n{more}10\n0\n20\n0\n")
}

#[test]
fn blocks_follow_the_layer_of_the_entity_and_of_the_insert() {
    let body = [line("0", 0, ""), line("SHOWN", 2, ""), line("FROZEN", 4, ""), line("OFF", 6, ""), line("SHOWN", 8, "60\n1\n")].concat();
    let blocks = block("B", &body);
    let at = |layer: &str, more: &str| read(&file(&LAYERS, &blocks, &insert("B", layer, more)));
    let own = [("hidden: invisible on layer SHOWN", 1), ("hidden: layer FROZEN is frozen", 1), ("hidden: layer OFF is off", 1)];
    // A shown INSERT: layer "0" takes its layer.
    let doc = at("SHOWN", "");
    assert_eq!(shown(&doc), ["SHOWN", "SHOWN"]);
    assert_eq!(counts(&doc), own);
    // An INSERT that is off hides what is on layer "0" of its block, and nothing else.
    let doc = at("OFF", "");
    assert_eq!(shown(&doc), ["SHOWN"]);
    assert_eq!(counts(&doc), [own[0], own[1], ("hidden: layer OFF is off", 2)]);
    // A frozen or an invisible INSERT hides the whole block, which is not read.
    for (layer, more, key) in [("FROZEN", "", "hidden: layer FROZEN is frozen"), ("SHOWN", "60\n1\n", "hidden: invisible on layer SHOWN")] {
        let doc = at(layer, more);
        assert!(doc.primitives.is_empty());
        assert_eq!(counts(&doc), [(key, 1)]);
    }
}

#[test]
fn a_nested_insert_takes_the_layer_down_and_layer_zero_itself_can_be_off() {
    let blocks = format!("{}{}", block("IN", &(line("0", 0, "") + &line("SHOWN", 2, ""))), block("OUT", &insert("IN", "0", "")));
    let at = |layer: &str| read(&file(&LAYERS, &blocks, &insert("OUT", layer, "")));
    assert_eq!(shown(&at("SHOWN")), ["SHOWN", "SHOWN"]);
    let off = at("OFF");
    assert_eq!(shown(&off), ["SHOWN"]);
    assert_eq!(counts(&off), [("hidden: layer OFF is off", 1)]);
    // A frozen outer INSERT takes the inner one with it.
    let frozen = at("FROZEN");
    assert!(frozen.primitives.is_empty());
    assert_eq!(counts(&frozen), [("hidden: layer FROZEN is frozen", 1)]);
    // Layer "0" off hides its own entities, not those that take a shown layer from an INSERT.
    let zero_off = [("0", 0, -7), ("SHOWN", 0, 7)];
    let doc = read(&file(&zero_off, &blocks, &(line("0", 10, "") + &insert("OUT", "SHOWN", ""))));
    assert_eq!(shown(&doc), ["SHOWN", "SHOWN"]);
    assert_eq!(counts(&doc), [("hidden: layer 0 is off", 1)]);
}

#[test]
fn a_hidden_curve_or_insert_inside_a_block_is_left_out() {
    let spline = "0\nSPLINE\n8\nOFF\n71\n1\n72\n4\n73\n2\n40\n0\n40\n0\n40\n1\n40\n1\n10\n0\n20\n0\n10\n1\n20\n0\n";
    let inner = block("IN", &line("SHOWN", 0, ""));
    let outer = block("OUT", &format!("{spline}{}{}", insert("IN", "FROZEN", ""), line("SHOWN", 4, "")));
    let doc = read(&file(&LAYERS, &(inner + &outer), &insert("OUT", "SHOWN", "")));
    assert_eq!(shown(&doc), ["SHOWN"]);
    assert_eq!(counts(&doc), [("hidden: layer FROZEN is frozen", 1), ("hidden: layer OFF is off", 1)]);
}

#[test]
fn hidden_block_content_puts_no_height_on_the_drawing() {
    let blocks = block("HIGH", "0\nLINE\n8\n0\n10\n0\n20\n0\n30\n5\n11\n1\n21\n0\n31\n5\n");
    let doc = read(&file(&LAYERS, &blocks, &(line("SHOWN", 0, "") + &insert("HIGH", "OFF", ""))));
    assert_eq!((doc.primitives.len(), doc.elevation), (1, Some(0.0)));
    let why = parse(file(&LAYERS, &blocks, &(line("SHOWN", 0, "") + &insert("HIGH", "SHOWN", ""))).as_bytes()).expect_err("two heights");
    assert!(why.0.contains("varying Z"), "{why}");
}

#[test]
fn a_drawing_with_only_hidden_content_is_refused_by_layer() {
    let doc = read(&drawing(&(line("OFF", 0, "") + &line("FROZEN", 2, ""))));
    let why = SketchData::from_dxf(doc, None, None).expect_err("nothing to place");
    assert!(matches!(why, SketchError::Hidden { .. }), "{why}");
    let why = why.to_string();
    assert!(why.contains("layer FROZEN is frozen, layer OFF is off"), "{why}");
}

#[test]
fn a_hidden_layer_defined_after_the_entities_is_refused() {
    let late = |colour: i32| {
        format!(
            "0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nA\n62\n{colour}\n0\nENDTAB\n0\nENDSEC\n0\nEOF\n",
            line("A", 0, "")
        )
    };
    assert_eq!(read(&late(7)).primitives.len(), 1);
    let why = parse(late(-7).as_bytes()).expect_err("too late");
    assert!(why.0.contains("defined after the entities"), "{why}");
}

#[test]
fn many_placed_copies_keep_a_readable_count() {
    let blocks = format!("{}{}", block("IN", &line("0", 0, "")), block("OUT", &insert("IN", "OFF", "70\n1\n")));
    let text = file(&LAYERS, &blocks, &(line("SHOWN", 0, "") + &insert("OUT", "SHOWN", "70\n20\n44\n1\n")));
    let limits = ImportLimits { max_entities: 10, ..ImportLimits::default() };
    let doc = parse_with_limits(text.as_bytes(), limits).expect("read");
    assert_eq!(counts(&doc), [("hidden: layer OFF is off", 10)]);
}

#[test]
fn a_fixture_profile_refuses_hidden_content_by_name() {
    let square = "0\nLWPOLYLINE\n8\nSHOWN\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n";
    assert!(extruded_from_dxf(drawing(square).as_bytes(), Some(5.0)).is_ok());
    let text = drawing(&format!("{square}{}", line("OFF", 20, "")));
    let why = extruded_from_dxf(text.as_bytes(), Some(5.0)).expect_err("refused").to_string();
    assert!(why.contains("hidden content (layer OFF is off)"), "{why}");
}
