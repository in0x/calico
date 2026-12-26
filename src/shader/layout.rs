use shader_slang::reflection::{Shader, TypeLayout};
use shader_slang::{MatrixLayoutMode, ParameterCategory, ScalarType, TypeKind};
use std::fmt::Debug;
use std::marker::PhantomData;

pub use shader_layout_derive::ShaderLayout;

pub trait ShaderLayout: Sized {
    const KIND: Kind;
    const LAYOUT: Layout = Layout {
        size: size_of::<Self>(),
        kind: Self::KIND,
    };
}

pub struct Layout {
    size: usize,
    kind: Kind,
}

pub enum Kind {
    Struct(&'static [Field]),
    Pointer(&'static Layout),
    Scalar(ScalarType),
    Vector(usize),
    Matrix(usize, usize),
}

pub struct Field {
    pub name: &'static str,
    pub offset: usize,
    pub layout: Layout,
}

/// A Vulkan address with the pointee type needed to verify the shader's stride.
#[repr(transparent)]
pub struct DeviceAddress<T>(pub ash::vk::DeviceAddress, pub PhantomData<T>);

impl<T: ShaderLayout> ShaderLayout for DeviceAddress<T> {
    const KIND: Kind = Kind::Pointer(&T::LAYOUT);
}

impl ShaderLayout for u32 {
    const KIND: Kind = Kind::Scalar(ScalarType::Uint32);
}

impl ShaderLayout for i32 {
    const KIND: Kind = Kind::Scalar(ScalarType::Int32);
}

impl ShaderLayout for f32 {
    const KIND: Kind = Kind::Scalar(ScalarType::Float32);
}

impl<const N: usize> ShaderLayout for [f32; N] {
    const KIND: Kind = Kind::Vector(N);
}

// Each inner array holds a contiguous row.
impl<const R: usize, const C: usize> ShaderLayout for [[f32; C]; R] {
    const KIND: Kind = Kind::Matrix(R, C);
}

pub fn check_push_constants(shader: &Shader, expected: &Layout) -> Result<(), String> {
    let mut blocks = shader
        .parameters()
        .filter(|param| param.category() == ParameterCategory::PushConstantBuffer);
    let block = blocks.next().ok_or("Missing Slang push constant block")?;
    if blocks.next().is_some() {
        return Err("Expected one Slang push constant block, found multiple".into());
    }
    let path = block.name().unwrap_or("push constants");
    let buffer = block.type_layout();
    check(path, "binding", TypeKind::ConstantBuffer, buffer.kind())?;
    expected.verify(path, buffer.element_type_layout())
}

fn check<T: Debug + PartialEq>(
    path: &str,
    property: &str,
    rust: T,
    slang: T,
) -> Result<(), String> {
    if rust != slang {
        return Err(format!("{path} {property}: Rust {rust:?}, Slang {slang:?}"));
    }
    Ok(())
}

impl Layout {
    fn verify(&self, path: &str, layout: &TypeLayout) -> Result<(), String> {
        use ParameterCategory::Uniform;

        let ty = layout
            .ty()
            .ok_or_else(|| format!("{path} has no Slang type"))?;
        match self.kind {
            Kind::Struct(fields) => {
                check(path, "type", TypeKind::Struct, layout.kind())?;
                for field in fields {
                    let path = format!("{path}.{}", field.name);
                    let member = layout
                        .fields()
                        .find(|member| member.name() == Some(field.name))
                        .ok_or_else(|| format!("{path} present in Rust, missing in Slang"))?;
                    check(&path, "offset", field.offset, member.offset(Uniform))?;
                    field.layout.verify(&path, member.type_layout())?;
                }
                check(path, "field count", fields.len(), layout.fields().len())?;
                check(path, "stride", self.size, layout.stride(Uniform))?;
            }
            Kind::Pointer(pointee) => {
                check(path, "type", TypeKind::Pointer, layout.kind())?;
                pointee.verify(path, layout.element_type_layout())?;
            }
            Kind::Scalar(scalar) => {
                check(path, "type", TypeKind::Scalar, layout.kind())?;
                check(path, "scalar", scalar, ty.scalar_type())?;
            }
            Kind::Vector(n) => {
                check(path, "type", TypeKind::Vector, layout.kind())?;
                check(path, "scalar", ScalarType::Float32, ty.scalar_type())?;
                check(path, "components", n, ty.element_count())?;
            }
            Kind::Matrix(rows, columns) => {
                check(path, "type", TypeKind::Matrix, layout.kind())?;
                check(path, "scalar", ScalarType::Float32, ty.scalar_type())?;
                check(path, "rows", rows, ty.row_count() as usize)?;
                check(path, "columns", columns, ty.column_count() as usize)?;
                check(
                    path,
                    "storage",
                    MatrixLayoutMode::RowMajor,
                    layout.matrix_layout_mode(),
                )?;
            }
        }
        check(path, "size", self.size, layout.size(Uniform))
    }
}
