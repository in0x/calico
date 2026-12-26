pub mod layout;

use shader_slang::{self as slang, Downcast, Stage};
use std::io::Cursor;

#[derive(Debug)]
pub struct GraphicsShaders {
    pub vertex: Vec<u32>,
    pub fragment: Vec<u32>,
}

/// Verify the linked push constant block and its pointees against `push_constants`.
/// Each SPIR-V module exports its entry point as `main`.
pub fn compile_graphics(
    path: &str,
    vertex: &str,
    fragment: &str,
    push_constants: &layout::Layout,
) -> Result<GraphicsShaders, String> {
    let global = slang::GlobalSession::new().ok_or("Failed to initialize Slang")?;
    // Slang 2025.6.1 ignores scalar layout on the session for push constants.
    // Set it on the target so the matrix follows the address at byte 8.
    let target_options = slang::CompilerOptions::default()
        .emit_spirv_directly(true)
        .glsl_force_scalar_layout(true);
    let targets = [slang::TargetDesc::default()
        .format(slang::CompileTarget::Spirv)
        .profile(global.find_profile("spirv_1_6"))
        .options(&target_options)];
    let session_options = slang::CompilerOptions::default().matrix_layout_row(true);
    let desc = slang::SessionDesc::default()
        .targets(&targets)
        .options(&session_options);
    let session = global
        .create_session(&desc)
        .ok_or("Failed to create Slang session")?;
    // Copy diagnostics while the Slang session still owns the compiler state.
    let diagnostics = |error: slang::Error| error.to_string();
    let module = session.load_module(path).map_err(diagnostics)?;
    let entry = |name| {
        module
            .find_entry_point_by_name(name)
            .ok_or_else(|| format!("{path} has no entry point named {name}"))
    };
    let program = session
        .create_composite_component_type(&[
            module.downcast().clone(),
            entry(vertex)?.downcast().clone(),
            entry(fragment)?.downcast().clone(),
        ])
        .map_err(diagnostics)?;
    let linked = program.link().map_err(diagnostics)?;
    let reflection = linked.layout(0).map_err(diagnostics)?;
    layout::check_push_constants(reflection, push_constants)
        .map_err(|error| format!("{path}: {error}"))?;
    let compile = |index, name, stage| {
        let entry = reflection
            .entry_point_by_index(index)
            .ok_or("Missing linked entry point")?;
        if entry.stage() != stage {
            return Err(format!(
                "{path}: expected {name} to be {stage:?}, got {:?}",
                entry.stage()
            ));
        }
        let code = linked
            .entry_point_code(index.into(), 0)
            .map_err(diagnostics)?;
        ash::util::read_spv(&mut Cursor::new(code.as_slice()))
            .map_err(|error| format!("{path}: invalid SPIR-V for {name}: {error}"))
    };
    Ok(GraphicsShaders {
        vertex: compile(0, vertex, Stage::Vertex)?,
        fragment: compile(1, fragment, Stage::Fragment)?,
    })
}

#[cfg(test)]
mod tests {
    use super::layout::ShaderLayout;
    use super::*;
    use crate::mesh::Draw;
    use std::io::Write;
    use std::process::{Command, Stdio};

    #[test]
    fn triangle_stages_pass_vulkan_validation() {
        let shaders = compile_graphics(
            "shaders/triangle.slang",
            "vertexMain",
            "fragmentMain",
            &Draw::LAYOUT,
        )
        .unwrap();
        for (stage, words) in [("vertex", shaders.vertex), ("fragment", shaders.fragment)] {
            let mut validator = Command::new("spirv-val")
                .args(["--target-env", "vulkan1.4", "--scalar-block-layout", "-"])
                .stdin(Stdio::piped())
                .spawn()
                .expect("Failed to run spirv-val from the Vulkan SDK");
            let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            validator.stdin.take().unwrap().write_all(&bytes).unwrap();
            assert!(
                validator.wait().unwrap().success(),
                "Invalid {stage} SPIR-V"
            );
        }
    }

    #[test]
    fn reports_moved_vertex_field_through_device_address() {
        let error = compile_graphics(
            "tests/shaders/moved_uv.slang",
            "vertexMain",
            "fragmentMain",
            &Draw::LAYOUT,
        )
        .unwrap_err();
        assert!(
            error.contains("draw.vertices.uv offset: Rust 12, Slang 16"),
            "{error}"
        );
    }

    #[test]
    fn rejects_signedness_change_at_same_size() {
        #[repr(C)]
        #[derive(ShaderLayout)]
        struct Params {
            index: u32,
            transform: [[f32; 2]; 2],
        }

        let error = compile_graphics(
            "tests/shaders/field_types.slang",
            "vertexMain",
            "fragmentMain",
            &Params::LAYOUT,
        )
        .unwrap_err();
        assert!(
            error.contains("params.index scalar: Rust Uint32, Slang Int32"),
            "{error}"
        );
    }

    #[test]
    fn rejects_column_major_matrix_at_same_size() {
        #[repr(C)]
        #[derive(ShaderLayout)]
        struct Params {
            index: i32,
            transform: [[f32; 2]; 2],
        }

        let error = compile_graphics(
            "tests/shaders/field_types.slang",
            "vertexMain",
            "fragmentMain",
            &Params::LAYOUT,
        )
        .unwrap_err();
        assert!(
            error.contains("params.transform storage: Rust RowMajor, Slang ColumnMajor"),
            "{error}"
        );
    }

    #[test]
    fn rejects_swapped_entry_points() {
        let error = compile_graphics(
            "shaders/triangle.slang",
            "fragmentMain",
            "vertexMain",
            &Draw::LAYOUT,
        )
        .unwrap_err();
        assert!(
            error.contains("fragmentMain") && error.contains("Vertex"),
            "{error}"
        );
    }

    #[test]
    fn reports_slang_diagnostics() {
        let error = compile_graphics(
            "tests/shaders/invalid.slang",
            "vertexMain",
            "fragmentMain",
            &Draw::LAYOUT,
        )
        .unwrap_err();
        assert!(
            error.contains("invalid.slang") && error.contains("undefinedColor"),
            "{error}"
        );
    }
}
