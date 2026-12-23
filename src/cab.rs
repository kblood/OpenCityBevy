//! The inside of a car for somebody who looks out of it: where their eyes and the wheel are, and what is drawn there and nowhere
//! else. The body itself is seen from outside only, so its inner side, the dashboard, the wheel and the seats are made here from the
//! body's own shape, once for each model, when somebody first looks out of one. Only the player's car has them, and only then.

use crate::{
    car::{Car, Model},
    core::Fleet,
    doors::seat_place,
    game::Game,
    join::shapes,
    look::{Builder, GLOW, INSIDE, Layer, Paint, TAG_TINT, rgb},
    stage::{CarParts, Drawn, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_figures::figure::{Cabin, EYE_IN_A_CAR, LOCK, WHEEL, WHEEL_LEANS, Wheel};
use oc_vehicles::facts::{self, Use};
use std::{collections::HashMap, f32::consts::TAU};

pub mod deck;

/// An open one with a seat, a wheel and instruments of its own.
const TRACTOR: &str = "burdock_tractor";
/// The seats of this one are under its roof plates; the eye is where its two panes are. They lie on a plate that has to be open too.
const SCOUT: (&str, Vec3) = ("army_scout", Vec3::new(0.45, 1.70, 0.55));
/// Nobody looks out of these but through a slit.
const SHUT: &str = "army_tracked";
/// No roof.
const OPEN: &str = "marlow_cabrio";
/// These have seats in their own shape.
const SEATED: [&str; 2] = ["city_bus", OPEN];
/// These have a wheel in their own shape, `make-vehicles.mjs` has it too: the driver's eye, and that wheel, in the frame of the model.
static WHEELED: [(&str, Vec3, Wheel); 3] = [
    (TRACTOR, Vec3::new(0.24, 1.85, -0.40), Wheel { middle: Vec3::new(0.235, 1.415, 0.015), rim: 0.185, leans: 0.785, hold: 1.9 }),
    ("city_bus", Vec3::new(0.70, 1.70, 4.96), Wheel { middle: Vec3::new(0.71, 1.145, 5.285), rim: 0.22, leans: 1.03, hold: 1.6 }),
    (OPEN, Vec3::new(0.36, 1.19, -0.22), Wheel { middle: Vec3::new(0.36, 0.77, 0.155), rim: 0.155, leans: 0.585, hold: 1.15 }),
];

fn wheeled(model: &Model) -> Option<&'static (&'static str, Vec3, Wheel)> {
    WHEELED.iter().find(|w| w.0 == model.id)
}

/// Hips, in the frame of the model.
fn hips(model: &Model, seat: u8) -> Option<Vec3> {
    let own = model.seats.get(usize::from(seat)).map(|s| Vec3::from(*s));
    own.or_else(|| facts::find(&model.id)?.seats.get(usize::from(seat)).copied())
}

/// The lower edge of the windows. The army's cars have none in the facts: their glass is as hard as the rest.
fn belt(model: &Model) -> Option<f32> {
    let facts = facts::of(&model.id);
    (facts.used_for != Use::Army).then_some(facts.belt)
}

/// The eye of whoever sits there, in the frame of the model: over the lower edge of the windows and under the roof.
pub fn eye(model: &Model, seat: u8) -> Option<Vec3> {
    if model.id == SHUT || model.bike.is_some() {
        return None;
    }
    if let Some((_, eye, _)) = wheeled(model).filter(|_| seat == 0) {
        return Some(*eye);
    }
    if model.id == SCOUT.0 {
        let aside = if seat.is_multiple_of(2) { 1.0 } else { -1.0 };
        return Some(SCOUT.1 * Vec3::new(aside, 1.0, 1.0));
    }
    let hips = hips(model, seat)?;
    let least = belt(model).map_or(0.0, |b| b + 0.18);
    let y = (hips.y + EYE_IN_A_CAR.y).clamp(least, least.max(model.size[1] - 0.2));
    Some(Vec3::new(hips.x, y, hips.z + EYE_IN_A_CAR.z))
}

/// The middle of the wheel from the driver's eye.
pub fn wheel(model: &Model) -> Vec3 {
    wheeled(model).map_or(WHEEL, |(_, eye, wheel)| wheel.middle - eye)
}

/// The room round a seat, for those who sit there: what is over their shoulders and under their feet, and the car's own wheel.
pub fn cabin(model: &Model, seat: u8) -> Cabin {
    /// Half of a head to both sides, and what is lower than somebody's chin is no roof.
    const HEAD: f32 = 0.12;
    const CHIN: f32 = 0.55;
    let hips = seat_place(model, seat) + Vec3::Z * (model.z[0] + model.z[1]) / 2.0;
    let behind = Cabin::AHEAD - Cabin::STEP * (Cabin::ROWS - 1) as f32;
    let mut roof = [Cabin::SKY; Cabin::ROWS];
    let mut belly = f32::MAX;
    for t in model.vertices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]) - hips);
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        belly = belly.min(low.y);
        if high.y < CHIN || low.x > HEAD || high.x < -HEAD || low.z > Cabin::AHEAD || high.z < behind {
            continue;
        }
        let normal = (b - a).cross(c - a);
        if normal.y.abs() < 1e-7 {
            continue;
        }
        for (i, over) in roof.iter_mut().enumerate() {
            let z = Cabin::AHEAD - Cabin::STEP * i as f32;
            for x in [-HEAD, 0.0, HEAD] {
                // On the inner side of all three edges, seen from above.
                let within = |s: Vec3, t: Vec3| ((t.z - s.z) * (x - s.x) - (t.x - s.x) * (z - s.z)) * normal.y.signum() >= -1e-6;
                if within(a, b) && within(b, c) && within(c, a) {
                    let y = a.y - (normal.x * (x - a.x) + normal.z * (z - a.z)) / normal.y;
                    if y > CHIN {
                        *over = over.min(y);
                    }
                }
            }
        }
    }
    let wheel = wheeled(model).filter(|_| seat == 0).map(|w| Wheel { middle: w.2.middle - hips, ..w.2 });
    // Behind the front seats there is less room to lie back.
    Cabin { roof, floor: belly, wheel, back: if seat < 2 { 0.61 } else { 0.36 } }
}

