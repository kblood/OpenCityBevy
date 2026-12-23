//! With the feature `measure`: what the game holds, asks for and would have drawn, told every ten game seconds. It sits
//! here because every program that runs on this Bevy gets it that way without a changed line of its own.
use real::{
    camera::visibility::ViewVisibility,
    ecs::{self as bevy_ecs, system::SystemState},
    mesh::{Mesh3d, VertexAttributeValues},
    platform::collections::HashSet,
    prelude::*,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

struct Counted;
static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
/// More or, with a `size` below zero, less. Gives what it is then. An Amiga has one processor and pays dearly for an exchange that cannot
/// be interrupted; there a number gets lost if two threads count in the same moment, and these are only for telling.
#[inline(always)]
fn count(what: &AtomicUsize, size: isize) -> usize {
    if cfg!(target_arch = "m68k") {
        let now = what.load(Relaxed).wrapping_add_signed(size);
        what.store(now, Relaxed);
        return now;
    }
    what.fetch_add(size as usize, Relaxed).wrapping_add_signed(size)
}
#[inline(always)]
fn hold(size: isize) {
    let now = count(&HELD, size);
    if now > MOST.load(Relaxed) {
        MOST.fetch_max(now, Relaxed);
    }
}
impl Counted {
    #[inline(always)]
    fn add(p: *mut u8, size: usize) {
        hold(size as isize);
        count(&CALLS, 1);
        #[cfg(feature = "spans")]
        crate::heap::add(size);
        #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
        crate::holders::add(p, size);
        let _ = p;
    }
    #[inline(always)]
    fn gone(p: *mut u8, size: usize) {
        count(&HELD, -(size as isize));
        #[cfg(feature = "spans")]
        crate::heap::gone(size);
        #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
        crate::holders::gone(p, size);
        let _ = p;
    }
}
// Never inlined: they would stand at each of the 60,000 places in the game that take memory or give it back, 2 MB of code.
unsafe impl GlobalAlloc for Counted {
    #[inline(never)]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        Self::add(p, l.size());
        p
    }
    #[inline(never)]
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        Self::add(p, l.size());
        p
    }
    #[inline(never)]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        Self::gone(p, l.size());
        unsafe { System.dealloc(p, l) }
    }
    /// The system's own may leave the block where it is.
    #[inline(never)]
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        // Counted as if both were there for a moment, which is so when the block moves.
        #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
        crate::holders::gone(p, l.size());
        let q = unsafe { System.realloc(p, l, new) };
        if q.is_null() {
            return q;
        }
        #[cfg(feature = "spans")]
        crate::heap::moved(l.size(), new);
        #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
        crate::holders::add(q, new);
        hold(new as isize);
        count(&HELD, -(l.size() as isize));
        count(&CALLS, 1);
        q
    }
}
#[global_allocator]
static MEMORY: Counted = Counted;

/// Bytes the program holds, and the most it ever held.
pub fn held() -> (usize, usize) {
    (HELD.load(Relaxed), MOST.load(Relaxed))
}

/// At the very start of a program: with `HOLDERS=0,900` everything held at picture 900 is told, not only what came later.
#[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
pub fn begin() {
    crate::holders::frame(0);
}

#[derive(Resource)]
struct Measure {
    frame: Instant,
    frames: u32,
    took: Vec<f32>,
    calls: usize,
}

pub fn build(app: &mut App) {
    app.insert_resource(Measure { frame: Instant::now(), frames: 0, took: Vec::new(), calls: 0 }).add_systems(Last, tell);
}

fn triangles(mesh: &Mesh) -> usize {
    mesh.try_indices().map_or(mesh.count_vertices(), |i| i.len()) / 3
}

type Seen<'w, 's> = (Query<'w, 's, (&'static Mesh3d, Option<&'static ViewVisibility>)>, Res<'w, Assets<Mesh>>, Res<'w, Assets<Image>>);

