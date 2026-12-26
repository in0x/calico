use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DataStruct, DeriveInput, Fields, Ident, parse_macro_input};

#[proc_macro_derive(ShaderLayout)]
pub fn derive_shader_layout(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let repr_c = input.attrs.iter().any(|attr| {
        attr.path().is_ident("repr") && attr.parse_args::<Ident>().is_ok_and(|repr| repr == "C")
    });
    let fields = match &input.data {
        Data::Struct(DataStruct {
            fields: Fields::Named(fields),
            ..
        }) if repr_c => &fields.named,
        _ => {
            return syn::Error::new_spanned(
                name,
                "ShaderLayout requires a #[repr(C)] struct with named fields",
            )
            .into_compile_error()
            .into();
        }
    };

    let fields = fields.iter().map(|field| {
        let ident = field.ident.as_ref().unwrap();
        let ty = &field.ty;
        quote! {
            crate::shader::layout::Field {
                name: stringify!(#ident),
                offset: ::std::mem::offset_of!(Self, #ident),
                layout: <#ty as crate::shader::layout::ShaderLayout>::LAYOUT,
            }
        }
    });
    quote! {
        impl crate::shader::layout::ShaderLayout for #name {
            const KIND: crate::shader::layout::Kind =
                crate::shader::layout::Kind::Struct(&[#(#fields),*]);
        }
    }
    .into()
}
