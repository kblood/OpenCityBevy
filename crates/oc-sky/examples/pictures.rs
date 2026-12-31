//! Draws the look on the processor, to judge it without a graphics card:
//!
//! `cargo run -p oc-sky --example pictures -- <city export> <folder for the pictures> [name ...]`
//!
//! The two shaders are written down here once more in Rust, without the city's textures. It is a sketch pad, not a test.

use glam::{Mat3, Quat, Vec2, Vec3, Vec4};
use oc_city::{
    collide::{LAKE, Obb, QUAY, World},
    export::{BoxRow, CURB, City, HIDDEN},
};
use oc_sky::{
    art::Atlas,
    far,
    fx::{self, Burst, CarLamps, Pool},
    look::{Air, look},
    mesh::{Shape, code, rgb},
    roads::Roads,
    signals, signs,
    wants::{Light, Signals},
};
use std::{fs, path::Path};

const W: usize = 480;
const H: usize = 270;

// ---- png ----------------------------------------------------------------------------------------------------------------

fn png(path: &Path, width: usize, height: usize, rgb: &[u8]) {
    let crc = |data: &[u8]| {
        !data.iter().fold(!0u32, |mut c, b| {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            c
        })
    };
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for row in rgb.chunks(width * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for v in &raw {
        a = (a + *v as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 1];
    let blocks = raw.chunks(65535).count();
    for (i, part) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == blocks) as u8);
        z.extend((part.len() as u16).to_le_bytes());
        z.extend((!(part.len() as u16)).to_le_bytes());
        z.extend_from_slice(part);
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((width as u32).to_be_bytes());
    head.extend((height as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", head), (b"IDAT", z), (b"IEND", Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let body: Vec<u8> = kind.iter().copied().chain(data).collect();
        out.extend_from_slice(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    fs::write(path, out).unwrap();
    println!("{}", path.display());
}

// ---- the shaders' common part -------------------------------------------------------------------------------------------

const LAMP_LIGHT: Vec3 = Vec3::new(1.0, 0.74, 0.42);

fn hash(p: Vec2) -> f32 {
    let q = (p * Vec2::new(0.1031, 0.1130) + 0.37).map(|v| v - v.floor());
    let r = q + q.dot(Vec2::new(q.y, q.x) + 33.33);
    let v = (r.x + r.y) * r.x;
    v - v.floor()
}
fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let u = f * f * (3.0 - 2.0 * f);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let top = mix(hash(i), hash(i + Vec2::X), u.x);
    mix(top, mix(hash(i + Vec2::Y), hash(i + Vec2::ONE), u.x), u.y)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn bayer(x: usize, y: usize) -> f32 {
    let (px, py) = (x as u32 & 3, y as u32 & 3);
    let x = px ^ py;
    ((((x & 1) << 3) | ((py & 1) << 2) | (x & 2) | ((py & 2) >> 1)) as f32 + 0.5) / 16.0
}

struct Frame<'a> {
    l: Light,
    eye: Vec3,
    seconds: f32,
    beam: Option<(Vec3, Vec3)>,
    atlas: &'a Atlas,
    town: &'a Town,
}

impl Frame<'_> {
    fn lamps_at(&self, at: Vec2) -> f32 {
        ((self.l.look.lamps - 0.75 * noise(at * 0.021)) / 0.25).clamp(0.0, 1.0)
    }
    fn clouds(&self, p: Vec2) -> Vec2 {
        let way = Vec2::new(self.l.drift.x, self.l.drift.y);
        let n = noise(p * 1.6 + way) * 0.6 + noise(p * 3.7 + way * 1.9) * 0.28 + noise(p * 8.0 + way * 3.1) * 0.12;
        let edge = lerp(0.74, 0.12, self.l.look.cloud);
        Vec2::new(smooth(edge, edge + 0.2, n), smooth(edge + 0.04, edge + 0.42, n))
    }
    fn sky(&self, dir: Vec3) -> Vec3 {
        let k = &self.l.look;
        let up = dir.y.clamp(0.0, 1.0);
        let to_sun = dir.dot(k.sun);
        let flat = Vec2::new(dir.x, dir.z);
        let mut c = k.fog.lerp(k.zenith, up.powf(0.62));
        if k.glow_amount > 0.0 {
            let side = flat.normalize_or_zero().dot(Vec2::new(k.sun.x, k.sun.z).normalize()) * 0.5 + 0.5;
            c = c.lerp(k.glow, k.glow_amount * side.powi(3) * (1.0 - up).powi(5));
        }
        if k.stars > 0.0 && dir.y > 0.05 {
            let star = hash((flat / (dir.y + 0.4) * 90.0).floor());
            c += Vec3::new(0.8, 0.85, 1.0) * (star >= 0.994) as u8 as f32 * k.stars * smooth(0.1, 0.4, dir.y);
        }
        let to_moon = dir.dot(k.moon);
        let marks = 0.78 + 0.22 * noise(Vec2::new(dir.x, dir.y) * 55.0);
        c = c.lerp(Vec3::new(0.88, 0.90, 0.94) * marks, smooth(0.99925, 0.9995, to_moon) * k.moon_shows);
        c += Vec3::new(0.30, 0.36, 0.50) * to_moon.max(0.0).powi(60) * 0.35 * k.moon_shows * k.night;
        let disc = Vec3::new(1.0, 0.96, 0.80).lerp(Vec3::new(1.0, 0.72, 0.42), (k.glow_amount * 1.6).min(1.0));
        c = c.lerp(disc, smooth(0.9988, 0.9992, to_sun) * k.sun_shows);
        c += k.light * to_sun.max(0.0).powi(40) * 0.2 * k.sun_shows;
        if dir.y > 0.0 {
            let cloud = self.clouds(flat / (dir.y + 0.12));
            let mut body = k.cloud_top.lerp(k.cloud_low, cloud.y);
            body += k.glow * k.glow_amount * to_sun.max(0.0).powi(6) * 0.4 * (1.0 - cloud.y);
            c = c.lerp(body, cloud.x * smooth(0.0, lerp(0.22, 0.08, k.cloud), dir.y) * lerp(0.75, 0.94, k.cloud));
        }
        c
    }
    fn spots(&self, at: Vec3, n: Vec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for [place, colour] in self.l.seen_spots() {
            if place.w > 0.0 {
                let way = place.truncate() - at;
                let far = way.length().max(0.01);
                let near = (1.0 - far / place.w).max(0.0);
                sum += colour.truncate() * near * near * (0.4 + 0.6 * n.dot(way / far).max(0.0));
            }
        }
        sum
    }
    fn beam(&self, at: Vec3, n: Vec3) -> Vec3 {
        let Some((from, way)) = self.beam else { return Vec3::ZERO };
        let d = at - from;
        let l = d.length().max(0.01);
        let cone = smooth(0.84, 0.975, (d / l).dot(way));
        Vec3::new(1.0, 0.95, 0.8) * cone * (0.35 + 0.65 * n.dot(-d / l).max(0.0)) * (1.0 - l / 48.0).clamp(0.0, 1.0) * 1.25
    }
    fn fog(&self, distance: f32) -> f32 {
        smooth(self.l.look.fog_start, self.l.look.fog_end, distance)
    }
    fn horizon(&self, dir: Vec3, clear: f32) -> Vec3 {
        let k = &self.l.look;
        let round = dir.z.atan2(-dir.x);
        let way = (Vec2::new(dir.x, dir.z) + 0.0001).normalize();
        let shore = (659.0 - self.eye.x) / dir.x.max(0.001);
        let land = smooth(-0.30, 0.15, -dir.x).max(smooth(1.8, 2.8, shore / k.fog_end));
        let east = smooth(0.30, 0.60, dir.x);
        let ridge = lerp(noise(Vec2::new(round * 4.0 + 20.0, 1.0)), noise(way * 4.0 + 31.0), east);
        let knobs = lerp(noise(Vec2::new(round * 15.0 + 60.0, 5.0)), noise(way * 15.0 + 47.0), east);
        let height = land * (0.016 + 0.052 * ridge + 0.016 * knobs);
        let mut c = k.fog.lerp(self.sky(dir), smooth(-0.05, 0.0, dir.y));
        if dir.y < height {
            let deep = k.fog.lerp(k.zenith * 0.55 + k.fog * 0.2, 0.34 * clear);
            c = c.lerp(k.fog, land).lerp(deep, smooth(-0.012, 0.012, dir.y) * smooth(0.0, 0.25, land));
            let cell = Vec2::new(round * 210.0, dir.y * 230.0).floor();
            if hash(cell + 400.0) >= 0.955 && dir.y >= 0.0 {
                c += LAMP_LIGHT * (1.0 - smooth(height * 0.4, height, dir.y)) * k.lamps * k.night * clear * 0.6;
            }
        }
        let low = (1.0 - smooth(8.0, 40.0, self.eye.y)) * smooth(0.5, 0.9, land);
        let far = noise(way * 6.0 + 11.0);
        let crowns = 0.55 * noise(way * 34.0 + 90.0) + 0.45 * noise(way * 120.0 + 200.0);
        if low > 0.0 && dir.y < low * (0.003 + smooth(0.25, 0.75, far) * (0.004 + 0.016 * crowns)) {
            let thin = 0.4 + 0.6 * smooth(0.0, 0.007, dir.y);
            c = k.fog.lerp(k.fog * Vec3::new(0.44, 0.55, 0.42), clear * thin * (0.42 + 0.33 * far));
        }
        c
    }

    /// The shader's `picture` with a sampler that mixes; `wide` is how much of the atlas a pixel covers.
    fn picture(&self, uv: Vec2, wide: Vec2) -> [f32; 4] {
        let size = Vec2::new(self.atlas.width as f32, self.atlas.height as f32);
        let seam = (uv * size + 0.5).floor();
        let half = Vec2::splat(0.5);
        let sharp = seam + ((uv * size - seam) / (wide * size).max(Vec2::splat(0.001))).clamp(-half, half);
        let level = ((wide * size).max_element() * 0.7).log2().clamp(0.0, 2.0);
        let mean = |level: usize| {
            let (w, h) = (self.atlas.width as usize >> level, self.atlas.height as usize >> level);
            let p = sharp / (1 << level) as f32 - 0.5;
            let (low, part) = (p.floor(), p - p.floor());
            let mut sum = [0.0; 4];
            for (dx, dy, much) in [
                (0.0, 0.0, (1.0 - part.x) * (1.0 - part.y)),
                (1.0, 0.0, part.x * (1.0 - part.y)),
                (0.0, 1.0, (1.0 - part.x) * part.y),
                (1.0, 1.0, part.x * part.y),
            ] {
                let (x, y) = (((low.x + dx).max(0.0) as usize).min(w - 1), ((low.y + dy).max(0.0) as usize).min(h - 1));
                for (k, s) in sum.iter_mut().enumerate() {
                    *s += self.atlas.levels[level][(y * w + x) * 4 + k] as f32 / 255.0 * much;
                }
            }
            sum
        };
        let (a, b) = (mean(level as usize), mean((level as usize + 1).min(2)));
        std::array::from_fn(|k| lerp(a[k], b[k], level.fract()))
    }

    fn mirror(&self, at: Vec3, eye: Vec3, n: Vec3, soft: f32) -> Vec3 {
        let k = &self.l.look;
        let r = eye - 2.0 * eye.dot(n) * n;
        let r = Vec3::new(r.x, r.y.max(0.015), r.z).normalize();
        let mut c = (k.ambient_down * 0.5).lerp(self.sky(r), lerp(smooth(0.02, 0.18, r.y), 0.62, soft));
        if k.lamps > 0.0 {
            let ahead = Vec2::new(r.x, r.z) / r.y.max(0.09);
            let at = Vec2::new(at.x, at.z);
            let shine: f32 = (0..3).map(|i| self.town.lamp_light(at + ahead * (1.4 + 1.9 * i as f32)).powi(3)).sum();
            c += LAMP_LIGHT * shine * 0.62 * self.lamps_at(at) * (0.45 + 0.55 * k.night);
        }
        c
    }

    /// `retro.wesl`.
    fn city(&self, t: &Tri, world: Vec3, uv: Vec2) -> Vec3 {
        let k = &self.l.look;
        let to_eye = self.eye - world;
        let distance = to_eye.length();
        let eye = -to_eye / distance;
        let flat = Vec2::new(world.x, world.z);
        let mut n = t.n;
        let grain = 0.94 + 0.12 * hash((flat * 6.0 + world.y * 31.0).floor());
        let mut base = t.colour * grain;
        let (mut glow, mut shine) = (0.0, 0.0);
        let lamps = self.lamps_at(flat);
        match t.code {
            CURTAIN => {
                let (room, inside) = ((uv * 2.0).floor(), uv * 2.0 - (uv * 2.0).floor());
                let glass = inside.x > 0.05 && inside.y > 0.16;
                let r = hash(room + (flat * 0.02).floor());
                shine = 0.4 * glass as u8 as f32;
                let on = ((k.lamps - 0.75 * hash(Vec2::new(room.y, room.x) + 3.7)) / 0.25).clamp(0.0, 1.0);
                if !glass {
                    base = Vec3::splat(0.52);
                } else if on > 0.0 && r < k.windows {
                    glow = on * lerp(0.55, 1.0, k.night);
                    base = if r < 0.27 { Vec3::new(0.98, 0.84, 0.52) } else { Vec3::new(0.72, 0.86, 0.92) } * (0.62 + r * 0.8);
                }
            }
            WARM | COOL => {
                shine = 0.4;
                let warm = if t.code == WARM { Vec3::new(1.0, 0.80, 0.44) } else { Vec3::new(0.70, 0.86, 0.92) };
                let on = lamps * smooth(0.0, 0.08, k.windows * 2.2 - hash((flat * 0.08).floor()));
                base = base.lerp(warm * (0.72 + 0.28 * hash((flat * 0.6).floor())), on);
                glow = on;
            }
            GLASS => shine = 0.45,
            BULB => {
                base = Vec3::new(0.85, 0.84, 0.78).lerp(Vec3::new(1.0, 0.86, 0.55), lamps);
                glow = lamps.max(0.35);
            }
            _ => {}
        }
        let steep = (1.0 - (-eye.y).clamp(0.0, 1.0)).powi(3);
        let (mut tilt, mut reflects, mut soft) = (Vec2::ZERO, 0.0, 0.0);
        if t.code == WATER {
            let s = self.seconds;
            let zx = Vec2::new(world.z, world.x);
            soft = smooth(50.0, 260.0, distance) * 0.8;
            let slow = (noise(flat * 0.22 + s * 0.22) + noise(zx * 0.55 - s * 0.31) - 1.0) * (1.0 - soft);
            let quick = noise(flat * 0.9 + s * 0.5) + noise(zx * 1.7 - s * 0.8) - 1.0;
            tilt = Vec2::new(slow * 0.16 + quick * 0.10, slow * 0.11 - quick * 0.13) * (0.1 + 0.9 / (1.0 + distance * 0.025));
            base *= 0.9 + 0.35 * slow;
            reflects = 0.10 + 0.75 * steep;
            n = Vec3::new(tilt.x, 1.0, tilt.y).normalize();
        } else if k.wet > 0.0 && n.y > 0.7 {
            base *= 1.0 - k.wet * if t.street { 0.30 } else { 0.14 };
            if t.street && world.y < 2.4 {
                let hollow = noise(flat * 0.21) * 0.68 + noise(flat * 0.83) * 0.32;
                let edge = lerp(1.02, 0.50, k.puddles);
                soft = smooth(16.0, 75.0, distance);
                let puddle = lerp(smooth(edge, edge + 0.05, hollow), k.puddles * 0.4, soft);
                tilt = (Vec2::new(noise(flat * 3.3), noise(Vec2::new(world.z, world.x) * 3.7 + 9.0)) - 0.5) * lerp(0.16, 0.015, puddle)
                    / (1.0 + distance * 0.06);
                if k.rain > 0.0 && distance < 26.0 {
                    let p = flat * 1.7;
                    let own = hash(p.floor());
                    let away = p - p.floor() - 0.5 - (Vec2::new(own, hash(p.floor() + 7.3)) - 0.5) * 0.5;
                    let age = (self.seconds * 1.4 + own * 9.0).fract();
                    let d = away.length().max(0.01);
                    let ring = 1.0 - smooth(0.0, 0.09, (d - age * 0.45).abs());
                    tilt += away / d * (1.0 - age) * ring * k.rain * lerp(0.05, 0.22, puddle);
                }
                reflects = k.wet * lerp(0.05 + 0.42 * steep, 0.16 + 0.70 * steep, puddle) * (1.0 - smooth(120.0, 240.0, distance));
            }
        }
        let mut shadow = 1.0;
        if world.y < 2.4 && t.n.y > 0.7 && t.code != WATER && k.shadow > 0.02 && distance < 260.0 {
            let free = self.town.world.sweep(world + Vec3::Y * 0.3, k.light_way, 90.0, 0.02) >= 89.9;
            shadow = if free { 1.0 } else { 1.0 - k.shadow };
        }
        let open = 1.0 - smooth(0.45, 0.85, k.cloud);
        shadow *= 1.0 - 0.38 * open * k.sun_shows * self.clouds(flat * 0.0042).x;
        let mut light = k.ambient_down.lerp(k.ambient_up, n.y * 0.5 + 0.5) + k.light * n.dot(k.light_way).max(0.0) * shadow;
        let pool = self.town.lamp_light(flat) * (1.15 - world.y / 6.5).clamp(0.0, 1.0) * (0.62 + 0.38 * n.y.max(0.0));
        light += LAMP_LIGHT * pool * 0.95 * lamps * (0.35 + 0.65 * k.night);
        light += self.beam(world, n) + self.spots(world, n);
        let mut c = base * light.lerp(Vec3::ONE, glow);
        if reflects > 0.0 {
            c = c.lerp(self.mirror(world, eye, Vec3::new(tilt.x, 1.0, tilt.y).normalize(), soft), reflects);
        } else if shine > 0.0 && glow < 0.5 {
            let r = eye - 2.0 * eye.dot(n) * n;
            let fresnel = 0.25 + 0.75 * (1.0 - (-eye).dot(n).max(0.0)).powi(3);
            let sky = k.fog.lerp(k.zenith, r.y.clamp(0.0, 1.0));
            c = c.lerp((k.ambient_down * 0.55).lerp(sky, smooth(0.02, 0.16, r.y)), shine * fresnel * 0.75);
        }
        let fog = self.fog(distance);
        c.lerp(k.fog, lerp(fog, fog * fog, glow))
    }

    /// `sky.wesl`.
    fn own(&self, t: &Tri, world: Vec3, uv: Vec2, wide: Vec2, threshold: f32) -> Option<Vec3> {
        let k = &self.l.look;
        let to_eye = self.eye - world;
        let distance = to_eye.length();
        let px = if uv.x + uv.y <= 0.0 { [1.0; 4] } else { self.picture(uv, wide) };
        let (texel, alpha) = (Vec3::new(px[0], px[1], px[2]), px[3]);
        let (solid, n) = (t.extra as f32 / 127.0, t.n);
        let clear = smooth(110.0, 420.0, k.fog_end);
        let fog = self.fog(distance);
        match t.code as u8 {
            code::DOME => return Some(self.horizon(-to_eye / distance, clear)),
            code::RAIN => {
                let shine = LAMP_LIGHT * 0.16 * k.lamps * k.night + self.spots(world, Vec3::Y) * 0.5;
                return (threshold <= 0.52).then(|| k.fog.lerp(k.ambient_up, 0.5) * 1.22 + 0.03 + shine);
            }
            _ => {}
        }
        let mut light = k.ambient_down.lerp(k.ambient_up, n.y * 0.5 + 0.5) + k.light * n.dot(k.light_way).max(0.0);
        let lamps = self.lamps_at(Vec2::new(t.p[0].x, t.p[0].z));
        match t.code as u8 {
            code::FAR => {
                if distance < 150.0 {
                    return None;
                }
                let low = smooth(-6.0, 42.0, world.y);
                let mut c = k.fog.lerp(t.colour * light, clear * low * lerp(0.36, 0.14, smooth(250.0, 850.0, distance)));
                let wall = 1.0 - n.abs();
                let place = world / Vec3::new(3.8, 3.5, 3.8) * wall + n * 7.0;
                let cell = place.floor();
                let inside = ((place - cell - 0.5).abs() * wall).max_element();
                let edge = lerp(0.27, 0.5, smooth(380.0, 620.0, distance));
                let own = Vec2::new(cell.x, cell.z) + cell.y * 17.0 + t.extra as f32 * 3.0;
                if n.y < 0.5 && inside <= edge && hash(own) < k.windows * 0.6 {
                    let much = k.lamps * k.night * clear * low * lerp(0.75, 0.35, smooth(300.0, 900.0, distance));
                    c = c.lerp(Vec3::new(1.0, 0.82, 0.52), much);
                }
                return Some(c);
            }
            code::GLOW | code::NIGHT => {
                let on = if t.code as u8 == code::NIGHT { lamps } else { 1.0 };
                return (threshold <= alpha * solid * on * (1.0 - 0.85 * fog)).then(|| t.colour * texel);
            }
            code::PUFF | code::MARK => {
                if threshold > alpha * solid {
                    return None;
                }
                let light = k.ambient_down.lerp(k.ambient_up, 0.75)
                    + k.light * 0.42
                    + self.spots(world, Vec3::Y)
                    + LAMP_LIGHT * 0.2 * lamps * k.night
                    + self.beam(world, Vec3::Y) * 0.6;
                return Some((t.colour * texel * light).lerp(k.fog, fog));
            }
            code::MIST => {
                let light = (k.ambient_up + k.light * k.light_way.y) * (1.1 + 0.33 * k.cloud * (1.0 - k.night))
                    + 0.08
                    + LAMP_LIGHT * 0.3 * lamps * k.night
                    + self.spots(world, Vec3::Y)
                    + self.beam(world, Vec3::Y) * 0.6;
                return (threshold <= alpha * solid).then(|| (t.colour * Vec3::ONE.lerp(texel, 0.4) * light).lerp(k.fog, fog));
            }
            code::BIRD => return Some((t.colour * light).lerp(k.fog, fog * 0.8)),
            _ => {}
        }
        light += LAMP_LIGHT * 0.26 * lamps * (0.35 + 0.65 * k.night) * (1.15 - world.y / 6.5).clamp(0.0, 1.0);
        light += self.beam(world, n) + self.spots(world, n);
        let (mut base, mut glow) = (t.colour, 0.0);
        if t.code as u8 == code::CUT {
            if alpha < 0.5 {
                return None;
            }
            if t.extra == 0 {
                base *= texel;
            }
        } else if t.code as u8 == code::SIGN {
            let open = if t.extra > 0 { k.shops[t.extra as usize - 1] } else { 1.0 };
            base *= texel;
            glow = alpha * lamps * open;
        }
        let c = base * light.lerp(Vec3::splat(1.06), glow);
        Some(c.lerp(k.fog, lerp(fog, fog * fog, glow)))
    }
}

// ---- the city, roughly --------------------------------------------------------------------------------------------------

const PLAIN: u32 = 100;
const WARM: u32 = 101;
const COOL: u32 = 102;
const GLASS: u32 = 103;
const CURTAIN: u32 = 104;
const BULB: u32 = 105;
const WATER: u32 = 106;

#[derive(Clone, Copy)]
struct Tri {
    p: [Vec3; 3],
    uv: [Vec2; 3],
    n: Vec3,
    colour: Vec3,
    /// Below 100 a code of this crate.
    code: u32,
    extra: u8,
    street: bool,
}

struct Town {
    city: City,
    world: World,
    lamps: Vec<Vec2>,
}
impl Town {
    fn lamp_light(&self, p: Vec2) -> f32 {
        self.lamps.iter().map(|l| (1.0 - p.distance_squared(*l) / (11.5 * 11.5)).max(0.0).powi(2)).sum::<f32>().min(1.0)
    }
}

fn colour(hex: u32) -> Vec3 {
    Vec3::from(rgb(hex).map(|v| v as f32 / 255.0))
}

#[derive(Default)]
struct Scene(Vec<Tri>);
impl Scene {
    fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], hex: u32, code: u32, street: bool) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
            self.0.push(Tri { p: [p[a], p[b], p[c]], uv: [uv[a], uv[b], uv[c]], n, colour: colour(hex), code, extra: 0, street });
        }
    }
    fn floor(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, hex: u32, code: u32, street: bool) {
        let p = [(x0, z0), (x0, z1), (x1, z1), (x1, z0)].map(|(x, z)| Vec3::new(x, y, z));
        self.quad(p, [Vec2::ZERO; 4], hex, code, street);
    }
    fn cuboid(&mut self, b: &BoxRow, hex: u32, code: u32) {
        let axes = Mat3::from_quat(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch));
        let (c, h) = (Vec3::from(b.centre), Vec3::from(b.size) / 2.0);
        let (x, y, z) = (axes.x_axis, axes.y_axis, axes.z_axis);
        for (n, u, v, hn, hu, hv) in [
            (x, -z, y, h.x, h.z, h.y),
            (-x, z, y, h.x, h.z, h.y),
            (y, x, -z, h.y, h.x, h.z),
            (z, x, y, h.z, h.x, h.y),
            (-z, -x, y, h.z, h.x, h.y),
        ] {
            let at = |a: f32, b: f32| c + n * hn + u * hu * a + v * hv * b;
            let uv = |a: f32, b: f32| Vec2::new((a + 1.0) * hu, (b + 1.0) * hv) / 8.0;
            let p = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
            self.quad(p, [uv(-1.0, -1.0), uv(1.0, -1.0), uv(1.0, 1.0), uv(-1.0, 1.0)], hex, code, false);
        }
    }
    fn shape(&mut self, s: &Shape) {
        for t in s.index.chunks(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            let n = s.normal[i[0]];
            let c = s.colour[i[0]];
            self.0.push(Tri {
                p: i.map(|i| Vec3::from(s.at[i])),
                uv: i.map(|i| Vec2::from(s.uv[i])),
                n: (Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32) / 127.0).normalize_or(Vec3::Y),
                colour: Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0,
                code: c[3] as u32,
                extra: n[3] as u8,
                street: false,
            });
        }
    }
    fn city(&mut self, city: &City, eye: Vec3, reach: f32) {
        let near = |x: f32, z: f32, r: f32| Vec2::new(x - eye.x, z - eye.z).length() < reach + r;
        self.floor(-1800.0, -1800.0, QUAY, 1800.0, -0.12, 0x7c8a5c, PLAIN, false);
        self.floor(QUAY + 1.0, -1800.0, 1800.0, 1800.0, -2.0, 0x2f5f74, WATER, false);
        self.floor(LAKE.0.x - LAKE.1.x, LAKE.0.y - LAKE.1.y, LAKE.0.x + LAKE.1.x, LAKE.0.y + LAKE.1.y, 0.05, 0x2f5f74, WATER, false);
        for t in &city.tiles {
            let b = t.bounds;
            if !near((b.min_x + b.max_x) / 2.0, (b.min_z + b.max_z) / 2.0, 180.0) {
                continue;
            }
            self.floor(b.min_x, b.min_z, b.max_x.min(QUAY + 1.0), b.max_z, -0.02, 0x6f705f, PLAIN, false);
            for r in &t.roads {
                self.floor(r.x0, r.z0, r.x1, r.z1, 0.0, 0x3b3e41, PLAIN, true);
            }
            for r in &t.slabs {
                let size = [r.x1 - r.x0, CURB, r.z1 - r.z0];
                let centre = [(r.x0 + r.x1) / 2.0, CURB / 2.0, (r.z0 + r.z1) / 2.0];
                self.cuboid(&BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: 0, flags: 0, facade: -1 }, 0xb7b1a2, PLAIN);
                self.floor(r.x0, r.z0, r.x1, r.z1, CURB + 0.001, 0xb7b1a2, PLAIN, true);
            }
            for f in &t.flats {
                let (w, d) = (f.width / 2.0, f.depth / 2.0);
                self.floor(f.x - w, f.z - d, f.x + w, f.z + d, f.y + 0.02, f.colour, PLAIN, f.kind != 1);
            }
            for b in t.boxes.iter().filter(|b| near(b.centre[0], b.centre[2], b.size[0]) && !(b.colour == 0 && b.flags & HIDDEN != 0)) {
                let pane = matches!(b.colour, 0x41575f | 0x4a6f7c | 0x3f6275 | 0x3d5568 | 0x26343b);
                let r = hash(Vec2::new(b.centre[0] * 3.1 + b.centre[1] * 7.7, b.centre[2] * 2.3));
                let code = match () {
                    _ if !pane => PLAIN,
                    _ if b.size[1] > 2.9 && b.size[0].max(b.size[2]) > 6.0 => CURTAIN,
                    _ if r > 0.36 => GLASS,
                    _ if r > 0.27 => COOL,
                    _ => WARM,
                };
                self.cuboid(b, b.colour, code);
            }
            let post = |s: &mut Scene, centre: [f32; 3], size: [f32; 3], hex: u32, code: u32| {
                s.cuboid(&BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: hex, flags: 0, facade: -1 }, hex, code);
            };
            for l in t.lamps.iter().filter(|l| near(l.x, l.z, 0.0)) {
                post(self, [l.x, l.bulb[1] / 2.0, l.z], [0.14, l.bulb[1], 0.14], 0x4a5054, PLAIN);
                post(self, l.bulb, [0.5, 0.12, 0.5], 0xfff0c8, BULB);
            }
            for l in t.trees.iter().filter(|l| near(l.x, l.z, 0.0)) {
                let h = 4.5 * l.scale;
                post(self, [l.x, h * 0.25, l.z], [0.25, h * 0.5, 0.25], 0x5c4a3a, PLAIN);
                post(self, [l.x, h * 0.68, l.z], [h * 0.42, h * 0.45, h * 0.42], l.crown, PLAIN);
            }
        }
    }
}

