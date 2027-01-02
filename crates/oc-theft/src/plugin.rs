//! The player at the door and at the wheel of a car that is not theirs.
//!
//! While a tool is at work the keys are its own ([`Focus::Play`]); the city goes on. Cost: nothing but one look at [`AtLock`] a frame
//! while the player is at no lock, and one at the few trackers that are awake.

use crate::{
    Dice,
    games::{Ease, Game, Keys, RAISED, SWING, Word},
    kit::{Kit, Tool},
    locks::Tracker,
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Our key among the saves.
pub const OWNER: &str = "theft";
/// Under the ways out of a burning car, over the counters.
const RANK: u8 = 24;
const START: &str = "E  START WITHOUT A KEY";
const LEAVE: &str = "{interact}: leave it";
/// Seconds between two coughs of an engine that is forced.
const COUGH: f32 = 1.6;
/// Seconds of a pull at the handle, before one knows that it is locked and does something about it.
const PULLS: f32 = 0.9;

/// The work at a car's lock. Whoever else fills [`Working`] does it after this.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LockWork;

pub struct TheftPlugin;
impl Plugin for TheftPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Done>()
            .add_message::<Traced>()
            .init_resource::<AtLock>()
            .init_resource::<Working>()
            .init_resource::<Easier>()
            .init_resource::<Rehearsal>()
            .init_resource::<NoGuards>()
            .add_message::<Bought>()
            .init_resource::<Theft>()
            .add_systems(Update, hold.after(Phase::Input).before(Phase::Think))
            .add_systems(Update, (load, bought, work.in_set(LockWork), trackers).chain().in_set(Phase::Think))
            .add_systems(Update, save.in_set(Phase::Show));
    }
}

#[derive(Resource, Debug, Default)]
pub struct Theft {
    pub kit: Kit,
    job: Option<Job>,
    /// The last press must end before a new one counts.
    fresh: bool,
    /// The player left the board at this wheel and asks for it again.
    left: Option<Entity>,
}
impl Theft {
    /// The keys are ours.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}
#[derive(Debug)]
struct Job {
    car: Entity,
    place: Place,
    /// What works quietly here. At the wheel it is the hands.
    tool: Option<Tool>,
    work: Game,
    blow: Game,
    /// Seconds with the hand on the handle.
    pulled: f32,
    /// Everybody hears it, and until the engine coughs again.
    loud: bool,
    cough: f32,
}

/// The keys belong to the running game, after a pause as before it.
fn hold(mut pressed: ResMut<Pressed>, menu: Res<Menu>, mut t: ResMut<Theft>, mut ours: Local<bool>) {
    if t.job.is_none() && !*ours {
        return;
    }
    let free = menu.owner.is_empty();
    match pressed.focus {
        Focus::Paused => return,
        Focus::Game | Focus::Play if free => {}
        _ => t.job = None,
    }
    if t.job.is_some() {
        (pressed.focus, *ours) = (Focus::Play, true);
    } else if std::mem::take(&mut *ours) && pressed.focus == Focus::Play {
        pressed.focus = if free { Focus::Game } else { Focus::Menu };
        pressed.just.clear();
    }
}

type Hero = (Entity, &'static Act, Option<&'static Seated>, Has<Dead>);

#[derive(SystemParam)]
struct Out<'w> {
    done: MessageWriter<'w, Done>,
    notice: MessageWriter<'w, Notice>,
}
impl Out<'_> {
    fn did(&mut self, at: &At, what: What, alarm: bool) {
        self.done.write(Done { car: at.car, at: at.at, what, alarm });
    }
    fn note(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
}

