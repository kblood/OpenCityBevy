//! The page in the game: opened by core's [`Enter`], drawn by the HUD, paid through the economy.

use crate::{
    page::{Did, Key, Page},
    tune::{Slot, Tune},
    wants::{Enter, Showroom, Trying, Tuned},
};
use bevy::prelude::*;
use oc_contract::*;

/// Our name in [`Menu`].
pub const OWNER: &str = "workshop";
/// The car may not roll further than this off the lift.
const ROLLS: f32 = 1.5;
/// Where the camera begins, from behind the car's right shoulder.
pub const FIRST_LOOK: f32 = 0.62;

pub struct WorkshopPlugin;
impl Plugin for WorkshopPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Enter>()
            .init_resource::<Lift>()
            .init_resource::<Writing>()
            .init_resource::<Showroom>()
            .add_systems(Update, (enter, work).chain().in_set(Phase::Think));
    }
}

/// The car whose page is open.
#[derive(Resource, Default)]
struct Lift(Option<Job>);
struct Job {
    page: Page,
    car: Entity,
    place: String,
    /// Where it stood when the page opened.
    at: Vec3,
    turn: f32,
    paid: bool,
}

fn enter(
    mut asked: MessageReader<Enter>,
    mut lift: ResMut<Lift>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    wallet: Res<Wallet>,
    cars: Query<(&Body, &Vehicle, Option<&Tuned>)>,
) {
    let Some(e) = asked.read().last() else { return };
    let Ok((body, vehicle, tuned)) = cars.get(e.car) else { return };
    if lift.0.is_some() || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    let tune = tuned.map_or(Tune::default(), |t| t.0.clone());
    let hint = if e.his { "" } else { "Not your car: keep it in a garage, or the work goes with it" };
    let page = Page::new(e.subject, tune, vehicle.paint, hint);
    draw(&page, &e.place, wallet.funds(), &mut menu);
    lift.0 = Some(Job { page, car: e.car, place: e.place.clone(), at: body.at, turn: FIRST_LOOK, paid: false });
    pressed.focus = Focus::Menu;
    // The press that opened it chooses nothing.
    pressed.just.clear();
}

fn draw(page: &Page, place: &str, cash: i64, menu: &mut Menu) {
    menu.owner = OWNER.into();
    menu.title = if page.view() == crate::page::View::Slots { place.into() } else { page.title().into() };
    let rows = page.rows(cash).into_iter();
    menu.rows = rows.map(|r| MenuRow { text: r.text, right: r.right, greyed: r.greyed }).collect();
    menu.chosen = page.index();
    menu.note = page.note();
}