// ---- drawing ------------------------------------------------------------------------------------------------------------

struct Camera {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    ahead: Vec3,
    zoom: f32,
}
impl Camera {
    fn new(eye: Vec3, to: Vec3) -> Camera {
        let ahead = (to - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        Camera { eye, right, up: right.cross(ahead), ahead, zoom: 1.0 / (32.0f32).to_radians().tan() }
    }
    fn view(&self, p: Vec3) -> Vec3 {
        let d = p - self.eye;
        Vec3::new(d.dot(self.right), d.dot(self.up), d.dot(self.ahead))
    }
}

fn render(cam: &Camera, frame: &Frame, scene: &Scene) -> Vec<u8> {
    // The nearest first, so that little is drawn twice.
    let mut order: Vec<(f32, &Tri)> = scene.0.iter().map(|t| (t.p.iter().map(|p| cam.view(*p).z).fold(f32::MIN, f32::max), t)).collect();
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let order = &order;
    let rows = |from: usize, to: usize| {
        let mut depth = vec![f32::INFINITY; W * (to - from)];
        let mut out = vec![Vec3::ZERO; W * (to - from)];
        for (_, t) in order.iter().filter(|o| o.0 > 0.1) {
            let v = t.p.map(|p| cam.view(p));
            // Cut off what is behind the camera.
            const NEAR: f32 = 0.1;
            let mut poly: Vec<(Vec3, Vec2)> = Vec::with_capacity(4);
            for i in 0..3 {
                let (a, b) = (i, (i + 1) % 3);
                if v[a].z > NEAR {
                    poly.push((v[a], t.uv[a]));
                }
                if (v[a].z > NEAR) != (v[b].z > NEAR) {
                    let k = (NEAR - v[a].z) / (v[b].z - v[a].z);
                    poly.push((v[a].lerp(v[b], k), t.uv[a].lerp(t.uv[b], k)));
                }
            }
            if poly.len() < 3 {
                continue;
            }
            let s: Vec<Vec3> = poly
                .iter()
                .map(|(p, _)| {
                    let k = cam.zoom * H as f32 / 2.0 / p.z;
                    Vec3::new(W as f32 / 2.0 + p.x * k, H as f32 / 2.0 - p.y * k, 1.0 / p.z)
                })
                .collect();
            for i in 1..poly.len() - 1 {
                let c = [0, i, i + 1];
                let q = c.map(|c| s[c]);
                let area = (q[1].x - q[0].x) * (q[2].y - q[0].y) - (q[2].x - q[0].x) * (q[1].y - q[0].y);
                if area.abs() < 1e-6 {
                    continue;
                }
                let low = |f: fn(&Vec3) -> f32| q.iter().map(f).fold(f32::MAX, f32::min);
                let high = |f: fn(&Vec3) -> f32| q.iter().map(f).fold(f32::MIN, f32::max);
                let (x0, x1) = (low(|p| p.x).max(0.0) as usize, high(|p| p.x).min(W as f32 - 1.0));
                let (y0, y1) = (low(|p| p.y).max(from as f32) as usize, high(|p| p.y).min(to as f32 - 1.0));
                if x1 < 0.0 || y1 < from as f32 {
                    continue;
                }
                for y in y0..=y1 as usize {
                    for x in x0..=x1 as usize {
                        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / area;
                        let w = [edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1])];
                        if w.iter().any(|w| *w < 0.0) {
                            continue;
                        }
                        let z = 1.0 / (w[0] * q[0].z + w[1] * q[1].z + w[2] * q[2].z);
                        let at = (y - from) * W + x;
                        if z >= depth[at] {
                            continue;
                        }
                        let k = [0, 1, 2].map(|j| w[j] * q[j].z * z);
                        let uv_at = |k: [f32; 3]| poly[c[0]].1 * k[0] + poly[c[1]].1 * k[1] + poly[c[2]].1 * k[2];
                        let uv = uv_at(k);
                        // What the graphics card finds from the pixels beside this one.
                        let step = |d: Vec2| {
                            let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (p.y + d.y - a.y) - (b.y - a.y) * (p.x + d.x - a.x)) / area;
                            let w = [edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1])];
                            let z = 1.0 / (w[0] * q[0].z + w[1] * q[1].z + w[2] * q[2].z);
                            (uv_at([0, 1, 2].map(|j| w[j] * q[j].z * z)) - uv).abs()
                        };
                        let v = poly[c[0]].0 * k[0] + poly[c[1]].0 * k[1] + poly[c[2]].0 * k[2];
                        let world = cam.eye + cam.right * v.x + cam.up * v.y + cam.ahead * v.z;
                        let threshold = bayer(x, y);
                        let seen = if t.code >= PLAIN {
                            Some(frame.city(t, world, uv))
                        } else {
                            frame.own(t, world, uv, step(Vec2::X) + step(Vec2::Y), threshold)
                        };
                        if let Some(c) = seen {
                            depth[at] = z;
                            out[at] = ((c.clamp(Vec3::ZERO, Vec3::ONE) * 31.0 + threshold).floor().min(Vec3::splat(31.0))) / 31.0;
                        }
                    }
                }
            }
        }
        out
    };
    let part = H.div_ceil(4);
    std::thread::scope(|s| {
        let work: Vec<_> = (0..4).map(|i| s.spawn(move || rows(i * part, ((i + 1) * part).min(H)))).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).flat_map(|c| (c * 255.0).to_array().map(|v| v as u8)).collect()
    })
}

