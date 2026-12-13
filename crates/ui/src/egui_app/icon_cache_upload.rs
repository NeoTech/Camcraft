//! Image decode, semantic composition and upload for the icon cache.
//! Provenance: CamCraft's 16-bit-safe premultiplied icon raster path.

use std::sync::OnceLock;

use egui::{ColorImage, TextureOptions};

use super::*;

fn decode(png: &[u8]) -> Result<image::RgbaImage, String> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    if image.dimensions() != (SOURCE_EDGE, SOURCE_EDGE) {
        return Err(format!(
            "expected {SOURCE_EDGE}x{SOURCE_EDGE}, got {:?}",
            image.dimensions()
        ));
    }
    Ok(image)
}

pub(super) fn keep_mask() -> Result<&'static [u8], &'static str> {
    static KEEP: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    const PNG: &[u8] = include_bytes!("../../../../assets/ui/icon-variants/badge-knockout.png");
    KEEP.get_or_init(|| decode(PNG).map(|image| image.pixels().map(|pixel| pixel[3]).collect()))
        .as_deref()
        .map_err(String::as_str)
}

fn scale(channel: u8, alpha: u8) -> i16 {
    ((i32::from(channel) * i32::from(alpha) + 127) / 255) as i16
}

fn shift(old: u8, new: u8, contribution: u8) -> i16 {
    ((i32::from(new) - i32::from(old)) * i32::from(contribution) / 255) as i16
}

fn baked_status(mode: Mode) -> [u8; 3] {
    if matches!(mode, Mode::Light) {
        STATUS_LIGHT
    } else {
        STATUS_DARK
    }
}

pub(super) fn compose_channel(
    channel: u8,
    alpha: u8,
    role: [u8; 3],
    keep: u8,
    mode: Mode,
    index: usize,
    palette: IconPalette,
) -> u8 {
    let base = if matches!(mode, Mode::Mono) {
        i16::from(alpha)
    } else {
        scale(channel, alpha)
    };
    let delta = if matches!(mode, Mode::Mono) {
        0
    } else {
        let kept = role.map(|contribution| scale(contribution, keep) as u8);
        shift(MACHINING[index], palette.machining[index], kept[0])
            + shift(
                MACHINING_DARK[index],
                palette.machining_dark[index],
                kept[1],
            )
            + shift(baked_status(mode)[index], palette.status[index], kept[2])
    };
    (base + delta).clamp(0, 255) as u8
}

pub(super) fn prepare(
    icon: Icon,
    size: Size,
    mode: Mode,
    knockout: bool,
    palette: IconPalette,
) -> Result<image::RgbaImage, String> {
    let small = !matches!(size, Size::Full);
    let png = icon
        .png(mode as usize, small)
        .ok_or_else(|| format!("{icon:?} has no {} raster", mode.suffix()))?;
    let mut image = decode(png)?;
    let roles = if matches!(mode, Mode::Mono) {
        None
    } else {
        let roles = icon
            .roles(small)
            .ok_or_else(|| format!("{icon:?} has no role mask"))?;
        Some(decode(roles)?)
    };
    let keep = knockout.then(keep_mask).transpose()?;
    for (index, pixel) in image.pixels_mut().enumerate() {
        let keep = keep.map_or(255, |mask| mask[index]);
        pixel[3] = scale(pixel[3], keep) as u8;
        let alpha = pixel[3];
        let role = roles.as_ref().map_or([0, 0, 0], |roles| {
            let pixel = roles.get_pixel((index % 32) as u32, (index / 32) as u32);
            [pixel[0], pixel[1], pixel[2]]
        });
        for (channel_index, channel) in pixel.0[..3].iter_mut().enumerate() {
            *channel = compose_channel(*channel, alpha, role, keep, mode, channel_index, palette);
        }
    }
    let edge = size.upload_edge();
    if edge != SOURCE_EDGE {
        image = image::imageops::resize(&image, edge, edge, image::imageops::FilterType::Triangle);
    }
    Ok(image)
}

pub(super) fn upload(
    ctx: &Context,
    icon: Icon,
    size: Size,
    mode: Mode,
    knockout: bool,
    palette: IconPalette,
) -> Result<TextureHandle, String> {
    let _span = crate::frame_cost::span("icon_upload");
    let image = prepare(icon, size, mode, knockout, palette)?;
    let edge = image.width();
    let raster = ColorImage::from_rgba_premultiplied([edge as usize; 2], image.as_raw());
    let mask = if knockout { ".badge" } else { "" };
    let key = if matches!(mode, Mode::Mono) {
        format!("{}.{edge}{mask}", icon.name())
    } else {
        format!(
            "{}.{}.{}.{edge}{mask}",
            icon.name(),
            mode.suffix(),
            palette.revision()
        )
    };
    Ok(ctx.load_texture(key, raster, TextureOptions::default()))
}
