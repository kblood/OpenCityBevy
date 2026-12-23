use crate::shader::ShaderRef;
use core::marker::PhantomData;
use real::{ecs as bevy_ecs, prelude::*};

#[derive(Component, Clone, Debug)]
pub struct MeshMaterial2d<M: Asset>(pub Handle<M>);

pub trait Material2d: Asset + Clone + Sized {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }
}

/// Makes the material an asset, so that handles to it work; nothing is drawn with it.
pub struct Material2dPlugin<M>(PhantomData<M>);
impl<M> Default for Material2dPlugin<M> {
    fn default() -> Self {
        Self(PhantomData)
    }
}
impl<M: Material2d> Plugin for Material2dPlugin<M> {
    fn build(&self, app: &mut App) {
        app.init_asset::<M>();
    }
}
