//! The rules that matter, without Bevy; all but one without the city export.

use crate::{
    Roll, art, far,
    fx::{self, BITS, Burst, CarLamps, LIGHTS, MARKS, Pool, Spot},
    look::{self, Air, look, smooth},
    mesh::{Paint, Shape, code, facing, rgb},
    roads::{Arm, Link, Roads, street_name},
    signals::{self, Shows},
    signs,
    snow::{PRINTS, RUTS, Tracks},
    wants::{BLOCK, Beam, Junction, Lamp, Light, Picture, SPOTS, Season, Walk},
    weather::{Kind, Saved, Skies},
};
use glam::{Vec2, Vec3, Vec4};
use oc_city::{
    collide::World,
    export::{BoxRow, City},
};

const SIGNS: &str = include_str!("../../../assets/sky/signs.json");
const ACROSS: &str = include_str!("../../../assets/sky/signs-larkhaven.json");
const RETRO: &str = include_str!("../../../assets/sky/retro.wesl");
const SKY: &str = include_str!("../../../assets/sky/sky.wesl");
const WATER: &str = include_str!("../../../assets/water/water.wesl");

fn close(a: Vec3, b: [f32; 3], by: f32) -> bool {
    (a - Vec3::from(b)).abs().max_element() < by
}

// ---- the look -----------------------------------------------------------------------------------------------------------

#[test]
fn the_look_never_jumps_midnight_included() {
    let rain = Air { cloud: 0.9, rain: 0.6, wet: 1.0, puddles: 0.5, ..Air::default() };
    let snow = Air { cloud: 0.9, snow: 0.7, cover: 1.0, cold: 1.0, ..Air::default() };
    let rows = |hour: f32, air: &Air| {
        let mut rows = look(hour, air).rows();
        // Metres and colours have different measures.
        (rows[4].w, rows[5].w) = (rows[4].w / 500.0, rows[5].w / 100.0);
        rows
    };
    for air in [Air::default(), Air { cloud: 0.5, ..Air::default() }, rain, snow, Air { fog: 1.0, cloud: 0.55, ..Air::default() }] {
        // 0.6 real seconds.
        const STEP: f32 = 0.005;
        let mut last = rows(24.0 - STEP, &air);
        for i in 0..4800 {
            let hour = i as f32 * STEP;
            let now = rows(hour, &air);
            for (k, (a, b)) in last.iter().zip(&now).enumerate() {
                let jump = (*a - *b).abs().max_element();
                assert!(jump < 0.08 && b.is_finite(), "row {k} jumps by {jump} at {hour}");
            }
            last = now;
        }
    }
}

#[test]
fn day_dusk_and_night_look_as_they_did() {
    let at = |hour: f32| look(hour, &Air::default());
    let (day, dusk, night) = (at(12.0), at(17.918), at(0.0));
    assert!(close(day.light, [0.66, 0.60, 0.48], 0.01) && close(day.fog, [0.70, 0.78, 0.84], 0.01) && day.night == 0.0);
    assert!(close(dusk.light, [0.62, 0.32, 0.20], 0.03) && close(dusk.fog, [0.86, 0.52, 0.40], 0.03));
    assert!(close(night.light, [0.10, 0.13, 0.22], 0.01) && close(night.zenith, [0.02, 0.03, 0.09], 0.01) && night.night == 1.0);
    assert_eq!((day.fog_end, night.fog_end), (520.0, 430.0));
    // Every hour keeps the light where the city's shadows were baked.
    assert!([day, dusk, night].iter().all(|l| l.light_way == look::baked_light()));
}

#[test]
fn a_day_lasts_48_minutes() {
    let (mut day, mut hour) = (0, look::FIRST_HOUR);
    for _ in 0..48 * 60 * 32 {
        look::tick(&mut day, &mut hour, 1.0 / 32.0);
    }
    assert!(day == 1 && (hour - look::FIRST_HOUR).abs() < 0.1, "day {day}, {hour}");
}