/// Twice as big, so that the pixels can be seen.
fn twice(from: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(from.len() * 4);
    for row in from.chunks(W * 3) {
        let wide: Vec<u8> = row.chunks(3).flat_map(|p| [p, p].concat()).collect();
        out.extend_from_slice(&wide);
        out.extend_from_slice(&wide);
    }
    out
}

/// The vertex shader's part for rain and birds.
fn rain(light: &Light, eye: Vec3) -> Shape {
    let mut s = far::rain();
    for i in 0..s.at.len() {
        let v = Vec3::from(s.at[i]) + light.drops.truncate() - eye / far::RAIN_BOX;
        let at = (v - v.floor() - 0.5) * far::RAIN_BOX + eye;
        let to = at - eye;
        let way = light.fall.normalize();
        let side = way.cross(to).normalize_or(Vec3::X);
        let uv = s.uv[i];
        let p = at + way * uv[1] * (0.35 + 0.05 * light.fall.length()) + side * uv[0] * (to.length() / W as f32 * 0.55).max(0.004);
        let seen = (s.normal[i][3] as f32 / 127.0) < light.drops.w;
        s.at[i] = if seen { p } else { eye - Vec3::Y * 500.0 }.to_array();
        s.uv[i] = [0.0; 2];
    }
    s
}
fn birds(eye: Vec3, seconds: f32) -> Shape {
    let mut s = far::birds();
    for i in 0..s.at.len() {
        let flock = Vec3::from(s.at[i]);
        let own = Vec3::new(s.normal[i][0] as f32, s.normal[i][1] as f32, s.normal[i][2] as f32) / 127.0;
        let (corner, beat) = (Vec2::from(s.uv[i]), s.normal[i][3] as f32 / 127.0);
        let turn = seconds * 0.16 + flock.x * 40.0;
        let v = Vec2::new(flock.x, flock.z) + Vec2::new(seconds * 0.007, seconds * 0.004) - Vec2::new(eye.x, eye.z) / far::BIRD_BOX;
        let square = (v - v.floor() - 0.5) * far::BIRD_BOX + Vec2::new(eye.x, eye.z);
        let ahead = Vec3::new(turn.cos(), 0.0, -turn.sin());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let middle =
            Vec3::new(square.x, flock.y, square.y) + Vec3::new(turn.sin(), 0.0, turn.cos()) * 34.0 + own * Vec3::new(13.0, 5.0, 13.0);
        let beating = smooth(-0.1, 0.5, (seconds * 0.7 + beat * 40.0).sin());
        let lift = ((seconds * 2.6 + beat) * std::f32::consts::TAU).sin() * 0.42 * beating + 0.12;
        let size = (middle.distance(eye) / W as f32 * 2.4).max(0.85);
        let wing = right * corner.x + Vec3::Y * corner.x.abs() * lift + ahead * corner.y * (0.31 - 0.21 * corner.x.abs());
        let p = middle + wing * size;
        s.at[i] = p.to_array();
        s.normal[i] = [0, 127, 0, 0];
        s.uv[i] = [0.0; 2];
    }
    s
}

