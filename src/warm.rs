//! The loading screen stays until the graphics card can draw the first picture.
//!
//! A shader is built for the card when something first wants it, beside the game, and until then Bevy leaves out whatever is drawn with
//! it. The driver keeps what it built, so this takes no time from the second start on; but the first start of every version that
//! changed a shader took some seconds more than the city, and its first picture was black behind the HUD. So something of every shader
//! is in the picture from the first frame on, while the city loads: the land beyond the city for `retro.wesl`, [`Warm`] for the
//! outlines and for what `retro.wesl` blends, and a `Warm` of their own in the crates of the sky and the water. [`crate::game`] asks
//! [`Shaders`] before it opens the town.
//!
//! Snow, rain and the night have no shaders of their own, they are numbers for these four. Should that ever change, a stutter would
//! come of it: what is built only while somebody plays is in the log and in the report of the smoke run.

use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PipelineCache, PipelineDescriptor},
    },
};
use oc_contract::Town;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The game's shaders. The town opens when all of them are built.
const WANTED: [&str; 4] = ["sky/retro.wesl", "sky/sky.wesl", "water/water.wesl", "sky/lines.wesl"];
/// Real seconds after the city itself is there. Then the game begins without the rest, which comes when it is built.
const PATIENCE: f32 = 30.0;
/// So many pictures in a row with nothing left to build: what is new in one picture can want another shader in the next.
const STILL: u32 = 3;
/// So many of the late ones are remembered by name.
const LATE: usize = 20;

/// Something that is drawn while the city loads, only so that its shader is built.
#[derive(Component)]
pub struct Warm;

/// What the renderer has built so far.
#[derive(Debug, Default)]
struct Seen {
    all: usize,
    /// Not finished yet. One that failed for good does not count: Bevy has logged it, and waiting does not help.
    left: usize,
    /// Which of [`WANTED`] have been asked for.
    asked: [bool; WANTED.len()],
    still: u32,
    /// The town is open: whatever comes now comes while somebody plays.
    open: bool,
    /// How long the city waited, and whether that was in vain.
    waited: f32,
    gave_up: bool,
    late: Vec<String>,
}

impl Seen {
    /// After every picture: the shaders that were asked for since the last one, and how many are not finished.
    fn look(&mut self, new: impl Iterator<Item = String>, left: usize) {
        let before = self.all;
        for name in new {
            self.all += 1;
            self.asked.iter_mut().zip(WANTED).for_each(|(asked, wanted)| *asked |= name == wanted);
            if self.open {
                info!("a shader is built while the game runs: {name}");
                if self.late.len() < LATE {
                    self.late.push(name);
                }
            }
        }
        self.left = left;
        let still = left == 0 && self.all == before && self.asked == [true; WANTED.len()];
        self.still = if still { self.still.saturating_add(1) } else { 0 };
    }

    fn ready(&self) -> bool {
        self.still >= STILL
    }
}

/// The same for the game and for the renderer, which works on the picture before while the game makes the next.
#[derive(Resource, Clone, Default)]
pub struct Shaders(Arc<Mutex<Seen>>);

impl Shaders {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the town may open, so many real seconds after the city was there.
    pub fn open(&self, waited: f32) -> bool {
        let mut seen = self.seen();
        let ready = seen.ready();
        if !ready && waited < PATIENCE {
            return false;
        }
        if ready {
            info!("{} shaders ready {waited:.1} s after the city", seen.all);
        } else {
            warn!("the game begins without {} of {} shaders, {waited:.0} s after the city", seen.left, seen.all);
        }
        (seen.open, seen.waited, seen.gave_up) = (true, waited, !ready);
        true
    }

    /// How many were asked for until now.
    pub fn wanted(&self) -> usize {
        self.seen().all
    }

    /// How much of it is built, 0 to 1.
    pub fn part(&self) -> f32 {
        let seen = self.seen();
        seen.all.saturating_sub(seen.left) as f32 / seen.all.max(1) as f32
    }

    /// For the smoke run: what the player would have seen of it.
    pub fn faults(&self) -> Vec<String> {
        let seen = self.seen();
        let late = seen.late.iter().filter(|name| WANTED.contains(&name.as_str())).map(|name| format!("{name} built while playing"));
        seen.gave_up.then(|| format!("not ready after {:.0} s", seen.waited)).into_iter().chain(late).collect()
    }

    pub fn report(&self) -> Value {
        let seen = self.seen();
        json!({ "built": seen.all - seen.left.min(seen.all), "waited": seen.waited, "gaveUp": seen.gave_up, "late": seen.late })
    }
}

/// The file a pipeline is made from, or else the name Bevy gave it.
fn name(of: &PipelineDescriptor) -> String {
    let (shader, label) = match of {
        PipelineDescriptor::RenderPipelineDescriptor(d) => (d.fragment.as_ref().map_or(&d.vertex.shader, |f| &f.shader), &d.label),
        PipelineDescriptor::ComputePipelineDescriptor(d) => (&d.shader, &d.label),
        PipelineDescriptor::MeshPipelineDescriptor(d) => (d.fragment.as_ref().map_or(&d.mesh.shader, |f| &f.shader), &d.label),
    };
    let label = || label.as_ref().map_or_else(|| "one without a name".into(), ToString::to_string);
    shader.path().map_or_else(label, ToString::to_string)
}

