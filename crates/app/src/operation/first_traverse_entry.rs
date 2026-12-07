//! #5769: the entry order of the post script that writes the program, as
//! the live first-traverse recheck reads it from the setup's mount in the
//! world (or from the script given at post time).
//!
//! A script that declares `traverseAtAxisTop = true` retracts the tool axis
//! to the top of its travel in each section, stops for the operator's
//! check of the tip height and the X/Y path, traverses X/Y at that top and
//! descends to the programmed start only in the column of the start point.
//! The programmed clearance height then governs the descent, not the X/Y
//! traverse: of the setup's steel, only what stands in that column is read
//! against it.
//!
//! Provenance: our own reading of the entry order that our own Klartext
//! post writes (`assets/posts/heidenhain-klartext.cps`, `onSection`); the
//! shop rule "never traverse through uncut stock or steel" (machine-tool
//! handbooks). No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::fixture::FixtureBox;
use crate::tools::Tool;

/// Whether the script that writes the program makes each section's first
/// X/Y traverse at the top of the tool axis: `script` when the caller posts
/// through a given script, else the setup's mounted post.
///
/// Only a shipped post is taken at its declaration: each one that declares
/// it has a posting test of the real order. A user's own script, a post
/// that is gone, a script that does not load and one that declares nothing
/// read the strict way (the traverse at the clearance height), never
/// looser.
pub(super) fn at_axis_top(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    let mounted;
    let text = match script {
        Some(text) => text,
        None => match crate::posting::script_of(&crate::setup_mount::post_of(world, setup)) {
            Ok((_, text)) => {
                mounted = text;
                &mounted
            }
            Err(_) => return false,
        },
    };
    shipped(text) && declares(text)
}

/// Whether `text` is, to the byte, the text of a post in the registry.
fn shipped(text: &str) -> bool {
    crate::posting::BUILTINS.iter().any(|(name, _)| crate::posting::builtin_post_text(name).is_ok_and(|t| t == text))
}

/// The most script texts [`declares`] keeps.
const SEEN_MAX: usize = 8;

/// The declaration of one script text, loaded once per text (a script
/// load runs the whole script). Keyed by the text itself: a hash that
/// collides must never lend one script the declaration of another.
fn declares(text: &str) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(text).copied()) {
        return v;
    }
    let v = crate::post::dialect::traverses_at_axis_top(text).unwrap_or(false);
    if let Ok(mut m) = seen.lock() {
        if m.len() >= SEEN_MAX {
            m.clear();
        }
        m.insert(text.to_owned(), v);
    }
    v
}

/// The steel that the descent of an axis-top entry can meet: each box
/// whose X/Y footprint, grown by the largest radius of the tool, its shank
/// and its holder, holds the path's start. `names` stay beside their
/// boxes. A start or a radius that is not finite keeps every box (the
/// strict reading).
pub(super) fn in_start_column(path: &Toolpath, tool: &Tool, fixtures: &[FixtureBox], names: &[String]) -> (Vec<String>, Vec<FixtureBox>) {
    let widths = [tool.diameter, tool.shank_d, tool.holder_d];
    let r = if widths.iter().all(|d| d.is_finite()) { widths.iter().fold(0.0_f64, |a, d| a.max(d * 0.5)) } else { f64::INFINITY };
    let start = path.start().filter(|p| p.x.is_finite() && p.y.is_finite());
    let inside = |b: &FixtureBox| match start {
        Some(p) if r.is_finite() => p.x >= b.min.x - r && p.x <= b.max.x + r && p.y >= b.min.y - r && p.y <= b.max.y + r,
        _ => true,
    };
    let finite = |b: &FixtureBox| [b.min.x, b.max.x, b.min.y, b.max.y].iter().all(|v| v.is_finite());
    fixtures
        .iter()
        .enumerate()
        .filter(|(_, b)| !finite(b) || inside(b))
        .map(|(i, b)| (names.get(i).cloned().unwrap_or_default(), *b))
        .unzip()
}
