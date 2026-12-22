//! The batch as a mesh for Bevy, in the vertex format of the game's one material. `src/join/beasts.rs` of the game puts that
//! material on everything that has [`BeastMesh`], so a crate needs no line of its own for it.

use crate::batch::Batch;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_city::collide::Obb;

// The numbers of `src/look.rs`.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
const TAG: u32 = 0x1000_0000 | 0xffffff;

/// The bodies of big animals among the solids of the game, so that cars and people bump into them. The game's join carries them over.
///
/// ```ignore
/// backs.set("farm", herd.backs(&models, view.eye)); // each frame; an empty list takes them all away again
/// ```
#[derive(Resource, Clone, Debug, Default)]
pub struct Backs(Vec<(&'static str, u32, Obb)>);
impl Backs {
    /// All bodies of one crate, with a number that stays the same for the same animal. At most about twenty: only the big ones, and
    /// only those near the player.
    pub fn set(&mut self, name: &'static str, all: impl IntoIterator<Item = (u32, Obb)>) {
        self.0.retain(|b| b.0 != name);
        self.0.extend(all.into_iter().map(|(i, o)| (name, i, o)));
    }
    pub fn all(&self) -> &[(&'static str, u32, Obb)] {
        &self.0
    }
}

/// On every entity that shows a [`Batch`].
#[derive(Component, Clone, Copy, Debug)]
pub struct BeastMesh;

/// Makes the entity for one batch; call it once in `Startup` and keep the handle for [`fill`]. Add your own marker to the entity if
/// you need to find it.
pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>) -> (Entity, Handle<Mesh>) {
    let mesh = meshes.add(mesh_of(&mut Batch::new(0)));
    let parts = (BeastMesh, Mesh3d(mesh.clone()), MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible);
    (commands.spawn(parts).id(), mesh)
}

/// Shows what is in the batch and empties it for the next frame. While nothing is drawn it costs nothing.
pub fn fill(meshes: &mut Assets<Mesh>, mesh: &Handle<Mesh>, batch: &mut Batch) {
    if batch.is_empty() && !batch.shown {
        batch.clear();
        return;
    }
    batch.shown = !batch.is_empty();
    _ = meshes.insert(mesh, mesh_of(batch));
    batch.clear();
}

fn mesh_of(b: &mut Batch) -> Mesh {
    if b.is_empty() {
        // The renderer wants something: one triangle without a size.
        b.positions = vec![[0.0, -100.0, 0.0]; 3];
        (b.normals, b.uvs, b.colours, b.indices) = (vec![[0, 127, 0, 0]; 3], vec![[0.0; 2]; 3], vec![[0; 4]; 3], vec![0, 1, 2]);
    }
    let room = b.positions.len() * 9 / 8;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, std::mem::replace(&mut b.positions, Vec::with_capacity(room)))
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(std::mem::replace(&mut b.normals, Vec::with_capacity(room))))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, std::mem::replace(&mut b.uvs, Vec::with_capacity(room)))
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(std::mem::replace(&mut b.colours, Vec::with_capacity(room))))
        .with_inserted_indices(Indices::U32(std::mem::replace(&mut b.indices, Vec::with_capacity(room * 3 / 2))))
}
