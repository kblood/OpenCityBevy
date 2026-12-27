use crate::{
    flat, ground,
    lamps::{self, LAMPS},
    land::{self, clear},
    people::{BOATS, LOCALS},
    pieces::{NEAR, pieces},
    places::{self, LIGHT, PLACES, STAIRS},
    plants::{self, MANGROVES},
    rim,
    shape::{Look, Shape},
    spots::{self, Kind, SPOTS},
};
use glam::{Vec2, Vec3};
use oc_city::outland::{CAMP, CHANNELS, ISLES, PIERS, ROAD, SEA, nearest_on};

#[test]
fn every_piece_is_cheap_and_has_its_step() {
    let all = pieces();
    // Squares in two steps, roads, islands and places.
    let rim = rim::woods().len();
    assert!((50..80).contains(&(all.len() - rim)) && rim < 90, "{} and {rim}", all.len());
    let squares = land::CUT.0 * land::CUT.1 * 2;
    for (i, p) in all.iter().enumerate() {
        let most = if i >= squares { 8_000 } else { [9_000, 1_500][i % 2] };
        let n = p.shape.triangles();
        assert!(n > 0 && n < most, "piece {i} at {} has {n} triangles", p.low);
        assert!(p.low.cmplt(p.high).all() && p.from < p.until);
        assert!(i >= squares || (p.from, p.until) == [(0.0, NEAR), (NEAR, f32::MAX)][i % 2]);
    }
}

#[test]
fn the_wood_goes_round_the_country_and_nobody_can_touch_it() {
    let (low, high) = oc_city::collide::LAND;
    let all = rim::woods();
    let (near, far): (Vec<_>, Vec<_>) = all.iter().partition(|p| p.from == 0.0);
    assert!(near.len() == far.len() && far.iter().all(|p| (p.from, p.until) == (rim::NEAR, f32::MAX)));
    let sum = |all: &[&crate::pieces::Piece]| all.iter().map(|p| p.shape.triangles()).sum::<usize>();
    assert!(sum(&near) < 75_000 && sum(&far) < 20_000, "{} {}", sum(&near), sum(&far));
    let most = near.iter().map(|p| p.shape.triangles()).max().unwrap();
    assert!(most < 2_600, "{most} in one stretch");
    for step in [near, far] {
        let at: Vec<Vec2> = step.iter().flat_map(|p| &p.shape.faces).map(|f| crate::flat(f.corners[0])).collect();
        // Whoever stands at the edge can put a hand out, and no more; and the sea keeps its shore.
        assert!(at.iter().all(|p| p.distance(p.clamp(low, high)) > 1.0 && p.x < high.x - 5.0));
        assert!(at.iter().all(|p| p.distance(p.clamp(low, high)) < rim::DEEP * 1.5));
        // No gap through which the bare fields could be seen going on.
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let x = low.x + (high.x - 40.0 - low.x) * t;
            for p in [Vec2::new(low.x, low.y + (high.y - low.y) * t), Vec2::new(x, low.y), Vec2::new(x, high.y)] {
                assert!(at.iter().any(|a| a.distance(p) < 58.0), "bare at {p}");
            }
        }
    }
}

/// The trees stand at the front of what is painted on the ground behind them, and that front is no line along a ruler.
#[test]
fn the_painted_woods_begin_where_the_trees_stand() {
    const RETRO: &str = include_str!("../../../assets/sky/retro.wesl");
    let (low, high) = oc_city::collide::LAND;
    let has = |text: String| assert!(RETRO.contains(&text), "the shader has no {text}");
    has(format!("const LAND_ENDS: vec3<f32> = vec3<f32>({:?}, {:?}, {:?});", low.x, low.y, high.y));
    has(format!("const RIM_CORNER: f32 = {:?};", rim::DEEP));
    rim::WAVES.iter().for_each(|[tall, turns, next]| has(format!("{tall:?} * (1.0 + sin(along * {turns:?} + side * {next:?}))")));
    let body = RETRO.split_once("fn woodland(").unwrap().1.split_once("\n}").unwrap().0;
    assert!(body.find("<= 0.0) { return vec4<f32>(0.0); }").unwrap() < body.find("noise(").unwrap(), "in the country it costs nothing");
    assert!(RETRO.find("base = woods.rgb;").unwrap() < RETRO.find("base = meadow(").unwrap(), "one of the two is enough");
    for side in 0..3 {
        // In every 400 metres it goes in and out by 20 m at least, and nowhere by more than 40.
        for from in (0..2800).step_by(200) {
            let all: Vec<f32> = (0..100).map(|i| rim::bay(side, (from + i * 4) as f32)).collect();
            let (least, most) = all.iter().fold((f32::MAX, f32::MIN), |(l, m), b| (l.min(*b), m.max(*b)));
            assert!(least >= 0.0 && most <= 40.0 && most - least > 20.0, "side {side} at {from}: {least} to {most}");
        }
    }
}

