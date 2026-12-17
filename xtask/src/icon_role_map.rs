//! Differential role-contribution masks for semantic icon recolouring.
//! Provenance: CamCraft's 24-unit icon pipeline (#6646).

use resvg::tiny_skia::Pixmap;
use roxmltree::Document;

use crate::icon_svg::{self, Probe};

/// Red carries machining/action contribution, green carries machining-dark
/// contribution, and blue carries status contribution.
pub(crate) fn role_map(doc: &Document<'_>) -> Result<Pixmap, String> {
    let contribution = |role| -> Result<Vec<u8>, String> {
        let black = icon_svg::render(&icon_svg::resolve_probe(doc, Some((role, false))), 32)?;
        let white = icon_svg::render(&icon_svg::resolve_probe(doc, Some((role, true))), 32)?;
        Ok(black
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(white.data().as_chunks::<4>().0.iter())
            .map(|(b, w)| {
                b[..3]
                    .iter()
                    .zip(&w[..3])
                    .map(|(x, y)| x.abs_diff(*y))
                    .max()
                    .unwrap_or(0)
            })
            .collect())
    };
    let primary = contribution(Probe::Machining)?;
    let dark = contribution(Probe::MachiningDark)?;
    let status = contribution(Probe::Status)?;
    let mut map = Pixmap::new(32, 32).ok_or("cannot allocate an icon role map")?;
    for (pixel, ((primary, dark), status)) in map
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(primary.into_iter().zip(dark).zip(status))
    {
        pixel.copy_from_slice(&[primary, dark, status, 255]);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon_palette;
    use crate::icon_svg::{Paint, master, render, resolve};

    const MASTER: &str = r#"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">
  <title>role map</title>
  <path data-role="accent" data-accent="machining" d="M3 5h12v12H3z"/>
  <path data-role="accent-dark" data-accent="machining" d="M15 5h6v12h-6z"/>
  <path data-role="action" stroke="currentColor" stroke-width="1.875" stroke-linecap="round" stroke-linejoin="round" d="M2 19l20-4"/>
  <circle data-role="status" stroke="currentColor" stroke-width="1.875" stroke-linecap="round" stroke-linejoin="round" cx="12" cy="12" r="1"/>
  <path data-role="geometry" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" d="M2 2h20"/>
</svg>
"#;

    fn assert_reconstructs(
        source: Pixmap,
        roles: &Pixmap,
        probe: Probe,
        old: [u8; 3],
        target: Pixmap,
    ) {
        for (pixel, (mask, expected)) in source.data().as_chunks::<4>().0.iter().zip(
            roles
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(target.data().as_chunks::<4>().0.iter()),
        ) {
            for channel in 0..3 {
                let contribution = mask[if matches!(probe, Probe::Machining) {
                    0
                } else if matches!(probe, Probe::MachiningDark) {
                    1
                } else {
                    2
                }];
                let rebuilt = (i32::from(pixel[channel])
                    + (255 - i32::from(old[channel])) * i32::from(contribution) / 255)
                    .clamp(0, 255) as u8;
                assert!(
                    rebuilt.abs_diff(expected[channel]) <= 1,
                    "channel {channel}: rebuilt {rebuilt}, expected {}",
                    expected[channel]
                );
            }
        }
    }

    #[test]
    fn role_maps_reconstruct_white_probes_with_antialiasing() {
        let doc = master(MASTER, false).expect("valid semantic master");
        let base = render(&resolve(&doc, Paint::Dark), 32).expect("base raster");
        let roles = role_map(&doc).expect("role map");
        let primary = render(
            &icon_svg::resolve_probe(&doc, Some((Probe::Machining, true))),
            32,
        )
        .expect("primary probe");
        let dark = render(
            &icon_svg::resolve_probe(&doc, Some((Probe::MachiningDark, true))),
            32,
        )
        .expect("dark probe");
        assert_reconstructs(
            base.clone(),
            &roles,
            Probe::Machining,
            icon_palette::MACHINING,
            primary,
        );
        assert_reconstructs(
            base.clone(),
            &roles,
            Probe::MachiningDark,
            icon_palette::MACHINING_DARK,
            dark,
        );
        let status = render(
            &icon_svg::resolve_probe(&doc, Some((Probe::Status, true))),
            32,
        )
        .expect("status probe");
        assert_reconstructs(
            base,
            &roles,
            Probe::Status,
            icon_palette::STATUS_DARK,
            status,
        );
    }
}