/// How far the wheel is turned to the left, radians.
pub fn turned(car: &Car, model: &Model) -> f32 {
    (car.steer / model.tuning.max_steer.max(0.01)).clamp(-1.0, 1.0) * LOCK
}

/// Where no rain falls round the eye of somebody in a car: x, z, x, z. The panes are about that far away.
pub fn dry(game: &Game) -> Option<Vec4> {
    let id = &game.models[game.vehicles[game.driving?].model].id;
    let eye = game.eye.own.filter(|o| o.seat.is_some() && id != TRACTOR && id != OPEN).map(|_| game.eye.place)?;
    Some(round(eye))
}
fn round(eye: Vec3) -> Vec4 {
    Vec4::new(eye.x - 1.0, eye.z - 1.0, eye.x + 1.0, eye.z + 1.0)
}

/// How far it is to the skin of the body, seen from inside or outside.
fn free(vertices: &[[f32; 8]], from: Vec3, way: Vec3, most: f32) -> f32 {
    let at = |v: &[f32; 8]| Vec3::new(v[0], v[1], v[2]);
    vertices.chunks_exact(3).fold(most, |best, t| {
        let (a, along, up) = (at(&t[0]), at(&t[1]) - at(&t[0]), at(&t[2]) - at(&t[0]));
        let p = way.cross(up);
        let det = along.dot(p);
        if det.abs() < 1e-9 {
            return best;
        }
        let to = from - a;
        let q = to.cross(along);
        let (u, v, far) = (to.dot(p) / det, way.dot(q) / det, up.dot(q) / det);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.02 && far < best { far } else { best }
    })
}

