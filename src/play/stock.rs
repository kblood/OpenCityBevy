//! What the game has of the machine's memory, and what fills it: the line of the step `memory`.
//!
//! Bevy keeps a table for every combination of components that anything ever had, and never forgets one. Each has a list as long as
//! the number of the last bundle that was put on something in it, 64 bytes for every number, and two by the numbers of its
//! components. So a new combination costs tens of thousands of bytes, though nothing may ever have it again. Every component that comes
//! and goes by itself can double their number: the line names those that did most.

use super::*;
use bevy::{
    ecs::{
        archetype::Archetypes,
        bundle::Bundles,
        component::{ComponentId, Components},
        entity::Entities,
    },
    mesh::Indices,
};

/// What Bevy keeps for one bundle that may be put on an archetype (`ArchetypeAfterBundleInsert`), and for one component.
const EDGE: usize = 64;
const COLUMN: usize = 8;
/// So many components are named.
const NAMED: usize = 12;

/// Places for entities and archetypes on the drawing side, which has a world of its own.
static DRAWN: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
pub(super) fn drawn(entities: &Entities, archetypes: &Archetypes) {
    DRAWN[0].store(entities.len() as usize, Ordering::Relaxed);
    DRAWN[1].store(archetypes.len(), Ordering::Relaxed);
}

/// What fills up when somebody forgets to tidy up.
#[derive(SystemParam)]
pub(super) struct Stock<'w> {
    entities: &'w Entities,
    archetypes: &'w Archetypes,
    bundles: &'w Bundles,
    components: &'w Components,
    meshes: Option<Res<'w, Assets<Mesh>>>,
    images: Option<Res<'w, Assets<Image>>>,
    looks: Option<Res<'w, Assets<crate::look::Retro>>>,
    sounds: Option<Res<'w, Assets<AudioSource>>>,
    city: Option<Res<'w, crate::stream::Stream>>,
}

impl Stock<'_> {
    pub(super) fn tell(&self, name: &str) -> String {
        fn count<A: Asset>(all: Option<&Assets<A>>) -> usize {
            all.map_or(0, Assets::len)
        }
        // Linux tells it; elsewhere the line says so.
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let of = |what: &str| status.lines().find(|l| l.starts_with(what)).map_or("unknown", |l| l[what.len()..].trim());
        let heap =
            heap().map_or("unknown".into(), |[used, free]| format!("{} kB in use and {} kB free but kept", used / 1024, free / 1024));
        let shapes: usize = self.meshes.iter().flat_map(|all| all.iter()).map(|(_, mesh)| weight(mesh)).sum();
        let sorts = Sorts::of(self.archetypes, self.bundles);
        format!(
            "MEMORY {name}: {}, {} without files and the card, at most {}; {} entities in {} places, {} meshes, {} images, {} looks, {} sounds; \
             heap {heap}; meshes {} kB; {} archetypes, {} of them empty, {} of people, {} of vehicles, at least {} kB, with {} bundles and {} components; \
             on the drawing side {} places, {} archetypes; {}; doubled by {}",
            of("VmRSS:"),
            of("RssAnon:"),
            of("VmHWM:"),
            self.entities.count_spawned(),
            self.entities.len(),
            count(self.meshes.as_deref()),
            count(self.images.as_deref()),
            count(self.looks.as_deref()),
            count(self.sounds.as_deref()),
            shapes / 1024,
            sorts.all,
            sorts.empty,
            self.having::<Person>(),
            self.having::<Vehicle>(),
            sorts.bytes / 1024,
            self.bundles.len(),
            self.components.len(),
            DRAWN[0].load(Ordering::Relaxed),
            DRAWN[1].load(Ordering::Relaxed),
            self.city.as_ref().map_or(String::new(), |c| c.count.tell()),
            self.doublers()
        )
    }

    fn having<C: Component>(&self) -> usize {
        self.components.component_id::<C>().map_or(0, |id| self.archetypes.iter().filter(|a| a.contains(id)).count())
    }

    fn doublers(&self) -> String {
        let sets: Vec<Vec<usize>> = self.archetypes.iter().map(|a| a.iter_components().map(ComponentId::index).collect()).collect();
        let known = names(self.components);
        let name = |id: usize| match known.iter().find(|(of, _)| of.is_some_and(|of| of.index() == id)) {
            Some((_, name)) => name.to_string(),
            // Bevy knows the names only in builds of another kind. Its number and its size tell which it is.
            None => {
                let size = self.components.get_info(ComponentId::new(id)).map_or(0, |info| info.layout().size());
                format!("number {id} of {size} bytes")
            }
        };
        let told: Vec<String> = doubled(&sets).into_iter().take(NAMED).map(|(id, times)| format!("{} {times}", name(id))).collect();
        told.join(", ")
    }
}