#[test]
fn lamps_windows_and_shops_keep_their_hours() {
    let at = |hour: f32| look(hour, &Air::default());
    assert_eq!((at(12.0).lamps, at(22.0).lamps), (0.0, 1.0));
    let storm = Air { cloud: 1.0, rain: 1.0, storm: 1.0, ..Air::default() };
    assert!(look(13.0, &storm).lamps > 0.9, "a storm at noon turns the lamps on");
    assert!(look(13.0, &Air::of("snow").unwrap()).lamps > 0.9, "and so does snow");
    assert_eq!(look(13.0, &Air { cover: 1.0, cold: 1.0, ..Air::default() }).lamps, 0.0, "not when it only lies there");
    assert!(at(3.0).windows < 0.5 * at(20.0).windows);
    // 9 to 21, 6 to 1, 9 to 17 and 11 to 24.
    assert_eq!(at(12.0).shops, [1.0; 4]);
    assert_eq!(at(0.5).shops, [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(at(4.0).shops, [0.0; 4]);
}

// ---- the weather --------------------------------------------------------------------------------------------------------

#[test]
fn a_seed_gives_the_same_weather_at_any_frame_rate() {
    let plan = |seed: u64, frame: f32| {
        let (mut skies, mut strikes, mut kinds) = (Skies::new(seed), Vec::new(), Vec::new());
        for _ in 0..240 {
            for _ in 0..(30.0 / frame) as usize {
                skies.advance(frame, &mut strikes);
            }
            kinds.push(skies.kind());
        }
        (kinds, strikes, skies.air())
    };
    let (fast, slow) = (plan(7, 1.0 / 64.0), plan(7, 1.0 / 8.0));
    assert!(fast == slow);
    assert_ne!(fast.0, plan(8, 0.125).0);
}

#[test]
fn every_weather_comes_and_changes_slowly() {
    // Without a winter there is no snow, and in one there is nothing else to fall.
    for (season, never) in [(Season::Mild, &[Kind::Snow][..]), (Season::Winter, &[Kind::Rain, Kind::Storm][..])] {
        let mut skies = Skies::new(1704);
        skies.set_season(season);
        let mut seen = Vec::new();
        let mut last = skies.air();
        // Ten hours of play.
        for _ in 0..10 * 3600 * 4 {
            skies.advance(0.25, &mut Vec::new());
            let air = skies.air();
            for (a, b) in [
                (last.cloud, air.cloud),
                (last.rain, air.rain),
                (last.fog, air.fog),
                (last.storm, air.storm),
                (last.wet, air.wet),
                (last.puddles, air.puddles),
                (last.snow, air.snow),
                (last.cover, air.cover),
                (last.cold, air.cold),
            ] {
                assert!((0.0..=1.0).contains(&b) && (a - b).abs() < 0.03, "{a} to {b}");
            }
            assert!(air.wind.length() < 35.0 && (0.0..=1.0).contains(&air.flash));
            if !seen.contains(&skies.kind()) {
                seen.push(skies.kind());
            }
            last = air;
        }
        assert!(seen.len() == Kind::ALL.len() - never.len() && never.iter().all(|k| !seen.contains(k)), "{season:?}: {seen:?}");
    }
}

/// Lets so many seconds pass.
fn wait(skies: &mut Skies, seconds: u32) {
    (0..seconds * 4).for_each(|_| skies.advance(0.25, &mut Vec::new()));
}

#[test]
fn snow_comes_seldom_by_itself_and_takes_the_place_of_rain() {
    // A day and an hour of play in each season, and how often it began to rain and to snow in them.
    let falls = |season: Season| {
        let mut skies = Skies::new(9);
        skies.set_season(season);
        let (mut rains, mut snows, mut last) = (0, 0, skies.kind());
        for _ in 0..25 * 1200 {
            wait(&mut skies, 3);
            let now = skies.kind();
            if now != last {
                rains += matches!(now, Kind::Rain | Kind::Storm) as u32;
                snows += (now == Kind::Snow) as u32;
            }
            last = now;
        }
        (rains, snows)
    };
    let (mild, rare, winter) = (falls(Season::Mild), falls(Season::Rare), falls(Season::Winter));
    assert!(mild.0 > 30 && mild.1 == 0, "{mild:?}");
    assert!((2..=8).contains(&rare.1) && rare.1 * 3 < rare.0, "{rare:?}");
    assert!(winter.0 == 0 && winter.1 > 20, "{winter:?}");
}

#[test]
fn snow_settles_slowly_and_melts_into_a_wet_road() {
    let mut skies = Skies::new(3);
    skies.set_season(Season::Rare);
    skies.order(Kind::Snow, 30.0, true);
    wait(&mut skies, 60);
    let soon = skies.air();
    assert!(soon.snow == 0.7 && soon.rain == 0.0 && soon.cold == 1.0 && (0.05..0.4).contains(&soon.cover), "{soon:?}");
    wait(&mut skies, 240);
    assert_eq!(skies.air().cover, 1.0);

    // Under a clear sky it is gone in ten minutes or so.
    skies.order(Kind::Clear, 30.0, true);
    wait(&mut skies, 240);
    let half = skies.air();
    assert!((0.3..0.8).contains(&half.cover) && half.snow == 0.0 && half.wet > 0.3, "{half:?}");
    wait(&mut skies, 420);
    assert_eq!((skies.air().cover, skies.air().cold), (0.0, 0.0));

    // In a winter it stays for the next one.
    skies.set_season(Season::Winter);
    skies.order(Kind::Snow, 0.0, true);
    assert_eq!(skies.air().cover, 1.0, "at once is at once");
    skies.order(Kind::Clear, 30.0, true);
    wait(&mut skies, 900);
    assert!(skies.air().cover > 0.6 && skies.air().cold == 1.0);
    // Unless it is ordered away: then the road is dry as well.
    assert!(skies.air().wet > 0.3);
    skies.order(Kind::Clear, 0.0, true);
    assert_eq!((skies.air().cover, skies.air().wet, skies.air().puddles), (0.0, 0.0, 0.0));
}

#[test]
fn whoever_wants_no_snow_gets_none_but_what_was_ordered() {
    let lies = Saved { kind: Kind::Snow, wet: 0.3, puddles: 0.0, cover: 0.8 };
    let mut skies = Skies::resume(5, lies);
    assert_eq!(skies.saved(), lies);
    assert!(skies.air().snow > 0.6 && skies.air().cover == 0.8, "a save brings its snow back");
    skies.set_season(Season::Mild);
    wait(&mut skies, 60);
    assert!(skies.kind() == Kind::Overcast && skies.air().snow == 0.0);
    wait(&mut skies, 60);
    assert_eq!(skies.air().cover, 0.0, "and it is soon gone");
    // A mission has its own reasons.
    skies.order(Kind::Snow, 5.0, true);
    skies.set_season(Season::Mild);
    wait(&mut skies, 30);
    assert_eq!(skies.kind(), Kind::Snow);

    let old: Saved = serde_json::from_str(r#"{"kind": "rain", "wet": 0.5, "puddles": 0.1}"#).unwrap();
    assert_eq!(old.cover, 0.0, "a save from before there was snow");
}

#[test]
fn rain_wets_the_road_and_a_storm_throws_lightning() {
    let mut skies = Skies::new(3);
    let mut strikes = Vec::new();
    let mut wait = |skies: &mut Skies, seconds: u32| {
        strikes.clear();
        (0..seconds * 4).for_each(|_| skies.advance(0.25, &mut strikes));
        strikes.clone()
    };
    skies.order(Kind::Rain, 5.0, true);
    assert!(wait(&mut skies, 120).is_empty());
    assert!(skies.air().wet > 0.9 && skies.air().puddles > 0.1);

    skies.order(Kind::Storm, 5.0, true);
    let struck = wait(&mut skies, 300);
    assert!((10..100).contains(&struck.len()), "{} strikes", struck.len());
    assert!(struck.iter().all(|s| (250.0..=6250.0).contains(&s.distance) && s.flash(s.seconds) > 0.1 && s.flash(s.seconds + 1.0) < 0.01));
    assert_eq!(skies.kind(), Kind::Storm, "an order holds");

    let mut later = Skies::resume(9, skies.saved());
    assert!(later.air().rain == 1.0 && later.air().wet == skies.air().wet);
    later.order(Kind::Clear, 5.0, true);
    wait(&mut later, 1500);
    assert!(later.air().wet < 0.05 && later.air().rain == 0.0);
}

// ---- effects ------------------------------------------------------------------------------------------------------------

#[test]
fn the_pool_keeps_its_caps_and_empties() {
    let atlas = art::Faces::default().pack();
    let mut pool = Pool::default();
    for i in 0..3000 {
        let kind = Burst::ALL[i % Burst::ALL.len()];
        pool.burst(kind, Vec3::new(i as f32 * 0.01, 0.0, 5.0), Vec3::Y, 2.0);
        if i % 50 == 0 {
            pool.step(1.0 / 60.0, Vec2::ONE);
        }
        assert!(pool.bits() <= BITS && pool.marks() <= MARKS && pool.lights() <= LIGHTS);
    }
    assert_eq!((pool.bits(), pool.marks()), (BITS, MARKS));
    let draw = |pool: &Pool| {
        let mut out = Shape::default();
        pool.draw(Vec3::Y, [Vec3::X, Vec3::Y], &atlas, &mut out);
        out
    };
    let full = draw(&pool);
    assert!(full.quads() <= BITS + MARKS && full.at.iter().flatten().all(|v| v.is_finite()));
    for _ in 0..1000 {
        pool.step(0.1, Vec2::ONE);
    }
    assert_eq!((pool.bits(), pool.lights(), draw(&pool).quads()), (0, 0, 0), "nothing stays for ever");
}

#[test]
fn a_firework_is_a_wide_ball_that_lights_the_beach_and_costs_less_in_the_smallest_picture() {
    let atlas = art::Faces::default().pack();
    let (at, eye) = (Vec3::Y * 90.0, Vec3::new(0.0, 1.5, 100.0));
    for (fine, bits, most) in [(true, 72, 256), (false, 30, 100)] {
        let mut pool = Pool::default();
        pool.firework(at, 0x62b8ff, 1.0, fine, 1.0);
        assert_eq!((pool.bits(), pool.lights()), (bits, 1));
        let [place, light] = pool.spots(eye, &[])[0];
        assert!(place.w > at.distance(eye) + 50.0 && light.z > 0.8 && light.z > 2.0 * light.x, "blue, as far as the beach");
        // Its stars fly about twenty metres in that time, and the shine round them is gone.
        (0..84).for_each(|_| pool.step(1.0 / 60.0, Vec2::ZERO));
        let mut out = Shape::default();
        pool.draw(eye, [Vec3::X, Vec3::Y], &atlas, &mut out);
        let (low, high) = out.bounds();
        assert!((26.0..52.0).contains(&(high.x - low.x)) && low.y > 55.0 && high.y < 120.0, "{low} {high}");
        // A whole evening of them, one every 0.9 seconds.
        for i in 0..600 {
            if i % 54 == 0 {
                pool.firework(at, 0xff5a4a, 1.8, fine, 1.0);
            }
            pool.step(1.0 / 60.0, Vec2::ZERO);
            assert!(pool.bits() <= most && pool.lights() <= 2);
        }
    }
    let mut pool = Pool::default();
    pool.firework(at, 0xffffff, 0.12, true, 1.0);
    assert_eq!((pool.bits(), pool.lights()), (1, 0), "the spark that climbs");
}

#[test]
fn smoke_is_thin_before_the_camera_and_never_hides_most_of_the_picture() {
    let atlas = art::Faces::default().pack();
    // The camera looks along -Z.
    let eye = Vec3::Y * 1.7;
    let draw = |pool: &Pool, soft: bool| {
        let mut out = Shape { soft, ..Shape::default() };
        pool.draw(eye, [Vec3::X, Vec3::Y], &atlas, &mut out);
        out
    };
    for soft in [false, true] {
        let solid = |deep: f32| {
            let mut pool = Pool::default();
            pool.burst(Burst::Smoke, eye - Vec3::Z * deep, Vec3::Y * 0.2, 2.0);
            pool.step(1.0, Vec2::ZERO);
            draw(&pool, soft).normal.first().map_or(0, |n| n[3])
        };
        assert_eq!((solid(-3.0), solid(1.0)), (0, 0), "none behind the camera or at it");
        assert!(solid(3.0) > 0 && solid(3.0) * 2 < solid(5.0) && solid(5.0) < solid(8.0), "{} {} {}", solid(3.0), solid(5.0), solid(8.0));
        assert!(solid(8.0) > 80, "smoke farther off stays thick");
    }

    // In the middle of the blackest cloud.
    let (mut pool, mut roll) = (Pool::default(), Roll(3));
    for _ in 0..400 {
        let off = Vec3::new(roll.both() * 10.0, roll.both() * 4.0, roll.both() * 10.0);
        pool.burst(Burst::Smoke, eye + off, Vec3::Y * 0.2, 4.0);
    }
    pool.step(1.5, Vec2::ZERO);
    for soft in [false, true] {
        let cloud = draw(&pool, soft);
        let mut hidden = 0.0;
        for i in 0..32 * 18 {
            let ray = Vec2::new(((i % 32) as f32 - 15.5) / 9.0, ((i / 32) as f32 - 8.5) / 9.0) * 0.57;
            let covers = cloud.at.chunks(4).zip(cloud.normal.chunks(4)).filter(|(at, _)| {
                let (a, c) = (Vec3::from(at[0]), Vec3::from(at[2]));
                let (middle, half) = (a.midpoint(c) - eye, (c.x - a.x) / 2.0);
                (ray * -middle.z).distance(middle.truncate()) < half * 0.9
            });
            // The dots of all puffs are the same pixels; blended ones each hide a share of what the last one left.
            let all = covers.map(|(_, n)| n[0][3] as f32 / 127.0);
            let one = if soft { 1.0 - all.map(|a| 1.0 - a).product::<f32>() } else { all.fold(0.0, f32::max) };
            hidden += one / (32.0 * 18.0);
        }
        assert!((0.3..0.45).contains(&hidden), "soft {soft}: {hidden}");
    }
}

/// Blended, every step in the picture of a glow is a step on the screen.
#[test]
fn a_glow_has_no_squares() {
    let atlas = art::Faces::default().pack();
    let [u0, v0, u1, v1] = atlas.sprite(art::Sprite::Halo);
    let texel = |u: f32, v: f32| {
        let (x, y) = ((u * atlas.width as f32) as usize, (v * atlas.height as f32) as usize);
        atlas.levels[0][(y * atlas.width as usize + x) * 4 + 3] as i32
    };
    let wide = ((u1 - u0) * atlas.width as f32).round() as i32;
    let across: Vec<i32> = (0..wide).map(|i| texel(u0 + (i as f32 + 0.5) / atlas.width as f32, (v0 + v1) / 2.0)).collect();
    let step = across.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
    assert!(across.iter().any(|a| *a > 230) && step <= 16, "up to {step} of 255 from one texel to the next");
}

#[test]
fn what_is_blended_is_drawn_from_the_back_and_marks_first() {
    let mut out = Shape::default();
    for (z, code) in [(3.0, code::GLOW), (9.0, code::PUFF), (1.0, code::MARK), (6.0, code::PUFF), (4.0, code::MARK)] {
        out.quad([Vec3::Z * z; 4], Vec3::Y, [0.0; 4], Paint::new(0xffffff, code));
    }
    let (before, mut order) = (out.index.clone(), Vec::new());
    out.sort(Vec3::ZERO, &mut order);
    let quads: Vec<u32> = out.index.chunks(6).map(|q| q[0] / 4).collect();
    assert_eq!(quads, [2, 4, 1, 3, 0]);
    let whole = |index: &[u32]| {
        let mut all: Vec<Vec<u32>> = index.chunks(6).map(<[u32]>::to_vec).collect();
        all.sort();
        all
    };
    assert_eq!(whole(&out.index), whole(&before), "the same triangles");
    // Of what stays where it is the solid part is drawn as ever.
    let mut patch = Shape::default();
    for (x, code) in [(1.0, code::SIGN), (2.0, code::NIGHT), (3.0, code::LIT), (4.0, code::MIRROR), (5.0, code::PUFF)] {
        patch.quad([Vec3::X * x; 4], Vec3::Y, [0.0; 4], Paint::new(0xffffff, code));
    }
    let sheer = patch.take_sheer();
    for (shape, xs) in [(&patch, vec![1.0, 3.0]), (&sheer, vec![2.0, 4.0, 5.0])] {
        assert_eq!(shape.at.chunks(4).map(|q| q[0][0]).collect::<Vec<_>>(), xs);
        assert_eq!(shape.index, (0..xs.len() as u32).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| 4 * q + k)).collect::<Vec<_>>());
        assert!([shape.at.len(), shape.normal.len(), shape.uv.len(), shape.colour.len()] == [4 * xs.len(); 4]);
    }
    // Every branch that lets something through asks the same two functions, and has its code in the list.
    let body = SKY.split_once("@fragment").unwrap().1;
    assert_eq!((body.matches("if (left_out(").count(), body.matches("return sheer(").count()), (4, 4));
    assert!(["MIRROR)", "GLOW || in.code == NIGHT)", "PUFF || in.code == MARK)", "MIST)"].iter().all(|c| {
        let (_, branch) = body.split_once(&format!("    if (in.code == {c} {{\n")).unwrap();
        branch.split_once("\n    }\n").unwrap().0.contains("return sheer(")
    }));
    assert!(SKY.contains("select(threshold > cover, (cover < 0.004), (look.grid.w > 0.5))"));
}

#[test]
fn a_tracer_ends_where_the_shot_did_and_rubber_fades() {
    let atlas = art::Faces::default().pack();
    let (from, way) = (Vec3::new(1.0, 1.5, 2.0), Vec3::new(12.0, 1.0, -30.0));
    let draw = |pool: &Pool| {
        let mut out = Shape::default();
        pool.draw(Vec3::new(5.0, 2.0, 5.0), [Vec3::X, Vec3::Y], &atlas, &mut out);
        out
    };
    let mut pool = Pool::default();
    pool.burst(Burst::Tracer, from, way, 1.0);
    let line = draw(&pool);
    assert!(line.at.iter().any(|p| Vec3::from(*p).distance(from + way) < 0.2));

    // One right past the eye stays a thin line there.
    let (eye, mut pool) = (Vec3::new(5.0, 2.0, 5.0), Pool::default());
    pool.burst(Burst::Tracer, eye + Vec3::new(0.3, 0.0, 20.0), Vec3::NEG_Z * 80.0, 1.0);
    let near: Vec<Vec3> = draw(&pool).at.iter().map(|p| Vec3::from(*p)).filter(|p| p.distance(eye) < 1.0).collect();
    assert!(!near.is_empty() && near.iter().all(|p| (p.x - eye.x - 0.3).hypot(p.y - eye.y) < 0.004), "{near:?}");

    let mut pool = Pool::default();
    pool.skid(Vec3::ZERO, Vec3::Z, 0.11, 0.8);
    let solid = |pool: &Pool| draw(pool).normal.first().map_or(0, |n| n[3]);
    let new = solid(&pool);
    (0..30).for_each(|_| pool.step(1.0, Vec2::ZERO));
    let old = solid(&pool);
    (0..15).for_each(|_| pool.step(1.0, Vec2::ZERO));
    assert!(new > old && old > 0 && solid(&pool) == 0, "{new}, {old}");
}

#[test]
fn tracks_in_the_snow_keep_their_caps_and_close() {
    let atlas = art::Faces::default().pack();
    let seen = |tracks: &Tracks, eye: Vec3, cover: f32| {
        let mut out = Shape::default();
        tracks.draw(eye, cover, &atlas, &mut out);
        out
    };
    let mut tracks = Tracks::default();
    for i in 0..500 {
        let at = Vec3::Z * (i as f32 * 0.1);
        tracks.rut(at, at + Vec3::Z * 3.0, 0.11);
        tracks.print(at, Vec3::Z, i % 2 == 0);
    }
    assert_eq!(tracks.count(), [RUTS, PRINTS], "the oldest made room");
    let eye = Vec3::new(0.0, 1.7, 45.0);
    let (much, little) = (seen(&tracks, eye, 1.0), seen(&tracks, eye, 0.4));
    assert!(much.quads() == RUTS + PRINTS && much.normal[0][3] > little.normal[0][3], "{} quads", much.quads());
    assert_eq!((seen(&tracks, eye, 0.2).quads(), seen(&tracks, eye + Vec3::X * 200.0, 1.0).quads()), (0, 0));
    // Lying snow keeps them for minutes, falling snow closes them soon.
    let after = |seconds: u32, snow: f32| {
        let mut tracks = tracks.clone();
        (0..seconds * 10).for_each(|_| tracks.step(0.1, snow));
        seen(&tracks, eye, 1.0).quads()
    };
    assert!(after(100, 0.0) > 0 && after(100, 0.7) == 0 && after(250, 0.0) == 0);

    // Left and right of the way, as long as a shoe, with the toe in front.
    let mut two = Tracks::default();
    two.print(Vec3::ZERO, Vec3::Z * 0.7, true);
    two.print(Vec3::Z * 0.7, Vec3::Z * 0.7, false);
    let out = seen(&two, eye.with_z(0.0), 1.0);
    let middle = |i: usize| out.at[i * 4..][..4].iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / 4.0;
    // Who looks along Z has X on the left.
    assert!((middle(0).x - 0.1).abs() < 0.01 && (middle(1).x + 0.1).abs() < 0.01, "{} {}", middle(0), middle(1));
    assert!(out.at[2][2] - out.at[0][2] > 0.25 && out.uv[2][1] < out.uv[0][1]);
}

#[test]
fn rain_splashes_outside_only_and_the_best_lights_are_kept() {
    let mut pool = Pool::default();
    pool.rain(Vec3::Y, Vec3::Z, 1.0, 0.05, |_| None);
    assert_eq!(pool.bits(), 0);
    pool.rain(Vec3::Y, Vec3::Z, 1.0, 0.05, |_| Some(0.16));
    assert!(pool.bits() > 0);

    let many: Vec<Spot> = (1..12).map(|i| Spot::now(Vec3::X * i as f32 * 10.0, 8.0, Vec3::ONE)).collect();
    let kept = pool.spots(Vec3::ZERO, &many);
    assert_eq!(kept.map(|s| s[0].x), [10.0, 20.0, 30.0, 40.0]);
}

#[test]
fn a_beam_is_seen_from_the_side_and_flashes_only_into_the_eye() {
    let atlas = art::Faces::default().pack();
    let beam = Beam { at: Vec3::Y * 24.0, glass: 1.5, way: Vec3::X, long: 130.0, colour: 0xfff2c4 };
    let seen = |eye: Vec3| {
        let mut out = Shape::default();
        fx::beam(&mut out, eye, &beam, 1.0, [Vec3::X, Vec3::Y], &atlas);
        out
    };
    let beside = seen(Vec3::new(0.0, 2.0, 60.0));
    // It begins at the glass and ends where it is no longer seen.
    let along = |f: fn(f32, f32) -> f32, from: f32| beside.at.iter().map(|p| p[0]).fold(from, f);
    assert!((along(f32::min, 999.0) - 1.5).abs() < 0.1 && (along(f32::max, 0.0) - 131.5).abs() < 0.1);
    assert!(beside.at.iter().all(|p| (p[1] - 24.0).abs() < 8.0));
    // One picture more where it points at somebody, and none that hides the view there.
    let into = seen(Vec3::new(90.0, 20.0, 0.0));
    assert_eq!(into.quads(), beside.quads() + 1);
    assert_eq!((fx::dazzles(&beam, Vec3::new(0.0, 2.0, 60.0)), fx::dazzles(&beam, Vec3::new(90.0, 24.0, 0.0))), (0.0, 1.0));
}

#[test]
fn a_siren_flashes_one_side_at_a_time() {
    let mut seen = [false; 2];
    for i in 0..200 {
        let [left, right] = fx::siren(i as f64 * 0.01, 5);
        assert!(left * right == 0.0);
        (seen[0], seen[1]) = (seen[0] || left > 0.0, seen[1] || right > 0.0);
    }
    assert_eq!(seen, [true; 2]);
    let car = CarLamps { half: Vec3::ONE, siren: true, own: 5, ..CarLamps::default() };
    let light = (0..100).find_map(|i| car.flash(i as f64 * 0.01, 1.0)).unwrap();
    assert!(light.colour.z > light.colour.x * 3.0, "blue");
    assert!((0..100).all(|i| CarLamps { siren: false, ..car }.flash(i as f64 * 0.01, 1.0).is_none()));
}

// ---- signals and signs --------------------------------------------------------------------------------------------------

#[test]
fn signals_never_let_two_streets_go() {
    let goes = |l: Lamp| matches!(l, Lamp::Green | Lamp::Amber);
    for id in ["j:152.24:129.791", "j:0:0", "a"] {
        let mut green = [0; 2];
        for t in 0..80 {
            let Junction { cars, walk } = signals::cycle(id, t as f64 * 0.5);
            assert!(cars[0] == cars[1] && cars[2] == cars[3] && !(goes(cars[0]) && goes(cars[2])));
            // People cross beside the cars that go their way.
            for (axis, walk) in walk.into_iter().enumerate() {
                assert!(walk == Walk::Stop || cars[axis * 2] == Lamp::Green);
                green[axis] += (walk == Walk::Go) as u32;
            }
        }
        assert_eq!(green, [14, 14]);
    }
    let left = Junction { cars: [Lamp::Left; 4], ..Junction::default() };
    assert_eq!(signals::shines(Shows::Cars(1), &left, 0.0).into_iter().flatten().count(), 2, "red and a green arrow");
}

#[test]
fn the_smaller_road_gives_way() {
    let link = |class: &str| Link {
        id: String::new(),
        street: String::new(),
        class: class.into(),
        from: String::new(),
        to: String::new(),
        length: 1.0,
        stand_start: 0.0,
        stand_end: 0.0,
        line: Vec::new(),
    };
    let (big, small) = (link("arterial"), link("local"));
    let arm = |link, x: f32, y: f32| Arm { link, way: Vec2::new(x, y), stand: 8.0, kerb: 6.0 };
    let gives = |arms: &[Arm]| arms.iter().map(|a| signs::must_give_way("yield", a, arms)).collect::<Vec<_>>();
    assert_eq!(gives(&[arm(&big, 1.0, 0.0), arm(&big, -1.0, 0.0), arm(&small, 0.0, 1.0)]), [false, false, true]);
    // The stem of a T among equals, and one of two equal streets.
    assert_eq!(gives(&[arm(&small, 1.0, 0.0), arm(&small, 0.0, -1.0), arm(&small, -1.0, 0.0)]), [false, true, false]);
    let cross = [arm(&small, 1.0, 0.0), arm(&small, -1.0, 0.0), arm(&small, 0.0, 1.0), arm(&small, 0.0, -1.0)];
    assert_eq!(gives(&cross), [false, false, true, true]);
    assert!(cross.iter().all(|a| signs::must_give_way("stop", a, &cross)));
}

/// Needs the exported city, which `tools/fetch-assets.mjs` fetches.
#[test]
fn no_post_stands_on_a_road_of_the_city() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").exists() {
        eprintln!("SKIPPED: no {}", folder.display());
        return;
    }
    let (city, roads) = (City::read(&folder).unwrap(), Roads::read(&folder).unwrap());
    let signs = signs::build(&city, &World::from_city(&city), &roads, &[], &signals::layout(&city, &roads));
    assert!(signs.count[2] > 100, "{:?}", signs.count);
    for post in &signs.solids {
        let p = Vec2::new(post.centre.x, post.centre.z);
        for link in &roads.links {
            for line in link.line.windows(2) {
                let (a, b) = (Vec2::from(line[0]), Vec2::from(line[1]));
                let t = ((p - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0);
                let away = p.distance(a.lerp(b, t));
                assert!(away > roads.kerb(link), "a post at {p}, {away} m from the middle of {}", link.id);
            }
        }
    }
}