/// Collects the furniture: everything in here is out of the sun.
struct Fit(Builder);
impl Fit {
    fn paint(hex: u32) -> Paint {
        Paint::new(hex, Layer::Plain).code(INSIDE)
    }
    /// From corner to corner.
    fn block(&mut self, a: Vec3, b: Vec3, side: u32, top: u32) {
        self.0.cuboid((a + b) / 2.0, (b - a).abs() / 2.0, Mat3::IDENTITY, 0x3f, Fit::paint(side), Fit::paint(top));
    }
    /// A plate that looks back at the driver.
    fn plate(&mut self, middle: Vec3, half: Vec2, hex: u32) {
        let corner = |x: f32, y: f32| middle + Vec3::new(x * half.x, y * half.y, 0.0);
        self.0.quad([corner(1.0, -1.0), corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)], [Vec2::ZERO; 4], Fit::paint(hex));
    }
    /// A round dial, lit from behind.
    fn dial(&mut self, middle: Vec3, r: f32) {
        const SIDES: usize = 10;
        let at = |i: usize| {
            let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            middle + Vec3::new(s, c, 0.0) * r
        };
        let paint = Paint::new(0xd8d2b8, Layer::Plain).code(GLOW);
        for i in 0..SIDES {
            self.0.triangle([middle, at(i), at(i + 1)], [Vec2::ZERO; 3], paint);
        }
    }
    /// `lift` is the height of the hips. The driver sees no more of their own seat than its back.
    fn seat(&mut self, x: f32, lift: f32, z: f32, own: bool) {
        const CLOTH: u32 = 0x403e42;
        const WORN: u32 = 0x4b484d;
        let at = |dx: f32, y: f32, dz: f32| Vec3::new(x + dx, lift + y, z + dz);
        if !own {
            self.block(at(-0.23, -0.12, -0.12), at(0.23, -0.02, 0.40), CLOTH, WORN);
            self.block(at(-0.11, 0.55, -0.25), at(0.11, 0.70, -0.17), CLOTH, CLOTH);
        }
        self.block(at(-0.22, -0.02, -0.27), at(0.22, if own { 0.44 } else { 0.52 }, -0.15), CLOTH, CLOTH);
    }
}

/// Everything inside a model but the wheel. `skin` is its place in the fleet. `None` where its own shape has it all.
fn inside(model: &Model, skin: usize) -> Option<Fit> {
    let eye = eye(model, 0).filter(|_| model.id != TRACTOR)?;
    let skin_of = |from: Vec3, way: Vec3, most: f32| free(&model.vertices, from, way, most);
    let mut fit = Fit(Builder::default());
    // The skin from inside. The shader leaves its glass open.
    let lining = Paint { colour: rgb(0x34363c), code: INSIDE, layer: Layer::Cars as u8 + skin as u8 };
    for t in model.vertices.chunks_exact(3) {
        if model.id == SCOUT.0 && t[0][4] > 0.8 && t[0][5] > 0.4 {
            continue;
        }
        let corner = |i: usize| Vec3::new(t[i][0], t[i][1], t[i][2]);
        let uv = |i: usize| Vec2::new(t[i][6], t[i][7]);
        fit.0.triangle([corner(2), corner(1), corner(0)], [uv(2), uv(1), uv(0)], lining);
    }

    // The dashboard reaches to the windscreen and from door to door.
    let top = (eye.y - 0.25).min(belt(model).map_or(f32::MAX, |b| b + 0.02));
    let near = eye.z + 0.56;
    let far = [-0.6, -0.3, 0.0, 0.3, 0.6].into_iter().fold(0.6f32, |far, x| {
        let from = Vec3::new(x * model.size[0] / 2.0, top - 0.02, near);
        far.min(skin_of(from, Vec3::Z, 0.62) - 0.04)
    });
    let far = near + far;
    let middle = Vec3::new(0.0, top - 0.06, near + 0.05);
    let wide = skin_of(middle, Vec3::X, 1.4).min(skin_of(middle, Vec3::NEG_X, 1.4));
    let wide = wide.min(skin_of(Vec3::new(0.0, top - 0.02, far - 0.05), Vec3::X, 1.4)) - 0.015;
    if far > near + 0.03 && wide > 0.0 {
        fit.block(Vec3::new(-wide, top - 0.22, near), Vec3::new(wide, top, far), 0x2b2d32, 0x3a3c42);
    }
    // Two clocks under a lid, and the radio.
    fit.block(Vec3::new(eye.x - 0.18, top + 0.045, near - 0.03), Vec3::new(eye.x + 0.18, top + 0.07, near + 0.16), 0x1d1e22, 0x1d1e22);
    fit.plate(Vec3::new(eye.x, top - 0.0225, near - 0.004), Vec2::new(0.15, 0.0675), 0x0c0d10);
    for x in [0.075, -0.075] {
        fit.dial(Vec3::new(eye.x + x, top - 0.01, near - 0.008), 0.05);
    }
    fit.plate(Vec3::new(0.0, top - 0.095, near - 0.005), Vec2::new(0.13, 0.035), 0x37506a);

    if !SEATED.contains(&model.id.as_str()) {
        let lift = eye.y - EYE_IN_A_CAR.y;
        let z = eye.z - EYE_IN_A_CAR.z;
        fit.seat(eye.x, lift, z, true);
        fit.seat(-eye.x, lift, z, false);
        if let Some(back) = hips(model, 2) {
            let wide = (skin_of(Vec3::new(0.0, lift + 0.1, back.z), Vec3::X, 1.4) - 0.03).min(1.1);
            fit.block(Vec3::new(-wide, lift - 0.12, back.z - 0.12), Vec3::new(wide, lift, back.z + 0.36), 0x403e42, 0x4b484d);
            fit.block(Vec3::new(-wide, lift, back.z - 0.27), Vec3::new(wide, lift + 0.46, back.z - 0.14), 0x403e42, 0x403e42);
        }
    }
    // The mirror hangs from the roof, if there is one.
    let roof = skin_of(Vec3::new(0.0, eye.y, eye.z + 0.40), Vec3::Y, 0.9);
    if roof < 0.89 {
        let y = eye.y + (roof - 0.03).min(0.2);
        let z = eye.z + 0.46;
        fit.block(Vec3::new(-0.11, y - 0.06, z), Vec3::new(0.11, y, z + 0.03), 0x17181b, 0x17181b);
        fit.plate(Vec3::new(0.0, y - 0.03, z - 0.004), Vec2::new(0.10, 0.022), 0x8fa3b4);
    }
    Some(fit)
}