/// The components that come and go on people and cars, as far as their crates show them.
fn names(all: &Components) -> Vec<(Option<ComponentId>, &'static str)> {
    macro_rules! of {
        ($($kind:ty),* $(,)?) => { vec![$((all.component_id::<$kind>(), stringify!($kind))),*] };
    }
    of![
        Seated,
        Dead,
        Pastime,
        Stalled,
        Shines,
        Muffled,
        Player,
        ChildOf,
        Children,
        oc_bodywork::wants::Bruises,
        oc_bodywork::wants::Lying,
        oc_bodywork::wants::Owned,
        oc_bodywork::wants::Panels,
        oc_combat::wants::CarAim,
        oc_combat::wants::HandsFull,
        oc_figures::figure::Carries,
        oc_figures::figure::Holds,
        oc_figures::wants::CarAim,
        oc_figures::wants::Dragged,
        oc_figures::wants::Inside,
        oc_figures::wants::Lies,
        oc_figures::wants::Muzzle,
        oc_figures::wants::Posed,
        oc_figures::wants::Rides,
        oc_figures::wants::Stance,
        oc_figures::wants::Unseen,
        oc_fuel::plugin::Tank,
        oc_people::plugin::Mine,
        oc_people::wants::StolenCash,
        oc_police::wants::Holds,
        oc_police::wants::Kneels,
        oc_police::wants::Leads,
        oc_police::wants::NeedsMedic,
        oc_police::wants::Overturned,
        oc_police::wants::Torch,
        oc_police::wants::Writes,
        oc_rescue::wants::Kneels,
        oc_rescue::wants::Lies,
        oc_rescue::wants::Overturned,
        oc_rescue::wants::Patient,
        oc_sound::wants::Hum,
        oc_sound::wants::Wields,
        oc_vehicles::damage::Damage,
        oc_water::swim::Swimmer,
        oc_workshop::wants::Tuned,
    ]
}

/// Bytes of a mesh that the game itself holds, besides what the card has.
fn weight(mesh: &Mesh) -> usize {
    let points: usize = mesh.try_attributes().map_or(0, |all| all.map(|(_, values)| values.get_bytes().len()).sum());
    let order = mesh.try_indices().map_or(0, |all| all.len() * if matches!(all, Indices::U16(_)) { 2 } else { 4 });
    points + order
}

/// All archetypes there have been.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sorts {
    all: usize,
    /// Nothing is of this kind now.
    empty: usize,
    /// The least that Bevy's lists for them take.
    bytes: usize,
}
impl Sorts {
    fn of(archetypes: &Archetypes, bundles: &Bundles) -> Sorts {
        let numbers: Vec<_> = bundles.iter().map(|b| b.id()).collect();
        let bytes = archetypes.iter().map(|a| {
            let last = numbers.iter().rposition(|id| a.edges().get_archetype_after_bundle_insert(*id).is_some());
            let columns = a.iter_components().map(|id| id.index() + 1).max().unwrap_or(0);
            // One list of the components for the archetype, and one for its table.
            last.map_or(0, |last| last + 1) * EDGE + columns * COLUMN * 2
        });
        Sorts { all: archetypes.len(), empty: archetypes.iter().filter(|a| a.is_empty()).count(), bytes: bytes.sum() }
    }
}

