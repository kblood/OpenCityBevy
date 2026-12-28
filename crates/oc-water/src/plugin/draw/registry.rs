//! Lettering is part of the hull. The extra mesh replaces the shared one at reading distance,
//! with the same tag, material, transform and draw call.

use super::*;
use oc_city::lettering::{Surface, line};

/// A band on each bow and a two-line cartouche on the transom. Each row gives the middle
/// (z on the bow, x on the stern), height, width, depth of the band and where to start
/// looking out from the centreline. Stay clear of rails, rudders and outboards.
#[rustfmt::skip]
fn bands(id: &str) -> Option<([f32; 5], [f32; 5])> {
    Some(match id {
        "cormorant_trawler" => ([2.62, 0.5, 2.88, 0.44, 0.42], [0.0, 0.45, 2.78, 0.42, 5.25]),
        "gannet_jetski" => ([0.69, 0.475, 0.82, 0.158, 0.15], [0.0, 0.34, 0.36, 0.19, 1.22]),
        "harbour_patrol" => ([2.13, 0.63, 2.15, 0.37, 0.21], [0.0, 0.515, 1.97, 0.462, 4.0]),
        "harbour_rib" => ([1.2, 0.437, 1.59, 0.22, 0.45], [0.495, 0.396, 0.47, 0.3, 2.54]),
        "heron_cruiser" => ([2.64, 0.78, 2.64, 0.445, 0.23], [0.0, 0.6, 2.45, 0.6, 4.5]),
        "otter_rowboat" => ([0.956, 0.287, 1.16, 0.175, 0.14], [0.0, 0.306, 0.73, 0.245, 1.95]),
        "reed_airboat" => ([1.29, 0.23, 1.62, 0.19, 0.88], [0.0, 0.205, 1.77, 0.245, 2.49]),
        "skerry_speedboat" => ([1.56, 0.445, 1.72, 0.27, 0.24], [0.679, 0.284, 0.62, 0.292, 2.92]),
        "tern_sloop" => ([2.13, 0.575, 2.26, 0.34, 0.22], [0.51, 0.49, 0.76, 0.39, 4.0]),
        _ => return None,
    })
}

fn colours(paint: u32) -> [u32; 3] {
    // Match the lightness of the hull even where a stripe runs under the name.
    let [_, r, g, b] = paint.to_be_bytes();
    if 3 * u32::from(r) + 6 * u32::from(g) + u32::from(b) > 1430 { [0xece5ce, 0x11253a, 0x814022] } else { [0x14293b, 0xfff8de, 0xffce73] }
}

fn print(shape: &mut Shape, surface: &Surface, size: Vec2, stern: bool, name: &str, paint: u32) {
    let [ground, ink, accent] = colours(paint);
    let mut draw = |[a, b, c]: [Vec3; 3], colour| {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        for p in [a, b, c] {
            let i = shape.point(p, normal, 0, Vec2::ZERO, (colour, mesh::PLAIN));
            shape.index.push(i);
        }
    };
    let half = size * 0.5;
    surface.rect(-half, half, 0.018, |t| draw(t, ground));
    // A little rake to the name. The port below is smaller, upright and in a second ink.
    let offset = if stern { 0.17 * size.y } else { 0.0 };
    let room = Vec2::new(size.x * 0.88, size.y * if stern { 0.48 } else { 0.78 });
    line(name, room, |lo, hi| {
        let by = Vec2::new((lo.y + hi.y) * 0.07, offset);
        surface.rect(lo + by, hi + by, 0.034, |t| draw(t, ink));
    });
    if stern {
        surface.write("PORT WREN", size * Vec2::new(0.73, 0.27), Vec2::Y * (-0.265 * size.y), 0.034, |t| draw(t, accent));
    }
}

fn mark(shape: &mut Shape, id: &str, body: &[[f32; 8]], name: &str, paint: u32) {
    let Some(([z, y, w, h, x], [across, high, wide, tall, back])) = bands(id) else { return };
    for side in [-1.0, 1.0] {
        let size = Vec2::new(w, h);
        let bow = Surface::new(body, Vec3::new(side * x, y, z), Vec3::NEG_Z * side, Vec3::Y, size);
        print(shape, &bow, size, false, name, paint);
    }
    let size = Vec2::new(wide, tall);
    let stern = Surface::new(body, Vec3::new(across, high, -back), Vec3::NEG_X, Vec3::Y, size);
    print(shape, &stern, size, true, name, paint);
}

const CAP: usize = 24;
const READ: f32 = 32.0;
const RELEASE: f32 = 42.0;

#[derive(Default)]
pub(super) struct Budget {
    pub count: usize,
    made: bool,
}