#[test]
fn a_mangrove_has_a_round_broken_crown_on_stilts_and_costs_what_it_did() {
    for (i, t) in MANGROVES.iter().enumerate().step_by(7) {
        let draw = |near| {
            let mut s = Shape::default();
            plants::mangrove(&mut s, t, near);
            s
        };
        let (near, far) = (draw(true), draw(false));
        assert!(near.triangles() <= 60 && far.triangles() <= 26, "{} {}", near.triangles(), far.triangles());
        let leaves = plants::is_leaves;
        let ends = |s: &Shape, crown: bool| {
            let all = s.faces.iter().filter(|f| leaves(f.colour) == crown).flat_map(|f| f.corners);
            let (low, high) = all.fold((Vec3::MAX, Vec3::MIN), |(l, h), c| (l.min(c), h.max(c)));
            ((low - t.foot) / t.size, (high - t.foot) / t.size)
        };
        for s in [&near, &far] {
            let (low, high) = ends(s, true);
            let size = high - low;
            assert!(size.y > 0.45 * size.x.max(size.z) && low.y > 1.3 && high.y < 5.0, "crown {i}: {low} {high}");
        }
        // Stilts: wide apart at the foot, in the mud, and they meet above a man's knee.
        let (low, high) = ends(&near, false);
        assert!(low.y < -0.3 && (high - low).x.min((high - low).z) > 1.6, "roots {i}: {low} {high}");
    }
}

#[test]
fn all_ground_and_every_road_looks_up() {
    for n in [12, 40] {
        let mut s = Shape::default();
        land::marsh_ground(&mut s, land::piece(1, 1), n);
        // After the squares come the skirts.
        assert!(s.faces[..2 * n * n].iter().all(|f| f.normal().y > 0.5));
        assert!(s.faces[2 * n * n..].iter().all(|f| f.normal().y.abs() < 0.01));
    }
    for i in &ISLES {
        let mut s = Shape::default();
        land::isle_ground(&mut s, i, 40);
        assert!(s.faces.iter().all(|f| f.normal().y > 0.5));
    }
    assert!(land::roads().iter().flat_map(|s| &s.faces).all(|f| f.normal().y > 0.5));
}

#[test]
fn the_ground_does_not_flicker_in_the_headlands_wall() {
    let face = oc_city::outland::MARSH.1.x;
    for (j, n) in [(0, 12), (0, 40), (1, 12), (2, 40)] {
        let mut s = Shape::default();
        land::marsh_ground(&mut s, land::piece(land::CUT.0 - 1, j), n);
        let hangs = s.faces[2 * n * n..].iter().filter(|f| f.corners.iter().all(|c| c.x > face - 1.0));
        let gaps: Vec<f32> = hangs.flat_map(|f| f.corners.map(|c| face - c.x)).collect();
        assert!(gaps.len() == 4 * n && gaps.iter().all(|g| (0.02..0.2).contains(g)), "{gaps:?}");
    }
}

#[test]
fn trees_and_reeds_keep_off_roads_boards_and_channels() {
    assert!((100..220).contains(&MANGROVES.len()), "{} trees", MANGROVES.len());
    for t in MANGROVES.iter() {
        let p = flat(t.foot);
        assert!(clear(p, 2.9) && t.foot.y == ground(p), "a tree at {p}");
        for (line, half) in CHANNELS {
            assert!(nearest_on(line, p).distance(p) > half * 0.4 + 3.0, "a tree in a channel at {p}");
        }
    }
    let (mut first, mut again) = (Shape::default(), Shape::default());
    for (i, j) in [(0, 1), (0, 2), (1, 1), (1, 2), (2, 1), (2, 2)] {
        plants::reeds(&mut first, land::piece(i, j), true);
        plants::reeds(&mut again, land::piece(i, j), true);
    }
    assert!(first.faces.len() > 2_000 && first.faces.len() == again.faces.len());
    for (a, b) in first.faces.iter().zip(&again.faces) {
        assert!(a.corners == b.corners && clear(flat(a.corners[0]), 0.1), "reeds at {}", a.corners[0]);
    }
}

