//! Runtime cache for the baked icon rasters. SVG is never parsed here.
//! Theme changes recolour prepared semantic role masks once at upload.
//! Provenance: CamCraft's semantic icon pipeline (#6646).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use camcraft_app::prefs::IconAppearance;
use camcraft_app::schema::ColorVision;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

use super::contrast;
use super::icon_badge_layout::{BADGE_EDGE, ROW_EDGE};
use super::icons::Icon;
use super::theme::Tokens;

const SOURCE_EDGE: u32 = 32;
const MACHINING: [u8; 3] = [59, 130, 246];
const MACHINING_DARK: [u8; 3] = [29, 78, 216];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Mode {
    Mono,
    Dark,
    Light,
}

impl Mode {
    fn suffix(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum IconPaint {
    MonoMask(Color32),
    RoleColour { fallback: Color32 },
}

impl IconPaint {
    pub(crate) fn choose(colour: bool, ink: Color32) -> Self {
        if colour {
            Self::RoleColour { fallback: ink }
        } else {
            Self::MonoMask(ink)
        }
    }
}

pub(crate) struct IconImage {
    pub(crate) texture: TextureHandle,
    pub(crate) tint: Color32,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Size {
    Badge,
    Tab,
    Row,
    Full,
}

impl Size {
    fn for_points(points: f32) -> Self {
        if points <= BADGE_EDGE as f32 {
            Self::Badge
        } else if points <= 12.0 {
            Self::Tab
        } else if points <= ROW_EDGE as f32 {
            Self::Row
        } else {
            Self::Full
        }
    }

    fn upload_edge(self) -> u32 {
        [18, 24, SOURCE_EDGE, 40][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct IconPalette {
    machining: [u8; 3],
    machining_dark: [u8; 3],
    vision: u8,
}

impl IconPalette {
    fn from_theme(tokens: &Tokens, vision: ColorVision) -> Self {
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        Self {
            machining: rgb(tokens.accent_hover),
            machining_dark: rgb(tokens.accent),
            vision: match vision {
                ColorVision::Off => 0,
                ColorVision::Protan => 1,
                ColorVision::Deutan => 2,
                ColorVision::Tritan => 3,
            },
        }
    }

    fn revision(self) -> String {
        format!(
            "{:02x}{:02x}{:02x}-{:02x}{:02x}{:02x}-v{}",
            self.machining[0],
            self.machining[1],
            self.machining[2],
            self.machining_dark[0],
            self.machining_dark[1],
            self.machining_dark[2],
            self.vision,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct CacheKey {
    icon: Icon,
    mode: Mode,
    size: Size,
    knockout: bool,
    palette: Option<IconPalette>,
}

#[derive(Default)]
struct Runtime {
    palette: Option<IconPalette>,
    handles: HashMap<CacheKey, Option<TextureHandle>>,
}

/// Shared handles per egui context. Each theme palette gets its own lazily
/// prepared colour textures; a palette change clears the old cache.
#[derive(Clone)]
pub(crate) struct IconSet {
    runtime: Arc<Mutex<Runtime>>,
    colour: Arc<AtomicBool>,
}

fn ctx_key() -> egui::Id {
    egui::Id::unique("camcraft-icon-set")
}

impl IconSet {
    pub(crate) fn load(ctx: &Context) -> Self {
        let set = Self {
            runtime: Arc::new(Mutex::new(Runtime {
                palette: Some(IconPalette::from_theme(
                    &super::theme::current(),
                    ColorVision::Off,
                )),
                ..Default::default()
            })),
            colour: Arc::new(AtomicBool::new(true)),
        };
        ctx.data_mut(|d| d.insert_temp(ctx_key(), Arc::new(set.clone())));
        set
    }

    pub(crate) fn from_ctx(ctx: &Context) -> Option<Arc<Self>> {
        ctx.data(|d| d.get_temp(ctx_key()))
    }

    pub(crate) fn set_appearance(&self, appearance: IconAppearance) {
        self.colour
            .store(appearance == IconAppearance::Colour, Ordering::Relaxed);
    }

    pub(crate) fn set_theme(&self, tokens: &Tokens, vision: ColorVision) {
        let next = IconPalette::from_theme(tokens, vision);
        let mut runtime = self.lock_runtime();
        if runtime.palette != Some(next) {
            runtime.palette = Some(next);
            runtime.handles.retain(|key, _| matches!(key.mode, Mode::Mono));
        }
    }

    pub(crate) fn paint(
        &self,
        ctx: &Context,
        icon: Icon,
        points: f32,
        paint: IconPaint,
        knockout: bool,
    ) -> Option<IconImage> {
        let size = Size::for_points(points);
        let ink = match paint {
            IconPaint::MonoMask(ink) => ink,
            IconPaint::RoleColour { fallback } => {
                if !self.colour.load(Ordering::Relaxed) || !icon.supports_colour() {
                    fallback
                } else {
                    let mode = if contrast::light_ground(ctx.global_style().visuals.panel_fill) {
                        Mode::Light
                    } else {
                        Mode::Dark
                    };
                    if let Some(texture) = self.cached(ctx, icon, size, mode, knockout) {
                        return Some(IconImage {
                            texture,
                            tint: Color32::WHITE,
                        });
                    }
                    fallback
                }
            }
        };
        self.cached(ctx, icon, size, Mode::Mono, knockout)
            .map(|texture| IconImage { texture, tint: ink })
    }

    fn cached(&self, ctx: &Context, icon: Icon, size: Size, mode: Mode, knockout: bool) -> Option<TextureHandle> {
        let palette = self
            .lock_runtime()
            .palette
            .unwrap_or(IconPalette::from_theme(
                &super::theme::current(),
                ColorVision::Off,
            ));
        let key = CacheKey {
            icon,
            mode,
            size,
            knockout,
            palette: (!matches!(mode, Mode::Mono)).then_some(palette),
        };
        if let Some(texture) = self.lock_runtime().handles.get(&key) {
            return texture.clone();
        }
        let texture = match upload(ctx, icon, size, mode, knockout, palette) {
            Ok(texture) => Some(texture),
            Err(err) => {
                diag_warn!("icon {icon:?} ({}) unavailable: {err}", mode.suffix());
                None
            }
        };
        self.lock_runtime().handles.insert(key, texture.clone());
        texture
    }

    fn lock_runtime(&self) -> MutexGuard<'_, Runtime> {
        match self.runtime.lock() {
            Ok(runtime) => runtime,
            Err(poisoned) => {
                diag_warn!("icon cache mutex was poisoned; recovered its entries");
                poisoned.into_inner()
            }
        }
    }
}

fn decode(png: &[u8]) -> Result<image::RgbaImage, String> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|err| err.to_string())?
        .into_rgba8();
    if image.dimensions() != (SOURCE_EDGE, SOURCE_EDGE) {
        return Err(format!(
            "expected {SOURCE_EDGE}x{SOURCE_EDGE}, got {:?}",
            image.dimensions()
        ));
    }
    Ok(image)
}

fn keep_mask() -> Result<&'static [u8], &'static str> {
    static KEEP: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    const PNG: &[u8] = include_bytes!("../../../../assets/ui/icon-variants/badge-knockout.png");
    KEEP.get_or_init(|| decode(PNG).map(|img| img.pixels().map(|p| p[3]).collect()))
        .as_deref()
        .map_err(String::as_str)
}

fn scale(channel: u8, alpha: u8) -> i16 {
    ((i32::from(channel) * i32::from(alpha) + 127) / 255) as i16
}

fn shift(old: u8, new: u8, contribution: u8) -> i16 {
    ((i32::from(new) - i32::from(old)) * i32::from(contribution) / 255) as i16
}

fn compose_channel(channel: u8, alpha: u8, role: [u8; 2], mode: Mode, index: usize, palette: IconPalette) -> u8 {
    let base = if matches!(mode, Mode::Mono) {
        i16::from(alpha)
    } else {
        scale(channel, alpha)
    };
    let delta = if matches!(mode, Mode::Mono) {
        0
    } else {
        shift(MACHINING[index], palette.machining[index], role[0])
            + shift(MACHINING_DARK[index], palette.machining_dark[index], role[1])
    };
    (base + delta).clamp(0, 255) as u8
}

fn upload(
    ctx: &Context,
    icon: Icon,
    size: Size,
    mode: Mode,
    knockout: bool,
    palette: IconPalette,
) -> Result<TextureHandle, String> {
    let _span = crate::frame_cost::span("icon_upload");
    let small = !matches!(size, Size::Full);
    let png = icon
        .png(mode as usize, small)
        .ok_or_else(|| format!("{icon:?} has no {} raster", mode.suffix()))?;
    let mut image = decode(png)?;
    let roles = if matches!(mode, Mode::Mono) {
        None
    } else {
        let roles = icon.roles(small).ok_or_else(|| format!("{icon:?} has no role mask"))?;
        Some(decode(roles)?)
    };
    let keep = knockout.then(keep_mask).transpose()?;
    for (i, pixel) in image.pixels_mut().enumerate() {
        if let Some(mask) = keep {
            pixel[3] = (scale(pixel[3], mask[i]).clamp(0, 255)) as u8;
        }
        let alpha = pixel[3];
        let role = roles.as_ref().map_or([0, 0], |roles| {
            let p = roles.get_pixel((i % 32) as u32, (i / 32) as u32);
            [p[0], p[1]]
        });
        for (c, channel) in pixel.0[..3].iter_mut().enumerate() {
            *channel = compose_channel(*channel, alpha, role, mode, c, palette);
        }
    }
    let edge = size.upload_edge();
    if edge != SOURCE_EDGE {
        image = image::imageops::resize(&image, edge, edge, image::imageops::FilterType::Triangle);
    }
    let raster = ColorImage::from_rgba_premultiplied([edge as usize; 2], image.as_raw());
    let mask = if knockout { ".badge" } else { "" };
    let key = if matches!(mode, Mode::Mono) {
        format!("{}.{edge}{mask}", icon.name())
    } else {
        format!("{}.{}.{}.{edge}{mask}", icon.name(), mode.suffix(), palette.revision())
    };
    Ok(ctx.load_texture(key, raster, TextureOptions::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: IconPalette = IconPalette {
        machining: [80, 190, 110],
        machining_dark: [36, 128, 67],
        vision: 0,
    };

    #[test]
    fn role_recolour_leaves_neutral_pixels_unchanged() {
        for (index, channel) in MACHINING.into_iter().enumerate() {
            assert_eq!(
                compose_channel(channel, 255, [0, 0], Mode::Dark, index, GREEN),
                channel
            );
        }
    }

    #[test]
    fn role_recolour_changes_only_baked_contributions() {
        assert_eq!(
            compose_channel(MACHINING[0], 255, [255, 0], Mode::Dark, 0, GREEN),
            GREEN.machining[0]
        );
        assert_eq!(compose_channel(MACHINING[1], 255, [128, 0], Mode::Dark, 1, GREEN), 160);
        assert_eq!(
            compose_channel(MACHINING_DARK[2], 255, [0, 255], Mode::Light, 2, GREEN),
            GREEN.machining_dark[2]
        );
    }

    #[test]
    fn monochrome_ignores_semantic_roles_and_palette() {
        for alpha in [0, 64, 128, 255] {
            assert_eq!(compose_channel(7, alpha, [255, 255], Mode::Mono, 0, GREEN), alpha);
        }
    }
}
