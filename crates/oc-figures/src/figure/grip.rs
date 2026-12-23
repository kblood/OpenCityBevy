//! Hands closed round a rod, as their owner sees them in first person: a rim, a bar, a stick. Four fingers go over it and the thumb
//! lies along it. Everybody else's hands, and those of the player seen from outside, stay the mittens of `body.rs`.

use super::*;
use crate::sculpt::{Ring, Sculpt, Skin, shade};

/// From the middle of what is held to the wrist, for a body of size 1, in the frame of [`turn`]; the right hand has x the other way.
const WRIST: Vec3 = Vec3::new(0.0155, 0.0, -0.084);
/// Hands before the eye look small on the thick arms of these people.
const LARGE: f32 = 1.1;
/// Half of the thickness of what a fist closes round.
pub const ROD: f32 = 0.014;

/// How a fist is turned: y along the rod to where the thumb is, z away from the shoulder. x is then to the back of the left hand and to
/// the palm of the right one.
fn turn(at: Vec3, along: Vec3, shoulder: Vec3) -> Quat {
    let y = along.normalize_or(Vec3::Y);
    let away = at - shoulder;
    let z = (away - y * away.dot(y)).try_normalize().unwrap_or_else(|| y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

fn wrist(at: Vec3, along: Vec3, shoulder: Vec3, side: f32, size: f32) -> Vec3 {
    at + turn(at, along, shoulder) * (WRIST * Vec3::new(side, 1.0, 1.0) * size)
}

/// A finger or whatever else is long and flat: through these places, each with half its width and half its thickness. `across` is
/// the way of its width, `inside` a place on the side that nobody sees.
fn limb(s: &mut Sculpt, side: f32, path: &[(Vec3, f32, f32)], across: Vec3, inside: Vec3, colour: u32) {
    /// Bevelled: the upper face is narrower than the limb.
    const ROUND: [(f32, f32); 6] = [(1.0, 0.0), (0.68, 1.0), (-0.68, 1.0), (-1.0, 0.0), (-0.68, -1.0), (0.68, -1.0)];
    let mirrored = Vec3::new(side, 1.0, 1.0);
    let last = path.len() - 1;
    let mut at = Vec::with_capacity(path.len() * 6);
    for (i, (p, wide, thick)) in path.iter().enumerate() {
        let way = path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0;
        let over = across.cross(way).normalize_or(Vec3::X);
        let over = if over.dot(p - inside) < 0.0 { -over } else { over };
        at.extend(ROUND.map(|(x, y)| (p + across * x * wide + over * y * thick) * mirrored));
    }
    let middle = |i: usize| path[i].0 * mirrored;
    let mut faces: Vec<([usize; 3], u32)> = Vec::new();
    let mut face = |c: &[usize], from: Vec3, by: f32| {
        // Whichever way round looks out.
        let out = (at[c[1]] - at[c[0]]).cross(at[c[2]] - at[c[0]]).dot(at[c[0]] - from) > 0.0;
        for i in 2..c.len() {
            faces.push((if out { [c[0], c[i - 1], c[i]] } else { [c[0], c[i], c[i - 1]] }, shade(colour, by)));
        }
    };
    for i in 0..last {
        for k in 0..6 {
            let j = (k + 1) % 6;
            let by = [0.86, 1.0, 0.86, 0.72, 0.66, 0.72][k];
            face(&[i * 6 + k, i * 6 + j, (i + 1) * 6 + j, (i + 1) * 6 + k], (middle(i) + middle(i + 1)) / 2.0, by);
        }
    }
    let end: Vec<usize> = (last * 6..last * 6 + 6).collect();
    face(&end, middle(last - 1), 0.92);
    s.facets(&at, faces, Skin::on(0));
}

/// The left (1) or the right (-1) fist round a rod along y, for a body of size 1. `bare` shows a nail.
fn fist(side: f32, colour: u32, bare: bool) -> Shape {
    let mut s = Sculpt::default();
    let v = Vec3::new;
    // From the sleeve to the knuckles.
    let back = [
        (v(0.0145, 0.0, -0.092), 0.022, 0.0140),
        (v(0.0140, 0.0, -0.074), 0.029, 0.0190),
        (v(0.018, 0.001, -0.036), 0.038, 0.0180),
        (v(0.030, 0.001, 0.003), 0.039, 0.0100),
    ];
    limb(&mut s, side, &back, Vec3::Y, v(-0.2, 0.0, -0.04), shade(colour, 0.95));
    // Each on its way round the rod: degrees from its outer side over its far side, and how far from its middle.
    for (y, wide, thick, short) in
        [(0.0295, 0.0097, 0.0082, 0.0), (0.0100, 0.0097, 0.0085, -6.0), (-0.0095, 0.0094, 0.0082, 0.0), (-0.0280, 0.0084, 0.0074, 14.0)]
    {
        let way = [(-6.0, 0.0315), (42.0, 0.0285), (92.0, 0.0235), (146.0, 0.0240), (198.0 - short, 0.0228)];
        let path = way.map(|(turn, far): (f32, f32)| {
            let (z, x) = turn.to_radians().sin_cos();
            (v(x * far, y, z * far), wide, thick)
        });
        limb(&mut s, side, &path, Vec3::Y, Vec3::Y * y, colour);
    }
    // The ball of the thumb, and the thumb along the near side.
    let ball =
        [(v(0.010, 0.010, -0.074), 0.013, 0.013), (v(0.003, 0.027, -0.038), 0.0185, 0.0125), (v(-0.006, 0.042, -0.027), 0.0105, 0.0095)];
    limb(&mut s, side, &ball, v(0.92, 0.0, 0.39), v(0.0, 0.0, 0.1), shade(colour, 0.97));
    let thumb = [
        (v(-0.006, 0.040, -0.027), 0.0105, 0.0090),
        (v(-0.0095, 0.055, -0.0245), 0.0105, 0.0088),
        (v(-0.0120, 0.072, -0.0220), 0.0080, 0.0065),
    ];
    limb(&mut s, side, &thumb, v(0.92, 0.0, 0.39), v(0.0, 0.04, 0.1), colour);
    if bare {
        let (right, up) = (v(-0.0052 * side, 0.0, -0.0022), v(-0.0016 * side, 0.0068, 0.0009));
        s.plate(v(-0.0081 * side, 0.0640, -0.0310), right * side, up, Skin::on(0), shade(colour, 1.16));
    }
    s.finish()
}

/// What the player's figure has for this, made when they first hold something.
pub(super) struct Fists {
    /// The body without head and hands.
    rest: Shape,
    hands: [Shape; 2],
    /// Where they are, while they hold something.
    at: Option<[Affine3A; 2]>,
}

impl Figure {
    /// The way of what each hand is closed round, in the world and to the thumb's end, while its owner sees that.
    pub(super) fn grasps(&self, seat: &Seat) -> Option<[Vec3; 2]> {
        let own = self.own.filter(|_| !self.leans_out && seat.hands.is_some())?;
        match own.wheel {
            Some((middle, turned)) => Some(Wheel { middle, ..cabin::USUAL }.along(Wheel::follows(turned)).map(|way| own.look * way)),
            None => self.rods,
        }
    }

    /// Where the wrist of a hand is that is closed round this, all in one frame.
    pub(super) fn wrist(&self, i: usize, at: Vec3, along: Vec3, shoulder: Vec3) -> Vec3 {
        wrist(at, along, shoulder, SIDE[i], self.frame.size * LARGE)
    }

    /// Closes the hands round what the seat has for them, once the bones are where they are.
    pub(super) fn close_hands(&mut self, seat: Option<&Seat>) {
        let held = seat.and_then(|seat| seat.hands.zip(self.grasps(seat)));
        let Some((hands, along)) = held else {
            if let Some(fists) = &mut self.fists {
                fists.at = None;
            }
            return;
        };
        let (by, size) = (self.moved_to_the_eye(), self.frame.size * LARGE);
        let at = [0, 1].map(|i| {
            let shoulder = Vec3::from(self.bones[ARM[i]].translation) + by;
            Affine3A::from_scale_rotation_translation(Vec3::splat(size), turn(hands[i], along[i], shoulder), hands[i])
        });
        let (near, looks) = (&self.near, &self.looks);
        let fists = self.fists.get_or_insert_with(|| {
            let bare = looks.more.gloves.is_none();
            let mut rest = near.without(HEAD).without(ARM[0] + 2).without(ARM[1] + 2);
            // A bare wrist out of each sleeve, whichever way the hand is bent.
            let mut s = Sculpt::default();
            for arm in ARM {
                let ring = |up: f32, x: f32, z: f32| {
                    Ring::new(self.frame.rest[arm + 2] + Vec3::new(0.0, up, -0.004) * size, x * size, z * size, Skin::on(arm + 1))
                };
                let rings = [ring(-0.022, 0.017, 0.020), ring(-0.006, 0.023, 0.027), ring(0.05, 0.022, 0.026)];
                let colour = shade(body::hand_colour(looks), 0.93);
                s.tube(&rings, 8, 1.0, |_, _| Some(colour));
                s.lid(&rings[0], 8, 1.0, false, colour);
            }
            rest.join(&s.finish());
            Fists { rest, hands: SIDE.map(|side| fist(side, body::hand_colour(looks), bare)), at: None }
        });
        fists.at = Some(at);
    }

    /// The body to draw with them, and the fists themselves with their places.
    pub(super) fn closed(&self) -> Option<(&Shape, [(&Shape, Affine3A); 2])> {
        let f = self.fists.as_ref()?;
        let at = f.at?;
        Some((&f.rest, [0, 1].map(|i| (&f.hands[i], at[i]))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::Kind;

    /// The nearest that any of the faces with this many of the first corners comes to the rod's middle line, and the farthest corner.
    fn round_the_rod(shape: &Shape) -> (f32, f32) {
        let flat = |i: u16| Vec3::from(shape.verts[usize::from(i)].at).xz();
        let mut near = f32::MAX;
        for f in &shape.faces {
            let c = f.map(flat);
            for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                let t = (-a.dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                near = near.min(a.lerp(b, t).length());
            }
        }
        (near, shape.verts.iter().map(|v| Vec3::from(v.at).length()).fold(0.0, f32::max))
    }

    #[test]
    fn a_fist_closes_round_the_rod_and_not_through_it() {
        for side in SIDE {
            let shape = fist(side, 0xc0_9070, true);
            let (near, far) = round_the_rod(&shape);
            assert!(near > ROD * 0.85, "side {side}: {near} m from the middle of the rod");
            assert!(far < 0.12, "side {side}: {far}");
            // Fingers on the far side and their tips back on the palm's.
            let has = |f: &dyn Fn(Vec3) -> bool| shape.verts.iter().any(|v| f(Vec3::from(v.at) * Vec3::new(side, 1.0, 1.0)));
            assert!(has(&|p| p.z > ROD && p.x.abs() < 0.01) && has(&|p| p.x < -ROD && p.y < 0.0), "side {side}");
            assert!(has(&|p| p.y > 0.07 && p.z < -ROD), "side {side}: the thumb");
            assert!((200..420).contains(&shape.faces.len()), "{}", shape.faces.len());
        }
    }

    /// Every face looks away from the middle of its own finger: seen from outside a mirrored hand has no holes.
    #[test]
    fn both_fists_are_closed_shapes() {
        let volume = |shape: &Shape| -> f32 {
            shape.faces.iter().map(|f| f.map(|i| Vec3::from(shape.verts[usize::from(i)].at))).map(|[a, b, c]| a.dot(b.cross(c)) / 6.0).sum()
        };
        let [left, right] = SIDE.map(|side| volume(&fist(side, 0xc0_9070, false)));
        assert!(left > 1e-4 && (left - right).abs() < 1e-6, "{left} {right}");
    }

    /// However the wheel is turned and whoever holds it: no arm is too short for the hand before the eye, or there would be air
    /// between it and its sleeve.
    #[test]
    fn the_sleeves_reach_the_fists() {
        let flat = oc_city::collide::World::default();
        for size in [0.88, 1.0, 1.065] {
            for (raised, turned) in [(0.0, 0.0), (0.045, 0.0), (0.0, 1.2), (0.045, -1.2), (0.0, -0.4)] {
                let mut figure = Figure::new(Looks { size, ..Looks::new(Kind::Player, 0) }, 0.0);
                let own = Own { eye: Vec3::Y, look: Quat::IDENTITY, room: 2.0, wheel: Some((own::WHEEL + Vec3::Y * raised, turned)) };
                let seat = Seat::own_car(&own, size);
                for _ in 0..30 {
                    figure.update(&Now {
                        at: seat.hips,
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
                        own: Some(own),
                        dt: 1.0 / 60.0,
                        solids: &flat,
                        cars: &[],
                    });
                }
                let (_, fists) = figure.closed().expect("both hands are closed");
                for (i, (_, at)) in fists.into_iter().enumerate() {
                    assert!(Vec3::from(at.translation).distance(seat.hands.unwrap()[i]) < 1e-4);
                    let wrist = at.transform_point3(WRIST * Vec3::new(SIDE[i], 1.0, 1.0));
                    let sleeve = Vec3::from(figure.bones[ARM[i] + 2].translation) + figure.moved_to_the_eye();
                    assert!(wrist.distance(sleeve) < 0.01, "size {size}, turned {turned}, hand {i}: {} m", wrist.distance(sleeve));
                }
            }
        }
    }
}