struct Shot {
    name: &'static str,
    eye: Vec3,
    to: Vec3,
    hour: f32,
    air: Air,
    extra: fn(&Shot, &mut Pool, &mut Vec<CarLamps>),
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, out, only @ ..] = args.as_slice() else { panic!("pictures <city export> <folder> [name ...]") };
    let (folder, out) = (Path::new(folder), Path::new(out));
    fs::create_dir_all(out).unwrap();
    let city = City::read(folder).unwrap();
    let world = World::from_city(&city);
    let lamps = city.tiles.iter().flat_map(|t| &t.lamps).map(|l| Vec2::new(l.bulb[0], l.bulb[2])).collect();
    let town = Town { city, world, lamps };
    let roads = Roads::read(folder).unwrap();
    let boards = signs::read(include_str!("../../../assets/sky/signs.json")).unwrap();
    let layout = signals::layout(&town.city, &roads);
    let before = std::time::Instant::now();
    let signs = signs::build(&town.city, &town.world, &roads, &boards, &layout);
    let a = &signs.atlas;
    println!(
        "signs {:?} in {:?}, atlas {} x {}, {} poles, {} heads",
        signs.count,
        before.elapsed(),
        a.width,
        a.height,
        layout.poles.len(),
        layout.heads.len()
    );
    let asked = |name: &str| only.iter().any(|n| name.starts_with(n.as_str()));
    if only.is_empty() || asked("atlas") {
        let px: Vec<u8> = a.levels[0].chunks(4).flat_map(|p| if p[3] == 0 { [90, 40, 90] } else { [p[0], p[1], p[2]] }).collect();
        png(&out.join("atlas.png"), a.width as usize, a.height as usize, &px);
    }
    if asked("cost") {
        cost(&layout, a);
    }
    let skyline = far::skyline(&town.city);
    let sea = far::sea_things();

    let clear = Air { cloud: 0.35, wind: Vec2::new(3.0, 1.0), ..Air::default() };
    let wet = Air { cloud: 0.92, rain: 0.6, wet: 1.0, puddles: 0.8, wind: Vec2::new(4.0, 3.0), ..Air::default() };
    let shots = shots(&roads, &signs.solids, clear, wet);
    for shot in shots.iter().filter(|s| only.is_empty() || asked(s.name)) {
        let cam = Camera::new(shot.eye, shot.to);
        let seconds = 12.3;
        let mut pool = Pool::default();
        let mut cars = Vec::new();
        (shot.extra)(shot, &mut pool, &mut cars);
        let look = look(shot.hour, &shot.air);
        let mut burning: Vec<_> = cars.iter().filter_map(|c| c.flash(seconds, look.night)).collect();
        burning.truncate(4);
        let light = Light {
            spots: pool.spots(cam.eye, &burning),
            drift: Vec4::new(3.7, 1.9, 0.0, 0.0),
            drops: Vec3::new(0.2, 0.6, 0.1).extend(look.rain),
            fall: Vec3::new(shot.air.wind.x, -12.0, shot.air.wind.y),
            filter: 0,
            look,
            room: Vec4::ZERO,
            leaves: Vec4::ZERO,
            grass: Vec4::ZERO,
            bare: Vec4::ZERO,
        };
        let axes = [cam.right, cam.up];
        let mut moving = Shape::default();
        let dark = look.night.max(look.lamps * 0.5);
        for c in &cars {
            c.draw(seconds, dark, cam.eye, axes, a, &mut moving);
        }
        layout.light(&layout.lamps(&Signals::default(), seconds), seconds, look.night, cam.eye, axes, a, &mut moving);
        pool.draw(cam.eye, axes, a, &mut moving);
        fx::halo(&mut moving, cam.eye, far::BEACON, 11.0, [255, 246, 214], 0.9 * dark, axes, a);
        if look.flash > 0.0 {
            fx::bolt(&mut moving, cam.eye, Vec2::new(cam.ahead.x + 0.1, cam.ahead.z).normalize(), 5, 1.0, a);
        }
        let mut scene = Scene::default();
        scene.city(&town.city, cam.eye, look.fog_end.min(330.0));
        for c in &cars {
            let row = |centre: Vec3, size: [f32; 3]| BoxRow {
                centre: centre.to_array(),
                size,
                yaw: c.yaw,
                pitch: 0.0,
                colour: 0,
                flags: 0,
                facade: -1,
            };
            scene.cuboid(
                &row(c.at + Vec3::Y * 0.6, [c.half.x * 2.0, 0.7, c.half.z * 2.0]),
                if c.siren { 0x20242a } else { 0xa83a2e },
                PLAIN,
            );
            scene.cuboid(&row(c.at + Vec3::Y * 1.15 - c.way() * 0.2, [c.half.x * 1.7, 0.5, c.half.z * 1.1]), 0x26343b, GLASS);
        }
        for shape in signs.patches.0.values().chain([&skyline, &sea, &moving]) {
            scene.shape(shape);
        }
        let mut dome = far::dome();
        dome.at.iter_mut().for_each(|p| *p = (Vec3::from(*p) + cam.eye).to_array());
        scene.shape(&dome);
        if look.rain > 0.01 {
            scene.shape(&rain(&light, cam.eye));
        }
        if look.night < 0.75 {
            scene.shape(&birds(cam.eye, 12.3));
        }
        let beam = cars.iter().find(|c| c.beam).map(|c| (c.at + c.way() * c.half.z + Vec3::Y * 0.7, (c.way() - Vec3::Y * 0.1).normalize()));
        let frame = Frame { l: light, eye: cam.eye, seconds: 12.3, beam: beam.filter(|_| dark > 0.0), atlas: a, town: &town };
        println!("{}: {} moving quads", shot.name, moving.quads());
        png(&out.join(format!("{}.png", shot.name)), W * 2, H * 2, &twice(&render(&cam, &frame, &scene)));
    }
}

