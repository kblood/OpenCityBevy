pub mod render_resource {
    pub use derive::{AsBindGroup, ShaderType};
    pub use real::mesh::{MissingVertexAttributeError, VertexBufferLayout};
    pub use wgpu_types::{Extent3d, Face, PrimitiveState, TextureDimension, TextureFormat, TextureUsages, VertexFormat};

    #[derive(Default)]
    pub struct VertexState {
        pub buffers: Vec<VertexBufferLayout>,
    }
    #[derive(Default)]
    pub struct RenderPipelineDescriptor {
        pub vertex: VertexState,
        pub primitive: PrimitiveState,
    }
    #[derive(Debug)]
    pub enum SpecializedMeshPipelineError {
        MissingVertexAttribute(MissingVertexAttributeError),
    }
    impl From<MissingVertexAttributeError> for SpecializedMeshPipelineError {
        fn from(e: MissingVertexAttributeError) -> Self {
            Self::MissingVertexAttribute(e)
        }
    }
}
