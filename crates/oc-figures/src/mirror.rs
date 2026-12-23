//! Somebody drawn into a small picture on the CPU, for menus: standing straight, seen from any side, in the game's few colours.
//! A picture of 110 x 200 takes well under a millisecond; callers draw a dozen a second while the menu is open and none otherwise.

use crate::{
    eyes::{self, EYE},
    sculpt::Shape,
};
use glam::{Vec2, Vec3};

/// From above the viewer's left shoulder, whichever way the person has turned.
const LIGHT: Vec3 = Vec3::new(-0.42, 0.62, 0.66);
const LIGHTS: Vec3 = Vec3::new(0.62, 0.57, 0.48);
const ABOVE: Vec3 = Vec3::new(0.56, 0.60, 0.68);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.40);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// From the soles to the top of a hat.
    Whole,
    /// Head and shoulders.
    Head,
}

/// `shape` turned by `yaw` as RGBA, `wide` x `high` dots from the top left; dots without a person have an alpha of 0.
pub fn picture(shape: &Shape, yaw: f32, wide: usize, high: usize, view: View) -> Vec<u8> {
    let mut dots = vec![0u8; wide * high * 4];
    let mut deep = vec![f32::MIN; wide * high];
    let (foot, tall) = match view {
        View::Whole => (-0.05, 2.02),
        View::Head => (1.26, 0.68),
    };
    let zoom = high as f32 / tall;
    let (sin, cos) = yaw.sin_cos();
    let turned = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, v.z * cos - v.x * sin);
    // Right and down in dots, and nearer is more.
    let seen: Vec<Vec3> = shape
        .verts
        .iter()
        .map(|v| {
            let p = turned(v.at.into());
            Vec3::new(wide as f32 * 0.5 + p.x * zoom, high as f32 - (p.y - foot) * zoom, p.z)
        })
        .collect();
    // How much of an eye a dot covers, across and up.
    let dot = Vec2::ONE / (eyes::HALF * zoom) / Vec2::new(cos.abs().max(0.1), 1.0);
    for face in &shape.faces {
        let i = face.map(usize::from);
        let [a, b, c] = i.map(|i| seen[i]);
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area >= 0.0 {
            continue;
        }
        let (low, most) = (a.min(b).min(c), a.max(b).max(c));
        let span = |low: f32, most: f32, end: usize| low.max(0.0) as usize..((most.max(-1.0) + 1.0) as usize).min(end);
        for y in span(low.y, most.y, high) {
            for x in span(low.x, most.x, wide) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                let w = [edge(b, c), edge(c, a), edge(a, b)];
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let z = a.z * w[0] + b.z * w[1] + c.z * w[2];
                let at = y * wide + x;
                if z <= deep[at] {
                    continue;
                }
                let of = |f: &dyn Fn(usize) -> Vec3| f(i[0]) * w[0] + f(i[1]) * w[1] + f(i[2]) * w[2];
                let normal = turned(of(&|k| shape.verts[k].normal.into())).normalize_or(Vec3::Y);
                let [r, g, b, code] = shape.verts[i[0]].colour;
                let mut base = Vec3::from([r, g, b].map(f32::from)) / 255.0;
                if code == EYE {
                    let on =
                        |k: usize| shape.eyes.iter().find(|e| usize::from(e.0) == k).map_or(Vec3::ZERO, |e| Vec2::from(e.1).extend(0.0));
                    let Some(colour) = eyes::eye(of(&on).truncate(), dot, base) else { continue };
                    base = colour;
                }
                deep[at] = z;
                let light = BELOW.lerp(ABOVE, normal.y * 0.5 + 0.5) + LIGHTS * normal.dot(LIGHT).max(0.0);
                let colour = (base * light).clamp(Vec3::ZERO, Vec3::ONE);
                // The game's own pattern of sixteen steps.
                let (u, v) = (x & 3, y & 3);
                let m = u ^ v;
                let step = (((m & 1) << 3 | (v & 1) << 2 | (m & 2) | (v & 2) >> 1) as f32 + 0.5) / 16.0;
                let colour = (colour * 31.0 + step).floor().min(Vec3::splat(31.0)) * (255.0 / 31.0);
                dots[at * 4..at * 4 + 4].copy_from_slice(&[colour.x as u8, colour.y as u8, colour.z as u8, 255]);
            }
        }
    }
    dots
}