/// The wheel round its own middle, z to the windscreen.
fn wheel_mesh() -> (Mesh, Aabb) {
    const SIDES: usize = 14;
    const RIM: (f32, f32, f32) = (0.182, 0.158, 0.012);
    let mut b = Builder::default();
    let uv = [Vec2::ZERO; 4];
    let at = |a: f32, r: f32, z: f32| Vec3::new(a.sin() * r, a.cos() * r, z);
    let (out, hollow, half) = RIM;
    for i in 0..SIDES {
        let [a, c] = [i, i + 1].map(|i| i as f32 / SIDES as f32 * TAU);
        b.quad([at(a, hollow, -half), at(a, out, -half), at(c, out, -half), at(c, hollow, -half)], uv, Fit::paint(0x17181b));
        b.quad([at(a, out, -half), at(a, out, half), at(c, out, half), at(c, out, -half)], uv, Fit::paint(0x101113));
        b.quad([at(c, hollow, -half), at(c, hollow, half), at(a, hollow, half), at(a, hollow, -half)], uv, Fit::paint(0x24262b));
    }
    for a in [0.25 * TAU, -0.25 * TAU, 0.5 * TAU] {
        let across = Vec3::new(a.cos(), -a.sin(), 0.0) * 0.016;
        let (from, to) = (at(a, 0.03, -0.006), at(a, 0.16, -0.006));
        b.quad([from - across, to - across, to + across, from + across], uv, Fit::paint(0x34363c));
    }
    for i in 0..8 {
        let [a, c] = [i, i + 1].map(|i| i as f32 / 8.0 * TAU);
        b.triangle([Vec3::NEG_Z * 0.014, at(a, 0.045, -0.014), at(c, 0.045, -0.014)], [Vec2::ZERO; 3], Fit::paint(0x3c3f46));
    }
    b.finish()
}

#[derive(Component)]
pub(crate) struct Steers;

/// The car that has its inside now, and the pieces of it.
pub(crate) struct Shown {
    car: Entity,
    shell: Entity,
    /// None where the car's own shape has one.
    wheel: Option<Entity>,
}

