//! The meshes of the city come and go with the camera, tile by tile. What the rules know of the city stays in memory whole; only what the
//! graphics card holds is let go of where nobody can see it, and built anew beside the game before anybody can.
//!
//! A tile has two layers: what is seen from afar, and the small things that are only drawn close by. Each is asked for a little farther
//! out than it is seen ([`Band::lead`]), and kept a little farther out than that, so that somebody who walks to and fro costs nothing.
//! Who gets somewhere at once (a cut in a film, a new life, a journey) sees no hole either: what is missing there is built in that frame.
//!
//! While the game loads, no tile is built. The first picture, which the loading screen still hides, has those built that it shows.
//!
//! In a browser all of them are loaded and nothing is let go of: there a tile would be built between two frames, and that would show.

use crate::{
    citymesh::{self, CHUNK, Chunk, SQUARES},
    game::{Game, Loader},
    look::{Live, Retro, TAG_DETAIL},
    stage::{Patch, Stage},
};
use bevy::{camera::visibility::NoAutoAabb, math::Vec3Swizzles, mesh::MeshTag, prelude::*};
use oc_build::wants::Changed;
use oc_city::export::City;
use oc_contract::Town;
use oc_platform::{thread, time};
use std::sync::{Mutex, PoisonError, mpsc};

/// Metres past what is seen.
#[derive(Clone, Copy)]
struct Band {
    /// Asked for from here on.
    lead: f32,
    /// Let go of from here on.
    keep: f32,
}
/// Whoever climbs in a helicopter sees almost two hundred metres farther each second, so what is seen from afar has the wider band.
const BANDS: [Band; 2] = [Band { lead: 200.0, keep: 320.0 }, Band { lead: 90.0, keep: 170.0 }];
/// So many layers go in one frame.
const GO: usize = 3;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum State {
    /// The tile has nothing of the kind.
    #[default]
    Empty,
    Held,
    Gone,
    Asked,
}

#[derive(Default)]
struct Layer {
    /// Of its pieces, once it was built.
    centres: Vec<Vec2>,
    /// The tile's, before that.
    bounds: Option<Rect>,
    held: Vec<Entity>,
    state: State,
}

impl Layer {
    fn distance(&self, eye: Vec2) -> f32 {
        match self.bounds {
            Some(all) => (eye.distance(eye.clamp(all.min, all.max)) - CHUNK).max(0.0),
            None => self.centres.iter().map(|c| c.distance(eye)).fold(f32::INFINITY, f32::min),
        }
    }
}

/// What is to happen to a layer.
#[derive(PartialEq, Debug)]
enum Next {
    Nothing,
    /// It is seen and not there.
    Now,
    Ask,
    Go,
}

fn next(state: State, distance: f32, reach: f32, band: Band) -> Next {
    match state {
        State::Gone | State::Asked if distance < reach => Next::Now,
        State::Gone if distance < reach + band.lead => Next::Ask,
        State::Held if distance > reach + band.keep => Next::Go,
        _ => Next::Nothing,
    }
}

/// A tile's chunks, built from the city as it was in generation `u32`: see [`Stream::forget`].
type Built = (usize, u32, Vec<Chunk>);

/// Which parts of the city are on the graphics card.
#[derive(Resource)]
pub struct Stream {
    /// By tile: what is seen from afar, and the small things.
    tiles: Vec<[Layer; 2]>,
    send: mpsc::Sender<Built>,
    from: Mutex<mpsc::Receiver<Built>>,
    /// Built beside the game and not yet needed.
    ready: Vec<Built>,
    /// By tile: which version of the city its meshes were built from. Raised by [`Stream::forget`], so that what was built before is dropped.
    gens: Vec<u32>,
    /// Everything was loaded and stays.
    whole: bool,
    pub count: Count,
}

/// For the reports.
#[derive(Default, Clone, Copy, Debug)]
pub struct Count {
    pub gone: usize,
    pub built: usize,
    /// Built while the picture waited, and the longest that it had to.
    pub hasty: usize,
    pub longest_ms: f32,
    /// Held now, and the fewest once the town was open.
    pub triangles: usize,
    pub fewest: usize,
}

/// Whether all of the city is loaded at the start and stays: in a browser, and with `OPENCITY_STREAM=off`, to compare with.
pub fn whole() -> bool {
    !oc_platform::THREADS || oc_platform::env::var("OPENCITY_STREAM").is_ok_and(|v| v == "off")
}

