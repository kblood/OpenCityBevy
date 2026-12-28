//! The player at the door and at the wheel of a car that is not theirs.
//!
//! While a tool is at work the keys are its own ([`Focus::Play`]); the city goes on. Cost: nothing but one look at [`AtLock`] a frame
//! while the player is at no lock, and one at the few trackers that are awake.

use crate::{
    Dice,
    games::{Ease, Game, Keys, RAISED, Word},
    kit::{Kit, Tool},
    locks::Tracker,
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Our key among the owners, menus and saves.
pub const OWNER: &str = "theft";
/// Under the ways out of a burning car, over the counters.
const RANK: u8 = 24;
const START: &str = "E  START WITHOUT A KEY";
const LEAVE: &str = "{interact}: leave it";
/// Seconds a pull at the tracker's wires takes.
const COUGH: f32 = 1.6;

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
    dice: Dice,
    /// The car whose choice of tools is open.
    choosing: Option<Entity>,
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
    tool: Option<Tool>,
    game: Game,
    title: String,
    /// Until the engine coughs again.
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
    sound: MessageWriter<'w, PlaySound>,
}
impl Out<'_> {
    fn did(&mut self, at: &At, what: What, alarm: bool) {
        self.done.write(Done { car: at.car, at: at.at, what, alarm });
    }
    fn tell(&mut self, name: &str, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.5, pitch });
    }
    fn note(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
}

fn rows(kit: &Kit, grade: u8) -> Vec<(Tool, MenuRow)> {
    let row = |tool: Tool| {
        let right = match tool {
            Tool::Blow => "loud".into(),
            Tool::Pick if kit.picks > 0 => format!("{} left", kit.picks),
            _ if kit.has(tool) => "quiet".into(),
            _ => "you have none".into(),
        };
        (tool, MenuRow { text: tool.name().into(), right, greyed: !kit.has(tool) })
    };
    Tool::ALL.into_iter().filter(|t| t.fits(grade)).map(row).collect()
}

