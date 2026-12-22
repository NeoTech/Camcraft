use super::upload::{compose_channel, keep_mask, prepare};
use super::*;

const GREEN: IconPalette = IconPalette {
    machining: [80, 190, 110],
    machining_dark: [36, 128, 67],
    status: [240, 210, 40],
    vision: 0,
};

#[test]
fn palette_is_derived_only_when_its_inputs_change() {
    let ctx = Context::default();
    let icons = IconSet::load(&ctx);
    let dark = Tokens::DARK;
    let count = || icons.lock_runtime().palette_derivations;
    let initial = count();
    icons.set_theme(&dark, ColorVision::Off);
    icons.set_theme(&dark, ColorVision::Off);
    assert_eq!(count(), initial);
    let mut unrelated = dark;
    unrelated.text = Color32::from_rgb(1, 2, 3);
    icons.set_theme(&unrelated, ColorVision::Off);
    assert_eq!(count(), initial);
    let mut accent = dark;
    accent.accent = Color32::from_rgb(20, 60, 100);
    icons.set_theme(&accent, ColorVision::Off);
    assert_eq!(count(), initial + 1);
    icons.set_theme(&accent, ColorVision::Off);
    assert_eq!(count(), initial + 1);
    icons.set_theme(&accent, ColorVision::Protan);
    assert_eq!(count(), initial + 2);
    icons.set_theme(&accent, ColorVision::Protan);
    assert_eq!(count(), initial + 2);
    accent.accent_hover = Color32::from_rgb(30, 70, 110);
    icons.set_theme(&accent, ColorVision::Protan);
    assert_eq!(count(), initial + 3);
    accent.ink = Tokens::LIGHT.ink;
    icons.set_theme(&accent, ColorVision::Protan);
    assert_eq!(count(), initial + 4);
}

#[test]
fn role_recolour_leaves_neutral_pixels_unchanged() {
    for (index, channel) in MACHINING.into_iter().enumerate() {
        assert_eq!(
            compose_channel(channel, 255, [0, 0, 0], 255, Mode::Dark, index, GREEN),
            channel
        );
    }
    for (index, channel) in STATUS_DARK.into_iter().enumerate() {
        assert_eq!(
            compose_channel(channel, 255, [0, 0, 0], 255, Mode::Dark, index, GREEN),
            channel
        );
    }
}

#[test]
fn role_recolour_changes_only_baked_contributions() {
    assert_eq!(
        compose_channel(MACHINING[0], 255, [255, 0, 0], 255, Mode::Dark, 0, GREEN),
        GREEN.machining[0]
    );
    assert_eq!(
        compose_channel(MACHINING[1], 255, [128, 0, 0], 255, Mode::Dark, 1, GREEN),
        160
    );
    assert_eq!(
        compose_channel(
            MACHINING_DARK[2],
            255,
            [0, 255, 0],
            255,
            Mode::Light,
            2,
            GREEN,
        ),
        GREEN.machining_dark[2]
    );
    assert_eq!(
        compose_channel(STATUS_DARK[0], 255, [0, 0, 255], 255, Mode::Dark, 0, GREEN,),
        GREEN.status[0]
    );
}

#[test]
fn monochrome_ignores_semantic_roles_and_palette() {
    for alpha in [0, 64, 128, 255] {
        assert_eq!(
            compose_channel(7, alpha, [255, 255, 255], 0, Mode::Mono, 0, GREEN),
            alpha
        );
    }
}

#[test]
fn badge_knockout_masks_rgb_as_well_as_alpha() {
    let mask = keep_mask().expect("badge keep mask");
    let palette = IconPalette {
        machining: [200, 80, 42],
        machining_dark: [150, 50, 25],
        status: [240, 80, 40],
        vision: 0,
    };
    let parent =
        prepare(Icon::Contour, Size::Row, Mode::Dark, false, palette).expect("unmasked parent");
    let masked =
        prepare(Icon::Contour, Size::Row, Mode::Dark, true, palette).expect("masked parent");
    let mut control = false;
    for (i, pixel) in masked.pixels().enumerate() {
        if mask[i] == 0 {
            assert_eq!(pixel.0, [0, 0, 0, 0], "knocked-out pixel {i}");
            control |= parent.as_raw()[i * 4 + 3] > 0;
        }
    }
    assert!(
        control,
        "the control parent has artwork in the separation area"
    );
}

#[test]
fn colour_vision_modes_prepare_different_pixels_but_not_monochrome_pixels() {
    let off = IconPalette::from_theme(&Tokens::DARK, ColorVision::Off);
    let protan = IconPalette::from_theme(&Tokens::DARK, ColorVision::Protan);
    let off_colour =
        prepare(Icon::Contour, Size::Full, Mode::Dark, false, off).expect("Off colour pixels");
    let protan_colour = prepare(Icon::Contour, Size::Full, Mode::Dark, false, protan)
        .expect("protan colour pixels");
    assert_ne!(
        off_colour.as_raw(),
        protan_colour.as_raw(),
        "the remap must change prepared RGB"
    );
    let off_mono =
        prepare(Icon::Contour, Size::Full, Mode::Mono, false, off).expect("Off mono pixels");
    let protan_mono =
        prepare(Icon::Contour, Size::Full, Mode::Mono, false, protan).expect("protan mono pixels");
    assert_eq!(
        off_mono.as_raw(),
        protan_mono.as_raw(),
        "monochrome pixels do not depend on the remap"
    );
}

#[test]
fn colour_vision_icon_inks_clear_the_non_text_contrast_floor() {
    for tokens in [&Tokens::DARK, &Tokens::LIGHT] {
        for vision in [
            ColorVision::Protan,
            ColorVision::Deutan,
            ColorVision::Tritan,
        ] {
            let palette = IconPalette::from_theme(tokens, vision);
            for name in ["machining", "machining-dark", "status"] {
                let rgb = match name {
                    "machining" => palette.machining,
                    "machining-dark" => palette.machining_dark,
                    _ => palette.status,
                };
                let ink = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                assert!(
                    contrast::ratio(ink, tokens.ink) >= contrast::UI,
                    "{vision:?} {name} on the {} ground",
                    if contrast::light_ground(tokens.ink) {
                        "light"
                    } else {
                        "dark"
                    }
                );
            }
        }
    }
}

#[test]
fn baked_status_ink_clears_light_and_dark_surface_contrast() {
    for (status, ground) in [
        (STATUS_DARK, Tokens::DARK.ink),
        (STATUS_LIGHT, Tokens::LIGHT.ink),
    ] {
        let ink = Color32::from_rgb(status[0], status[1], status[2]);
        assert!(
            contrast::ratio(ink, ground) >= contrast::UI,
            "{status:?} on {ground:?}"
        );
    }
}
