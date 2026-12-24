//! Records while somebody drives, offers, and says from where to look. In a frame it takes one look at the ground below the car, and
//! thirty times a second it writes one sample of fixed size; twice a second it goes over all cars and people to pick the nearest.

#[cfg(test)]
mod tests;

use crate::{
    moment::{Moment, Watcher},
    shots::{Reel, Scene, UP, lens, plan},
    tape::{CARS, CarAt, Nearest, PEOPLE, PersonAt, SECONDS},
    wants::{Levers, Picture, Showing, Taken},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_platform::time::Instant;

/// It gives way to every other line.
const RANK: u8 = 1;
const LINE: &str = "{replay}  SEE IT AGAIN";
/// Seconds between two choices of who is on the tape, and how far away they may be.
const CHOOSES: f64 = 0.5;
const CARS_FAR: f32 = 75.0;
const PEOPLE_FAR: f32 = 45.0;
/// A car that stands counts as if it were so much farther away.
const RESTS: f32 = 25.0;
/// The sea lies so high. A car that falls into it has landed.
const SEA: f32 = oc_city::outland::SEA;
/// Seconds until the picture comes out of the black and goes back into it, and the longest wait for whoever plays in it.
const FADE: f32 = 0.2;
const WAITS: f32 = 4.0;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rewatch {
    /// In `Phase::React`: the tape goes on.
    Record,
    /// What is shown in this frame. **Core** puts it before `Phase::Think` and after its [`Levers`].
    Direct,
}

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct RewatchPlugin;
impl Plugin for RewatchPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.init_resource::<Levers>().init_resource::<Taken>().init_resource::<Showing>().init_resource::<Desk>();
        app.configure_sets(Update, Rewatch::Record.in_set(Phase::React))
            .add_systems(Update, record.in_set(Rewatch::Record).run_if(town))
            .add_systems(Update, direct.in_set(Rewatch::Direct).run_if(town))
            .add_systems(Update, offer.in_set(Phase::Think));
    }
}

#[derive(Resource, Default)]
struct Desk {
    watcher: Watcher,
    /// The car the player drives or drove last, and when they were in it last.
    lead: Option<(Entity, f64)>,
    /// Who is on the tape, and when that was chosen.
    cars: Nearest<Entity, { CARS - 1 }>,
    people: Nearest<Entity, { PEOPLE - 1 }>,
    chosen: Option<f64>,
    stage: Stage,
    number: u32,
}

#[derive(Default)]
enum Stage {
    #[default]
    Off,
    /// For so many seconds, behind the black. The key has been let go.
    Waits { moment: Moment, since: f32, armed: bool },
    /// `since`: how long the picture is there.
    Rolls { moment: Moment, reel: Reel, last: Option<Picture>, since: f32, armed: bool },
    /// The last picture goes into the black.
    Ends { moment: Moment, last: Option<Picture>, since: f32 },
}

// ---- the tape -----------------------------------------------------------------------------------------------------------

#[derive(SystemParam)]
struct News<'w, 's> {
    crashes: MessageReader<'w, 's, Crash>,
    teleports: MessageReader<'w, 's, Teleport>,
    setbacks: MessageReader<'w, 's, Setback>,
    restored: MessageReader<'w, 's, Restored>,
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body), (With<Vehicle>, OnRoad, Without<Cast>)>;
type People<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Act, Option<&'static Seated>), (With<Person>, Without<Cast>)>;

