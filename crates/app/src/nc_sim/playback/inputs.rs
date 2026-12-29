//! Read-only control inputs for #2221. Provenance: CamCraft's mounted posts,
//! NC reader and simulate_gcode reference rules (#7190).
use camcraft_gcode::{self as nc, MAX_ABS_MM, ParseOptions, ParsedProgram, ReferencePositions};
use flecs_ecs::prelude::World;

use crate::{geometry::Point3, mcp::nc_sim_tools, posting, setup};

/// The same byte and expansion limits as the headless reader.
pub const MAX_BYTES: u64 = nc_sim_tools::MAX_NC_BYTES;

/// A preset is selectable only if the installed reader can parse it.
/// This keeps an unknown turning control from falling through to a mill.
pub fn controls() -> impl Iterator<Item = (&'static str, &'static str)> {
    [
        ("rs274", "RS-274"),
        ("fanuc", "Fanuc mill"),
        ("fanuc-lathe", "Fanuc lathe"),
        ("tormach", "Tormach PathPilot mill"),
        ("tormach-lathe", "Tormach PathPilot lathe"),
        ("haas", "Haas mill"),
        ("linuxcnc", "LinuxCNC"),
        ("grblhal", "grblHAL"),
        ("tinyg", "TinyG"),
        ("carvera", "Carvera"),
        ("klartext", "HEIDENHAIN Klartext"),
    ]
    .into_iter()
    .filter(|(id, _)| *id == "klartext" || nc_sim_tools::dialect(Some(id)).is_ok())
}

/// Choose a suggestion, never run it automatically. A file post, an
/// unknown brand and a control without a matching reader need a choice.
#[must_use]
pub fn suggested(world: &World) -> Option<&'static str> {
    let post = posting::post_of(world);
    let name = posting::post_name(&post)?;
    let lathe = crate::machine::kind(crate::machine::of_setup(world, setup::active(world).as_deref()).1.as_ref())
        == crate::machine::Kind::Lathe;
    let key = match name {
        "Fanuc Lathe" => "fanuc-lathe",
        "Tormach PathPilot Lathe" => "tormach-lathe",
        posting::KLARTEXT_POST => "klartext",
        _ if posting::LATHE_POSTS.contains(&name) => return None,
        _ if lathe && matches!(post, crate::schema::PostRef::Builtin) => "fanuc-lathe",
        _ if lathe => return None,
        _ => {
            let lower = name.to_ascii_lowercase();
            controls().map(|(id, _)| id).find(|id| lower.starts_with(id))?
        }
    };
    controls().find(|(id, _)| *id == key).map(|(id, _)| id)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    pub dialect: String,
    /// Tip in the first work frame. Lathe X is a radius in millimetres.
    pub initial_mm: Option<[f64; 3]>,
    /// Machine zero of the active setup's offset only, never a shared default.
    pub work_origin_mm: Option<[f64; 3]>,
    pub g28_mm: Option<[f64; 3]>,
    pub g30_mm: Option<[f64; 3]>,
    /// End of the Klartext tool-axis traverse in work coordinates.
    pub max_z_mm: Option<f64>,
}

impl Default for Inputs {
    fn default() -> Self {
        Self { dialect: "rs274".into(), initial_mm: None, work_origin_mm: None, g28_mm: None, g30_mm: None, max_z_mm: None }
    }
}

fn point([x, y, z]: [f64; 3]) -> Result<Point3, String> {
    if [x, y, z].iter().any(|v| !v.is_finite() || v.abs() > MAX_ABS_MM) {
        return Err(format!("each coordinate must be finite and within ±{MAX_ABS_MM} mm"));
    }
    Ok(Point3::new(x, y, z))
}

/// Parse the text once, in the selected control. No reference is guessed.
///
/// # Errors
/// Unknown position, unreadable block, rejected control or reader limit.
pub fn parse(world: &World, text: &str, inputs: &Inputs) -> Result<ParsedProgram, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("NC file exceeds the 16 MiB limit".into());
    }
    let initial_position = point(inputs.initial_mm.ok_or("give the initial tool position in the work frame")?)?;
    let limit = nc_sim_tools::MAX_NC_MOVES;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if inputs.dialect == "klartext" {
        let opts = nc::KlartextOptions { initial_position, tool_axis_max_z: inputs.max_z_mm, ..Default::default() };
        let result = nc::parse_klartext_with(text, &opts).map_err(|e| e.to_string())?;
        if result.sections.iter().map(|s| s.toolpath.moves.len()).sum::<usize>() > limit {
            return Err(format!("NC exceeds the limit of {limit} moves"));
        }
        return Ok(result);
    }
    let mut dialect = nc_sim_tools::dialect(Some(&inputs.dialect))?;
    // The control checks the initial point and each used reference. An
    // off-plane return must name its actual G28/G30 block in the file.
    dialect.initial_position = initial_position;
    let mut references = ReferencePositions {
        g28: inputs.g28_mm.map(point).transpose()?,
        g30: inputs.g30_mm.map(point).transpose()?,
        ..Default::default()
    };
    if let Some(origin) = inputs.work_origin_mm {
        let index = setup::wcs_slot(world, setup::active(world).as_deref());
        let slot = references.wcs_origins.get_mut(index).ok_or("work offset is outside G54 to G59")?;
        *slot = Some(point(origin)?);
    }
    let options = ParseOptions { dialect, references, ..Default::default() };
    nc::parse_with_move_limit(text, &options, limit).map_err(|e| e.to_string())
}
