use crate::{
    render::render_resource::{RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use core::marker::PhantomData;
use real::{asset as bevy_asset, ecs as bevy_ecs, mesh::MeshVertexBufferLayoutRef, prelude::*, reflect as bevy_reflect};

/// Never added, so the game's own drawing plugins stay out; a back end brings its own.
#[derive(Default)]
pub struct PbrPlugin;
impl Plugin for PbrPlugin {
    fn build(&self, _: &mut App) {}
}

#[derive(Component, Clone, Debug)]
pub struct MeshMaterial3d<M: Asset>(pub Handle<M>);

#[derive(Asset, TypePath, Clone, Debug)]
pub struct StandardMaterial {
    pub base_color: Color,
    pub perceptual_roughness: f32,
}
impl Default for StandardMaterial {
    fn default() -> Self {
        Self { base_color: Color::WHITE, perceptual_roughness: 0.5 }
    }
}

pub struct MaterialPipeline;
pub struct MaterialPipelineKey<M>(PhantomData<M>);

pub trait Material: Asset + Clone + Sized {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn enable_prepass() -> bool {
        true
    }
    fn enable_shadows() -> bool {
        true
    }
    fn specialize(
        _: &MaterialPipeline,
        _: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        Ok(())
    }
}

/// Makes the material an asset, so that handles to it work; nothing is drawn with it.
pub struct MaterialPlugin<M>(PhantomData<M>);
impl<M> Default for MaterialPlugin<M> {
    fn default() -> Self {
        Self(PhantomData)
    }
}
impl<M: Material> Plugin for MaterialPlugin<M> {
    fn build(&self, app: &mut App) {
        app.init_asset::<M>();
    }
}