impl Count {
    pub fn tell(&self) -> String {
        let Count { gone, built, hasty, longest_ms, triangles, fewest } = self;
        format!(
            "the city: {triangles} triangles on the card, {fewest} at the fewest; {gone} layers let go of, {built} tiles built again, \
             {hasty} of them in haste, {longest_ms:.0} ms at the longest"
        )
    }
}

impl Default for Stream {
    fn default() -> Stream {
        let (send, from) = mpsc::channel();
        Stream {
            tiles: Vec::new(),
            send,
            from: Mutex::new(from),
            ready: Vec::new(),
            gens: Vec::new(),
            whole: whole(),
            count: Count::default(),
        }
    }
}

impl Stream {
    /// Puts a piece on the graphics card.
    pub fn take(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, stage: &Stage, tile: usize, chunk: Chunk) {
        if self.tiles.len() <= tile {
            self.tiles.resize_with(tile + 1, default);
        }
        let layer = &mut self.tiles[tile][chunk.detail as usize];
        let mut e = commands.spawn((
            Mesh3d(meshes.add(chunk.mesh)),
            MeshMaterial3d(stage.retro.clone()),
            chunk.bounds,
            NoAutoAabb,
            MeshTag::new(if chunk.detail { TAG_DETAIL } else { 0 }),
            Visibility::Hidden,
            Patch { centre: chunk.centre, detail: chunk.detail, gone: false },
            Piece(chunk.triangles),
        ));
        if let Some(winter) = chunk.winter {
            e.insert(CrownPart(winter));
        }
        layer.held.push(e.id());
        layer.centres.push(chunk.centre);
        layer.state = State::Held;
        self.count.triangles += chunk.triangles;
    }

    /// Lets go of the meshes of these tiles, whose city has changed: what is built next comes from the city as it is now, and whatever
    /// was being built from the old one is dropped when it arrives. Says what to despawn; the caller does that.
    pub fn forget(&mut self, city: &City, tiles: &[usize]) -> Vec<Entity> {
        let mut gone = Vec::new();
        let known = self.tiles.len();
        for &k in tiles.iter().filter(|k| **k < known) {
            self.gens[k] += 1;
            let b = &city.tiles[k].bounds;
            for layer in self.tiles[k].iter_mut() {
                gone.append(&mut layer.held);
                layer.centres.clear();
                layer.bounds = Some(Rect::new(b.min_x, b.min_z, b.max_x, b.max_z));
                layer.state = State::Gone;
            }
        }
        self.ready.retain(|(k, _, _)| !tiles.contains(k));
        gone
    }

    /// Everything of a tile that is not there, and only that.
    fn put(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, stage: &Stage, (tile, _, chunks): Built, wanted: [bool; 2]) {
        let missing = [0, 1].map(|k| !matches!(self.tiles[tile][k].state, State::Held | State::Empty));
        for (layer, _) in self.tiles[tile].iter_mut().zip(missing).filter(|(_, missing)| *missing) {
            (layer.bounds, layer.state) = (None, State::Empty);
            layer.centres.clear();
        }
        for chunk in chunks.into_iter().filter(|c| missing[c.detail as usize]) {
            if wanted[chunk.detail as usize] {
                self.take(commands, meshes, stage, tile, chunk);
            } else {
                // Built along with the other, or out of reach again before it came.
                let layer = &mut self.tiles[tile][chunk.detail as usize];
                layer.centres.push(chunk.centre);
                layer.state = State::Gone;
            }
        }
        self.count.built += 1;
    }
}

/// The triangles of a piece of the city.
#[derive(Component)]
pub struct Piece(usize);

/// A crown of a tree: the leaves (`false`), or the bare crown of winter (`true`). See [`Chunk::winter`].
#[derive(Component)]
pub struct CrownPart(pub bool);