fn record(
    (clock, town): (Res<Clock>, Res<Town>),
    mut news: News,
    me: Query<Entity, With<Player>>,
    (cars, people): (Cars, People),
    mut desk: ResMut<Desk>,
    mut taken: ResMut<Taken>,
) {
    let began = Instant::now();
    let (now, Desk { watcher, lead, chosen, .. }) = (clock.seconds, &mut *desk);
    taken.fresh = false;
    let Ok(me) = me.single() else { return };
    // Another place or another life: what was before does not belong to it.
    let moved = news.teleports.read().filter(|t| t.who == me || lead.is_some_and(|l| l.0 == t.who)).count();
    let elsewhere = moved + news.setbacks.read().count() + news.restored.read().count() > 0;
    let gap = |last: f64| !(0.0..1.0).contains(&(now - last));
    if elsewhere || taken.tape.last().is_some_and(|s| gap(s.when)) {
        taken.tape.clear();
        watcher.forget();
        (*lead, *chosen) = (None, None);
    }
    let sits = people.get(me).ok().and_then(|p| p.3).and_then(|s| cars.get(s.car).ok());
    if let Some((car, _)) = sits {
        if lead.is_some_and(|l| l.0 != car) {
            watcher.forget();
        }
        *lead = Some((car, now));
    }
    let Some((car, last)) = lead.filter(|l| now - l.1 < SECONDS as f64) else {
        news.crashes.clear();
        *lead = None;
        return;
    };

    let hits = news.crashes.read().filter(|c| c.car == car || c.other == Some(car)).map(|c| c.speed);
    let hit = hits.reduce(f32::max).filter(|_| now - last < 0.3);
    let over = sits.map(|(_, body)| {
        let floor = town.solids.ground(Vec2::new(body.at.x, body.at.z), body.at.y + 0.5, 0.3);
        body.at.y - floor.max(SEA)
    });
    watcher.step(now, hit, over);

    if taken.tape.due(now) {
        if hit.is_some() || chosen.is_none_or(|c| now - c >= CHOOSES) {
            desk.choose(now, me, car, &cars, &people);
        }
        let sample = taken.tape.take(now);
        for (e, body) in std::iter::once(car).chain(desk.cars.iter()).filter_map(|e| cars.get(e).ok()) {
            sample.add_car(CarAt { who: e.to_bits(), at: body.at, velocity: body.velocity, yaw: body.yaw, ..default() });
        }
        for (e, body, act, seated) in std::iter::once(me).chain(desk.people.iter()).filter_map(|e| people.get(e).ok()) {
            let seat = seated.map(|s| (s.car.to_bits(), s.seat));
            sample.add_person(PersonAt { who: e.to_bits(), at: body.at, velocity: body.velocity, yaw: body.yaw, act: *act, seat });
        }
        taken.fresh = true;
    }
    taken.took += began.elapsed();
    taken.frames += 1;
}

impl Desk {
    /// The nearest of all: cars that move before those that stand, and whoever sits in one of them before those who walk.
    fn choose(&mut self, now: f64, me: Entity, lead: Entity, cars: &Cars, people: &People) {
        self.chosen = Some(now);
        (self.cars, self.people) = default();
        let Ok((_, Body { at, .. })) = cars.get(lead).or_else(|_| people.get(me).map(|p| (p.0, p.1))) else { return };
        for (e, body) in cars.iter().filter(|c| c.0 != lead) {
            let far = body.at.distance(*at);
            if far < CARS_FAR {
                self.cars.add(if body.velocity.length_squared() < 0.25 { far + RESTS } else { far }, e);
            }
        }
        for (e, body, _, seated) in people.iter().filter(|p| p.0 != me) {
            let far = body.at.distance(*at);
            if far > CARS_FAR {
                continue;
            }
            match seated {
                Some(s) if s.car == lead || self.cars.iter().any(|c| c == s.car) => self.people.add(far - CARS_FAR, e),
                None if far < PEOPLE_FAR => self.people.add(far, e),
                _ => {}
            }
        }
    }
}

// ---- the offer ----------------------------------------------------------------------------------------------------------

#[derive(SystemParam)]
struct Now<'w> {
    clock: Res<'w, Clock>,
    pressed: Res<'w, Pressed>,
    menu: Res<'w, Menu>,
    goal: Res<'w, Goal>,
    wanted: Res<'w, Wanted>,
    filming: Option<Res<'w, Filming>>,
    levers: Res<'w, Levers>,
}
impl Now<'_> {
    /// Not where it would cost the player something, or where the picture belongs to somebody else.
    fn allows(&self) -> bool {
        let watched = self.filming.as_ref().is_some_and(|f| f.on);
        let calm = self.wanted.stars == 0 && self.goal.seconds_left.is_none();
        calm && self.levers.free && !watched && self.pressed.focus == Focus::Game && self.menu.owner.is_empty()
    }
}