/// The camera behind somebody who walks there came so close to one that its bare back hid a third of the street.
#[test]
fn no_sign_hangs_in_the_way_of_the_camera() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").exists() {
        eprintln!("SKIPPED: no {}", folder.display());
        return;
    }
    let (city, roads) = (City::read(&folder).unwrap(), Roads::read(&folder).unwrap());
    let world = World::from_city(&city);
    let signs = signs::build(&city, &world, &roads, &[], &signals::layout(&city, &roads));
    let mut seen = 0;
    for shape in signs.patches.0.values() {
        for (at, colour) in shape.at.chunks(4).zip(shape.colour.chunks(4)).filter(|(_, c)| c[0][3] == code::CUT) {
            let low = Vec3::from(at[0]).min(Vec3::from(at[2]));
            let over = low.y - world.ground(Vec2::new(low.x, low.z), 0.6, 0.0);
            assert!(over > signs::CLEAR - 0.2, "a sign {over} m over the ground at {low}");
            assert_eq!(colour[0][..3], [255; 3], "its picture has the colours, on the back too");
            seen += 1;
        }
    }
    assert!(seen > 2 * signs.count[2], "{seen}");
}

#[test]
fn every_bus_shelter_has_a_poster_on_both_sides_of_its_panel() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").exists() {
        eprintln!("SKIPPED: no {}", folder.display());
        return;
    }
    let (city, roads) = (City::read(&folder).unwrap(), Roads::read(&folder).unwrap());
    let signs = signs::build(&city, &World::from_city(&city), &roads, &[], &signals::layout(&city, &roads));
    let quads = signs.patches.0.values().flat_map(|s| s.at.chunks(4).zip(s.uv.chunks(4)).zip(s.colour.chunks(4)));
    let quads: Vec<_> = quads.filter(|(_, c)| c[0][3] == code::SIGN).map(|((at, uv), _)| (at, uv[0])).collect();
    let panels: Vec<_> = city.tiles.iter().flat_map(|t| &t.boxes).filter(|b| signs::is_panel(b)).collect();
    assert!(panels.len() > 15, "{}", panels.len());
    for b in panels {
        // Where each poster on it is in the panel's own frame: sideways, up, and before or behind it.
        let (ahead, middle) = (facing(b.yaw), Vec3::from(b.centre));
        let local = |p: &[f32; 3]| {
            let d = Vec3::from(*p) - middle;
            Vec3::new(d.dot(Vec3::new(ahead.z, 0.0, -ahead.x)), d.y, d.dot(ahead))
        };
        let on: Vec<_> = quads.iter().filter(|(at, _)| at.iter().all(|p| local(p).length() < 1.3)).collect();
        assert_eq!(on.len(), 2, "at {middle}");
        assert!(on[0].1 != on[1].1, "the same picture on both sides at {middle}");
        assert!(local(&on[0].0[0]).z * local(&on[1].0[0]).z < 0.0, "both on one side at {middle}");
        let size = Vec3::from(b.size) / 2.0;
        assert!(on.iter().flat_map(|(at, _)| at.iter()).all(|p| {
            let p = local(p).abs();
            p.x < size.x && p.y < size.y && (0.005..0.03).contains(&(p.z - size.z))
        }));
    }
}