/// Rebuilds the tiles that a plot's clearing, or the putting back of its filling, has changed. Meshes come and go as the camera moves, so the next [`stream`] builds them
/// when they are seen; but a city that is all loaded at once has no such pass, so there they are built here, in this frame.
#[allow(clippy::too_many_arguments)]
pub fn forget_cleared(
    mut commands: Commands,
    mut stream: ResMut<Stream>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut changed: MessageReader<Changed>,
    town: Option<Res<Town>>,
    stage: Res<Stage>,
    pieces: Query<&Piece>,
) {
    let Some(town) = town else { return };
    let grounds: Vec<[f32; 4]> = changed.read().map(|c| c.ground).collect();
    if grounds.is_empty() {
        return;
    }
    let stream = &mut *stream;
    for tile in town.city.tiles.iter().skip(stream.tiles.len()) {
        let b = &tile.bounds;
        let bounds = Some(Rect::new(b.min_x, b.min_z, b.max_x, b.max_z));
        stream.tiles.push([0, 1].map(|_| Layer { bounds, state: State::Gone, ..default() }));
        stream.gens.push(0);
    }
    for ground in grounds {
        let tiles: Vec<usize> = town
            .city
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let b = &t.bounds;
                b.max_x >= ground[0] && b.min_x <= ground[2] && b.max_z >= ground[1] && b.min_z <= ground[3]
            })
            .map(|(k, _)| k)
            .collect();
        for e in stream.forget(&town.city, &tiles) {
            stream.count.triangles -= pieces.get(e).map_or(0, |p| p.0);
            commands.entity(e).despawn();
        }
        if stream.whole {
            let wanted = [true, true];
            for (k, chunks) in at_once(&town.city, &tiles) {
                let version = stream.gens[k];
                stream.put(&mut commands, &mut meshes, &stage, (k, version, chunks), wanted);
            }
        }
    }
}

/// How far from the camera the middle of a piece may be to be drawn. Buildings lean out of their chunk by up to half their size.
pub fn reach(detail: bool, small: f32, haze: f32) -> f32 {
    if detail { small + 46.0 } else { haze + 75.0 }
}

/// Builds these tiles while the picture waits, on as many threads as there are tiles, up to eight.
fn at_once(city: &City, tiles: &[usize]) -> Vec<(usize, Vec<Chunk>)> {
    thread::scope(|s| {
        let work: Vec<_> = tiles
            .chunks(tiles.len().div_ceil(8).max(1))
            .map(|part| s.spawn(move || part.iter().map(|&k| (k, citymesh::tile_chunks(&city.tiles[k]))).collect::<Vec<_>>()))
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    })
}

