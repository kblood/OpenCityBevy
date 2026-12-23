//! Names of Bevy's renderer that the game mentions. There is no render world here: what stands under them does nothing.
use bevy_app::{App, AppLabel, Plugin};
use bevy_ecs::schedule::{ScheduleLabel, SystemSet};
use real::{app as bevy_app, asset as bevy_asset, ecs as bevy_ecs};

/// Fits where the real one is set or switched off; opens no graphics card.
#[derive(Default)]
pub struct RenderPlugin {
    pub render_creation: settings::RenderCreation,
}
impl Plugin for RenderPlugin {
    fn build(&self, _app: &mut App) {
        #[cfg(feature = "measure")]
        crate::measure::build(_app);
    }
}
#[derive(AppLabel, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct RenderApp;
#[derive(ScheduleLabel, Clone, Debug, Hash, PartialEq, Eq)]
pub struct Render;
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub enum RenderSystems {
    ExtractCommands,
    PrepareAssets,
    PrepareBindGroups,
    Render,
    Cleanup,
}
#[derive(ScheduleLabel, Clone, Debug, Hash, PartialEq, Eq)]
pub struct ExtractSchedule;
pub type Extract<'w, 's, P> = bevy_ecs::system::StaticSystemParam<'w, 's, P>;

pub mod diagnostic {
    #[derive(Default)]
    pub struct RenderDiagnosticsPlugin;
    impl super::Plugin for RenderDiagnosticsPlugin {
        fn build(&self, _: &mut super::App) {}
    }
}

pub mod render_asset {
    use super::bevy_ecs::{self, resource::Resource};
    use real::{asset::Handle, image::Image};

    #[derive(Resource)]
    pub struct RenderAssets<A: Send + Sync + 'static>(core::marker::PhantomData<A>);
    impl<A: Send + Sync + 'static> RenderAssets<A> {
        pub fn get(&self, _: &Handle<Image>) -> Option<&A> {
            None
        }
    }
}

pub mod texture {
    use super::render_resource::{Sampler, TextureView};
    pub struct GpuImage {
        pub texture_view: TextureView,
        pub sampler: Sampler,
    }
}

pub mod settings {
    #[derive(Default)]
    pub struct WgpuSettings {
        pub backends: Option<()>,
    }
    pub enum RenderCreation {
        Automatic(Box<WgpuSettings>),
    }
    impl Default for RenderCreation {
        fn default() -> Self {
            Self::Automatic(Box::default())
        }
    }
}

/// Never put into the world, so systems that ask for them with `Option` find nothing.
pub mod renderer {
    use super::{bevy_ecs, render_resource::PollType};
    use bevy_ecs::resource::Resource;

    #[derive(Resource)]
    pub struct RenderQueue;
    #[derive(Resource)]
    pub struct RenderDevice;
    impl RenderDevice {
        pub fn poll(&self, _: PollType) -> Result<(), ()> {
            Ok(())
        }
    }
    #[derive(Default)]
    pub struct AdapterInfo {
        pub name: String,
        pub driver: String,
        pub driver_info: String,
        pub backend: &'static str,
        pub device_type: &'static str,
    }
    #[derive(Resource)]
    pub struct RenderAdapterInfo(pub AdapterInfo);
    impl core::ops::Deref for RenderAdapterInfo {
        type Target = AdapterInfo;
        fn deref(&self) -> &AdapterInfo {
            &self.0
        }
    }
}

pub mod view {
    use super::bevy_ecs;
    use bevy_ecs::component::Component;

    #[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Msaa {
        Off,
        #[default]
        Sample4,
    }

    /// Nobody takes these pictures yet; a back end that can read its picture back sends [`screenshot::ScreenshotCaptured`].
    pub mod screenshot {
        use super::super::{bevy_asset, bevy_ecs};
        use bevy_asset::Handle;
        use bevy_ecs::{component::Component, entity::Entity, event::EntityEvent, observer::On};
        use real::image::Image;
        use std::path::Path;

        #[derive(Component, Clone, Debug)]
        pub struct Screenshot(pub Option<Handle<Image>>);
        impl Screenshot {
            pub fn image(image: Handle<Image>) -> Self {
                Self(Some(image))
            }
            pub fn primary_window() -> Self {
                Self(None)
            }
        }
        #[derive(EntityEvent, Clone, Debug)]
        pub struct ScreenshotCaptured {
            pub entity: Entity,
            pub image: Image,
        }
        pub fn save_to_disk(_: impl AsRef<Path>) -> impl FnMut(On<ScreenshotCaptured>) {
            |_: On<ScreenshotCaptured>| {}
        }
    }
}