/// What a frame costs this crate's rules when everything is full.
fn cost(layout: &signals::Layout, atlas: &Atlas) {
    let mut pool = Pool::default();
    let (eye, axes) = (Vec3::new(140.0, 2.0, 120.0), [Vec3::X, Vec3::Y]);
    for i in 0..400 {
        let way = Vec3::new(0.3, 0.0, 0.8);
        pool.burst(Burst::ALL[i % Burst::ALL.len()], eye + Vec3::new((i % 20) as f32 - 10.0, 0.0, 12.0), way, 1.0);
        pool.skid(eye + way * i as f32 * 0.1, eye + way * (i + 1) as f32 * 0.1, 0.11, 0.8);
    }
    let cars = [CarLamps { siren: true, brake: true, blinker: 2, ..car(eye + Vec3::Z * 20.0, 0.3) }; 40];
    let mut shape = Shape::default();
    let mut most = 0;
    const FRAMES: u32 = 2000;
    let before = std::time::Instant::now();
    for i in 0..FRAMES {
        let seconds = i as f64 / 60.0;
        let look = look(i as f32 * 0.01 % 24.0, &Air::default());
        shape.clear();
        cars.iter().for_each(|c| c.draw(seconds, 1.0, eye, axes, atlas, &mut shape));
        layout.light(&layout.lamps(&Signals::default(), seconds), seconds, look.night, eye, axes, atlas, &mut shape);
        pool.step(0.0001, Vec2::ONE);
        pool.draw(eye, axes, atlas, &mut shape);
        let light = Light { spots: pool.spots(eye, &[]), look, ..Light::default() };
        std::hint::black_box((light.block(), shape.clone()));
        most = most.max(shape.quads());
    }
    println!("a full frame: {:?}, {} sprites, {} marks, {most} quads", before.elapsed() / FRAMES, pool.bits(), pool.marks());
}

