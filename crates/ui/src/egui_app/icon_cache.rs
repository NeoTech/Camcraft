//! Runtime cache for the baked icon rasters. SVG is never parsed here.
//! Theme changes recolour prepared semantic role masks once at upload.
//! Provenance: CamCraft's semantic icon pipeline (#6646).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use camcraft_app::prefs::IconAppearance;
use camcraft_app::schema::ColorVision;
use egui::{Color32, Context, TextureHandle};

use super::super::colorvision;
use super::super::contrast;
use super::icon_badge_layout::{BADGE_EDGE, ROW_EDGE};
use super::icon_palette_generated::{MACHINING, MACHINING_DARK, STATUS_DARK, STATUS_LIGHT};
use super::Icon;
use super::super::theme::Tokens;

const SOURCE_EDGE: u32 = 32;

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
    status: [u8; 3],
    vision: u8,
}

impl IconPalette {
    fn from_theme(tokens: &Tokens, vision: ColorVision) -> Self {
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        let (machining, machining_dark, status) = if vision == ColorVision::Off {
            (
                rgb(tokens.accent_hover),
                rgb(tokens.accent),
                if contrast::light_ground(tokens.ink) {
                    STATUS_LIGHT
                } else {
                    STATUS_DARK
                },
            )
        } else {
            let palette = colorvision::palette(vision);
            let text = palette.text_on(tokens.ink);
            (rgb(text.warn), rgb(text.error), rgb(text.warn))
        };
        Self {
            machining,
            machining_dark,
            status,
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
            "{:02x}{:02x}{:02x}-{:02x}{:02x}{:02x}-{:02x}{:02x}{:02x}-v{}",
            self.machining[0],
            self.machining[1],
            self.machining[2],
            self.machining_dark[0],
            self.machining_dark[1],
            self.machining_dark[2],
            self.status[0],
            self.status[1],
            self.status[2],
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

struct Runtime {
    palette: IconPalette,
    inputs: PaletteInputs,
    handles: HashMap<CacheKey, Option<TextureHandle>>,
    #[cfg(test)]
    palette_derivations: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PaletteInputs {
    accent: Color32,
    accent_hover: Color32,
    ink: Color32,
    vision: ColorVision,
}

impl PaletteInputs {
    fn of(tokens: &Tokens, vision: ColorVision) -> Self {
        Self {
            accent: tokens.accent,
            accent_hover: tokens.accent_hover,
            ink: tokens.ink,
            vision,
        }
    }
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
        let tokens = super::super::theme::current();
        let set = Self {
            runtime: Arc::new(Mutex::new(Runtime {
                palette: IconPalette::from_theme(&tokens, ColorVision::Off),
                inputs: PaletteInputs::of(&tokens, ColorVision::Off),
                handles: HashMap::new(),
                #[cfg(test)]
                palette_derivations: 1,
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
        let mut runtime = self.lock_runtime();
        let inputs = PaletteInputs::of(tokens, vision);
        if runtime.inputs == inputs {
            return;
        }
        runtime.inputs = inputs;
        #[cfg(test)]
        {
            runtime.palette_derivations += 1;
        }
        let next = IconPalette::from_theme(tokens, vision);
        if runtime.palette != next {
            runtime.palette = next;
            runtime
                .handles
                .retain(|key, _| matches!(key.mode, Mode::Mono));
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

    fn cached(
        &self,
        ctx: &Context,
        icon: Icon,
        size: Size,
        mode: Mode,
        knockout: bool,
    ) -> Option<TextureHandle> {
        let palette = self.lock_runtime().palette;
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
        let texture = match upload::upload(ctx, icon, size, mode, knockout, palette) {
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

#[path = "icon_cache_upload.rs"]
mod upload;

#[cfg(test)]
#[path = "icon_cache_tests.rs"]
mod tests;