#[test]
fn the_spots_file_has_every_kind_and_each_name_once() {
    for (i, s) in SPOTS.iter().enumerate() {
        assert!(SPOTS[..i].iter().all(|o| o.id != s.id), "{} twice", s.id);
        assert!(!s.name.is_empty() && !s.note.is_empty() && s.yaw.abs() < 6.3, "{}", s.id);
    }
    assert!(spots::of(Kind::Sleep).count() >= 2 && spots::of(Kind::Hidden).count() >= 5 && spots::of(Kind::Hideout).count() >= 1);
    assert!(spots::read(r#"[{ "id": "x", "kind": "palace" }]"#).is_err());
}

#[test]
fn the_road_and_everybody_have_a_lamp() {
    let nearest = |p: Vec2| LAMPS.iter().map(|l| Vec2::new(l.x, l.z).distance(p)).fold(f32::MAX, f32::min);
    // The avenue's own lamps shine as far as the first.
    for w in ROAD.windows(2) {
        for i in 0..=20 {
            let p = w[0].lerp(w[1], i as f32 / 20.0);
            assert!(p.y > -640.0 || nearest(p) < 30.0, "the road is dark at {p}");
        }
    }
    for l in &LOCALS {
        assert!(nearest(flat(l.at)) < 9.0, "{} stands in the dark", l.name);
    }
    for s in SPOTS.iter().filter(|s| s.kind != Kind::Hidden) {
        assert!(nearest(flat(s.place())) < 9.0, "{} is dark", s.id);
    }
    assert!(LAMPS.iter().all(|l| l.w > 5.0));
    // Nobody in the city pays for them.
    assert_eq!(lamps::near(Vec3::new(0.0, 2.0, 0.0)).count(), 0);
    assert_eq!(lamps::near(Vec3::new(200.0, 2.0, -800.0)).count(), LAMPS.len());
    assert_eq!(lamps::near(LIGHT).count(), LAMPS.len());
}

#[test]
fn the_light_goes_round() {
    let beams = |i: i32| lamps::beams(f64::from(i) * 0.1 + 0.05);
    for [a, b] in (0..400).map(beams) {
        assert!((a.length() - 1.0).abs() < 1e-4 && a.y == 0.0 && a == -b);
    }
    // Whoever stands somewhere sees it flash every four seconds.
    let to = (Vec3::new(1030.0, LIGHT.y, -640.0) - LIGHT).normalize();
    let states: Vec<bool> = (0..400).map(|i| beams(i).iter().any(|w| w.dot(to) > 0.95)).collect();
    let (lit, turns) = (states.iter().filter(|s| **s).count(), states.windows(2).filter(|w| !w[0] && w[1]).count());
    assert!((60..100).contains(&lit) && (9..=10).contains(&turns), "{lit} of 400, {turns} turns");
}

#[test]
fn the_boats_lie_in_water_beside_their_boards() {
    for (model, at, ..) in BOATS {
        let p = flat(at);
        assert!(ground(p) < -2.6, "{model} sits on the ground at {}", ground(p));
        let beside = |gap: f32| PIERS.iter().any(|b| b.over(p, gap));
        assert!(!beside(1.6) && beside(2.6), "{model} lies on or far from its boards");
    }
}

#[cfg(feature = "game")]
mod plugin {
    use super::*;
    use crate::plugin::{Wilds, WildsPlugin};
    use bevy::prelude::*;
    use oc_city::{collide::World as Solids, export::City};
    use oc_contract::*;
    use std::sync::Arc;

    #[derive(Resource, Default)]
    struct Heard {
        paid: i64,
        people: usize,
        boats: usize,
        said: usize,
        went: Vec<Vec3>,
    }

    /// What core does, in a few lines.
    fn small_core(
        mut commands: Commands,
        mut h: ResMut<Heard>,
        mut people: MessageReader<MakePerson>,
        mut boats: MessageReader<MakeCar>,
        mut pay: MessageReader<Pay>,
        mut say: MessageReader<Say>,
        mut teleport: MessageReader<Teleport>,
    ) {
        for m in people.read() {
            h.people += 1;
            let body = Body { at: m.at, yaw: m.yaw, ..default() };
            commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner)));
        }
        for m in boats.read() {
            h.boats += 1;
            let body = Body { at: m.at, yaw: m.yaw, ..default() };
            commands.entity(m.entity).insert((body, Vehicle { keeper: m.keeper, ..default() }, Owner(m.owner)));
        }
        h.paid += pay.read().map(|p| p.amount).sum::<i64>();
        h.said += say.read().count();
        h.went.extend(teleport.read().map(|t| t.at));
    }

    struct Game {
        app: App,
        me: Entity,
    }
    impl Game {
        fn new(at: Vec3, cash: i64) -> Game {
            let mut app = App::new();
            app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<Notice>().add_message::<Say>();
            app.add_message::<Pay>().add_message::<PlaySound>().add_message::<Teleport>();
            app.configure_sets(Update, (Phase::Think, Phase::Move).chain());
            app.init_resource::<Blips>().init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Heard>();
            app.insert_resource(Wallet { cash, ..default() });
            app.insert_resource(Clock { dt: 0.1, ..default() });
            let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
            app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "".into() });
            app.add_plugins(WildsPlugin).add_systems(Update, small_core.in_set(Phase::Move));
            let health = Health { now: 30.0, full: 100.0, armour: 0.0 };
            let me = app.world_mut().spawn((Player, Body { at, ..default() }, health)).id();
            Game { app, me }
        }
        /// A bit more than a second at a place.
        fn stay(&mut self, at: Vec3) {
            self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = at;
            (0..13).for_each(|_| self.app.update());
        }
        /// Presses E there; what the hint line said.
        fn press(&mut self, at: Vec3) -> String {
            self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = at;
            *self.app.world_mut().resource_mut::<Prompt>() = Prompt::default();
            self.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
            self.app.update();
            self.app.world_mut().resource_mut::<Pressed>().just.clear();
            self.app.world().resource::<Prompt>().text.clone()
        }
        fn heard(&self) -> &Heard {
            self.app.world().resource()
        }
        fn health(&self) -> f32 {
            self.app.world().get::<Health>(self.me).unwrap().now
        }
    }
    /// On the road, with the village in the haze.
    const ON_THE_WAY: Vec3 = Vec3::new(110.0, 0.0, -748.0);

    #[test]
    fn who_lives_here_comes_with_the_player_and_goes() {
        let mut game = Game::new(Vec3::ZERO, 0);
        game.stay(Vec3::ZERO);
        assert_eq!((game.heard().people, game.heard().boats), (0, 0));
        game.stay(ON_THE_WAY);
        game.stay(ON_THE_WAY);
        assert_eq!((game.heard().people, game.heard().boats), (3, 1));
        assert_eq!(there(&game), (3, 1));
        assert_eq!(game.app.world().resource::<Blips>().0.len(), 2);
        game.stay(Vec3::ZERO);
        assert_eq!(there(&game), (0, 0));
        assert_eq!(game.app.world_mut().query::<&Person>().iter(game.app.world()).count(), 0);
    }

    /// How many people and boats are out here.
    fn there(game: &Game) -> (usize, usize) {
        let w = game.app.world().resource::<Wilds>();
        (w.people.iter().flatten().count(), w.boats.iter().flatten().count())
    }
    /// On the long stage, beside the airboat.
    const ON_THE_STAGE: Vec3 = Vec3::new(241.5, -1.4, -826.0);

    #[test]
    fn a_game_loaded_in_the_village_finds_it_lived_in() {
        let mut game = Game::new(ON_THE_STAGE, 0);
        game.stay(ON_THE_STAGE);
        assert_eq!(there(&game), (3, 1));
        // The same when the player comes from the city in one leap.
        let mut game = Game::new(Vec3::ZERO, 0);
        game.stay(Vec3::ZERO);
        game.stay(ON_THE_STAGE);
        assert_eq!(there(&game), (3, 1));
        // But nobody appears before the eyes of somebody who is there.
        let odile = game.app.world().resource::<Wilds>().people[0].unwrap();
        game.app.world_mut().despawn(odile);
        game.stay(ON_THE_STAGE);
        assert_eq!(there(&game), (2, 1));
    }

    #[test]
    fn a_hired_boat_that_was_saved_has_the_berth_for_itself() {
        let mut game = Game::new(ON_THE_STAGE, 100);
        let body = Body { at: BOATS[0].1 + Vec3::new(1.0, 0.1, 2.0), ..default() };
        let own = game.app.world_mut().spawn((body, Vehicle { keeper: Keeper::Player, ..default() }, Owner("water"))).id();
        game.stay(ON_THE_STAGE);
        assert_eq!((there(&game), game.heard().boats), ((3, 0), 0));
        // Nobody pays twice for it.
        assert_eq!(game.press(LOCALS[0].at + Vec3::new(0.0, 0.0, -2.2)), "E  HIRE THE AIRBOAT, $60");
        assert!(game.heard().paid == 0 && game.heard().said == 1);
        // Once it is gone, and the player too for a while, there is a new one.
        game.app.world_mut().despawn(own);
        game.stay(ON_THE_WAY);
        assert_eq!(there(&game), (3, 1));
    }

    #[test]
    fn stew_heals_and_the_airboat_is_hired_once() {
        let mut game = Game::new(ON_THE_WAY, 100);
        game.stay(ON_THE_WAY);
        let [odile, benoit] = [0, 1].map(|i| LOCALS[i].at + Vec3::new(0.0, 0.0, -2.2));
        assert_eq!(game.press(benoit), "E  BOWL OF STEW, $9");
        assert!(game.health() == 70.0 && game.heard().paid == -9);
        assert_eq!(game.press(odile), "E  HIRE THE AIRBOAT, $60");
        assert_eq!(game.heard().paid, -69);
        let boat = game.app.world().resource::<Wilds>().boats[0].unwrap();
        assert_eq!(game.app.world().get::<Vehicle>(boat).unwrap().keeper, Keeper::Player);
        game.press(odile);
        game.app.insert_resource(Wallet { cash: 3, ..default() });
        game.press(benoit);
        assert!(game.heard().paid == -69 && game.heard().said == 4 && game.health() == 70.0);
    }

    #[test]
    fn nobody_pays_for_a_stew_they_have_not_read_of() {
        for (line, paid) in [("E  STOP CALL", 0), ("E  BOWL OF STEW, $9", -9)] {
            let mut game = Game::new(ON_THE_WAY, 100);
            game.stay(ON_THE_WAY);
            let read = move |mut p: ResMut<Prompt>| p.was = Some([line.into(), String::new()]);
            game.app.add_systems(Update, read.before(Phase::Think));
            assert_eq!(game.press(LOCALS[1].at + Vec3::new(0.0, 0.0, -2.2)), "E  BOWL OF STEW, $9");
            assert_eq!((game.heard().paid, game.health() > 30.0), (paid, paid < 0), "{line}");
        }
    }

    #[test]
    fn the_stairs_lead_up_and_down() {
        let mut game = Game::new(STAIRS.foot, 0);
        assert_eq!(game.press(STAIRS.foot), "E  UP TO THE LIGHT");
        assert_eq!(game.press(STAIRS.head), "E  DOWN THE STAIRS");
        assert_eq!(game.heard().went, [STAIRS.head, STAIRS.foot]);
        assert_eq!(game.press(Vec3::ZERO), "");
    }
}