impl Budget {
    pub(super) fn update(
        &mut self,
        shown: &mut Shown,
        distance: f32,
        craft: &Craft,
        paint: u32,
        m: &Model,
        stage: &Stage,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands,
    ) {
        let remove = distance > RELEASE;
        match &shown.inscription {
            None if distance > READ || self.count >= CAP || self.made => return,
            Some((old, colour)) if !remove && (self.made || (*colour == paint && *old == craft.name)) => return,
            _ => {}
        }
        let Some(k) = m.parts.iter().position(|p| p.name == "hull") else { return };
        let replacement = if remove {
            self.count -= 1;
            shown.inscription = None;
            stage.parts[craft.kind][k].clone()
        } else {
            self.made = true;
            self.count += usize::from(shown.inscription.is_none());
            shown.inscription = Some((craft.name.clone(), paint));
            let hull = &m.parts[k];
            let mut shape = mesh::part(hull, craft.kind as u8);
            mark(&mut shape, &m.id, &hull.vertices, &craft.name, paint);
            meshes.add(mesh(&shape, RenderAssetUsages::RENDER_WORLD))
        };
        commands.entity(shown.parts[k]).try_insert(Mesh3d(replacement));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_bows_and_the_stern_of_every_model_take_paint() {
        let yard = Yard::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/boats"));
        assert_eq!(yard.0.len(), berths::BOATS.len());
        for kind in yard.0.iter() {
            let model = &kind.model;
            let hull = model.part("hull").unwrap();
            let mut shape = Shape::default();
            mark(&mut shape, &model.id, &hull.vertices, "WWWWWWWWWWWW", 0x102030);
            let mut faces = [0; 4];
            for ((p, n), c) in shape.at.iter().zip(&shape.normal).zip(&shape.colour) {
                assert!(p.iter().all(|x| x.is_finite()) && p[1] > 0.0);
                assert_eq!(c[3], mesh::PLAIN);
                match (c[0], p[2] > 0.0) {
                    (0xff, true) => {
                        assert!(p[0] * f32::from(n[0]) > 0.0);
                        faces[usize::from(p[0] > 0.0)] += 1;
                    }
                    (0xff, false) => {
                        assert!(n[2] < 0);
                        faces[if c[1] == 0xf8 { 2 } else { 3 }] += 1;
                    }
                    _ => {}
                }
            }
            assert!(faces.iter().all(|&n| n > 100), "{}: {faces:?}", model.id);
            assert!(shape.index.len() < 12000, "{}: {} vertices", model.id, shape.index.len());
        }
    }

    #[test]
    fn one_hull_per_frame_and_the_shared_mesh_returns_out_of_range() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<WaterMaterial>>();
        let yard = Yard::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/boats"));
        let kind = yard.find("otter_rowboat").unwrap();
        let k = yard.0[kind].model.parts.iter().position(|p| p.name == "hull").unwrap();
        let mut boats = Vec::new();
        for _ in 0..=CAP {
            boats.push(world.spawn(Craft::staged(&yard, "otter_rowboat", 0x212121, Vec3::ZERO).unwrap()).id());
        }
        world.insert_resource(yard);
        world.init_resource::<Clock>();
        world.init_resource::<OwnHelm>();
        world.init_resource::<Shine>();
        world.init_resource::<Fleet>();
        world.insert_resource(View { eye: Vec3::ZERO, ..default() });
        world.run_system_once(set_stage).unwrap();
        world.run_system_once(fleet).unwrap();
        let shared = world.resource::<Stage>().parts[kind][k].clone();
        let hull = |world: &World, boat: Entity| world.get::<Mesh3d>(world.resource::<Fleet>().0[&boat].parts[k]).unwrap().0.clone();
        let count = |world: &World| boats.iter().filter(|&&e| hull(world, e) != shared).count();
        for n in 1..=CAP + 1 {
            world.run_system_once(fleet).unwrap();
            assert_eq!(count(&world), n.min(CAP));
        }
        let boat = *boats.iter().find(|&&e| hull(&world, e) != shared).unwrap();
        let before = hull(&world, boat);
        world.resource_mut::<View>().eye = Vec3::Z * (READ + 1.0);
        world.run_system_once(fleet).unwrap();
        assert_eq!(hull(&world, boat), before);
        world.get_mut::<Craft>(boat).unwrap().name = "NEW INK".into();
        world.run_system_once(fleet).unwrap();
        assert_ne!(hull(&world, boat), before);
        world.resource_mut::<View>().eye = Vec3::Z * (RELEASE + 1.0);
        world.run_system_once(fleet).unwrap();
        assert_eq!(count(&world), 0);
    }

    #[test]
    fn pale_paint_gets_dark_ink_and_dark_paint_gets_pale_ink() {
        let [light, dark, _] = colours(0xe4e2da);
        let [navy, cream, _] = colours(0x2f5d7c);
        assert!(light > dark && cream > navy);
        assert_eq!(colours(0x2f5d7c), colours(0xff2f5d7c));
    }
}