/// For every component how many sets there are both with it and without it, all else being the same; the most first.
fn doubled(sets: &[Vec<usize>]) -> Vec<(usize, usize)> {
    // A set is known by the numbers of its components put together, each stirred well.
    let stir = |id: usize| {
        let mut v = (id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        v = (v ^ v >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        v = (v ^ v >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        v ^ v >> 31
    };
    let whole = |set: &Vec<usize>| set.iter().fold(0, |sum, id| sum ^ stir(*id));
    let all: HashSet<u64> = sets.iter().map(whole).collect();
    let mut times: HashMap<usize, usize> = HashMap::new();
    for set in sets {
        let sum = whole(set);
        for id in set.iter().filter(|id| all.contains(&(sum ^ stir(**id)))) {
            *times.entry(*id).or_default() += 1;
        }
    }
    let mut times: Vec<_> = times.into_iter().collect();
    times.sort_by_key(|(id, times)| (std::cmp::Reverse(*times), *id));
    times
}

/// Bytes that somebody in the program holds, and bytes that were given back but not yet to the system. If only the second grows, nothing
/// is forgotten.
#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
fn heap() -> Option<[usize; 2]> {
    use std::ffi::{c_char, c_void};
    /// `struct mallinfo2`: ten numbers, of which the fifth is what was mapped by itself, the eighth what is used and the ninth what is
    /// free.
    #[repr(C)]
    struct Told([usize; 10]);
    unsafe extern "C" {
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // Asked for by its name, because older systems do not have it, and the game has to start there too.
    // SAFETY: no library means all that are loaded; the name ends with a zero; the answer is an address or null.
    let found = unsafe { dlsym(std::ptr::null_mut(), c"mallinfo2".as_ptr()) };
    if found.is_null() {
        return None;
    }
    // SAFETY: this is what the C library calls by that name: it takes nothing and gives the structure back.
    let ask = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> Told>(found) };
    let Told(all) = ask();
    Some([all[4] + all[7], all[8]])
}
#[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
fn heap() -> Option<[usize; 2]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::world::World;

    #[derive(Component)]
    struct Walks;
    #[derive(Component)]
    struct Waves;

    #[test]
    fn an_archetype_stays_when_nothing_has_it_any_more() {
        let mut world = World::new();
        let of = |world: &World| Sorts::of(world.archetypes(), world.bundles());
        let before = of(&world);
        let id = world.spawn(Walks).id();
        for _ in 0..3 {
            world.entity_mut(id).insert(Waves);
            world.entity_mut(id).remove::<Waves>();
        }
        world.despawn(id);
        let after = of(&world);
        assert_eq!((after.all, after.empty), (before.all + 2, before.empty + 2), "with it and without it, once each");
        assert!(after.bytes >= before.bytes + EDGE, "{before:?} {after:?}");
    }

    #[test]
    fn the_component_that_comes_and_goes_is_named_first() {
        // 7 is on everything; 9 came to three of them, 4 to one.
        let sets = [vec![7], vec![7, 9], vec![7, 8], vec![7, 8, 9], vec![1, 7], vec![1, 7, 9], vec![1, 4, 7]];
        assert_eq!(doubled(&sets), [(9, 3), (1, 2), (8, 2), (4, 1)]);
    }

    #[test]
    fn a_mesh_weighs_its_points_and_their_order() {
        let mesh = Mesh::from(Rectangle::new(1.0, 1.0));
        // Four corners with a place, a normal and a place in the picture; two triangles.
        assert_eq!(weight(&mesh), 4 * (12 + 12 + 8) + 6 * 4);
    }

    #[test]
    fn the_heap_is_told_where_the_system_knows_it() {
        // On Linux with an older C library it is not known either.
        if let Some([used, free]) = heap() {
            assert!(used > 0 && used < 1 << 40 && free < 1 << 40, "{used} {free}");
        }
    }
}