fn work(
    mut commands: Commands,
    mut theft: ResMut<Theft>,
    (hands, clock, easier, script): (Res<AtLock>, Res<Clock>, Res<Easier>, Res<Rehearsal>),
    (mut pressed, menu, mut prompt): (ResMut<Pressed>, Res<Menu>, ResMut<Prompt>),
    mut working: ResMut<Working>,
    player: Query<Hero, With<Player>>,
    mut cars: Query<(&mut Guarded, &Vehicle, Has<Unstarted>)>,
    mut out: Out,
) {
    let t = &mut *theft;
    let calm = player.single().is_ok_and(|(_, act, _, dead)| !dead && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp));
    let at = hands.0.filter(|_| calm);
    let car = at.and_then(|at| Some((at, cars.get_mut(at.car).ok()?)));
    let Some((at, (mut guard, vehicle, dead))) = car else {
        drop_it(t, &mut pressed, &menu, &mut working);
        t.left = None;
        return;
    };
    let guard = &mut guard.bypass_change_detection().0;
    if t.job.as_ref().is_some_and(|j| j.car != at.car || j.place != at.place) || pressed.focus == Focus::Paused {
        if pressed.focus != Focus::Paused {
            drop_it(t, &mut pressed, &menu, &mut working);
        }
        return;
    }
    let works = [Action::Jump, Action::Handbrake].iter().any(|a| pressed.is(*a));
    let strikes = pressed.is(Action::Fire);
    t.fresh |= !works && !strikes;

    if t.job.is_none() {
        let (tool, all, loud) = match at.place {
            Place::Door if !guard.locked => return,
            Place::Door => {
                if !menu.owner.is_empty() {
                    return;
                }
                let tool = guard.best(&t.kit);
                (tool, tool.map_or(0.0, |tool| guard.door(tool)), false)
            }
            Place::Wheel => {
                if !dead {
                    return;
                }
                let (all, loud) = guard.start(t.kit.reader);
                if all <= 0.0 {
                    commands.entity(at.car).try_remove::<Unstarted>();
                    out.did(&at, What::Started { forced: false }, false);
                    return;
                }
                if t.left == Some(at.car) {
                    prompt.offer(RANK, START);
                    if script.0.is_none() && !pressed.takes(Action::Interact, &prompt, START) {
                        return;
                    }
                    t.left = None;
                }
                if pressed.focus != Focus::Game {
                    return;
                }
                (None, all, loud)
            }
        };
        let (work, blow) = (Game::Hold { done: 0.0, all }, Game::Swing { up: 0.0 });
        t.job = Some(Job { car: at.car, place: at.place, tool, work, blow, pulled: 0.0, loud, cough: 0.0 });
        t.fresh = false;
        pressed.focus = Focus::Play;
        pressed.just.clear();
        return;
    }

    let Some(job) = &mut t.job else { return };
    let door = job.place == Place::Door;
    if pressed.now(Action::Interact) || pressed.now(Action::EnterCar) || pressed.now(Action::Back) {
        drop_it(t, &mut pressed, &menu, &mut working);
        t.left = (!door).then_some(at.car);
        if door {
            out.did(&at, What::LeftIt, false);
        }
        return;
    }
    if door && job.pulled < PULLS {
        let before = job.pulled;
        job.pulled += clock.dt;
        if before < PULLS / 2.0 && job.pulled >= PULLS / 2.0 {
            guard.tried = true;
            out.did(&at, What::Tried, false);
        }
        // Twice at the handle, as one does.
        let raised = (job.pulled / PULLS * std::f32::consts::TAU).sin().abs();
        let title = if job.pulled < PULLS / 2.0 { oc_name(&vehicle.model) } else { guard.locked_how() };
        *working = Working { place: Some(Place::Door), raised, title, ..default() };
        return;
    }

    let blows = door && (breaks(strikes, pressed.is(Action::Jump), job.tool.is_some()) && t.fresh || script.0 == Some(Tool::Blow));
    let quiet = !door || job.tool.is_some();
    let busy = quiet && !blows && (works && t.fresh || script.0.is_some_and(|s| s != Tool::Blow));
    let struck = door && {
        let keys = if script.0 == Some(Tool::Blow) { job.blow.answer() } else { Keys { hold: blows, ..default() } };
        job.blow.step(keys, clock.dt, 1.0, &mut Dice(1)) == Word::Done
    };
    if struck {
        drop_it(t, &mut pressed, &menu, &mut working);
        // The key that struck may still be down: it must not shoot.
        pressed.down.clear();
        pressed.just.clear();
        let alarm = guard.smash();
        out.did(&at, What::Smashed, alarm);
        return;
    }
    let hand = t.kit.hand() * if easier.0 == Ease::None { 1.0 } else { 2.0 };
    if busy && job.loud {
        // The loud way wakes all there is.
        guard.tracker.stir(guard.grade, clock.seconds);
        job.cough -= clock.dt;
        if job.cough <= 0.0 {
            job.cough = COUGH;
            out.did(&at, What::Coughs, std::mem::take(&mut guard.alarm));
        }
    }
    let done = quiet && job.work.step(Keys { hold: busy, ..default() }, clock.dt * hand, 1.0, &mut Dice(1)) == Word::Done;
    if done {
        let (tool, loud) = (job.tool, job.loud);
        drop_it(t, &mut pressed, &menu, &mut working);
        pressed.down.clear();
        if let (true, Some(tool)) = (door, tool) {
            let alarm = guard.hears(tool);
            (guard.locked, guard.alarm) = (false, guard.alarm && !alarm);
            out.did(&at, What::Opened, alarm);
            if alarm {
                out.note("THE ALARM!");
            }
            if tool == Tool::Pick && t.kit.twist() {
                out.note("THE PICK BROKE");
            }
            return;
        }
        commands.entity(at.car).try_remove::<Unstarted>();
        guard.key = true;
        guard.tracker.stir(guard.grade, clock.seconds);
        out.did(&at, What::Started { forced: loud }, false);
        if !guard.broken
            && !loud
            && let Some(said) = t.kit.practise(vehicle.seed())
        {
            out.note(said);
        }
        if let Tracker::Wakes(wakes) = guard.tracker {
            out.note(format!("THE TRACKER WAKES IN {:.0} S", wakes - clock.seconds));
        }
        return;
    }
    let raised = match job.blow {
        Game::Blow { up } => (up / RAISED).min(1.0),
        Game::Swing { up } => (up / SWING).min(1.0),
        _ => 0.0,
    };
    let tool = if raised > 0.0 { Some(Tool::Blow) } else { job.tool };
    let title = match (door, job.tool) {
        (true, _) => guard.locked_how(),
        _ => "NO KEY".into(),
    };
    let mut hint = String::new();
    if door {
        match job.tool {
            Some(tool) => {
                let wakes = if guard.hears(tool) { ", wakes the alarm" } else { "" };
                hint = format!("Hold {{jump}}: {}{wakes} · {{fire}}: break the window", tool.name().to_lowercase());
            }
            // Without a tool one press of either key breaks it.
            None => hint = "{fire} or {jump}: break the window".into(),
        }
    } else {
        hint = format!("Hold {{jump}}: start it{}", if job.loud { ", loudly" } else { "" });
    }
    *working = Working {
        tool,
        place: Some(job.place),
        at_it: busy || raised > 0.0,
        raised,
        title,
        hint: format!("{hint} · {LEAVE}"),
        parts: if raised > 0.0 || !quiet { job.blow.picture() } else { job.work.picture() },
        gear: None,
    };
}