#[test]
fn one_sees_through_a_bus_shelter_and_reads_when_the_bus_comes() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").exists() {
        eprintln!("SKIPPED: no {}", folder.display());
        return;
    }
    let (city, roads) = (City::read(&folder).unwrap(), Roads::read(&folder).unwrap());
    let signs = signs::build(&city, &World::from_city(&city), &roads, &[], &signals::layout(&city, &roads));
    // The middle, the width and the height of all upright pictures of a kind.
    let flat = |kind: u8| -> Vec<(Vec3, f32, f32)> {
        let quads = signs.patches.0.values().flat_map(|s| s.at.chunks(4).zip(s.colour.chunks(4)));
        let quads = quads.filter(|(_, c)| c[0][3] == kind).map(|(at, _)| [0, 1, 2, 3].map(|i| Vec3::from(at[i])));
        quads.map(|q| ((q[0] + q[2]) / 2.0, q[0].distance(q[1]), q[0].distance(q[3]))).collect()
    };
    let (panes, pictures) = (flat(code::PUFF), flat(code::SIGN));
    let boxes = || city.tiles.iter().flat_map(|t| &t.boxes);
    let mut walls: Vec<&BoxRow> = Vec::new();
    for b in boxes().filter(|b| signs::is_glass(b)) {
        if walls.iter().all(|w| Vec3::from(w.centre).distance(b.centre.into()) > 0.5) {
            walls.push(b);
        }
    }
    assert!(walls.len() > 30 && walls.len().is_multiple_of(2), "a back and an end each: {}", walls.len());
    for b in &walls {
        let (middle, back) = (Vec3::from(b.centre), b.size[2] > b.size[0]);
        let (sin, cos) = b.yaw.sin_cos();
        let local = |p: Vec3| {
            let d = p - middle;
            Vec3::new(d.x * cos - d.z * sin, d.y, d.x * sin + d.z * cos)
        };
        let half = Vec3::from(b.size) / 2.0;
        // Panes cover each wall, and no part of it twice, not even where the export has the stop twice.
        let own = panes.iter().filter(|p| local(p.0).abs().cmple(half).all());
        let area: f32 = own.map(|(_, w, h)| w * h).sum();
        assert!((area / (b.size[1] * b.size[0].max(b.size[2])) - 1.0).abs() < 0.01, "{area} m2 of glass at {middle}");
        if !back {
            continue;
        }
        let on = |width: f32| -> Vec<Vec3> {
            let near =
                pictures.iter().map(|p| (local(p.0), p.1)).filter(|(p, w)| p.abs().cmple(half + 0.1).all() && (w - width).abs() < 0.01);
            near.map(|p| p.0).collect()
        };
        let (map, times) = (on(1.2), on(0.5));
        assert!(map.len() == 1 && times.len() == 1, "at {middle}: {map:?} {times:?}");
        // Both look to the road, where the coloured strip is, and the panel does not hide them.
        let line = |b: &&BoxRow| art::street::LINES.iter().any(|l| l.0 == b.colour) && b.size[0] < 0.02;
        let strip = boxes().filter(line).map(|b| local(b.centre.into())).find(|p| p.length() < 2.6).unwrap();
        assert!(map[0].x * strip.x > 0.0 && times[0].x * strip.x > 0.0, "behind the glass at {middle}");
        let panel = boxes().filter(|b| signs::is_panel(b)).map(|b| local(b.centre.into())).find(|p| p.length() < 2.6).unwrap();
        assert!(panel.z * times[0].z < 0.0 && map[0].z.abs() < 0.01, "{panel} {times:?}");
    }
    // Each stop has a pole with a case, and the times are on both sides of it.
    let cases = pictures.iter().filter(|p| (p.1 - 0.28).abs() < 0.005 && (p.2 - 0.37).abs() < 0.005).count();
    assert_eq!(cases, walls.len());

    let booths = signs::booths(boxes());
    assert_eq!(booths.len(), 2);
    for (back, yaw) in booths {
        let (front, right, ground) = (facing(yaw), facing(yaw + std::f32::consts::FRAC_PI_2), back.y - 1.3);
        let local = |p: Vec3| Vec3::new((p - back).dot(right), p.y - ground, (p - back).dot(front));
        let before = |p: Vec3| p.x.abs() < 1.2 && p.z > 0.0 && p.z < 3.5;
        let own: Vec<_> = signs.solids.iter().map(|o| (local(o.centre), o.half)).filter(|o| before(o.0)).collect();
        assert_eq!(own.len(), 2, "a machine and the awning at {back}: {own:?}");
        for (p, half) in own {
            if p.y > 2.0 {
                assert!(p.y - half.y > 2.2, "one hits one's head at {}", p.y - half.y);
            } else {
                // The cash machine is 0.45 m to either side of the middle and 0.54 m deep, and one stands before it.
                assert!(p.x.abs() - half.x > 0.455 && p.x.abs() + half.x < 1.01, "{p} {half} is in the wall or in the cash machine");
                assert!(p.z - half.z > 0.06 && p.z + half.z < 0.54, "{p} {half} is in the way");
            }
        }
        let posters: Vec<_> =
            pictures.iter().filter(|p| (p.1 - 1.18).abs() < 0.005).map(|p| local(p.0)).filter(|p| p.length() < 2.2).collect();
        assert_eq!(posters.len(), 3, "one on each wall at {back}: {posters:?}");
        assert!(posters.iter().all(|p| p.x.abs() > 1.11 || p.z < -0.06), "inside: {posters:?}");
    }
}