pub mod render_resource {
    pub struct PollType;
    impl PollType {
        pub fn wait_indefinitely() -> Self {
            Self
        }
    }
    pub use derive::{AsBindGroup, ShaderType};
    pub use real::mesh::{MissingVertexAttributeError, VertexBufferLayout};
    pub use wgpu_types::{
        BindGroupLayoutEntry, BindingType, BufferBindingType, Extent3d, Face, PrimitiveState, SamplerBindingType, ShaderStages,
        TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureViewDimension, VertexFormat,
    };

    use super::{
        bevy_ecs::{
            self,
            resource::Resource,
            system::{SystemParam, SystemParamItem},
        },
        renderer::{RenderDevice, RenderQueue},
    };
    use crate::shader::Shader;
    use core::num::NonZeroU64;
    use real::asset::Handle;
    use std::borrow::Cow;

    #[derive(Clone)]
    pub struct Buffer;
    #[derive(Clone)]
    pub struct Sampler;
    #[derive(Clone)]
    pub struct TextureView;
    pub struct BindGroupLayout;
    pub enum UnpreparedBindingResource {
        Buffer(Buffer),
        TextureView(TextureViewDimension, TextureView),
        Sampler(SamplerBindingType, Sampler),
    }
    pub struct BindGroupBuilder {
        pub binding_resources: Vec<(u32, UnpreparedBindingResource)>,
    }
    pub enum AsBindGroupError {
        RetryNextUpdate,
    }
    /// Only for materials that write it out themselves: the derive makes nothing, and nobody asks for it.
    pub trait AsBindGroup {
        type Data;
        type Param: SystemParam + 'static;
        fn label() -> &'static str;
        fn bind_group_data(&self) -> Self::Data;
        fn build_bind_group(
            &self,
            _: &BindGroupLayout,
            _: &RenderDevice,
            _: &mut SystemParamItem<'_, '_, Self::Param>,
            _: bool,
            _: &mut BindGroupBuilder,
        ) -> Result<(), AsBindGroupError>;
        fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry>;
    }
    pub trait ShaderType {
        fn min_size() -> NonZeroU64 {
            NonZeroU64::MIN
        }
    }
    impl<T> ShaderType for T {}

    /// Keeps the numbers and sends them nowhere.
    pub struct UniformBuffer<T>(T);
    impl<T> From<T> for UniformBuffer<T> {
        fn from(v: T) -> Self {
            Self(v)
        }
    }
    impl<T> UniformBuffer<T> {
        pub fn set(&mut self, v: T) {
            self.0 = v;
        }
        pub fn write_buffer(&mut self, _: &RenderDevice, _: &RenderQueue) {}
        pub fn buffer(&self) -> Option<&Buffer> {
            None
        }
    }

    pub struct CachedPipeline {
        pub descriptor: PipelineDescriptor,
    }
    /// Never in the world.
    #[derive(Resource)]
    pub struct PipelineCache;
    impl PipelineCache {
        pub fn pipelines(&self) -> impl Iterator<Item = &CachedPipeline> {
            core::iter::empty()
        }
        pub fn waiting_pipelines(&self) -> impl Iterator<Item = usize> {
            core::iter::empty()
        }
    }
    pub enum PipelineDescriptor {
        RenderPipelineDescriptor(Box<RenderPipelineDescriptor>),
        ComputePipelineDescriptor(Box<ComputePipelineDescriptor>),
        MeshPipelineDescriptor(Box<MeshPipelineDescriptor>),
    }
    pub struct ComputePipelineDescriptor {
        pub label: Option<Cow<'static, str>>,
        pub shader: Handle<Shader>,
    }
    pub struct MeshPipelineDescriptor {
        pub label: Option<Cow<'static, str>>,
        pub mesh: FragmentState,
        pub fragment: Option<FragmentState>,
    }
    #[derive(Default)]
    pub struct FragmentState {
        pub shader: Handle<Shader>,
    }

    #[derive(Default)]
    pub struct VertexState {
        pub shader: Handle<Shader>,
        pub buffers: Vec<VertexBufferLayout>,
    }
    #[derive(Default)]
    pub struct RenderPipelineDescriptor {
        pub label: Option<Cow<'static, str>>,
        pub fragment: Option<FragmentState>,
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