/// Whether a press breaks the window: Fire always does; Space (Jump) does too when there is no tool, as the hands have none to use.
pub fn breaks(fire: bool, jump: bool, tool: bool) -> bool {
    fire || (jump && !tool)
}

/// The hands leave the lock. The keys go back to the game.
fn drop_it(t: &mut Theft, pressed: &mut Pressed, menu: &Menu, working: &mut ResMut<Working>) {
    if t.job.take().is_some() && pressed.focus == Focus::Play && menu.owner.is_empty() {
        pressed.focus = Focus::Game;
        pressed.just.clear();
    }
    working.set_if_neq(Working::default());
}

/// `linden_saloon` as `LINDEN SALOON`; core's own names are the same but for a few.
fn oc_name(model: &str) -> String {
    model.replace('_', " ").to_uppercase()
}

fn trackers(clock: Res<Clock>, mut cars: Query<(Entity, &mut Guarded)>, mut told: MessageWriter<Traced>) {
    for (car, mut guard) in &mut cars {
        if matches!(guard.0.tracker, Tracker::Wakes(_) | Tracker::Awake(_)) && guard.0.tracker.reports(clock.seconds) {
            told.write(Traced { car });
        }
    }
}

fn bought(mut got: MessageReader<Bought>, mut theft: ResMut<Theft>) {
    for b in got.read() {
        theft.kit.buy(b.0);
    }
}

fn load(mut restored: MessageReader<Restored>, parts: Res<SaveParts>, mut theft: ResMut<Theft>) {
    if restored.read().count() > 0 {
        let kit = parts.0.get(OWNER).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        *theft = Theft { kit, ..default() };
    }
}
fn save(mut saving: MessageReader<Saving>, mut parts: ResMut<SaveParts>, theft: Res<Theft>) {
    if saving.read().count() > 0
        && let Ok(kit) = serde_json::to_value(&theft.kit)
    {
        parts.0.insert(OWNER.into(), kit);
    }
}

#[cfg(test)]
mod tests {
    use super::breaks;

    #[test]
    fn fire_breaks_the_window_with_or_without_a_tool() {
        assert!(breaks(true, false, true));
        assert!(breaks(true, false, false));
    }

    #[test]
    fn space_breaks_the_window_only_when_there_is_no_tool() {
        assert!(breaks(false, true, false), "no tool: one press of Space breaks it");
        assert!(!breaks(false, true, true), "with a tool Space works the tool");
        assert!(!breaks(false, false, false), "no key, no blow");
    }
}