/// Bytes per row of the entities that have this part, and how many there are.
fn rows(world: &World, part: &str) {
    let named = |id| world.components().get_name(id).is_some_and(|n| n.to_string().ends_with(part));
    let (mut n, mut bytes, mut parts, mut kinds) = (0, 0, 0, 0);
    for a in world.archetypes().iter().filter(|a| !a.is_empty() && a.components().iter().any(|c| named(*c))) {
        let size: usize = a.components().iter().filter_map(|c| world.components().get_info(*c)).map(|c| c.layout().size() + 8).sum();
        n += a.len() as usize;
        bytes += size * a.len() as usize;
        parts = parts.max(a.components().len());
        kinds += 1;
    }
    println!("  {n} with {part}: {} bytes each in Bevy, up to {parts} parts, {kinds} archetypes", bytes / n.max(1));
}

fn tell(world: &mut World, state: &mut SystemState<Seen<'static, 'static>>) {
    #[cfg(all(windows, target_arch = "x86_64"))]
    let (stepped, step) = {
        let frames = world.resource::<Measure>().frames;
        let list = std::env::var("STEP_FRAMES").unwrap_or_default();
        let wanted = |n: u32| list.split(',').any(|f| f.trim().parse() == Ok(n));
        (wanted(frames), wanted(frames + 1))
    };
    #[cfg(all(windows, target_arch = "x86_64"))]
    if stepped {
        crate::steps::end();
        rows(world, "contract::Person");
        rows(world, "contract::Vehicle");
        let sizes: usize = world.components().iter_registered().count();
        println!("  {sizes} component kinds");
    }
    let mut m = world.resource_mut::<Measure>();
    let took = m.frame.elapsed().as_secs_f32() * 1000.0;
    m.took.push(took);
    m.frames += 1;
    #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
    crate::holders::frame(m.frames);
    if m.frames.is_multiple_of(300) {
        let mut took = std::mem::take(&mut m.took);
        took.sort_by(f32::total_cmp);
        let calls = (CALLS.load(Relaxed) - m.calls) / 300;
        let frames = m.frames;
        println!(
            "frame {frames}: {:.3} ms on average, middle {:.3}, 95 of 100 under {:.3}, worst {:.2}; {calls} allocations a frame; {:.1} MB held, {:.1} at most; {} entities, {} archetypes",
            took.iter().sum::<f32>() / 300.0,
            took[150],
            took[285],
            took[299],
            HELD.load(Relaxed) as f32 / 1048576.0,
            MOST.load(Relaxed) as f32 / 1048576.0,
            world.entities().count_spawned(),
            world.archetypes().len(),
        );
        if let Ok((drawn, meshes, images)) = state.get(world) {
            let (mut all, mut seen, mut objects) = (0, 0, 0);
            for (mesh, visible) in &drawn {
                let n = meshes.get(&mesh.0).map_or(0, triangles);
                all += n;
                if visible.is_some_and(|v| v.get()) {
                    seen += n;
                    objects += 1;
                }
            }
            let bytes: usize = meshes
                .iter()
                .map(|(_, m)| m.try_attributes().map_or(0, |a| a.map(|(_, v): (_, &VertexAttributeValues)| v.get_bytes().len()).sum()))
                .sum();
            let kept: usize = meshes.iter().map(|(_, m)| triangles(m)).sum();
            println!(
                "  meshes: {} of them, {kept} triangles, {:.1} MB; put up {} objects with {all} triangles; before the camera {objects} with {seen}",
                meshes.iter().count(),
                bytes as f32 / 1048576.0,
                drawn.iter().count(),
            );
            let mut sizes = HashSet::new();
            let bytes: usize = images.iter().map(|(_, i)| i.data.as_ref().map_or(0, Vec::len)).sum();
            for (_, i) in images.iter() {
                let s = i.texture_descriptor.size;
                sizes.insert(format!("{}x{}x{} {:?}", s.width, s.height, s.depth_or_array_layers, i.texture_descriptor.format));
            }
            println!("  images: {:.2} MB: {sizes:?}", bytes as f32 / 1048576.0);
        }
        world.resource_mut::<Measure>().calls = CALLS.load(Relaxed);
    }
    world.resource_mut::<Measure>().frame = Instant::now();
    #[cfg(all(windows, target_arch = "x86_64"))]
    if step {
        crate::steps::begin();
    }
}
