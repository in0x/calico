use crate::shader::layout::{DeviceAddress, ShaderLayout};

#[repr(C)]
#[derive(ShaderLayout)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(ShaderLayout)]
pub struct Draw {
    pub vertices: DeviceAddress<Vertex>,
    pub transform: [[f32; 4]; 4],
}
