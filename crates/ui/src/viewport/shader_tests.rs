//! #8694: the stock alphas of the shader are the constants that the palette gate uses
//! (`colorvision::STOCK_ALPHA`, `STOCK_ALPHA_SELECTED`), which judge "selected/plain stock" as drawn.
//! Provenance: our own test over our own shader text.
//!
//! Gate map: covers ui::viewport (shader).

use super::SHADER;
use crate::egui_app::colorvision::{STOCK_ALPHA, STOCK_ALPHA_SELECTED};

#[test]
fn the_shader_alphas_of_the_stock_are_the_constants_of_the_gate() {
    let want = format!("var alpha = mix({STOCK_ALPHA:.2}, {STOCK_ALPHA_SELECTED:.2}, in.sel);");
    assert!(SHADER.contains(&want), "fs_stock mixes the plain and the selected alpha as the gate says: {want}");
}

#[test]
fn the_face_shader_distinguishes_tool_holders_and_inserts_without_changing_plain_models() {
    assert!(SHADER.contains("var albedo = vec3<f32>(0.66, 0.70, 0.76);"));
    assert!(SHADER.contains("if (kind == 1)"));
    assert!(SHADER.contains("else if (kind == 2)"));
}
