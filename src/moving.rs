//! Shapes that are made anew for every picture, people, animals and foam, on their way to the graphics card.
//!
//! Bevy gives such a shape a new place in the card's memory each time and writes it there column by column: all places of the corners, then
//! all normals, and so on, four to twelve bytes at a time with gaps between. On Windows that memory is on the card itself, where every
//! small write is one of its own on the way there: 4 ms a megabyte on a PC where the same megabyte in one go takes 0.9 (docs/COSTS.md,
//! "Windows"). Here a shape keeps its place, with some room to grow, and is put together in ordinary memory and sent in one go.

use bevy::{
    asset::AssetId,
    camera::primitives::MeshAabb,
    mesh::{Indices, MeshVertexAttributeId, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        mesh::{
            RenderMesh,
            allocator::{MeshAllocator, allocate_and_free_meshes},
        },
        render_asset::{ExtractedAssets, RenderAssets},
        renderer::RenderQueue,
    },
};

pub struct MovingPlugin;

impl MovingPlugin {
    /// What `--moving-shapes` asks for: `bevy` leaves them to Bevy, to compare the two.
    pub fn asked(how: Option<&str>) -> Option<Self> {
        (how != Some("bevy")).then_some(Self)
    }
}

impl Plugin for MovingPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Moving>()
                .add_systems(Render, send.in_set(RenderSystems::PrepareAssets).before(allocate_and_free_meshes));
        }
    }
}

/// The bytes of an index.
const INDEX: usize = size_of::<u32>();
type Kinds = Vec<(MeshVertexAttributeId, VertexFormat)>;

/// Where a shape lies: it has room for so many corners and indices.
struct Place {
    kinds: Kinds,
    corners: usize,
    indices: usize,
    /// So many of the indices are not zero; what lies behind them draws nothing.
    used: usize,
}

#[derive(Resource, Default)]
struct Moving {
    places: HashMap<AssetId<Mesh>, Place>,
    /// Those that changed for the picture before.
    before: HashSet<AssetId<Mesh>>,
    corners: Vec<u8>,
    indices: Vec<u8>,
}

fn send(
    mut extracted: ResMut<ExtractedAssets<RenderMesh>>,
    allocator: Option<Res<MeshAllocator>>,
    drawn: Option<ResMut<RenderAssets<RenderMesh>>>,
    queue: Option<Res<RenderQueue>>,
    mut moving: ResMut<Moving>,
) {
    let (Some(allocator), Some(mut drawn), Some(queue)) = (allocator, drawn, queue) else { return };
    moving.take(&mut extracted, |id, mesh, place, corners, indices| {
        let (Some(to), Some(list), Some(drawn)) = (allocator.mesh_vertex_slice(id), allocator.mesh_index_slice(id), drawn.get_mut(*id))
        else {
            return false;
        };
        if to.range.len() < place.corners || list.range.len() < place.indices {
            return false;
        }
        // What is seen through is drawn in the order of these.
        drawn.aabb_center = mesh.get_aabb().map_or(Vec3::ZERO, |b| b.center.into());
        queue.write_buffer(to.buffer, u64::from(to.range.start) * mesh.get_vertex_size(), corners);
        queue.write_buffer(list.buffer, u64::from(list.range.start) * INDEX as u64, indices);
        true
    });
}

