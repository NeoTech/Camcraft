//! #8796: each stage of the viewport shader translates to GLSL ES 3.00, the
//! language of WebGL2. The browser app stops at start-up when one does not:
//! `Device::create_render_pipeline` panics there. Not on macOS: wgpu has no
//! GL backend there, so its naga has no GLSL writer.
//! Provenance: our own test, on naga's public API (through wgpu).
//!
//! Gate map (M4.4): covers ui::viewport (init, wide, arrow, shader).

use egui_wgpu::wgpu::naga;
use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Translate each entry point of `wgsl`; the names that passed, or the
/// first stage that WebGL2 refuses.
fn to_webgl2(wgsl: &str) -> Result<Vec<String>, String> {
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|e| e.emit_to_string(wgsl))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module).map_err(|e| format!("{e:?}"))?;
    let options = glsl::Options { version: glsl::Version::new_gles(300), ..Default::default() };
    let mut done = Vec::new();
    for entry in &module.entry_points {
        let stage = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
        let mut out = String::new();
        glsl::Writer::new(&mut out, &module, &info, &options, &stage, naga::proc::BoundsCheckPolicies::default())
            .and_then(|mut w| w.write())
            .map_err(|e| format!("{}: {e}", entry.name))?;
        done.push(entry.name.clone());
    }
    Ok(done)
}

#[test]
fn each_viewport_shader_stage_translates_to_webgl2() {
    let done = to_webgl2(&super::source()).expect("WebGL2 takes each stage");
    for stage in ["vs_main", "fs_main", "vs_wide", "fs_wide", "vs_arrow", "fs_arrow", "vs_occluded", "fs_occluded", "vs_shadow", "fs_shadow"] {
        assert!(done.iter().any(|d| d == stage), "{stage} was translated: {done:?}");
    }
}

/// The check sees the fault of #8796: a screen-linear varying is refused.
#[test]
fn a_linear_varying_is_refused_by_name() {
    let wgsl = "
struct O { @builtin(position) p: vec4<f32>, @location(0) @interpolate(linear) d: f32 };
@vertex fn vs_bad() -> O { return O(vec4<f32>(0.0), 1.0); }
";
    let why = to_webgl2(wgsl).expect_err("GLSL ES has no noperspective");
    assert!(why.contains("vs_bad") && why.contains("NOPERSPECTIVE"), "{why}");
}
