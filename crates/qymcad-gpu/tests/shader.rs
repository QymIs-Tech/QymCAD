//! THE SHADER OF THE CARD IS SOUND BEFORE ANY CARD SEES IT: the WGSL the drawing gives the graphics card parses and
//! passes the validator of the shader language, with no device asked, so a fault in it is found by the checks and
//! not by a window that opens black on a person's machine.

/// The shader the drawing builds its pipelines from.
const SHADER: &str = include_str!("../src/shader.wgsl");

#[test]
fn the_shader_of_the_card_parses_and_validates() {
    let module = match wgpu::naga::front::wgsl::parse_str(SHADER) {
        Ok(module) => module,
        Err(error) => panic!("the shader does not parse: {}", error.emit_to_string(SHADER)),
    };
    let flags = wgpu::naga::valid::ValidationFlags::all();
    let capabilities = wgpu::naga::valid::Capabilities::default();
    let checked = wgpu::naga::valid::Validator::new(flags, capabilities).validate(&module);
    assert!(checked.is_ok(), "the shader does not validate: {checked:?}");
    assert!(!module.entry_points.is_empty(), "GUARD: the shader has entry points");
}