fn nothing(_: &Shot, _: &mut Pool, _: &mut Vec<CarLamps>) {}

fn car(at: Vec3, yaw: f32) -> CarLamps {
    CarLamps { at, yaw, half: Vec3::new(0.9, 0.72, 2.2), on: true, ..CarLamps::default() }
}
/// Traffic before the camera, with a police car.
fn traffic(shot: &Shot, _: &mut Pool, cars: &mut Vec<CarLamps>) {
    let way = (shot.to - shot.eye).with_y(0.0).normalize();
    let right = Vec3::new(-way.z, 0.0, way.x);
    let foot = shot.eye.with_y(0.0);
    let yaw = way.x.atan2(way.z);
    cars.push(CarLamps { beam: true, brake: true, ..car(foot + way * 9.0, yaw) });
    cars.push(CarLamps { blinker: 1, own: 2, ..car(foot + way * 24.0 + right * 0.4, yaw) });
    cars.push(CarLamps { siren: true, own: 1, ..car(foot + way * 34.0 - right * 7.0, yaw + std::f32::consts::PI) });
    cars.push(CarLamps { own: 4, ..car(foot + way * 58.0 - right * 6.8, yaw + std::f32::consts::PI) });
}
/// Every effect in a row, at three ages, one row behind the other.
fn all_effects(shot: &Shot, pool: &mut Pool, _: &mut Vec<CarLamps>) {
    let way = (shot.to - shot.eye).with_y(0.0).normalize();
    let right = Vec3::new(-way.z, 0.0, way.x);
    for (row, wait) in [(2, 0.5), (1, 0.16), (0, 0.03)] {
        for (i, kind) in Burst::ALL.into_iter().enumerate() {
            let at = shot.eye.with_y(0.2) + way * (7.0 + 5.0 * row as f32) + right * (i as f32 - 5.0) * 1.35;
            let up = if matches!(kind, Burst::Spark | Burst::Dust | Burst::Glass | Burst::Muzzle) { 1.0 } else { 0.0 };
            let aim = match kind {
                Burst::Tracer => right * 1.2 + way * 3.0,
                Burst::Skid => way * 1.5,
                Burst::Muzzle => right,
                _ => Vec3::Y,
            };
            pool.burst(kind, at + Vec3::Y * up, aim, if kind == Burst::Blast { 0.5 } else { 1.0 });
        }
        pool.step(wait, Vec2::new(1.0, 0.0));
    }
}
/// A burning car, one that smokes, and skid marks round the corner.
fn wreck(shot: &Shot, pool: &mut Pool, cars: &mut Vec<CarLamps>) {
    let way = (shot.to - shot.eye).with_y(0.0).normalize();
    let right = Vec3::new(-way.z, 0.0, way.x);
    let foot = shot.eye.with_y(0.0);
    let (a, b) = (foot + way * 12.0 + right * 1.5, foot + way * 17.0 - right * 5.0);
    cars.push(CarLamps { on: false, ..car(a, 0.8) });
    cars.push(CarLamps { on: false, blinker: 2, ..car(b, way.x.atan2(way.z) + 3.0) });
    let line = |t: f32, x: f32| foot + way * (4.0 + t * 0.8) + right * (3.2 - 0.02 * t * t + x);
    for i in 0..14 {
        for x in [-0.7, 0.7] {
            pool.skid(line(i as f32, x), line(i as f32 + 1.0, x), 0.11, 0.75);
        }
    }
    for step in 0..100 {
        if step % 4 == 0 {
            pool.burst(Burst::Flame, a + Vec3::Y * 0.9 + way * 0.8, Vec3::Y * 1.6, 1.0);
            pool.burst(Burst::Smoke, a + Vec3::Y * 1.5 + way * 0.8, Vec3::Y * 1.6, 1.4);
        }
        if step % 9 == 0 {
            pool.burst(Burst::Smoke, b + Vec3::Y * 0.9 - way * 1.5, Vec3::Y * 1.6, 0.5);
        }
        pool.step(1.0 / 30.0, Vec2::new(2.0, 1.0));
    }
}