#[test]
fn a_booth_is_open_where_its_side_walls_are() {
    let wall = |centre: [f32; 3], size: [f32; 3]| BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: 0x2f3d3b, flags: 1, facade: -1 };
    let booth = |ahead: f32| {
        let sides = [-1.06, 1.06].map(|x| wall([10.0 + x, 1.46, 5.0 + 1.05 * ahead], [0.1, 2.6, 2.2]));
        [wall([10.0, 1.46, 5.0], [2.2, 2.6, 0.12]), sides[0], sides[1]]
    };
    for ahead in [-1.0, 1.0] {
        let found = signs::booths(booth(ahead).iter());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, Vec3::new(10.0, 1.46, 5.0));
        assert!((facing(found[0].1).z - ahead).abs() < 1e-5, "{}", found[0].1);
    }
    assert!(signs::booths(booth(1.0)[..2].iter()).is_empty(), "a corner is no booth");
}

#[test]
fn glass_is_mostly_not_there_and_papers_glow_but_a_little() {
    use art::street;
    let pane = street::pane();
    let there = pane.px.iter().map(|p| p[3] as u32).sum::<u32>() / pane.px.len() as u32;
    assert!((15..70).contains(&there), "{there} of 255");
    for (number, colour) in street::LINES.map(|l| (l.1, l.0)) {
        let sheet = street::times(number, colour);
        assert_eq!((sheet.w, sheet.h, sheet.px.len()), (50, 66, 50 * 66));
        assert!(art::width(number) * 2 < 26, "{number} runs into the word beside it");
        assert_eq!(sheet.px[3 * 50 + 26][..3], rgb(colour), "the line's own colour is at its head");
    }
    // Its letters glow, the case does not.
    let c = street::drinks();
    assert!(c.px.iter().any(|p| p[3] > 200) && c.px[0][3] < 60 && c.px.len() == 27 * 92);
    assert!(art::writable("CASH & DRINKS") && art::writable("COLD") && art::writable("LINES"));
}

#[test]
fn the_back_of_a_sign_shows_how_it_is_held() {
    for front in [art::stop(), art::give_way(), art::speed_limit(25)] {
        let back = art::back(&front);
        let cut = |c: &art::Canvas| c.px.iter().map(|p| p[3] > 127).collect::<Vec<_>>();
        assert!(cut(&front) == cut(&back), "another outline");
        let mut tones: Vec<_> = back.px.iter().filter(|p| p[3] > 127).collect();
        let bright = tones.iter().filter(|p| p[1] > 0xa0).count();
        assert!(bright * 2 > tones.len(), "dark metal is a hole in the sky");
        tones.sort();
        tones.dedup();
        assert_eq!(tones.len(), 4, "metal, rim, rails and their shadow");
    }
}

#[test]
fn every_sign_can_be_written() {
    let boards = signs::read(SIGNS).unwrap();
    assert_eq!(boards.len(), 505);
    for b in &boards {
        assert!(art::writable(&b.text.to_uppercase()), "{}", b.text);
        assert!(b.size.min_element() > 0.1 && b.at.is_finite());
    }
    assert!((0..=4).all(|g| boards.iter().any(|b| b.group == g)), "each of the opening hours occurs");
    assert!(boards.iter().any(|b| b.neon));
    let streets = ["arterial.ew#3", "downtown.v2", "suburb.u5.0", "nowhere"].map(street_name);
    assert_eq!(streets, ["CORAL GATE BLVD", "IBIS AVE", "MANGROVE LN", "SERVICE RD"]);
    assert!(streets.iter().all(|s| art::writable(s)));
}

/// Every lettered board that the game hangs up.
fn boards() -> Vec<signs::Board> {
    let transit = signs::read(include_str!("../../../assets/transit/signs.json")).unwrap();
    [signs::city().unwrap(), transit, signs::places().unwrap()].concat()
}
fn face(b: &signs::Board) -> art::Canvas {
    art::sign(&b.text, b.size, b.ink, b.back, b.neon)
}
fn turns(b: &signs::Board) -> bool {
    art::turns(b.ink, b.back, b.neon)
}
/// The colour of a texel while the sign is lit, as `sky.wesl` has it.
fn lit(b: &signs::Board, [r, g, blue, a]: [u8; 4]) -> Vec3 {
    let part = |c: [u8; 3]| Vec3::from(c.map(|v| v as f32 / 255.0));
    let dim = art::DIM as f32;
    let share = if turns(b) { ((a as f32 - dim) / (255.0 - dim)).max(0.0) } else { 0.0 };
    part([r, g, blue]).lerp(part(rgb(art::LIGHT)), share)
}
/// How much a sign shines, letters and panel together, 0 to 1. A plate that shines all over comes to 0.7 to 0.9.
fn glow(b: &signs::Board) -> f32 {
    let c = face(b);
    let light = |p: &[u8; 4]| lit(b, *p).dot(Vec3::new(0.2126, 0.7152, 0.0722)) * p[3] as f32 / 255.0;
    c.px.iter().map(light).sum::<f32>() / c.px.len() as f32
}
fn median(mut all: Vec<f32>) -> f32 {
    all.sort_by(f32::total_cmp);
    all[all.len() / 2]
}

/// The bar in the wetland had a board of light, six metres wide, that said nothing.
#[test]
fn every_lit_sign_says_something_that_one_can_read_at_night() {
    for b in boards() {
        let c = face(&b);
        let letters = b.text.chars().filter(|l| l.is_alphanumeric()).count();
        let ink = c.px.iter().filter(|p| p[3] == 255 && p[..3] == b.ink).count();
        assert!(art::writable(&b.text) && letters > 0 && ink >= 9 * letters, "{}: {ink} texels for {letters} letters", b.text);
        // As `sky.wesl` mixes it, under a sky that gives a tenth of the light of day. Beside the frame lies the bare panel.
        let shade = |p: [u8; 4]| lit(&b, p) * (0.1 + 0.96 * p[3] as f32 / 255.0);
        let apart = (shade([b.ink[0], b.ink[1], b.ink[2], 255]) - shade(c.px[c.w + 1])).abs().max_element();
        assert!(apart > 0.3, "{}: its letters are only {apart} apart from the panel", b.text);
    }
}

/// The diner and 24 more had dark letters on teal, which nobody could read by lamplight.
#[test]
fn letters_that_the_night_would_hide_turn_light_while_the_sign_is_lit() {
    let city = signs::city().unwrap();
    let (turning, others): (Vec<_>, Vec<_>) = city.iter().partition(|b| turns(b));
    assert_eq!(turning.len(), 40);
    assert!(turning.iter().any(|b| b.text == "MARROW DINER"));
    let usual = median(others.iter().map(|b| glow(b)).collect());
    let shine: Vec<f32> = turning.iter().map(|b| glow(b)).collect();
    assert!(shine.iter().all(|g| (0.14..usual * 1.1).contains(g)), "{shine:?} where {usual} is usual");
    let all = median(city.iter().map(glow).collect());
    assert!((0.245..0.265).contains(&all), "the city shone 0.251 before, and now {all}");
    for b in turning {
        // By day only the colours of the picture count, and they are those of the board: dark letters on its panel, and the rim.
        let c = face(b);
        let mut colours: Vec<_> = c.px.iter().map(|p| [p[0], p[1], p[2]]).collect();
        colours.sort();
        colours.dedup();
        assert!(colours.len() == 3 && colours.contains(&b.ink) && colours.contains(&b.back), "{}: {colours:?}", b.text);
    }
    let named = format!("const DIM: f32 = {:?} / 255.0;", art::DIM as f32);
    assert!(SKY.contains(&named) && SKY.contains(&format!("const TURNS: u32 = {}u;", code::TURNS)));
    assert!(usize::from(code::TURNS) > look::HOURS.len(), "every group has a number below it");
}

#[test]
fn signs_of_small_places_are_no_brighter_than_those_of_the_city() {
    let usual = median(signs::read(SIGNS).unwrap().iter().map(glow).collect());
    assert!((0.2..0.3).contains(&usual), "{usual}");
    for b in signs::places().unwrap() {
        assert!(glow(&b) < usual && !b.neon && b.size.x <= 5.0, "{} shines {} where {usual} is usual", b.text, glow(&b));
    }
}

#[test]
fn almost_half_of_the_low_signs_that_never_go_out_are_neon() {
    let (city, again) = (signs::city().unwrap(), signs::city().unwrap());
    assert_eq!(city.len(), [SIGNS, ACROSS].map(|s| signs::read(s).unwrap().len()).iter().sum::<usize>());
    let low: Vec<_> = city.iter().filter(|b| b.group == 0 && signs::is_low(b)).collect();
    let neon = low.iter().filter(|b| b.neon).count();
    assert!((low.len() * 2 / 5..=low.len() * 3 / 5).contains(&neon), "{neon} of {}", low.len());
    assert!(city.iter().zip(&again).all(|(a, b)| (a.neon, a.ink, a.at) == (b.neon, b.ink, b.at)), "the same ones each time");
}

