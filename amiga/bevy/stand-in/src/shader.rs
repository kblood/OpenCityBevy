/// Which shader a material would use. A back end without shaders may choose its fixed way of drawing by this name.
#[derive(Clone, Debug, Default)]
pub enum ShaderRef {
    #[default]
    Default,
    Path(&'static str),
}
impl From<&'static str> for ShaderRef {
    fn from(path: &'static str) -> ShaderRef {
        ShaderRef::Path(path)
    }
}