fn shots(roads: &Roads, solids: &[Obb], clear: Air, wet: Air) -> Vec<Shot> {
    // The busiest junction with signals, from its longest arm.
    let hub = roads.junctions.iter().filter(|j| j.mode == "signal").min_by(|a, b| (a.at().length()).total_cmp(&b.at().length())).unwrap();
    let arms = roads.arms(hub);
    let arm = arms.iter().max_by(|a, b| a.link.length.total_cmp(&b.link.length)).unwrap();
    let right = oc_sky::roads::right(arm.way);
    let from = hub.at() - arm.way * (arm.stand + 26.0) + right * (arm.kerb * 0.45);
    let street = (Vec3::new(from.x, 2.6, from.y), Vec3::new(hub.x, 3.4, hub.z));
    let walk = hub.at() - arm.way * (arm.stand + 60.0) + right * (arm.kerb + 1.6);
    let shops = (
        Vec3::new(walk.x, 1.9, walk.y),
        Vec3::new(walk.x + arm.way.x * 30.0 + right.x * 9.0, 4.2, walk.y + arm.way.y * 30.0 + right.y * 9.0),
    );
    let quay = (Vec3::new(QUAY - 14.0, 3.2, -90.0), Vec3::new(QUAY + 90.0, 6.0, -140.0));
    let roof = (Vec3::new(330.0, 95.0, 110.0), Vec3::new(500.0, 74.0, 215.0));
    let down = (Vec3::new(-330.0, 70.0, 20.0), Vec3::new(300.0, 30.0, 180.0));
    let row = (Vec3::new(88.0, 2.0, 121.0), Vec3::new(76.0, 3.6, 139.6));
    let motel = (Vec3::new(-377.0, 2.2, -140.0), Vec3::new(-373.8, 7.0, -166.0));
    let corner = hub.at() + right * (arm.kerb + 3.0) - arm.way * (arm.stand + 9.0);
    let corner = (Vec3::new(corner.x, 1.8, corner.y), Vec3::new(hub.x + arm.way.x * 14.0, 3.2, hub.z + arm.way.y * 14.0));
    let quiet = roads.junctions.iter().filter(|j| j.mode == "stop").min_by(|a, b| (a.at().length()).total_cmp(&b.at().length())).unwrap();
    let arms = roads.arms(quiet);
    let side = arms.iter().find(|a| signs::must_give_way(&quiet.mode, a, &arms)).unwrap();
    let at = quiet.at() - side.way * (side.stand + 9.0) + oc_sky::roads::right(side.way) * (side.kerb * 0.4);
    let stop = (Vec3::new(at.x, 1.8, at.y), Vec3::new(quiet.x, 1.9, quiet.z) + Vec3::new(-side.way.y, 0.0, side.way.x) * 4.0);
    // Before the first two billboards.
    let boards: Vec<_> = solids.iter().filter(|o| (o.half.x - 5.0).abs() < 0.01 && (o.half.y - 2.2).abs() < 0.01).collect();
    let before = |i: usize| (boards[i].centre + boards[i].axes.z_axis * 22.0 - Vec3::Y * 3.0, boards[i].centre);
    let west = (Vec3::new(-330.0, 14.0, 20.0), Vec3::new(-600.0, 24.0, -20.0));
    let storm = Air { rain: 1.0, storm: 1.0, cloud: 1.0, fog: 0.14, wind: Vec2::new(9.0, 7.0), ..wet };
    let mist = Air { fog: 1.0, cloud: 0.55, ..Air::default() };
    let shot = |name, (eye, to): (Vec3, Vec3), hour, air, extra| Shot { name, eye, to, hour, air, extra };
    vec![
        shot("street-10", street, 10.0, clear, traffic),
        shot("street-18", street, 18.1, clear, traffic),
        shot("street-23", street, 23.0, clear, traffic),
        shot("street-23-rain", street, 23.0, wet, traffic),
        shot("street-14-storm", street, 14.0, Air { flash: 0.7, ..storm }, traffic),
        shot("street-08-fog", street, 8.0, mist, traffic),
        shot("street-15-wet", street, 15.0, Air { rain: 0.0, cloud: 0.5, ..wet }, nothing),
        shot("shops-12", shops, 12.0, clear, nothing),
        shot("shops-21", shops, 20.5, clear, nothing),
        shot("shops-03", shops, 3.0, clear, nothing),
        shot("quay-06", quay, 6.3, clear, nothing),
        shot("quay-13", quay, 13.0, clear, nothing),
        shot("quay-22", quay, 22.0, clear, nothing),
        shot("roof-11", roof, 11.0, clear, nothing),
        shot("roof-18", roof, 17.8, clear, nothing),
        shot("roof-22", roof, 22.0, clear, nothing),
        shot("down-11", down, 11.0, clear, nothing),
        shot("down-22", down, 22.0, clear, nothing),
        shot("row-12", row, 12.0, clear, nothing),
        shot("row-21", row, 20.5, clear, nothing),
        shot("row-21-rain", row, 20.5, wet, nothing),
        shot("motel-22", motel, 22.0, clear, nothing),
        shot("corner-13", corner, 13.0, clear, nothing),
        shot("corner-22", corner, 22.0, clear, nothing),
        shot("stop-09", stop, 9.0, clear, nothing),
        shot("board-15", before(0), 15.0, clear, nothing),
        shot("board-22", before(1), 22.0, clear, nothing),
        shot("board-roof", before(boards.len() - 1), 16.0, clear, nothing),
        shot("west-18", west, 17.7, clear, nothing),
        shot("fx-12", street, 12.0, clear, all_effects),
        shot("fx-22", street, 22.0, clear, all_effects),
        shot("wreck-15", street, 15.0, clear, wreck),
        shot("wreck-22", street, 22.0, clear, wreck),
    ]
}
