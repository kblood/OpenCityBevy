//! The two derives a shader material asks for. Without shaders they have nothing to make.
use proc_macro::TokenStream;

#[proc_macro_derive(AsBindGroup, attributes(uniform, texture, sampler, storage, data, bind_group_data))]
pub fn as_bind_group(_: TokenStream) -> TokenStream {
    TokenStream::new()
}

#[proc_macro_derive(ShaderType, attributes(align, size, shader))]
pub fn shader_type(_: TokenStream) -> TokenStream {
    TokenStream::new()
}
