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
    PrepareBindGroups,
    Render,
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