fn offer(now: Now, me: Query<(&Act, Has<Dead>), With<Player>>, mut desk: ResMut<Desk>, mut prompt: ResMut<Prompt>) {
    let Some(moment) = desk.watcher.offered(now.clock.seconds) else { return };
    let able = me.single().is_ok_and(|(act, dead)| !dead && !matches!(act, Act::Cuffed | Act::HandsUp));
    if !able || !now.allows() || !matches!(desk.stage, Stage::Off) {
        return;
    }
    if now.levers.hint {
        prompt.offer(RANK, LINE);
    }
    if now.pressed.now(Action::Replay) {
        // Once is enough.
        desk.watcher.forget();
        desk.number = desk.number.wrapping_add(1);
        desk.stage = Stage::Waits { moment, since: 0.0, armed: false };
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

fn direct(
    (time, levers, town): (Res<Time<Real>>, Res<Levers>, Res<Town>),
    taken: Res<Taken>,
    mut desk: ResMut<Desk>,
    mut showing: ResMut<Showing>,
) {
    if matches!(desk.stage, Stage::Off) {
        if showing.on {
            *showing = Showing { number: showing.number, ..default() };
        }
        return;
    }
    let real = if levers.paused { 0.0 } else { time.delta_secs().min(0.1) };
    let lead = desk.lead.map_or(0, |l| l.0.to_bits());
    let gone = levers.stop || lead == 0;
    let next = match std::mem::take(&mut desk.stage) {
        _ if gone => Stage::Off,
        Stage::Off => Stage::Off,
        Stage::Waits { armed, .. } | Stage::Rolls { armed, .. } if armed && levers.skip => Stage::Off,
        Stage::Waits { since, .. } if since > WAITS => Stage::Off,
        Stage::Waits { moment, armed, .. } if levers.ready => {
            let reel = Reel::new(shots(&moment, lead, &taken, &town));
            Stage::Rolls { moment, reel, last: None, since: 0.0, armed: armed || !levers.skip }
        }
        Stage::Waits { moment, since, armed } => Stage::Waits { moment, since: since + real, armed: armed || !levers.skip },
        Stage::Rolls { moment, mut reel, last, since, armed } => match reel.step(real) {
            Some(frame) => {
                let car = taken.tape.car(lead, frame.when).map_or(Vec3::ZERO, |c| c.at);
                let (eye, look) = (frame.shot.eye(car), car + Vec3::Y * UP);
                let hit = frame.when >= moment.at && last.is_none_or(|l| l.when < moment.at || l.shot != frame.number);
                let last = Picture {
                    eye,
                    look,
                    fov: lens(eye.distance(look)),
                    when: frame.when,
                    dt: frame.dt,
                    shot: frame.number,
                    hit: hit.then_some((moment.hard, frame.shot.speed)),
                };
                Stage::Rolls { moment, reel, last: Some(last), since: since + real, armed: armed || !levers.skip }
            }
            None => Stage::Ends { moment, last, since: 0.0 },
        },
        Stage::Ends { since, .. } if since > FADE => Stage::Off,
        Stage::Ends { moment, last, since } => {
            Stage::Ends { moment, last: last.map(|l| Picture { dt: 0.0, hit: None, ..l }), since: since + real }
        }
    };
    let (moment, picture, black) = match &next {
        Stage::Off => (None, None, 0.0),
        Stage::Waits { moment, .. } => (Some(moment), None, 1.0),
        Stage::Rolls { moment, last, since, .. } => (Some(moment), *last, if last.is_some() { 1.0 - since / FADE } else { 1.0 }),
        Stage::Ends { moment, last, since } => (Some(moment), *last, since / FADE),
    };
    let (from, to) = moment.map_or((0.0, 0.0), |m| (m.from, m.until));
    let new = Showing { on: moment.is_some(), number: desk.number, black: black.clamp(0.0, 1.0), from, to, lead, picture };
    desk.stage = next;
    showing.set_if_neq(new);
}

/// All looks at the city that a replay needs are taken here, once and behind the black: at most 48 places for each of
/// three shots.
fn shots(moment: &Moment, lead: u64, taken: &Taken, town: &Town) -> Vec<crate::shots::Shot> {
    let clear = |eye: Vec3, car: Vec3| {
        let (way, far) = ((car - eye).normalize_or(Vec3::Z), (car - eye).length() - 1.2);
        far <= 0.0 || town.solids.sweep(eye, way, far, 0.15) >= far - 0.01
    };
    let scene = Scene {
        path: &|when| taken.tape.car(lead, when).map_or(Vec3::ZERO, |c| c.at),
        clear: &clear,
        floor: &|at| town.solids.ground(Vec2::new(at.x, at.z), at.y + 1.0, 0.2).max(SEA),
    };
    plan(moment, taken.tape.first().unwrap_or(moment.from), &scene)
}