fn work(
    mut commands: Commands,
    mut writing: ResMut<Writing>,
    (mut lift, mut showroom): (ResMut<Lift>, ResMut<Showroom>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    (wallet, wanted): (Res<Wallet>, Res<Wanted>),
    player: Query<Option<&Seated>, (With<Player>, Without<Dead>)>,
    mut cars: Query<(&Body, &mut Vehicle, Option<&Trying>)>,
    (mut pay, mut save): (MessageWriter<Pay>, MessageWriter<SaveRequest>),
    (mut sound, mut notice): (MessageWriter<PlaySound>, MessageWriter<Notice>),
) {
    let Some(job) = &mut lift.0 else { return };
    let mut click = |name: &str| {
        sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    };
    let drives = player.single().ok().flatten().is_some_and(|s| s.car == job.car && s.seat == 0);
    let on_lift = cars.get(job.car).is_ok_and(|(b, v, _)| b.at.distance(job.at) < ROLLS && v.shape > 0.0);
    let ours = menu.owner == OWNER;
    let mut shut = !ours || !drives || !on_lift;
    if wanted.stars > 0 && !shut {
        notice.write(Notice { text: "The mechanics want no trouble with the police".into(), big: false, answer: true });
        shut = true;
    }
    let mut cash = wallet.funds();
    if !shut {
        if menu.chosen != job.page.index() && job.page.point(menu.chosen) {
            click("menu-move");
        }
        if writing.owner == OWNER && !writing.typed.is_empty() {
            job.page.type_in(&writing.typed);
        }
        const KEYS: [(Action, Key); 6] = [
            (Action::Back, Key::Back),
            (Action::Accept, Key::Accept),
            (Action::Up, Key::Up),
            (Action::Down, Key::Down),
            (Action::Left, Key::Left),
            (Action::Right, Key::Right),
        ];
        let key = KEYS.iter().find(|(a, _)| pressed.now(*a)).map(|k| k.1);
        let did = key.map_or(Did::Nothing, |k| job.page.press(k, cash));
        match did {
            Did::Nothing => {}
            Did::Moved => click("menu-move"),
            Did::Turned(by) => job.turn += by,
            Did::Opened | Did::Asked => click("menu-choose"),
            Did::Refused => click("menu-denied"),
            Did::Back => click("menu-back"),
            Did::Shut => {
                click("menu-back");
                shut = true;
            }
            Did::Fitted { slot, price } => {
                click("menu-yes");
                let Ok((body, mut vehicle, _)) = cars.get_mut(job.car) else { return };
                if price > 0 {
                    pay.write(Pay { amount: -price, why: format!("{} · {}", slot.name(), job.place) });
                    cash -= price;
                }
                if vehicle.paint != job.page.paint {
                    vehicle.paint = job.page.paint;
                }
                job.paid = true;
                commands.entity(job.car).try_insert(Tuned(job.page.tune.clone()));
                let tool = if matches!(slot, Slot::Paint | Slot::Second | Slot::Pattern | Slot::Finish | Slot::Decals | Slot::Name) {
                    "spray"
                } else {
                    "wrench"
                };
                sound.write(PlaySound { name: tool.into(), at: Some(body.at), volume: 1.0, pitch: 1.0 });
            }
        }
    }
    if shut {
        if writing.owner == OWNER {
            writing.owner = "";
        }
        commands.entity(job.car).try_remove::<Trying>();
        if ours {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
            pressed.just.clear();
        }
        if job.paid {
            save.write(SaveRequest { load: false });
        }
        (lift.0, showroom.0) = (None, None);
        return;
    }
    let (tune, paint, slot) = job.page.trying();
    let now = Trying { tune, paint, slot };
    if cars.get(job.car).is_ok_and(|c| c.2 != Some(&now)) {
        commands.entity(job.car).try_insert(now);
    }
    showroom.set_if_neq(Showroom(Some((job.car, job.turn))));
    writing.owner = if job.page.writing() { OWNER } else { "" };
    draw(&job.page, &job.place, cash, &mut menu);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tune::{Kind, Subject};

    #[derive(Resource, Default)]
    struct Heard {
        paid: Vec<i64>,
        saves: usize,
        notices: usize,
    }

    /// The page open on a car that the player sits in.
    fn game() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<Pay>().add_message::<SaveRequest>().add_message::<PlaySound>().add_message::<Notice>();
        app.init_resource::<Menu>().init_resource::<Pressed>().init_resource::<Wanted>().init_resource::<Heard>();
        app.insert_resource(Wallet { cash: 1000, ..default() });
        app.configure_sets(Update, (Phase::Think, Phase::React).chain());
        app.add_plugins(WorkshopPlugin);
        let listen = |mut heard: ResMut<Heard>,
                      mut pay: MessageReader<Pay>,
                      mut save: MessageReader<SaveRequest>,
                      mut notice: MessageReader<Notice>| {
            heard.paid.extend(pay.read().map(|p| p.amount));
            heard.saves += save.read().filter(|s| !s.load).count();
            heard.notices += notice.read().count();
        };
        app.add_systems(Update, listen.in_set(Phase::React));
        let vehicle = Vehicle { model: "mote_hatch".into(), shape: 1.0, paint: 0x111111, ..default() };
        let car = app.world_mut().spawn((Body::default(), vehicle)).id();
        app.world_mut().spawn((Player, Seated { car, seat: 0 }));
        let subject = Subject { kind: Kind::Car, livery: false, convertible: false, winged: false, sides: false };
        app.world_mut().write_message(Enter { car, place: "Slant".into(), subject, his: true });
        app.update();
        (app, car)
    }
    fn press(app: &mut App, actions: &[Action]) {
        for a in actions {
            app.world_mut().resource_mut::<Pressed>().just = vec![*a];
            app.update();
        }
    }

    #[test]
    fn he_looks_buys_pays_and_drives_away_with_it() {
        let (mut app, car) = game();
        let menu = app.world().resource::<Menu>();
        assert_eq!((menu.owner.as_str(), menu.title.as_str(), menu.rows.len()), (OWNER, "Slant", crate::tune::SLOTS.len()));
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu);
        assert!(app.world().resource::<Showroom>().0.is_some_and(|s| s.0 == car));
        press(&mut app, &[Action::Accept, Action::Down]);
        let tried = app.world().get::<Trying>(car).expect("it is seen before it is bought");
        assert_eq!((tried.tune.engine, tried.slot), (1, Some(Slot::Engine)));
        assert!(app.world().get::<Tuned>(car).is_none() && app.world().resource::<Heard>().paid.is_empty());
        press(&mut app, &[Action::Accept, Action::Accept]);
        assert_eq!(app.world().get::<Tuned>(car).map(|t| t.0.engine), Some(1));
        assert_eq!((app.world().resource::<Heard>().paid.as_slice(), app.world().resource::<Heard>().saves), (&[-140][..], 0));
        press(&mut app, &[Action::Back, Action::Back]);
        assert!(app.world().get::<Trying>(car).is_none() && app.world().resource::<Menu>().owner.is_empty());
        assert_eq!((app.world().resource::<Pressed>().focus, app.world().resource::<Showroom>().0), (Focus::Game, None));
        assert_eq!(app.world().resource::<Heard>().saves, 1);
    }

    #[test]
    fn the_page_shuts_when_the_car_rolls_off_or_the_police_come() {
        let (mut app, car) = game();
        press(&mut app, &[Action::Accept, Action::Down]);
        app.world_mut().get_mut::<Body>(car).unwrap().at.x = 2.0;
        app.world_mut().resource_mut::<Pressed>().just.clear();
        app.update();
        assert!(app.world().resource::<Menu>().owner.is_empty() && app.world().get::<Trying>(car).is_none());
        assert_eq!(app.world().resource::<Heard>().saves, 0, "nothing was bought");
        let (mut app, _) = game();
        app.world_mut().resource_mut::<Wanted>().stars = 1;
        app.update();
        assert!(app.world().resource::<Menu>().owner.is_empty() && app.world().resource::<Heard>().notices == 1);
    }
}