#[test]
fn a_bullet_mark_lies_on_its_wall_and_fades() {
    let atlas = art::Faces::default().pack();
    let at = Vec3::new(4.0, 1.5, 9.0);
    for normal in [Vec3::X, Vec3::NEG_Z, Vec3::Y] {
        let mut pool = Pool::default();
        pool.hole(at, normal);
        let draw = |pool: &Pool| {
            let mut out = Shape::default();
            pool.draw(at + normal * 5.0, [Vec3::X, Vec3::Y], &atlas, &mut out);
            out
        };
        let new = draw(&pool);
        assert_eq!(new.quads(), 1);
        for p in &new.at {
            let off = Vec3::from(*p) - at;
            assert!((off.dot(normal) - 0.025).abs() < 1e-3 && off.length() < 0.13, "{off} on {normal}");
        }
        (0..61).for_each(|_| pool.step(1.0, Vec2::ZERO));
        assert_eq!(draw(&pool).quads(), 0);
    }
}

#[test]
fn what_wheels_and_wind_throw_is_little() {
    let bits = |kind: Burst, size: f32| {
        let mut pool = Pool::default();
        pool.burst(kind, Vec3::Y, Vec3::Y, size);
        (pool.bits(), pool.lights())
    };
    // Six cars throw at most three of these seven times a second each.
    assert_eq!([Burst::Exhaust, Burst::Dirt, Burst::Leaf].map(|k| bits(k, 1.4)), [(1, 0); 3]);
    assert_eq!((bits(Burst::Spray, 0.6), bits(Burst::Spray, 1.5)), ((1, 0), (8, 0)));
}

#[test]
fn spray_of_a_wave_falls_back() {
    let atlas = art::Faces::default().pack();
    let mut pool = Pool::default();
    pool.burst(Burst::Spray, Vec3::ZERO, Vec3::Y * 3.0, 1.5);
    let mut high = |steps: u32| {
        (0..steps).for_each(|_| pool.step(0.05, Vec2::ZERO));
        let mut out = Shape::default();
        pool.draw(Vec3::Z * 20.0, [Vec3::X, Vec3::Y], &atlas, &mut out);
        // The three clouds, not the drops.
        let clouds: Vec<f32> = out
            .at
            .chunks(4)
            .filter(|q| Vec3::from(q[0]).distance(Vec3::from(q[2])) > 0.4)
            .map(|q| q.iter().map(|p| p[1]).sum::<f32>() / 4.0)
            .collect();
        assert_eq!(clouds.len(), 3);
        clouds.iter().sum::<f32>() / 3.0
    };
    let (middle, late) = (high(8), high(7));
    assert!(late < middle - 0.1, "{middle} then {late}");
}

#[test]
fn wet_streets_mirror_lamps_from_the_right_side() {
    let mut out = Shape::default();
    out.streak(Vec3::ZERO, Vec3::Z, 0.2, 0.0, [255; 3]);
    assert_eq!(out.quads(), 0, "nothing high, nothing to mirror");
    let mut car = CarLamps {
        at: Vec3::new(5.0, 0.0, 0.0),
        yaw: 0.0,
        half: Vec3::new(0.9, 0.7, 2.2),
        on: true,
        brake: false,
        blinker: 0,
        siren: false,
        sign: false,
        beam: false,
        own: 1,
    };
    let count = |car: &CarLamps| {
        let mut out = Shape::default();
        car.mirrors(0.0, Vec3::new(0.0, 1.7, 20.0), &mut out);
        out.quads()
    };
    assert_eq!(count(&car), 4, "two in front, two behind");
    car.beam = true;
    assert_eq!(count(&car), 2, "the driver does not see his own");
    (car.on, car.brake) = (false, false);
    assert_eq!(count(&car), 0);
}

#[test]
fn mirrored_signs_of_a_row_lie_side_by_side() {
    // As `mirror_at` lays them: where a streak begins and ends on the way from the foot to the eye, and half its width there.
    let ends = |far: f32, high: f32, half: f32, eye: f32| {
        let middle = far * high / (high + eye);
        let long = (0.5 + far * 0.15).min(middle * 0.8).min((far - middle) * 0.9);
        [middle - long, middle + long].map(|on| (on / far, half * (1.0 - on / far) + 0.05))
    };
    for line in [
        "let middle = far * high / (high + eye.y - foot.y);",
        "let half = min(min(0.5 + far * 0.15, middle * 0.8), (far - middle) * 0.9);",
        "let wide = abs(size.x) * select(1.0 - on / far, 1.0, water) + select(0.05, 0.0, water);",
        "let side = in.uv.x / max(in.normal.x, 0.001);",
        "far > STREAK_END",
    ] {
        assert!(SKY.contains(line), "{line}");
    }
    // Two shops 6.6 m apart with signs of 5.8 m, from the lot in front of them: the middles come nearer towards the eye just as fast.
    for far in [4.0, 9.0, 18.0, 40.0] {
        for eye in [1.2, 2.4, 6.0] {
            for (share, wide) in ends(far, 4.3, 2.9, eye) {
                assert!((0.0..1.0).contains(&share), "{far} {eye}: not behind the eye");
                assert!(2.0 * wide <= 6.6 * (1.0 - share) + 0.1, "{far} {eye}: {wide} at {share}");
            }
        }
    }
    // Dry pieces between them have no common pattern, and what stands close to the eye is no wall of dots.
    let streaks = SKY.split_once("if (in.code == MIRROR) {").unwrap().1.split_once("if (in.code == RAIN)").unwrap().0;
    assert!(streaks.contains("noise(in.world.xz") && streaks.find("if (water)").unwrap() < streaks.find("sin(").unwrap());
    let cone = RETRO.split_once("if (in.code == CONE) {").unwrap().1.split_once("if (in.code == HALO)").unwrap().0;
    assert!(cone.contains("let near = smoothstep(6.0, 20.0, distance);") && cone.contains("let bright = shaft * near;"));
}

#[test]
fn many_lights_on_one_spot_do_not_burn_it_out_at_night() {
    let text = "light *= mix(1.0, (1.15 - 0.15 * exp(1.0 - peak)) / peak, night);";
    let (before, after) = RETRO.split_once(text).expect("the limit");
    assert!(before.contains("light += spots(in.world, n);") && after.contains("var c = base * mix(light"), "after the last light");
    // The same sum: it begins where the light did, always grows, and ends below what makes the paving white.
    let limit = |peak: f32| 1.15 - 0.15 * (1.0 - peak).exp();
    assert!((limit(1.0) - 1.0).abs() < 1e-6 && limit(2.0) > limit(1.5) && limit(9.0) <= 1.15);
}

#[test]
fn snow_keeps_its_shades_in_the_sun_and_under_lamps() {
    for (name, shader) in [("city", RETRO), ("water", WATER)] {
        for text in [
            "let knee = mix(0.80, 0.50, night);",
            "let rest = mix(0.17, 0.26, night);",
            "knee + rest * (1.0 - exp((knee - top) / rest))",
            "* (1.0 + 0.30 * look.cloud_top.w * (1.0 - night))",
        ] {
            assert!(shader.contains(text), "{name}: {text}");
        }
    }
    assert!(RETRO.contains("let lit = mix(mix(0.35, 0.10, snowed), 1.0, night);"));
    // The same sums, for flat ground that is all white.
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let seen = |light: Vec3, l: &look::Look| {
        let c = Vec3::new(0.92, 0.95, 1.0) * (1.0 + 0.30 * l.cloud * (1.0 - l.night)) * light;
        let (top, knee, rest) = (c.max_element(), mix(0.80, 0.50, l.night), mix(0.17, 0.26, l.night));
        if top > knee { c * (knee + rest * (1.0 - ((knee - top) / rest).exp())) / top } else { c }
    };
    // Right under a street lamp; the light in all is held at night.
    let lamp = |l: &look::Look| Vec3::new(1.0, 0.74, 0.42) * 1.61 * mix(0.10, 1.0, l.night);
    let falls = Air { cloud: 0.9, snow: 0.7, cover: 1.0, cold: 1.0, ..Air::default() };
    // The grain takes or gives seven hundredths.
    let grain = 1.07;
    for hour in [8.0, 10.0, 12.0, 15.0] {
        let clear = look(hour, &Air { cover: 1.0, cold: 1.0, ..Air::default() });
        let (sun, shade) = (seen(clear.ambient_up + clear.light * 0.9, &clear), seen(clear.ambient_up, &clear));
        assert!(sun.max_element() * grain < 1.01 && sun.y > shade.y + 0.15 && sun.y > 0.88, "{hour}: {sun} {shade}");
    }
    let day = look(12.0, &falls);
    let (under, beside) = (day.ambient_up + day.light * 0.8 + lamp(&day), day.ambient_up + day.light * 0.8);
    let (under, beside) = (seen(under, &day), seen(beside, &day));
    assert!(under.max_element() * grain < 0.95 && under.y > beside.y + 0.02 && beside.y > 0.6, "{under} {beside}");
    assert!((under.x - under.z).abs() < 0.08, "{under}: by day a lamp does not dye it");
    let night = look(23.0, &falls);
    let light = night.ambient_up + lamp(&night);
    let light = light / light.max_element() * 1.15;
    let (under, beside) = (seen(light, &night), seen(night.ambient_up, &night));
    assert!(under.max_element() * grain < 0.85 && under.x > 2.0 * beside.x, "{under} {beside}");
    // Breath is brighter than the snow behind it at any hour, away from the lamps too; its picture is 0.8 bright and counts for 0.4.
    let mist = SKY.split_once("if (in.code == MIST) {").unwrap().1.split_once("\n    }").unwrap().0;
    for text in [
        "(look.ambient_up.rgb + look.sun_colour.rgb * look.sun.y) * (1.1 + 0.33 * look.cloud_top.w * (1.0 - night)) + 0.08;",
        "mix(vec3<f32>(1.0), texel.rgb, 0.4)",
    ] {
        assert!(mist.contains(text), "{text}");
    }
    for hour in (0..24).map(|h| h as f32) {
        for air in [falls, Air { cover: 1.0, cold: 1.0, ..Air::default() }] {
            let l = look(hour, &air);
            let light = l.ambient_up + l.light * l.light_way.y;
            let breath = (light * (1.1 + 0.33 * l.cloud * (1.0 - l.night)) + 0.08) * 0.92 * 0.96;
            let (breath, snow) = (breath.min(Vec3::ONE), seen(light, &l));
            assert!(breath.y > snow.y + 0.05, "{hour}: {breath} {snow}");
        }
    }
}