impl Moving {
    /// Takes the shapes out that go to a place they have already: `send` gets their corners and indices as the card wants them, and says
    /// whether they could go there. Bevy sees nothing of those. Others that change picture after picture get some room to grow first.
    fn take(
        &mut self,
        extracted: &mut ExtractedAssets<RenderMesh>,
        mut send: impl FnMut(&AssetId<Mesh>, &Mesh, &Place, &[u8], &[u8]) -> bool,
    ) {
        let ExtractedAssets { extracted, removed, modified, added } = extracted;
        self.places.retain(|id, _| !removed.contains(id));
        let before = std::mem::replace(&mut self.before, modified.clone());
        extracted.retain_mut(|(id, mesh)| {
            let Some(kinds) = kinds(mesh) else {
                self.places.remove(id);
                return true;
            };
            if let Some(place) = self.places.get_mut(id)
                && place.kinds == kinds
                && place.corners >= mesh.count_vertices()
                && let Some(list) = mesh.get_index_buffer_bytes()
                && place.indices >= list.len() / INDEX
            {
                in_rows(mesh, &mut self.corners);
                self.indices.clear();
                self.indices.extend_from_slice(list);
                // The end of the list before is still there.
                self.indices.resize(list.len().max(place.used * INDEX), 0);
                if send(id, mesh, place, &self.corners, &self.indices) {
                    place.used = list.len() / INDEX;
                    modified.remove(id);
                    added.remove(id);
                    return false;
                }
            }
            self.places.remove(id);
            if before.contains(id)
                && let Some(place) = widen(mesh, kinds)
            {
                self.places.insert(*id, place);
            }
            true
        });
    }
}

/// How the corners of a shape are laid out, if it is one of ours: triangles from a list, in formats that `widen` knows.
fn kinds(mesh: &Mesh) -> Option<Kinds> {
    use VertexFormat::*;
    let ours = mesh.primitive_topology() == PrimitiveTopology::TriangleList && matches!(mesh.indices(), Some(Indices::U32(_)));
    let kinds: Kinds = mesh.attributes().map(|(a, _)| (a.id, a.format)).collect();
    (ours && kinds.iter().all(|(_, f)| matches!(f, Float32x3 | Float32x2 | Snorm8x4 | Unorm8x4))).then_some(kinds)
}

/// Room for a quarter more, and what lies in it draws nothing: every index there is the same corner, and nobody asks for the corners.
fn widen(mesh: &mut Mesh, kinds: Kinds) -> Option<Place> {
    fn more<T: Copy>(values: &mut Vec<T>, to: usize) {
        if let Some(first) = values.first().copied() {
            values.resize(to, first);
        }
    }
    if mesh.count_vertices() == 0 {
        return None;
    }
    let corners = mesh.count_vertices() * 5 / 4 + 64;
    for (_, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(v) => more(v, corners),
            VertexAttributeValues::Float32x2(v) => more(v, corners),
            VertexAttributeValues::Snorm8x4(v) => more(v, corners),
            VertexAttributeValues::Unorm8x4(v) => more(v, corners),
            _ => return None,
        }
    }
    let Some(Indices::U32(list)) = mesh.indices_mut() else { return None };
    let used = list.len();
    let indices = (used * 5 / 4 + 96).next_multiple_of(3);
    list.resize(indices, 0);
    Some(Place { kinds, corners, indices, used })
}

