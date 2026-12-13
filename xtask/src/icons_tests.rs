//! Pins the icon pipeline (#661): the masters' house rules, the render, and that every committed
//! PNG under assets/ui/ is in step with its SVG master (a master edited without `cargo xtask icons`
//! fails here, not in the running app).
//! Provenance: our own pipeline (docs/decisions/661-icon-set.md).

use crate::icon_badge;
use crate::icon_svg::{self, Paint};
use crate::icons::{self, PNG_PX};

const CLEAN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><path data-role="geometry" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1" d="M4 12H20"/></svg>"#;

#[test]
fn lint_accepts_a_clean_master() {
    icon_svg::master(CLEAN, true).expect("valid semantic master");
}

#[test]
fn mixed_optical_weights_are_required_by_drawing_kind() {
    let spatial = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><path data-role="action" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" d="M4 12H20"/></svg>"#;
    let flat = spatial.replace(r#"stroke-width="1.25""#, r#"stroke-width="1.875""#);
    icon_svg::master(spatial, true).expect("3D action uses 50% of 2.5");
    icon_svg::master(&flat, false).expect("flat action uses 75% of 2.5");
    assert!(icon_svg::master(&flat, true).is_err());
    assert!(icon_svg::master(spatial, false).is_err());
}

#[test]
fn lint_refuses_raster_scripts_text_and_external_refs() {
    for bad in [
        r#"<image href="x.png"/>"#,
        "<script>alert(1)</script>",
        "<text>G0</text>",
        r#"<use href="other.svg#a"/>"#,
        r#"<rect fill="url(#g)"/>"#,
        "<style>path{}</style>",
    ] {
        let svg = CLEAN.replace("</svg>", &format!("{bad}</svg>"));
        assert!(icon_svg::master(&svg, true).is_err(), "lint let through {bad}");
    }
}

#[test]
fn lint_refuses_off_grid_sizes_caps_and_weights() {
    let off_grid = CLEAN.replace("0 0 24 24", "0 0 64 64");
    let sized = CLEAN.replace(r#"width="24""#, r#"width="32""#);
    let butt = CLEAN.replace(r#"stroke-linecap="round""#, r#"stroke-linecap="butt""#);
    let weight = CLEAN.replace(r#"stroke-width="1""#, r#"stroke-width="3""#);
    let untagged = CLEAN.replace(r#"data-role="geometry""#, "");
    let dash_on_geometry = CLEAN.replace(
        r#"data-role="geometry""#,
        r#"data-role="geometry" data-dash="true" stroke-dasharray="1.5 2.5""#,
    );
    for svg in [off_grid, sized, butt, weight, untagged, dash_on_geometry] {
        assert!(icon_svg::master(&svg, true).is_err(), "lint let through {svg}");
    }
}

#[test]
fn render_draws_ink_on_the_32_px_grid() {
    let master = icon_svg::master(CLEAN, true).expect("clean master");
    let pm = icon_svg::render(&icon_svg::resolve(&master, Paint::Dark), PNG_PX).expect("clean master renders");
    assert_eq!((pm.width(), pm.height()), (PNG_PX, PNG_PX));
    // The horizontal line through the centre is inked; a corner is not.
    let alpha = |x: u32, y: u32| pm.pixel(x, y).map(|p| p.alpha()).unwrap_or(0);
    assert!(alpha(16, 16) > 100, "centre of the thin stroke is inked");
    assert_eq!(alpha(1, 1), 0, "corner stays transparent");
}

#[test]
fn committed_icon_pngs_match_their_svg_masters() {
    let root = crate::root();
    let bad = icons::check(&root).expect("check runs");
    assert!(
        bad.is_empty(),
        "icon PNGs out of step - run `cargo xtask icons`:\n{}",
        bad.join("\n")
    );
}

#[test]
fn palette_resolution_is_mono_first_and_keeps_the_mask_transparent() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">
      <defs><mask id="gap" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
        <rect width="24" height="24" fill="white"/><circle cx="12" cy="12" r="2" fill="black"/>
      </mask></defs>
      <rect data-role="accent" data-accent="tool" x="4" y="4" width="16" height="16" mask="url(#gap)"/>
      <path data-role="geometry" stroke="currentColor" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" d="M4 3H20"/>
    </svg>"##;
    let master = icon_svg::master(svg, true).expect("an approved local mask");
    for (mode, edge_colour, body_colour) in [
        (Paint::Mono("#000000"), [0, 0, 0], [0, 0, 0, 0]),
        (Paint::Dark, [203, 213, 225], [245, 158, 11, 255]),
        (Paint::Light, [51, 65, 85], [245, 158, 11, 255]),
    ] {
        let pm = icon_svg::render(&icon_svg::resolve(&master, mode), 24).expect("both modes rasterize");
        let pixel = |x, y| {
            let p = pm.pixel(x, y).expect("pixel within proof");
            [p.red(), p.green(), p.blue(), p.alpha()]
        };
        let edge = pixel(12, 3);
        assert!(edge[3] >= 100, "the antialiased thin edge has coverage");
        let unpremultiply =
            |component: u8| ((u16::from(component) * 255 + u16::from(edge[3]) / 2) / u16::from(edge[3])) as i16;
        let observed = edge[..3].iter().map(|c| unpremultiply(*c)).collect::<Vec<_>>();
        let expected = edge_colour.iter().map(|c| *c as i16).collect::<Vec<_>>();
        assert!(
            observed.iter().zip(&expected).all(|(a, b)| (a - b).abs() <= 2),
            "{observed:?} resolves to {expected:?}"
        );
        assert_eq!(pixel(7, 9), body_colour);
        assert_eq!(pixel(12, 12), [0; 4], "a knockout must not paint the background");
    }
}

#[test]
fn badge_keep_mask_cuts_the_parent_not_the_panel() {
    let pm = icon_badge::badge_mask(32).expect("parent keep mask rasterizes");
    assert_eq!(pm.pixel(25, 25).expect("badge centre").alpha(), 0);
    assert_eq!(pm.pixel(12, 12).expect("unaffected upper left").alpha(), 255);
}

/// The contact sheet names each icon (#661 slice 2): stems wrap at '-' into lines the narrow cell
/// holds, keeping the family prefix (`op-drill` and `tool-drill` must not read alike), and every
/// character of the stems' alphabet draws something.
#[test]
fn sheet_labels_wrap_stems_and_keep_the_family() {
    use crate::icon_font::{label_lines, pixels};
    assert_eq!(
        label_lines("tool-threading-insert", 10),
        ["tool", "threading", "insert"]
    );
    assert_eq!(label_lines("op-drill", 10), ["op-drill"]);
    assert_eq!(label_lines("tool-drill", 10), ["tool-drill"]);
    assert_eq!(label_lines("op-trochoidal-slot", 10), ["op", "trochoidal", "slot"]);
    for c in "abcdefghijklmnopqrstuvwxyz0123456789-".chars() {
        assert!(!pixels(&c.to_string()).is_empty(), "'{c}' draws nothing");
    }
    assert_ne!(pixels("o"), pixels("0"), "letter o and digit 0 differ");
}