#[test]
fn a_breath_is_one_sprite_and_never_before_the_eye() {
    let atlas = art::Faces::default().pack();
    let draw = |far: f32| {
        let (mut pool, mut out) = (Pool::default(), Shape::default());
        pool.burst(Burst::Breath, Vec3::new(0.0, 0.0, far), Vec3::ZERO, 1.0);
        (0..18).for_each(|_| pool.step(1.0 / 30.0, Vec2::ZERO));
        // `axes` that look along +z.
        pool.draw(Vec3::ZERO, [Vec3::NEG_X, Vec3::Y], &atlas, &mut out);
        out.colour.iter().map(|c| c[3]).collect::<Vec<_>>()
    };
    assert_eq!(draw(5.0), [code::MIST; 4]);
    assert!(draw(0.1).is_empty(), "nothing where the camera is inside it");
}

#[test]
fn the_meadow_blooms_less_in_the_seasons_and_as_before_at_summer() {
    // Bloom is 1 in summer (no bare crowns, no leaf tint), so every flower is drawn as before; winter has none.
    let meadow = RETRO.split_once("fn meadow(").unwrap().1.split_once("\n}").unwrap().0;
    assert!(meadow.contains("let bloom = 1.0 - look.bare.y;"), "{meadow}");
    assert!(meadow.contains("hash(cell + 21.0) < bloom"), "{meadow}");
    // The season's grass tint is in the meadow, before the worn earth and the flowers; Low keeps it in the season block.
    let tint = meadow.find("c = season_grass(c, tint, desat);").expect("the tint in the meadow");
    assert!(tint < meadow.find("worn = ").unwrap() && tint < meadow.find("hash(cell + 21.0)").unwrap(), "{meadow}");
    assert!(RETRO.contains(
        "base = meadow(base, texel.g, in.world.xz, eye, distance, mix(vec3<f32>(1.0), look.grass.rgb, look.grass.w * (1.0 - snowed)), look.bare.z * (1.0 - snowed));"
    ));
    assert!(RETRO.contains("let meadowed = rich > 0.5 && snowed < 0.97 && n.y > 0.7;"));
    assert!(RETRO.contains("if (in.layer == GRASS && look.grass.w > 0.0 && !meadowed) {"));
    assert!(RETRO.contains(
        "base = season_grass(base, mix(vec3<f32>(1.0), look.grass.rgb, look.grass.w * (1.0 - snowed)), look.bare.z * (1.0 - snowed));"
    ));
    assert!(meadow.contains("hash(cell + 5.0) > 1.02 - 0.11 * noise(at * 0.09 + 3.0)"), "the flowers as they were: {meadow}");
}

#[test]
fn thick_snow_costs_no_noise_that_nobody_sees() {
    // The wear of paving under it, the meadow, the bare land and the puddles, and its own patches: on asphalt only, once all has fallen.
    // The quality is the same for the whole picture, so it is asked first: Low is through with one question.
    let ground = RETRO.split_once("} else if (rich > 0.5 && snowed < 0.97 && n.y > 0.7) {").unwrap().1.split_once("\n    }\n").unwrap().0;
    assert!(["noise(in.world.xz * 0.085)", "= meadow(", "= waste("].iter().all(|what| ground.contains(what)), "{ground}");
    assert_eq!((RETRO.matches(" meadow(").count(), RETRO.matches(" waste(").count()), (2, 2), "made once and used once");
    assert!(RETRO.contains("if (street && flat_ground && snowed < 0.97) {"));
    assert!(RETRO.contains("if (quality() > 0.5 && lies < 1.0) {"));
    assert!(RETRO.contains("select(select(1.15, 1.04, layer == 2u || layer == 3u), 0.72, layer == 1u || code == DECAL)"));
}

/// From the ground the land ends at hills and woods on every side but the sea's, and from the air in haze without an edge.
#[test]
fn the_horizon_is_land_wherever_the_sea_is_far() {
    use oc_city::collide::{EDGE, LAND};
    let body = SKY.split_once("fn inland(").unwrap().1.split_once("// Letters stay").unwrap().0;
    let coast: f32 = SKY.split_once("const COAST: f32 = ").unwrap().1.split_once(';').unwrap().0.parse().unwrap();
    assert!((coast - EDGE).abs() < 3.0 && coast > LAND.1.x, "the city's wall stands at {EDGE}");
    let number_of = |text: &str, from: &str| -> [f32; 2] {
        let mut all = text.split_once(from).unwrap().1.split([',', ')']).map(|n| n.trim().parse::<f32>().unwrap());
        [all.next().unwrap(), all.next().unwrap()]
    };
    let number = |from: &str| number_of(body, from);
    let [from, to] = number("return smoothstep(");
    let inland = |x: f32, east: f32, end: f32| smooth(from, to, (coast - x) / east.max(0.001) / end);
    let end = look(14.0, &Air::default()).haze(Vec3::Y * 2.0).1;
    // From the meadows in the west no sea is seen, from the quay and from a boat it is; nor in the west of any place at sea.
    assert!(inland(-860.0, 1.0, end) > 0.95 && inland(-1870.0, 1.0, end) == 1.0);
    assert!(inland(600.0, 0.2, end) == 0.0 && inland(0.0, 1.0, end) == 0.0);
    assert!([-1.0, -0.1, 0.0, 0.1, 1.0].iter().all(|e| inland(700.0, *e, end) == 0.0), "out at sea");
    // The pale layer over the sea and what darkens the hills' feet leave the line of the horizon alone where one looks down on it.
    assert!(body.contains("smoothstep(0.0, 0.08, dir.y), high_up())") && body.contains("dir.y) * smoothstep(0.0, 0.25, land)"));
    let [low, high] = number("fn high_up() -> f32 { return smoothstep(");
    assert!(low > 5.0 && high < 60.0, "whoever rides or drives sees the woods, whoever flies looks over them");
    // From the edge a far tower fades into the hills and not into the sky over them, or it would be a white ghost again.
    let [near, far] = number_of(SKY, "let lost = smoothstep(");
    let tower = LAND.0.distance(glam::Vec2::new(150.0, 100.0));
    assert!(near > 1200.0 && far < tower, "{near} {far} {tower}");
    assert!(SKY.contains("hills(-to_eye / distance, far_haze, clear, 0.0), lost)") && SKY.contains("var c = mix(behind, in.colour"));
}

/// The haze has the colour of the horizon, and a tower does not stand before the horizon only.
#[test]
fn far_towers_fade_into_the_sky_behind_them() {
    // The same mixture as in `sky`, and for all of the city.
    let part = |from: &str| RETRO[RETRO.find(from).unwrap()..].split("\n}").next().unwrap();
    let power = "look.zenith.rgb, pow(";
    let air = part("\nfn far_air(");
    assert!(air.contains("let low = haze(dir);") && air.contains(&format!("mix(low, {power}clamp(dir.y, 0.0, 1.0), 0.62)")));
    assert!(part("\nfn sky(").contains(&format!("mix(haze(dir), {power}up, 0.62))")));
    assert!(RETRO.contains("let out = finish(mix(c, far_air(eye), "));
    // Twenty degrees up at noon the haze is far too pale, or none of this would be needed.
    let day = look(12.0, &Air::default());
    let behind = day.fog.lerp(day.zenith, 0.34f32.powf(0.62));
    assert!((day.fog - behind).max_element() > 0.2, "{} {behind}", day.fog);
}

#[test]
fn the_three_qualities_differ() {
    let (day, of) = (look(12.0, &Air::default()), |quality: u8| Picture { quality, ..Picture::default() });
    let ends = [0, 1, 2].map(|q| of(q).haze(&day, Vec3::Y * 1.7).1);
    assert!(ends[0] < 0.75 * ends[1] && ends[1] == ends[2], "{ends:?}");
    // Halfway over the bay the town on the other side is there, but not through fog.
    let halfway = Vec3::new(1300.0, 3.0, 0.0);
    assert!(of(2).haze(&day, halfway).1 > 1000.0 && of(0).haze(&day, halfway).1 > 700.0);
    let fog = look(12.0, &Air { fog: 1.0, ..Air::default() });
    assert!(of(2).haze(&fog, halfway).1 < 150.0);
    let detail = [0, 1, 2, 9].map(|q| of(q).detail());
    assert!(detail[0] < detail[1] && detail[1] < detail[2] && detail[2] == detail[3]);
    // The streaks of signs and quay lamps lie in meshes that are always there, so the shader leaves them out in low quality.
    let streak = SKY.split_once("fn mirror_at(").unwrap().1.split_once("\n}").unwrap().0;
    assert!(streak.contains("if (look.beam_dir.w < 0.5 || "));
    let mut rows = Light::default().block();
    Picture { quality: 2, outline: true, ..Picture::default() }.mark(&mut rows);
    assert_eq!((rows[8].w, rows[15].w), (2.0, 1.0));
    Picture { depth: true, ..Picture::default() }.mark(&mut rows);
    assert_eq!(rows[15].w, 2.0);
    // What costs most is asked for in the shaders themselves.
    assert!(RETRO.contains("look.beam_dir.w > 0.5") && RETRO.contains("look.wet.w > 0.5") && SKY.contains("look.beam_dir.w > 1.5"));
    // The cheapest one has no light in the air, no cloud shadows on land or water and no uneven walls, and only grass is looked up
    // twice: that pays for the light of the signs, which it has too.
    assert!(RETRO.contains("if (look.lamps.x <= 0.0 || look.beam_dir.w < 0.5) {"));
    assert!(RETRO.contains("look.disc.w > 0.0 && rich > 0.5") && WATER.contains("look.disc.w > 0.0 && look.beam_dir.w > 0.5"));
    let wall = RETRO.split_once("in.layer >= 5u && in.layer <= 7u").unwrap().1;
    assert!(wall.find("rich > 0.5").unwrap() < wall.find("noise(").unwrap());
    // Twig crowns look the twig layer up once more, in winter only, and the rest of the picture is looked up once as before.
    assert_eq!((RETRO.matches("textureSample(").count(), RETRO.matches("textureSampleGrad(").count()), (2, 1));
    // By day no pixel asks for the noise by which the lamps go on.
    let lamps = RETRO.split_once("fn lamps_at(").unwrap().1.split_once("\n}").unwrap().0;
    assert!(lamps.find("if (look.lamps.x <= 0.0 || ").unwrap() < lamps.find("noise(").unwrap());
}

