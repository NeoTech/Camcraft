//! #8165 end to end: a cut into the edge of a keyway that no ray of the field
//! meets holds the post, the bar without the keyway posts, and the way out
//! that the refusal names leads to a program that posts.
//! Provenance: our own bars and tools; no vendor material.

use super::*;
use camcraft_app::posting;
use camcraft_app::units::{self, Unit};

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");

/// The job of the issue: a round bar of radius 6.5 mm, 8 mm long, in a 14 mm
/// blank, a 3 mm ball with a flute of 25 mm.
fn bar(o: &Outline, tolerance: f64) -> Job {
    Job {
        machine: MICROARC,
        along_y: false,
        part: prism(o, -4.0, 4.0),
        stock: blank(14.0 / (TAU / 64.0).cos(), -4.01, 4.01),
        ball: [3.0, 25.0, 3.0, 40.0, 12.0],
        tolerance,
        clearance: 18.5,
        top: 6.5,
        climb: true,
        lead: None,
        parallel: None,
    }
}

/// A bar of radius 10.47 mm with a keyway just wider than its 2 mm ball.
fn across(tolerance: f64) -> Job {
    let (r, half) = (10.470_006_5, 3.283_928_2);
    let o = turned(&keyway(r, 2.159_421, 3.244_881_56), 6.271_242_7);
    Job {
        part: prism(&o, -half, half),
        stock: blank(2.0 * (r + 0.05) / (TAU / 64.0).cos(), -half - 0.01, half + 0.01),
        ball: [2.0, 25.0, 2.0, 40.0, 12.0],
        clearance: r + 12.0,
        top: r,
        climb: false,
        parallel: Some((0.6, r + 6.0)),
        ..bar(&o, tolerance)
    }
}

/// The post of the job: nothing, or the text that refuses it.
fn refusal(job: &Job, unit: Unit, leave: f64, name: &str) -> Option<String> {
    let (world, _) = made(job, leave);
    units::set(&world, unit);
    refused(&world, name)
}

fn refused(world: &World, name: &str) -> Option<String> {
    let out = std::env::temp_dir().join(format!("camcraft-8165-{name}-{}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, TORMACH);
    let _ = std::fs::remove_file(&out);
    posted.err().map(|e| e.to_string())
}

#[test]
fn a_cut_into_a_keyways_edge_between_the_rays_holds_the_post() {
    let keyed = keyway(6.5, 3.4, 3.2);
    let (held, field) = found(bar(&keyed, 0.1));
    assert_eq!(field, vec![], "the field law does not judge the flute");
    assert!(!held.is_empty() && held.iter().all(|w| matches!(w, Warning::Gouge { .. })), "{held:?}");
    assert_eq!(refusal(&bar(&oval(64, 6.5, 1.0), 0.1), Unit::Millimeters, 0.0, "round"), None, "the bar without the keyway posts");

    let text = refusal(&bar(&keyed, 0.1), Unit::Millimeters, 0.0, "keyed").expect("refused");
    assert!(text.contains("deeper than the Cusp height of 0.100 mm allows: raise the Cusp height if the part may keep a deeper cut"), "{text}");
    assert!(!text.contains("Stock to leave"), "Rotary Contour has none: {text}");
    let text = refusal(&bar(&keyed, 0.1), Unit::Inches, 0.0, "inch").expect("refused");
    assert!(text.contains("Cusp height of 0.00394 in allows"), "the unit of the document: {text}");

    assert_eq!(refusal(&bar(&keyed, 0.25), Unit::Millimeters, 0.0, "raised"), None, "the way out of the text posts");
}

#[test]
fn the_ways_out_of_a_keyways_edge_post_on_rotary_parallel() {
    let text = refusal(&across(0.05), Unit::Millimeters, 0.0, "across").expect("refused");
    assert!(text.contains("raise the Cusp height if the part may keep a deeper cut, or set a Stock to leave"), "{text}");
    assert_eq!(refusal(&across(0.1), Unit::Millimeters, 0.0, "across-raised"), None, "a larger Cusp height posts");
    assert_eq!(refusal(&across(0.05), Unit::Millimeters, 0.1, "across-leave"), None, "a Stock to leave posts");
}

#[test]
fn on_a_coarse_model_the_refusal_says_the_depth_that_is_judged() {
    // The importer's promise is 0.005 mm: this bar is 0.007 mm coarser, so the
    // flute may stand 0.093 mm deep at a Cusp height of 0.1 mm.
    let (world, _) = made(&bar(&keyway(6.5, 3.4, 3.2), 0.1), 0.0);
    let model = model::find_by_name(&world, "bar").expect("the bar");
    camcraft_app::model_fidelity::set(&world, &model, Some(0.012));
    History::default().execute(&world, GenerateOperation::new(&world, "R").expect("generate"));
    let text = refused(&world, "coarse").expect("refused");
    assert!(text.contains("deeper than the 0.093 mm that is allowed here with a Cusp height of 0.100 mm: raise the Cusp height"), "{text}");
}