/// The pictures of the light on the ground of every town, as they come. The material wears those of the nearest.
#[derive(Resource, Default)]
pub struct GroundLight {
    pub sets: [Option<[Handle<Image>; 3]>; SQUARES.len()],
    worn: usize,
}
impl GroundLight {
    /// The town whose pictures are wanted. In the middle of the bay it stays as it is for a while.
    fn nearest(&self, at: Vec2) -> usize {
        let far = |k: usize| SQUARES[k].distance(at) - if k == self.worn { 60.0 } else { 0.0 };
        (0..SQUARES.len()).filter(|k| self.sets[*k].is_some()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(self.worn)
    }
}

/// Takes in the pictures of the towns after the first and changes to those of the nearest.
pub fn light_ground(
    mut light: ResMut<GroundLight>,
    (game, loader, stage): (Res<Game>, Res<Loader>, Res<Stage>),
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Retro>>,
    mut live: ResMut<Live>,
) {
    if !loader.done {
        return;
    }
    if let Ok((k, set)) = loader.others.lock().unwrap_or_else(PoisonError::into_inner).try_recv() {
        light.sets[k] = Some(set.map(|image| images.add(image)));
    }
    let eye = game.eye_transform().translation;
    let k = light.nearest(eye.xz());
    if k == light.worn {
        return;
    }
    let Some([baked, neon, roofs]) = light.sets[k].clone() else { return };
    // The card needs a moment for a new picture; until then the old ones stay with their own square.
    for of in [&stage.retro, &stage.blended] {
        if let Some(mut m) = materials.get_mut(of) {
            (m.baked, m.neon, m.roofs) = (baked.clone(), neon.clone(), roofs.clone());
        }
    }
    live.square = SQUARES[k].row();
    light.worn = k;
}

/// Lets go of what is far away and has what comes nearer built.
#[allow(clippy::too_many_arguments)]
pub fn stream(
    mut commands: Commands,
    mut stream: ResMut<Stream>,
    mut meshes: ResMut<Assets<Mesh>>,
    (game, town, loader): (Res<Game>, Option<Res<Town>>, Res<Loader>),
    (light, picture): (Res<oc_sky::wants::Light>, Res<oc_sky::wants::Picture>),
    stage: Res<Stage>,
    pieces: Query<&Piece>,
) {
    let Some(town) = town.filter(|_| loader.done && game.ready && !stream.whole) else { return };
    let eye = game.eye_transform().translation;
    let at = Vec2::new(eye.x, eye.z);
    let (_, haze) = picture.haze(&light.look, eye);
    let reaches = [false, true].map(|detail| reach(detail, picture.detail(), haze));
    let stream = &mut *stream;
    for tile in town.city.tiles.iter().skip(stream.tiles.len()) {
        let b = &tile.bounds;
        let bounds = Some(Rect::new(b.min_x, b.min_z, b.max_x, b.max_z));
        stream.tiles.push([0, 1].map(|_| Layer { bounds, state: State::Gone, ..default() }));
        stream.gens.push(0);
    }

    let (mut now, mut ask, mut go) = (Vec::new(), Vec::new(), Vec::new());
    for (k, layers) in stream.tiles.iter_mut().enumerate() {
        let next: [Next; 2] = std::array::from_fn(|i| next(layers[i].state, layers[i].distance(at), reaches[i], BANDS[i]));
        if next.contains(&Next::Now) {
            now.push(k);
        } else if next.contains(&Next::Ask) {
            ask.push(k);
        }
        for i in 0..2 {
            match next[i] {
                Next::Ask => layers[i].state = State::Asked,
                Next::Go => go.push((k, i)),
                _ => (),
            }
        }
    }

    for &(k, i) in go.iter().take(GO) {
        let layer = &mut stream.tiles[k][i];
        layer.state = State::Gone;
        for e in layer.held.drain(..) {
            stream.count.triangles -= pieces.get(e).map_or(0, |p| p.0);
            commands.entity(e).despawn();
        }
        stream.count.gone += 1;
    }

    if !ask.is_empty() {
        let (city, send) = (town.city.clone(), stream.send.clone());
        let asked: Vec<(usize, u32)> = ask.iter().map(|&k| (k, stream.gens[k])).collect();
        thread::spawn(move || asked.into_iter().all(|(k, version)| send.send((k, version, citymesh::tile_chunks(&city.tiles[k]))).is_ok()));
    }
    let near = |layers: &[Layer; 2]| std::array::from_fn(|i| layers[i].distance(at) < reaches[i] + BANDS[i].lead);
    let fresh: Vec<Built> = stream.from.get_mut().unwrap_or_else(PoisonError::into_inner).try_iter().collect();
    stream.ready.extend(fresh.into_iter().filter(|b| stream.gens.get(b.0) == Some(&b.1)));
    // What is seen now comes now, of the rest one tile a frame.
    let mut spare = true;
    let (ready, later) = std::mem::take(&mut stream.ready).into_iter().partition(|(k, _, _)| now.contains(k) || std::mem::take(&mut spare));
    stream.ready = later;
    let ready: Vec<Built> = ready;
    now.retain(|k| !ready.iter().any(|(r, _, _)| r == k));
    for built in ready {
        let wanted = near(&stream.tiles[built.0]);
        stream.put(&mut commands, &mut meshes, &stage, built, wanted);
    }

    if !now.is_empty() {
        let begun = time::Instant::now();
        for (k, chunks) in at_once(&town.city, &now) {
            let wanted = near(&stream.tiles[k]);
            stream.put(&mut commands, &mut meshes, &stage, (k, stream.gens[k], chunks), wanted);
        }
        stream.count.hasty += now.len();
        stream.count.longest_ms = stream.count.longest_ms.max(begun.elapsed().as_secs_f32() * 1000.0);
    }
    if go.is_empty() {
        let fewest = &mut stream.count.fewest;
        *fewest = if *fewest == 0 { stream.count.triangles } else { stream.count.triangles.min(*fewest) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_there_before_it_is_seen_and_does_not_come_and_go() {
        let band = Band { lead: 200.0, keep: 320.0 };
        let at = |state, distance| next(state, distance, 500.0, band);
        assert_eq!([at(State::Held, 100.0), at(State::Held, 800.0)], [Next::Nothing, Next::Nothing]);
        assert_eq!(at(State::Held, 821.0), Next::Go);
        // Whoever let go of it has to come a good deal nearer before it is asked for again.
        assert_eq!([at(State::Gone, 821.0), at(State::Gone, 701.0)], [Next::Nothing, Next::Nothing]);
        assert_eq!([at(State::Gone, 699.0), at(State::Asked, 699.0)], [Next::Ask, Next::Nothing]);
        // Seen, and not there: at once, whether it was asked for or not.
        assert_eq!([at(State::Gone, 499.0), at(State::Asked, 499.0)], [Next::Now, Next::Now]);
        assert_eq!([at(State::Empty, 0.0), at(State::Empty, 9999.0)], [Next::Nothing, Next::Nothing]);
    }

    #[test]
    fn a_layer_without_pieces_is_nowhere_near() {
        assert_eq!(Layer::default().distance(Vec2::ZERO), f32::INFINITY);
    }

    #[test]
    fn whoever_flies_up_as_fast_as_can_be_finds_the_town_there() {
        // A tile takes less than a quarter of a second. In that time the haze moves away from who climbs by 30 m a second.
        let look = oc_sky::look::look(14.0, &default());
        let farther =
            (0..60).map(|k| k as f32 * 5.0).map(|h| look.haze(Vec3::Y * (h + 7.5)).1 - look.haze(Vec3::Y * h).1).fold(0.0, f32::max);
        assert!(farther + 110.0 * 0.25 < BANDS[0].lead, "{farther}");
        // And so does whoever flies low out over the bay, where it draws back too.
        let out = |x: f32| look.haze(Vec3::new(x, 3.0, 0.0)).1;
        let farther = (140..380).map(|k| k as f32 * 5.0).map(|x| (out(x + 27.5) - out(x)).abs()).fold(0.0, f32::max);
        assert!(farther > 50.0 && farther + 110.0 * 0.25 < BANDS[0].lead, "{farther}");
    }

    /// `OPENCITY_CITY=<folder of the city> cargo test --release -- --ignored --nocapture probe_tiles`: what the tiles of the real city weigh, and how long each takes.
    #[test]
    #[ignore = "a measurement"]
    fn probe_tiles() {
        let folder = oc_platform::env::var("OPENCITY_CITY").unwrap_or("assets/imported/city-export".into());
        let city = City::read(std::path::Path::new(&folder)).unwrap();
        let (mut sums, mut times) = ([(0, 0); 2], Vec::new());
        for tile in &city.tiles {
            let begun = time::Instant::now();
            let chunks = citymesh::tile_chunks(tile);
            times.push(begun.elapsed().as_secs_f32() * 1000.0);
            for c in chunks {
                let bytes = c.mesh.get_vertex_buffer_size() + c.mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
                let sum = &mut sums[c.detail as usize];
                *sum = (sum.0 + c.triangles, sum.1 + bytes);
            }
        }
        let total: f32 = times.iter().sum();
        times.sort_by(f32::total_cmp);
        println!(
            "{} tiles; far, near (triangles, bytes): {sums:?}; ms: {:?} to {:?}; total {total:.1} ms",
            times.len(),
            times.first(),
            times.last()
        );
    }

    /// A tile whose city has changed is let go of at once, and the meshes built from the city before are dropped, wherever they are.
    #[test]
    fn a_changed_tile_is_let_go_of_and_what_was_built_from_the_old_city_is_dropped() {
        let folder = oc_city::export::folder();
        if !folder.join("layout.json").is_file() {
            eprintln!("skipped: no city at {}", folder.display());
            return;
        }
        let city = City::read(&folder).unwrap();
        let n = city.tiles.len();
        let mut stream =
            Stream { tiles: (0..n).map(|_| [Layer::default(), Layer::default()]).collect(), gens: vec![0; n], ..Stream::default() };
        for layer in &mut stream.tiles[0] {
            layer.state = State::Held;
            layer.centres.push(Vec2::ZERO);
        }
        stream.ready.push((0, 0, Vec::new()));
        stream.ready.push((1, 0, Vec::new()));
        let gone = stream.forget(&city, &[0]);
        assert!(gone.is_empty(), "no pieces were on the card in this test");
        assert_eq!((stream.gens[0], stream.gens[1]), (1, 0), "only the changed tile is a new version");
        assert!(stream.tiles[0].iter().all(|l| l.state == State::Gone && l.centres.is_empty() && l.bounds.is_some()));
        assert!(stream.tiles[1].iter().all(|l| l.state == State::Empty), "the other tiles are as they were");
        assert_eq!(stream.ready.iter().map(|b| b.0).collect::<Vec<_>>(), vec![1], "what was built ready for the changed tile is dropped");
    }
}