// ---- shaders ------------------------------------------------------------------------------------------------------------

#[test]
fn both_shaders_agree_with_each_other_and_with_the_rules() {
    let shared = |text: &'static str| {
        let from = text.find("// ---- shared").unwrap();
        &text[from..text.find("// ---- ... to here").unwrap()]
    };
    assert!(shared(RETRO) == shared(SKY), "the shared lines differ");
    // The water has its own rows after these, and does without the rooms, which come last, and the street lamps.
    let rows = shared(SKY).split_once("struct Look {").unwrap().1.split_once("    room: vec4<f32>,").unwrap().0;
    assert!(WATER.contains(rows), "the water reads other rows");
    for function in shared(SKY).split("\nfn ").skip(1).filter(|f| !f.starts_with("lamps_at")) {
        let whole = &function[..function.find("\n}").unwrap()];
        assert!(WATER.contains(whole), "the water has another {}", whole.lines().next().unwrap());
    }
    let body = shared(SKY);
    let body = &body[body.find("struct Look {").unwrap()..];
    let body = &body[..body.find("};").unwrap()];
    let single = body.matches(": vec4<f32>").count();
    assert_eq!(single + 2 * SPOTS, BLOCK);
    assert!(body.contains(&format!("array<vec4<f32>, {}>", 2 * SPOTS)));

    for (name, number) in [
        ("LIT", code::LIT),
        ("SIGN", code::SIGN),
        ("CUT", code::CUT),
        ("GLOW", code::GLOW),
        ("PUFF", code::PUFF),
        ("DOME", code::DOME),
        ("RAIN", code::RAIN),
        ("FAR", code::FAR),
        ("MARK", code::MARK),
        ("NIGHT", code::NIGHT),
        ("BIRD", code::BIRD),
        ("MIRROR", code::MIRROR),
        ("MIST", code::MIST),
    ] {
        assert!(SKY.contains(&format!("const {name}: u32 = {number}u;")), "{name}");
    }
    let b = far::RAIN_BOX;
    assert!(SKY.contains(&format!("RAIN_BOX: vec3<f32> = vec3<f32>({:?}, {:?}, {:?});", b.x, b.y, b.z)));
    assert!(SKY.contains(&format!("SNOW_BOX: f32 = {:?};", far::SNOW_BOX)));
    assert!(SKY.contains(&format!("BIRD_BOX: f32 = {:?};", far::BIRD_BOX)));
}

#[test]
fn the_block_has_everything_in_its_place() {
    let mut light =
        Light { drift: Vec4::splat(5.0), drops: Vec4::splat(6.0), fall: Vec3::splat(7.0), room: Vec4::splat(3.0), ..Light::default() };
    light.look = look(0.0, &Air::default());
    light.spots[2] = [Vec4::splat(8.0), Vec4::splat(9.0)];
    let block = light.block();
    assert_eq!(BLOCK, 32);
    assert_eq!((block[16], block[22], block[23]), (light.drift, Vec4::splat(8.0), Vec4::splat(9.0)));
    assert_eq!((block[26], block[27]), (light.drops, Vec4::new(7.0, 7.0, 7.0, 0.0)));
    assert_eq!(block[28], light.room);
    light.leaves = Vec4::new(1.0, 2.0, 3.0, 0.5);
    light.grass = Vec4::new(4.0, 5.0, 6.0, 0.25);
    let block = light.block();
    assert_eq!((block[29], block[30]), (light.leaves, light.grass));
    assert_eq!((block[4].w, block[1].w, block[14].x), (light.look.fog_end, 1.0, 1.0));
    light.filter = 6;
    assert_eq!(light.block()[27].w, 6.0);
    // By day the same fire hardly lights the street.
    light.look = look(12.0, &Air::default());
    assert!(light.block()[23].x < 0.3 * 9.0);
    assert!(facing(0.0).distance(Vec3::Z) < 1e-6);
}

/// The seasons' odds: over an even grid of rolls each kind comes up as often as its weight says, to within half a point.
#[test]
fn the_season_odds_come_up_as_the_table_says() {
    use crate::{
        season::Season as Calendar,
        weather::{Kind, season_odds, season_pick},
    };
    let n = 100_000;
    for season in [Calendar::Spring, Calendar::Summer, Calendar::Autumn, Calendar::Winter] {
        let table = season_odds(season);
        let total: f32 = table.iter().map(|(_, w)| w).sum();
        assert!((total - 1.0).abs() < 1e-4, "{season:?} adds up to {total}");
        for (kind, weight) in table {
            let got = (0..n).filter(|i| season_pick(season, true, (*i as f32 + 0.5) / n as f32) == *kind).count();
            let share = got as f32 / n as f32;
            assert!((share - weight).abs() < 0.005, "{season:?} {kind:?}: {share} against {weight}");
        }
    }
    // Without the snow setting the snow odds go to the others in proportion, and no snow comes at all.
    let winter = season_odds(Calendar::Winter);
    let rest: f32 = winter.iter().filter(|(k, _)| *k != Kind::Snow).map(|(_, w)| w).sum();
    for (kind, weight) in winter.iter().filter(|(k, _)| *k != Kind::Snow) {
        let got = (0..n).filter(|i| season_pick(Calendar::Winter, false, (*i as f32 + 0.5) / n as f32) == *kind).count();
        let share = got as f32 / n as f32;
        assert!((share - weight / rest).abs() < 0.005, "without snow {kind:?}: {share}");
    }
    assert!((0..n).all(|i| season_pick(Calendar::Winter, false, (i as f32 + 0.5) / n as f32) != Kind::Snow));
}

/// The plan itself with the seasons on and the snow setting off: a winter's plan never snows, and it does change its weather.
#[test]
fn a_winter_without_the_snow_setting_never_snows() {
    use crate::{
        season::Season as Calendar,
        weather::{Kind, Skies},
    };
    for seed in 1..=4u64 {
        let mut skies = Skies::new(seed);
        skies.set_odds(Some(Calendar::Winter));
        let mut seen = std::collections::HashSet::new();
        let mut strikes = Vec::new();
        for _ in 0..40_000 {
            skies.advance(0.5, &mut strikes);
            seen.insert(skies.kind());
        }
        assert!(!seen.contains(&Kind::Snow), "seed {seed} snowed: {seen:?}");
        assert!(seen.len() > 1, "seed {seed} never changed: {seen:?}");
    }
}

/// An old save on day 40 (the seasons were off, the weather ran, snow was Rare) opened with the seasons on: day 40 is summer at once,
/// the weather running at that moment does not jump, and the snow setting keeps its value.
#[test]
fn an_old_save_on_day_40_falls_into_summer_without_a_weather_jump_or_snow_change() {
    use crate::{
        season::{self, Season as Calendar},
        wants::Season,
        weather::{Kind, Skies},
    };
    assert_eq!(season::season_of_day(40), Calendar::Summer);
    assert_eq!(season::season_now(40, 0), Calendar::Summer, "automatic follows the calendar");
    assert_eq!(season::window(true, 40, 13.0, 0), season::daylight(Some(Calendar::Summer)), "the sun of the season at once");
    for seed in 1..=4u64 {
        let mut skies = Skies::new(seed);
        skies.set_season(Season::Rare);
        // Some weather that is running, with the seasons still off.
        let mut strikes = Vec::new();
        for _ in 0..2_000 {
            skies.advance(0.5, &mut strikes);
        }
        let (running, snow) = (skies.kind(), skies.snow_setting());
        skies.set_odds(Some(season::season_now(40, 0)));
        assert_eq!(skies.kind(), running, "seed {seed}: the weather does not jump when the seasons come on");
        assert_eq!(skies.snow_setting(), snow, "seed {seed}: the snow setting keeps its value");
        assert_eq!(snow, Season::Rare);
        // The weather that was running finishes first (it is not cut short); only picks made after it ends follow the summer odds.
        let mut steps = 0;
        while skies.kind() == running && steps < 200_000 {
            skies.advance(0.5, &mut strikes);
            steps += 1;
        }
        assert!(steps < 200_000, "seed {seed}: the running weather never ended");
        // From then on the summer odds apply: no snow in summer, whatever the setting.
        let mut seen = std::collections::HashSet::new();
        for _ in 0..20_000 {
            skies.advance(0.5, &mut strikes);
            seen.insert(skies.kind());
        }
        assert!(!seen.contains(&Kind::Snow), "seed {seed} snowed in summer: {seen:?}");
    }
}