/// The renderer only ever adds to its list, so nothing is read twice.
fn look(cache: Res<PipelineCache>, shaders: Res<Shaders>) {
    let mut seen = shaders.seen();
    let known = seen.all;
    let waiting: Vec<usize> = cache.waiting_pipelines().collect();
    if waiting.len() != seen.left {
        let names = cache.pipelines().enumerate().filter(|(i, _)| waiting.contains(i)).map(|(_, p)| {
            let mut told = name(&p.descriptor);
            if let PipelineDescriptor::RenderPipelineDescriptor(d) = &p.descriptor
                && let Some(f) = &d.fragment
            {
                ["LOW", "SOFT"].into_iter().filter(|w| f.shader_defs.contains(&(*w).into())).for_each(|w| told += w);
            }
            told
        });
        info!("BUILDS {} left: {}", waiting.len(), names.collect::<Vec<_>>().join(" "));
    }
    seen.look(cache.pipelines().skip(known).map(|p| name(&p.descriptor)), cache.waiting_pipelines().count());
}

fn cool(warm: Query<Entity, With<Warm>>, mut commands: Commands) {
    warm.iter().for_each(|e| commands.entity(e).despawn());
}

pub struct WarmPlugin;
impl Plugin for WarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, cool.run_if(resource_added::<Town>));
        let shaders = Shaders::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            let there = resource_exists::<PipelineCache>;
            render.insert_resource(shaders.clone()).add_systems(Render, look.run_if(there).in_set(RenderSystems::Cleanup));
            // Without a renderer nobody waits for it.
            app.insert_resource(shaders);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The renderer has asked for the game's shaders and one of Bevy's, and so many are not finished.
    pub(crate) fn picture(shaders: &Shaders, left: usize) {
        let mut seen = shaders.seen();
        let all = WANTED.iter().map(ToString::to_string).chain(["embedded://sprite.wesl".into()]);
        let new: Vec<String> = all.skip(seen.all).collect();
        seen.look(new.into_iter(), left);
    }

    #[test]
    fn the_town_opens_when_nothing_is_left_to_build() {
        let shaders = Shaders::default();
        assert!(!shaders.open(0.0), "nothing has been asked for yet");
        for left in [5, 2, 1, 0, 0] {
            picture(&shaders, left);
            assert!(!shaders.open(1.0), "{left} left");
        }
        // One thing more turns up, as when the light needs another step: it starts again.
        shaders.seen().look(["blit".to_string()].into_iter(), 1);
        assert_eq!(shaders.part(), 5.0 / 6.0);
        for _ in 0..STILL {
            assert!(!shaders.open(1.0));
            shaders.seen().look(std::iter::empty(), 0);
        }
        assert!(shaders.open(1.0) && shaders.faults().is_empty() && shaders.part() == 1.0);
    }

    #[test]
    fn a_shader_nobody_asked_for_is_waited_for_too() {
        let shaders = Shaders::default();
        for _ in 0..9 {
            // All that is known is finished, but the water has not come into the picture yet.
            let new = if shaders.seen().all == 0 { vec![WANTED[0], WANTED[1], WANTED[3]] } else { Vec::new() };
            shaders.seen().look(new.into_iter().map(String::from), 0);
        }
        assert!(!shaders.open(PATIENCE - 0.1));
        assert!(shaders.open(PATIENCE), "but not for ever");
        assert_eq!(shaders.faults(), ["not ready after 30 s"]);
        assert!(shaders.report()["gaveUp"] == true);
    }

    #[test]
    fn a_stutter_has_a_name() {
        let shaders = Shaders::default();
        (0..5).for_each(|_| picture(&shaders, 0));
        assert!(shaders.open(0.2));
        shaders.seen().look(["embedded://screenshot.wesl".to_string()].into_iter(), 1);
        assert!(shaders.faults().is_empty(), "Bevy's own for a photo is no fault of ours");
        shaders.seen().look([WANTED[1].to_string()].into_iter(), 1);
        assert_eq!(shaders.faults(), ["sky/sky.wesl built while playing"]);
        assert_eq!(shaders.report()["late"], json!(["embedded://screenshot.wesl", "sky/sky.wesl"]));
        // However much comes, the list stays short.
        shaders.seen().look((0..100).map(|i| i.to_string()), 0);
        assert_eq!(shaders.seen().late.len(), LATE);
    }

    /// A shader that is renamed, or a new material, has to be in the list, or the first picture could be without it again.
    #[test]
    fn the_list_has_the_shader_of_every_material() {
        let sources = [
            include_str!("look.rs"),
            include_str!("../crates/oc-sky/src/plugin.rs"),
            include_str!("../crates/oc-water/src/plugin/draw.rs"),
        ];
        let mut used: Vec<&str> = sources
            .iter()
            .flat_map(|s| s.lines())
            .filter_map(|l| l.trim().strip_prefix('"')?.strip_suffix("\".into()"))
            .filter(|l| l.ends_with(".wesl"))
            .collect();
        used.sort_unstable();
        used.dedup();
        let mut wanted = WANTED;
        wanted.sort_unstable();
        assert_eq!(used, wanted);
    }

    #[test]
    fn what_warms_the_shaders_goes_when_the_town_is_there() {
        let mut app = App::new();
        app.add_plugins(WarmPlugin);
        assert!(!app.world().contains_resource::<Shaders>(), "there is no renderer to wait for");
        let warm = app.world_mut().spawn(Warm).id();
        app.update();
        assert!(app.world().get_entity(warm).is_ok());
        app.insert_resource(Town { city: Arc::default(), solids: Arc::default(), folder: default() });
        app.update();
        assert!(app.world().get_entity(warm).is_err());
    }
}