#[test]
fn no_strip_of_grass_runs_through_the_camps_yard() {
    let roads = land::roads();
    let faces = roads.iter().flat_map(|s| &s.faces).filter(|f| f.corners.iter().all(|c| CAMP.ring(flat(*c)) < 0.6));
    let faces: Vec<_> = faces.collect();
    let flat_earth = |f: &&crate::shape::Face| f.look == Look::Earth && f.corners.iter().all(|c| (c.y - f.corners[0].y).abs() < 0.01);
    assert!(!faces.is_empty() && faces.iter().all(flat_earth), "a side of the track shows in the yard");
}

#[test]
fn every_bulb_hangs_from_a_roof() {
    let world = oc_city::collide::World::from_boxes(places::solids().collect());
    let cords: Vec<_> = PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| b.size.x == places::CORD).collect();
    assert_eq!(cords.len(), 7);
    for c in cords {
        let foot = c.at - Vec3::Y * c.size.y / 2.0;
        let roof = world.sweep(foot, Vec3::Y, 8.0, 0.0);
        assert!((roof - c.size.y).abs() < 0.1, "the cord at {foot} is {} m long, the roof {roof} m up", c.size.y);
    }
}

/// The shader lights nothing more than 6 m below a bulb. Where the light still shows, that would be a hard edge on a beach.
#[test]
fn the_islands_lamps_light_their_beaches_without_an_edge() {
    let shown = |l: &&glam::Vec4| l.truncate() != LIGHT && ISLES.iter().any(|i| i.ring(flat(l.truncate())) < 1.0);
    let lamps: Vec<_> = LAMPS.iter().filter(shown).collect();
    assert!(lamps.len() > 5);
    for l in lamps {
        for k in 0..32 * 12 {
            let far = l.w * (k / 32 + 1) as f32 / 13.0;
            let p = flat(l.truncate()) + Vec2::from_angle((k % 32) as f32 * std::f32::consts::TAU / 32.0) * far;
            assert!(ground(p) < SEA || l.y - ground(p) < 6.0, "the light of the lamp at {l} ends at {p}");
        }
    }
}