/// The corners as the card wants them, one after the other with all they have.
fn in_rows(mesh: &Mesh, to: &mut Vec<u8>) {
    fn column<const N: usize>(to: &mut [u8], row: usize, from: &[u8]) {
        for (to, from) in to.chunks_mut(row).zip(from.as_chunks::<N>().0) {
            to[..N].copy_from_slice(from);
        }
    }
    let row = mesh.get_vertex_size() as usize;
    to.clear();
    to.resize(row * mesh.count_vertices(), 0);
    let mut left = 0;
    for (kind, values) in mesh.attributes() {
        let from = values.get_bytes();
        let size = kind.format.size() as usize;
        match (to.get_mut(left..), size) {
            (Some(to), 4) => column::<4>(to, row, from),
            (Some(to), 8) => column::<8>(to, row, from),
            (Some(to), 12) => column::<12>(to, row, from),
            _ => {}
        }
        left += size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{COLOUR_CODE, NORMAL_LAYER};
    use bevy::asset::{RenderAssetUsages, uuid::Uuid};

    /// So many triangles, each with corners of its own.
    fn shape(triangles: u32) -> Mesh {
        let corners = || 0..triangles * 3;
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners().map(|i| [i as f32, 1.0, 2.0]).collect::<Vec<_>>())
            .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(corners().map(|i| [i as i8, 1, 2, 3]).collect()))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners().map(|i| [0.5, i as f32]).collect::<Vec<_>>())
            .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(corners().map(|i| [9, 8, 7, i as u8]).collect()))
            .with_inserted_indices(Indices::U32(corners().collect()))
    }

    fn list(mesh: &Mesh) -> &[u32] {
        match mesh.indices() {
            Some(Indices::U32(list)) => list,
            _ => &[],
        }
    }

    /// One picture in which the shape is as given; what was sent past Bevy, and what was left to it.
    fn picture(moving: &mut Moving, mesh: Mesh, place: bool) -> (Option<(Vec<u8>, Vec<u32>)>, Option<Mesh>) {
        let id = AssetId::Uuid { uuid: Uuid::from_u128(1) };
        let mut all = ExtractedAssets::<RenderMesh>::default();
        all.extracted.push((id, mesh));
        all.modified.insert(id);
        all.added.insert(id);
        let mut sent = None;
        moving.take(&mut all, |_, _, _, corners, indices| {
            sent = Some((corners.to_vec(), indices.as_chunks().0.iter().map(|i| u32::from_ne_bytes(*i)).collect()));
            place
        });
        let left = all.extracted.pop().map(|(_, mesh)| mesh);
        // Whatever Bevy still knows of would lose its place.
        assert_eq!((left.is_some(), left.is_some()), (all.modified.contains(&id), all.added.contains(&id)));
        (sent, left)
    }

    #[test]
    fn a_row_is_what_bevy_makes_of_it() {
        let mut rows = vec![7; 3];
        in_rows(&shape(5), &mut rows);
        assert_eq!(rows, shape(5).create_packed_vertex_buffer_data());
        assert_eq!(rows.len(), 15 * 28);
    }

    #[test]
    fn a_shape_that_goes_on_changing_keeps_its_place() {
        let mut moving = Moving::default();
        // Once may be the only time: it stays as it is.
        let (sent, left) = picture(&mut moving, shape(40), true);
        assert!(sent.is_none() && left.is_some_and(|m| m.count_vertices() == 120));
        // Then it gets room, and draws no more than before.
        let (sent, left) = picture(&mut moving, shape(40), true);
        let wide = left.expect("Bevy makes the place");
        assert!(sent.is_none() && wide.count_vertices() == 214 && list(&wide).len() == 246);
        assert_eq!(list(&wide)[..120], list(&shape(40))[..]);
        assert!(list(&wide)[120..].iter().all(|i| *i == 0));
        assert_eq!(wide.create_packed_vertex_buffer_data()[..120 * 28], shape(40).create_packed_vertex_buffer_data());
        // From now on it goes past Bevy: what is longer, and what is shorter with nothing left of the longer one.
        for (triangles, told) in [(60, 180), (10, 180), (12, 36)] {
            let (sent, left) = picture(&mut moving, shape(triangles), true);
            let (corners, indices) = sent.expect("it has a place");
            assert!(left.is_none());
            assert_eq!(corners, shape(triangles).create_packed_vertex_buffer_data());
            assert_eq!((indices.len(), &indices[..triangles as usize * 3]), (told, list(&shape(triangles))));
            assert!(indices[triangles as usize * 3..].iter().all(|i| *i == 0));
        }
        // Too large: Bevy makes a larger place, and there it goes on.
        let (sent, left) = picture(&mut moving, shape(100), true);
        assert!(sent.is_none() && left.is_some_and(|m| m.count_vertices() == 439));
        assert!(picture(&mut moving, shape(101), true).1.is_none());
        // The place is gone: Bevy makes another.
        assert!(picture(&mut moving, shape(101), false).1.is_some());
    }

    #[test]
    fn other_shapes_are_left_to_bevy() {
        let mut moving = Moving::default();
        for _ in 0..3 {
            let lines = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; 2]);
            let (sent, left) = picture(&mut moving, lines, true);
            assert!(sent.is_none() && left.is_some_and(|m| m.count_vertices() == 2));
        }
        assert!(MovingPlugin::asked(Some("bevy")).is_none() && MovingPlugin::asked(None).is_some());
    }
}