/// Hangs the inside of the player's car on its body while they look out of it, and takes it away again.
pub(crate) fn show(
    mut commands: Commands,
    (game, fleet, stage): (Res<Game>, Res<Fleet>, Res<Stage>),
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<&CarParts>,
    mut wheels: Query<&mut Transform, With<Steers>>,
    mut made: Local<HashMap<usize, Option<[Drawn; 2]>>>,
    mut shown: Local<Option<Shown>>,
) {
    let looks_out = game.eye.own.is_some_and(|o| o.seat.is_some());
    let vehicle = game.driving.filter(|_| looks_out).map(|i| &game.vehicles[i]);
    let now = vehicle.map(|v| v.entity);
    if let Some(old) = shown.take_if(|s| Some(s.car) != now) {
        for piece in [Some(old.shell), old.wheel].into_iter().flatten() {
            commands.entity(piece).try_despawn();
        }
    }
    let Some(v) = vehicle else { return };
    let model = &fleet.models[v.model];
    let turn = Quat::from_rotation_x(WHEEL_LEANS) * Quat::from_rotation_z(-turned(&v.car, model));
    if let Some(shown) = &*shown {
        if let Some(Ok(mut at)) = shown.wheel.map(|w| wheels.get_mut(w))
            && at.rotation != turn
        {
            at.rotation = turn;
        }
        return;
    }
    let (Ok(parts), Some(eye)) = (cars.get(v.entity), eye(model, 0)) else { return };
    let drawn = made.entry(v.model).or_insert_with(|| {
        let shell = inside(model, v.model)?.0.finish();
        Some([shell, wheel_mesh()].map(|m| shapes::dress(&stage, &mut meshes, m)))
    });
    let Some([shell, wheel_drawn]) = &*drawn else { return };
    let mut piece =
        |drawn: &Drawn, at: Transform| commands.spawn((drawn.clone(), at, MeshTag::new(TAG_TINT | 0xff_ffff), ChildOf(parts.body))).id();
    let shell = piece(shell, Transform::IDENTITY);
    let wheel = wheeled(model).is_none().then(|| piece(wheel_drawn, Transform::from_translation(eye + wheel(model)).with_rotation(turn)));
    if let Some(wheel) = wheel {
        commands.entity(wheel).insert(Steers);
    }
    *shown = Some(Shown { car: v.entity, shell, wheel });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ARMY, CARS, TRANSIT, car_file};
    use oc_city::collide::World;
    use oc_figures::{
        acts::Doing,
        body,
        figure::{Figure, Now, Own, Seat},
        looks::{Cut, Hat, HatShape, Kind, Looks},
        rig::{ARM, HEAD, LEG},
    };
    use std::path::Path;

    fn all() -> impl Iterator<Item = Model> {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        CARS.iter().chain(&ARMY).chain(&TRANSIT).map(move |id| Model::read(&car_file(&assets, id, "json")).unwrap())
    }

    #[test]
    fn the_driver_of_every_car_looks_out_of_its_windows() {
        let mut seen = 0;
        for model in all() {
            let Some(eye) = eye(&model, 0) else {
                assert_eq!(model.id, SHUT);
                continue;
            };
            seen += 1;
            let [wide, high, _] = model.size;
            assert!(eye.x > 0.1 && eye.x < wide / 2.0 - 0.1, "{}: on the left, {eye}", model.id);
            assert!(eye.y > belt(&model).unwrap_or(1.0) + 0.1 && eye.y < high - 0.1, "{}: {eye} of {high}", model.id);
            assert!(eye.z > model.z[0] + 0.5 && eye.z < model.z[1] - 0.5, "{}: {eye}", model.id);
            let wheel = wheel(&model);
            // Room for it before the windscreen, unless it is the car's own.
            if wheeled(&model).is_none() {
                let ahead = free(&model.vertices, eye.with_y(eye.y + wheel.y), Vec3::Z, 9.0);
                assert!(ahead > wheel.z - 0.05, "{}: {ahead} m", model.id);
            }
            assert!(wheel.z > 0.3 && wheel.z < 0.7 && wheel.y < -0.15, "{}: {wheel}", model.id);
        }
        assert_eq!(seen, CARS.len() + ARMY.len() + TRANSIT.len() - 1);
    }

    /// Seen from outside they sit where they look out of, behind the windscreen.
    #[test]
    fn the_driver_of_every_car_sits_behind_its_windscreen() {
        for model in all() {
            let middle = Vec3::Z * (model.z[0] + model.z[1]) / 2.0;
            for seat in 0..2 {
                let (hips, sits) = (hips(&model, seat).unwrap(), crate::doors::seat_place(&model, seat) + middle);
                assert!(sits.distance(hips) < 0.01, "{} seat {seat}: {sits} for {hips}", model.id);
            }
        }
    }

    fn hips_in(model: &Model, seat: u8) -> Vec3 {
        seat_place(model, seat) + Vec3::Z * (model.z[0] + model.z[1]) / 2.0
    }

    /// Small, usual and tall ones, with the highest hair and the widest hats.
    fn folk() -> Vec<Looks> {
        let usual = Looks::new(Kind::Player, 0);
        let hat = |shape| Some(Hat { shape, colour: 0x24_504f, band: 0xf2_efe6 });
        vec![
            Looks { size: 0.88, woman: true, ..usual },
            usual,
            Looks { size: 1.065, hat: None, cut: Cut::Short, ..usual },
            Looks { size: 1.065, hat: None, cut: Cut::Afro, ..usual },
            Looks { size: 1.065, hat: None, cut: Cut::Mohawk, ..usual },
            Looks { size: 1.0, hat: hat(HatShape::Peaked), ..usual },
            Looks { size: 1.065, hat: hat(HatShape::Helmet), ..usual },
            Looks { size: 1.04, hat: hat(HatShape::Sun), ..usual },
        ]
    }

    /// Sits there in the frame of the model until the pose is at rest.
    fn sits(figure: &mut Figure, hips: Vec3, turned: Option<f32>, cabin: &Cabin, own: Option<Own>) -> Seat {
        let flat = World::default();
        let seat = figure.in_cabin(hips, Quat::IDENTITY, turned, cabin, own.as_ref());
        for _ in 0..40 {
            figure.update(&Now {
                at: hips,
                yaw: 0.0,
                velocity: Vec3::ZERO,
                doing: Doing::Move,
                wields: "",
                crouch: false,
                lean: 0.0,
                seat: Some(seat),
                gun: None,
                water: None,
                load: None,
                pulled: None,
                target: None,
                own,
                dt: 1.0 / 60.0,
                solids: &flat,
                cars: &[],
            });
        }
        seat
    }

    fn palm(figure: &Figure, i: usize) -> Vec3 {
        figure.bones[ARM[i] + 2].transform_point3(Vec3::NEG_Y * figure.frame.palm * 0.62)
    }

    /// No head, hair or hat goes through a roof or a windscreen, and no foot through the floor, whoever sits wherever.
    #[test]
    fn everybody_fits_into_every_car() {
        let open: Vec<Model> = all().filter(|m| m.id != SHUT).collect();
        for looks in folk() {
            let head: Vec<Vec3> = {
                let rest = body::frame(&looks).rest[HEAD];
                let of_head = |v: &&oc_figures::sculpt::Vert| usize::from(if v.skin.w < 0.5 { v.skin.a } else { v.skin.b }) == HEAD;
                let near = body::near(&looks).verts;
                near.iter().filter(of_head).map(|v| Vec3::from(v.at) - rest).filter(|v| v.y > 0.1 * looks.size).collect()
            };
            assert!(head.len() > 20);
            for model in &open {
                let seats = model.seats.len().max(facts::of(&model.id).seats.len()).min(4);
                for seat in 0..seats as u8 {
                    let who = format!("{} seat {seat}, size {}, {:?} {:?}", model.id, looks.size, looks.cut, looks.hat.map(|h| h.shape));
                    let (hips, cabin) = (hips_in(model, seat), cabin(model, seat));
                    let mut figure = Figure::new(looks, 0.0);
                    sits(&mut figure, hips, (seat == 0).then_some(0.0), &cabin, None);
                    let bone = figure.bones[HEAD];
                    let joint = Vec3::from(bone.translation);
                    let about: Vec<[f32; 8]> = {
                        let near = |t: &&[[f32; 8]]| {
                            let [a, b, c] = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]) - joint);
                            a.min(b).min(c).max_element() < 0.7 && a.max(b).max(c).min_element() > -0.7
                        };
                        model.vertices.chunks_exact(3).filter(near).flatten().copied().collect()
                    };
                    for v in &head {
                        let to = bone.transform_vector3(*v);
                        let far = to.length();
                        let skin = free(&about, joint, to / far, far);
                        assert!(skin >= far, "{who}: {v} of the head is {} m through the skin", far - skin);
                    }
                    for leg in LEG {
                        let sole = figure.bones[leg + 2].translation.y - figure.frame.ankle;
                        assert!(sole > hips.y + cabin.floor - 0.03, "{who}: a foot at {sole}, the floor at {}", hips.y + cabin.floor);
                    }
                }
            }
        }
    }

    /// With the wheel straight and at both locks. A wheel that the car has in its own shape is held at its rim.
    #[test]
    fn the_hands_of_every_driver_reach_the_wheel() {
        let open: Vec<Model> = all().filter(|m| m.id != SHUT).collect();
        let mut misses = Vec::new();
        for looks in folk().into_iter().take(3) {
            for model in &open {
                let (hips, cabin) = (hips_in(model, 0), cabin(model, 0));
                let mut figure = Figure::new(looks, 0.0);
                for turned in [-LOCK, 0.0, LOCK] {
                    let goals = sits(&mut figure, hips, Some(turned), &cabin, None).hands.unwrap();
                    for (i, goal) in goals.into_iter().enumerate() {
                        let palm = palm(&figure, i);
                        let off = palm.distance(goal);
                        let from_rim = wheeled(model).map_or(0.0, |(_, _, wheel)| palm.distance(wheel.middle) - wheel.rim);
                        if off >= 0.05 || from_rim.abs() >= 0.05 {
                            let who = format!("{}, size {}, turned {turned}, hand {i}", model.id, looks.size);
                            misses.push(format!("{who}: {off:.3} m off, {from_rim:.3} m from the rim"));
                        }
                    }
                }
            }
        }
        assert!(misses.is_empty(), "{} misses:\n{}", misses.len(), misses.join("\n"));
    }

    /// The car's own wheels are where the table says: something of the shape is all round the rim.
    #[test]
    fn the_wheels_of_the_table_are_in_the_shapes() {
        for model in all() {
            let Some((_, eye, wheel)) = wheeled(&model) else { continue };
            let near = |p: Vec3| model.vertices.iter().map(|v| p.distance(Vec3::new(v[0], v[1], v[2]))).fold(f32::MAX, f32::min);
            for turned in [0.0, 0.4, -0.4] {
                for hand in wheel.hands(turned) {
                    assert!(near(hand) < 0.12, "{}: nothing within {} m of {hand}", model.id, near(hand));
                }
            }
            assert!(eye.distance(wheel.middle) < 0.75, "{}", model.id);
        }
    }

    /// The driver sees their hands on the wheel, and in a car with its own wheel these are where they are from outside.
    #[test]
    fn the_player_sits_the_same_from_within() {
        let looks = Looks::new(Kind::Player, 0);
        for model in all().filter(|m| m.id != SHUT) {
            let (hips, cabin, eye) = (hips_in(&model, 0), cabin(&model, 0), eye(&model, 0).unwrap());
            let middle = wheel(&model);
            let mut figure = Figure::new(looks, 0.0);
            sits(&mut figure, hips, Some(0.0), &cabin, None);
            let off = figure.eye().distance(eye);
            // In the scout one bends back to its panes.
            let most = if model.id == SCOUT.0 { 0.4 } else { 0.2 };
            assert!(off < most, "{}: the eye is {off} m from the one seen from outside", model.id);
            let own = Own { eye, look: Quat::IDENTITY, room: 2.0, wheel: Some((middle, 0.0)) };
            let mut figure = Figure::new(looks, 0.0);
            sits(&mut figure, hips, Some(0.0), &cabin, Some(own));
            let rim = wheeled(&model).map_or(oc_figures::figure::RIM, |w| w.2.rim);
            for i in 0..2 {
                // As it is drawn, with the figure's eye in the camera.
                let far = (palm(&figure, i) + eye - figure.eye()).distance(eye + middle);
                assert!((far - rim).abs() < 0.08, "{}: hand {i} is {far} m from the middle of the wheel", model.id);
            }
        }
    }

    #[test]
    fn the_inside_is_the_skin_and_a_little_furniture() {
        for (i, model) in all().enumerate() {
            let Some(fit) = inside(&model, i) else {
                assert!(model.id == SHUT || model.id == TRACTOR, "{}", model.id);
                continue;
            };
            let more = fit.0.triangles() - model.vertices.len() / 3;
            assert!((30..160).contains(&more), "{}: {more} triangles", model.id);
        }
        assert!(wheel_mesh().1.half_extents.x < 0.2);
    }

    #[test]
    fn the_wheel_follows_the_wheels() {
        let model = all().next().unwrap();
        let mut car = Car::new(Vec3::ZERO, 0.0);
        assert_eq!(turned(&car, &model), 0.0);
        car.steer = model.tuning.max_steer;
        assert_eq!(turned(&car, &model), LOCK);
    }
}