fn work(
    mut commands: Commands,
    mut theft: ResMut<Theft>,
    (hands, clock, easier, script): (Res<AtLock>, Res<Clock>, Res<Easier>, Res<Rehearsal>),
    (mut pressed, mut menu, mut prompt): (ResMut<Pressed>, ResMut<Menu>, ResMut<Prompt>),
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
        drop_it(t, &mut pressed, &mut menu, &mut working);
        t.left = None;
        return;
    };
    let guard = &mut guard.bypass_change_detection().0;
    if t.job.as_ref().is_some_and(|j| j.car != at.car || j.place != at.place) || pressed.focus == Focus::Paused {
        if pressed.focus != Focus::Paused {
            drop_it(t, &mut pressed, &mut menu, &mut working);
        }
        return;
    }
    if t.dice.0 == 0 {
        t.dice = Dice((clock.seconds * 1000.0) as u32 ^ vehicle.paint);
    }
    let title = || oc_name(&vehicle.model);
    let hold_down = [Action::Jump, Action::Fire, Action::Handbrake].iter().any(|a| pressed.is(*a));
    t.fresh |= !hold_down;

    if t.job.is_none() {
        match at.place {
            Place::Door if !guard.locked => return,
            Place::Door => {
                let list = rows(&t.kit, guard.grade);
                if t.choosing != Some(at.car) {
                    if !menu.owner.is_empty() && menu.owner != OWNER {
                        return;
                    }
                    t.choosing = Some(at.car);
                    *menu = Menu { owner: OWNER.into(), beside: true, ..default() };
                    menu.chosen = list.iter().position(|r| !r.1.greyed).unwrap_or(0);
                    pressed.focus = Focus::Menu;
                    pressed.just.clear();
                }
                if menu.owner != OWNER || pressed.now(Action::Back) {
                    drop_it(t, &mut pressed, &mut menu, &mut working);
                    out.did(&at, What::LeftIt, false);
                    return;
                }
                (menu.title, menu.note) = (title(), guard.tells());
                let n = list.len();
                let step = usize::from(pressed.now(Action::Down)) + (n - 1) * usize::from(pressed.now(Action::Up));
                menu.chosen = (menu.chosen.min(n - 1) + step) % n;
                if step > 0 {
                    out.tell("menu-move", 1.0);
                }
                let scripted = script.0.and_then(|s| list.iter().position(|r| r.0 == s && !r.1.greyed));
                let take = scripted.or(pressed.now(Action::Accept).then_some(menu.chosen));
                let chosen = take.map(|i| (list[i].0, list[i].1.greyed));
                menu.rows = list.into_iter().map(|r| r.1).collect();
                match chosen {
                    None => return,
                    Some((_, true)) => {
                        menu.note = "Slant Motor Works sells them".into();
                        out.tell("menu-denied", 1.0);
                        return;
                    }
                    Some((tool, _)) => {
                        let game = match tool {
                            Tool::Blow => Game::Blow { up: 0.0 },
                            Tool::Bar => Game::bar(&mut t.dice),
                            Tool::Pick => Game::pick(&mut t.dice, guard.grade),
                            Tool::Reader => Game::wave(&mut t.dice, guard.grade),
                        };
                        begin(t, &at, Some(tool), game, title(), easier.0);
                        *menu = Menu::default();
                        (pressed.focus, t.choosing) = (Focus::Play, None);
                        pressed.just.clear();
                    }
                }
            }
            Place::Wheel => {
                if !dead {
                    return;
                }
                let signs = guard.signs(t.kit.reader);
                if signs == 0 {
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
                let coded = guard.grade >= 3 && !t.kit.reader;
                if coded {
                    // The loud way wakes all there is.
                    if std::mem::take(&mut guard.alarm) {
                        out.did(&at, What::Coughs, true);
                    }
                    guard.tracker.stir(guard.grade, clock.seconds);
                }
                let game = if coded { Game::force(&mut t.dice, guard.grade) } else { Game::signs(&mut t.dice, signs) };
                begin(t, &at, None, game, "NO KEY".into(), easier.0);
                pressed.focus = Focus::Play;
                pressed.just.clear();
            }
        }
        return;
    }

    let Some(job) = &mut t.job else { return };
    if pressed.now(Action::Interact) || pressed.now(Action::EnterCar) {
        let wheel = job.place == Place::Wheel;
        drop_it(t, &mut pressed, &mut menu, &mut working);
        t.left = wheel.then_some(at.car);
        if !wheel {
            out.did(&at, What::LeftIt, false);
        }
        return;
    }
    let keys = match script.0 {
        Some(_) => job.game.answer(),
        None => Keys { x: pressed.step.x, y: pressed.step.y, hold: hold_down && t.fresh },
    };
    let wide = t.kit.hand() * if easier.0 == Ease::Wide { 2.0 } else { 1.0 };
    let word = job.game.step(keys, clock.dt, wide, &mut t.dice);
    let forced = matches!(job.game, Game::Force { .. });
    job.cough -= clock.dt;
    if forced && job.cough <= 0.0 {
        job.cough = COUGH;
        out.did(&at, What::Coughs, false);
    }
    let raised = if let Game::Blow { up } = job.game { (up / RAISED).min(1.0) } else { 0.0 };
    let (tool, place) = (job.tool, job.place);
    match word {
        Word::Works => {}
        Word::Slip if place == Place::Door => {
            t.fresh = false;
            let alarm = guard.slip();
            out.did(&at, What::Slipped, alarm);
            out.note(if alarm { "THE ALARM!" } else { "IT SLIPPED" });
        }
        Word::Slip => out.tell("menu-denied", 0.8),
        Word::Twist => {
            let broke = t.kit.twist();
            out.did(&at, if broke { What::Snapped } else { What::Slipped }, false);
            out.note(if broke { "THE PICK BROKE" } else { "TOO HARD" });
            if t.kit.picks == 0 {
                drop_it(t, &mut pressed, &mut menu, &mut working);
                return;
            }
        }
        Word::Done => {
            drop_it(t, &mut pressed, &mut menu, &mut working);
            // The key that struck is still down: it must not shoot.
            pressed.down.clear();
            match place {
                Place::Door if tool == Some(Tool::Blow) => {
                    let alarm = guard.smash();
                    out.did(&at, What::Smashed, alarm);
                }
                Place::Door => {
                    (guard.locked, guard.slips) = (false, 0);
                    out.did(&at, What::Opened, false);
                }
                Place::Wheel => {
                    commands.entity(at.car).try_remove::<Unstarted>();
                    guard.key = true;
                    guard.tracker.stir(guard.grade, clock.seconds);
                    out.did(&at, What::Started { forced }, false);
                    if !guard.broken
                        && !forced
                        && let Some(said) = t.kit.practise(vehicle.seed())
                    {
                        out.note(said);
                    }
                    if let Tracker::Wakes(wakes) = guard.tracker {
                        out.note(format!("THE TRACKER WAKES IN {:.0} S", wakes - clock.seconds));
                    }
                }
            }
            return;
        }
    }
    let job = t.job.as_ref().expect("still at it");
    *working = Working {
        tool,
        place: Some(place),
        raised,
        title: job.title.clone(),
        hint: format!("{} · {LEAVE}", job.game.hint()),
        parts: job.game.picture(),
        gear: None,
    };
}

fn begin(t: &mut Theft, at: &At, tool: Option<Tool>, game: Game, title: String, ease: Ease) {
    let game = if ease == Ease::Hold { game.held() } else { game };
    let title = tool.map_or(title, |tool| tool.name().to_uppercase());
    t.job = Some(Job { car: at.car, place: at.place, tool, game, title, cough: 0.0 });
    t.fresh = false;
}

/// The hands leave the lock. The keys go back to the game.
fn drop_it(t: &mut Theft, pressed: &mut Pressed, menu: &mut ResMut<Menu>, working: &mut ResMut<Working>) {
    let mut had = t.job.take().is_some();
    if t.choosing.take().is_some() && menu.owner == OWNER {
        **menu = Menu::default();
        had = true;
    }
    if had && matches!(pressed.focus, Focus::Play | Focus::Menu) && menu.owner.is_empty() {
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
