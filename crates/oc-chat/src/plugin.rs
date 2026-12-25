//! Joins the talk to the game through `oc-contract` and [`wants`](crate::wants).
//!
//! It costs nothing that grows with the crowd: it looks at the few people the crowd names, and the memory holds sixteen.

use crate::{
    gossip::{Ear, Notices, Shadow},
    talk::{self, After, Answer, Ask, Day, Memory},
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

pub const OWNER: &str = "chat";
/// Lower than whatever else could be done there, also than the "Skip" of a scene. Only what can be done anywhere is lower.
const RANK: u8 = 1;
/// The player stands: a hint for everybody one passes would be a nuisance.
const STANDS: f32 = 0.9;
/// How long somebody waits for the next word, in seconds.
const WAITS: f32 = 25.0;
/// How far off the talk is over.
const APART: f32 = 4.0;
/// Seconds the crowd has to answer [`Order::Listen`].
const GRACE: f64 = 0.4;
const NAME: &str = "Passer-by";
const HINT: &str = "E  TALK";

pub struct ChatPlugin;
impl Plugin for ChatPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Bid>().add_message::<MarkMap>();
        app.init_resource::<Street>().init_resource::<Known>().init_resource::<Chat>();
        app.add_systems(Update, (talking, listening).chain().in_set(Phase::Think));
        app.add_systems(Update, look_back.in_set(Phase::Show));
    }
}

/// The talk that goes on, and those before.
#[derive(Resource, Default)]
struct Chat {
    open: Option<Open>,
    memory: Memory,
    ear: Ear,
    shadow: Shadow,
    /// The hint in the last picture was ours, so the key is meant for us.
    hinted: bool,
}
struct Open {
    with: Someone,
    since: f64,
    /// Asks the way: the places to choose from.
    ways: Option<Vec<Place>>,
    chosen: usize,
    note: String,
}

#[derive(SystemParam)]
struct Out<'w> {
    bid: MessageWriter<'w, Bid>,
    mark: MessageWriter<'w, MarkMap>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
}
impl Out<'_> {
    fn bid(&mut self, who: Entity, order: Order) {
        self.bid.write(Bid { who, order });
    }
    fn say(&mut self, who: &str, text: &str) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 2.8, kind: Spoken::Street });
    }
    fn click(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    }
}

fn draw(open: &Open, menu: &mut Menu) {
    menu.owner = OWNER.into();
    menu.title = NAME.into();
    menu.rows.clear();
    let row = |text: &str, right: &str| MenuRow { text: text.into(), right: right.into(), greyed: false };
    match &open.ways {
        Some(ways) => menu.rows.extend(ways.iter().map(|p| row(p.want, &p.name)).chain([row("Never mind", "")])),
        None => menu.rows.extend(Ask::ALL.iter().map(|a| row(a.text(), ""))),
    }
    menu.chosen = open.chosen;
    menu.note.clone_from(&open.note);
}

fn close(menu: &mut Menu, pressed: &mut Pressed) {
    if menu.owner == OWNER {
        *menu = Menu::default();
        pressed.focus = Focus::Game;
    }
    // The same press opens nothing else.
    pressed.just.clear();
}

fn talking(
    clock: Res<Clock>,
    weather: Option<Res<Weather>>,
    wanted: Option<Res<Wanted>>,
    held: Option<Res<Held>>,
    street: Res<Street>,
    known: Res<Known>,
    mut chat: ResMut<Chat>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut prompt: ResMut<Prompt>,
    player: Query<(&Body, Has<Seated>, Has<Dead>), With<Player>>,
    others: Query<&Body, Without<Player>>,
    mut out: Out,
) {
    let chat = &mut *chat;
    let Ok((body, seated, dead)) = player.single() else { return };
    let day = Day { hour: clock.hour, rain: weather.map_or(0.0, |w| w.rain), stars: wanted.map_or(0, |w| w.stars) };

    let Some(mut open) = chat.open.take() else {
        let armed = held.is_some_and(|h| h.aiming);
        if seated || dead || armed || pressed.focus != Focus::Game || !menu.owner.is_empty() || body.velocity.length() > STANDS {
            return;
        }
        let Some(with) = street.facing else { return };
        prompt.offer(RANK, HINT);
        if !chat.hinted || !pressed.now(Action::Interact) {
            return;
        }
        if let Some(no) = talk::refuses(&with.is, with.who.to_bits(), &mut chat.memory, &day) {
            finish(with.who, &no, &mut out);
            return;
        }
        out.bid(with.who, Order::Listen(WAITS));
        out.click("menu-choose");
        let open = Open { with, since: clock.seconds, ways: None, chosen: 0, note: with.is.hello().into() };
        draw(&open, &mut menu);
        pressed.focus = Focus::Menu;
        pressed.just.clear();
        chat.open = Some(open);
        return;
    };

    // They were frightened off, or one of the two is gone.
    let who = open.with.who;
    let near = others.get(who).is_ok_and(|o| o.at.distance(body.at) < APART);
    let listens = street.listens == Some(who) || clock.seconds < open.since + GRACE;
    if seated || dead || !near || !listens || menu.owner != OWNER {
        close(&mut menu, &mut pressed);
        return;
    }
    // The police are after the player by now: nobody stands talking with them, and the player needs the keys.
    if day.stars > 0
        && let Some(no) = talk::refuses(&open.with.is, who.to_bits(), &mut chat.memory, &day)
    {
        finish(who, &no, &mut out);
        close(&mut menu, &mut pressed);
        return;
    }
    let count = open.ways.as_ref().map_or(Ask::ALL.len(), |w| w.len() + 1);
    open.chosen = menu.chosen.min(count - 1);
    let step = pressed.now(Action::Down) as usize + (count - 1) * pressed.now(Action::Up) as usize;
    if step > 0 {
        open.chosen = (open.chosen + step) % count;
        out.click("menu-move");
        draw(&open, &mut menu);
    }
    if pressed.now(Action::Back) {
        out.click("menu-back");
        if open.ways.take().is_none() {
            finish(who, &talk::answer(Ask::Bye, &open.with.is, who.to_bits(), &mut chat.memory, &day, &[]), &mut out);
            close(&mut menu, &mut pressed);
            return;
        }
        open.chosen = 0;
        draw(&open, &mut menu);
    } else if pressed.now(Action::Accept) {
        out.click("menu-choose");
        let (s, id) = (open.with.is, who.to_bits());
        let from = Vec2::new(body.at.x, body.at.z);
        let reply = match open.ways.take() {
            Some(ways) => {
                let place = ways.get(open.chosen);
                open.chosen = 0;
                place.map(|p| talk::way_to(&s, p, from))
            }
            None if Ask::ALL[open.chosen] == Ask::Way => {
                let ways = talk::nearest(&known.places, from).into_iter().cloned().collect();
                (open.ways, open.chosen) = (Some(ways), 0);
                None
            }
            None => Some(talk::answer(Ask::ALL[open.chosen], &s, id, &mut chat.memory, &day, &known.tips)),
        };
        // They wait anew for the next word.
        open.since = clock.seconds;
        out.bid(who, Order::Listen(WAITS));
        if let Some(reply) = reply {
            if reply.after != After::Stays {
                finish(who, &reply, &mut out);
                close(&mut menu, &mut pressed);
                return;
            }
            if let Some(at) = reply.mark {
                out.mark.write(MarkMap(at));
            }
            open.note = reply.line;
        }
        draw(&open, &mut menu);
    }
    chat.open = Some(open);
}

/// Whose hint the player reads, now that all have offered theirs.
fn look_back(prompt: Res<Prompt>, mut chat: ResMut<Chat>) {
    chat.hinted = prompt.text == HINT;
}

/// The last word, which is heard when the menu is gone, and what they do then.
fn finish(who: Entity, answer: &Answer, out: &mut Out) {
    out.say(NAME, &answer.line);
    let order = match answer.after {
        After::Stays | After::Goes => Order::Leave,
        After::StepsBack => Order::StepBack,
        After::Flees => Order::Flee,
        After::ComesAt => Order::ComeAt,
    };
    out.bid(who, order);
}

/// What the player hears while they walk about.
fn listening(clock: Res<Clock>, street: Res<Street>, wanted: Option<Res<Wanted>>, menu: Res<Menu>, mut chat: ResMut<Chat>, mut out: Out) {
    // Nobody chats beside a manhunt, and a menu hides what is said.
    if !menu.owner.is_empty() || wanted.is_some_and(|w| w.stars > 0) {
        return;
    }
    let near = street.pair.map(|(a, b)| ((a.who.to_bits(), b.who.to_bits()), a.is.seed));
    if let Some((turn, line)) = chat.ear.step(clock.seconds, near) {
        out.say([NAME, "Their friend"][turn], line);
    }
    let Some(notices) = chat.shadow.step(clock.dt, street.ahead.map(|a| a.who.to_bits())) else { return };
    let Some(ahead) = street.ahead else { return };
    let last = notices == Notices::Last;
    out.say(NAME, ahead.is.notices_follower(last));
    let order = match notices {
        Notices::First => Order::Listen(1.8),
        Notices::Last if ahead.is.fights() => Order::ComeAt,
        Notices::Last => Order::Flee,
    };
    out.bid(ahead.who, order);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame with these keys.
    fn press(app: &mut App, keys: &[Action]) {
        *app.world_mut().resource_mut::<Prompt>() = Prompt::default();
        app.world_mut().resource_mut::<Pressed>().just = keys.to_vec();
        app.world_mut().resource_mut::<Messages<Bid>>().clear();
        app.update();
    }

    /// The player talks with somebody timid.
    fn talks() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ChatPlugin)).add_message::<Say>().add_message::<PlaySound>();
        app.configure_sets(Update, (Phase::Think, Phase::Show).chain());
        app.init_resource::<Clock>().init_resource::<Wanted>().init_resource::<Menu>();
        app.init_resource::<Pressed>().init_resource::<Prompt>();
        app.world_mut().spawn((Body::default(), Player));
        let who = app.world_mut().spawn(Body { at: Vec3::Z * 1.5, ..Body::default() }).id();
        let is = talk::Stranger { kind: talk::Kind::Timid, nerve: 0.5, seed: 77 };
        app.insert_resource(Street { facing: Some(Someone { who, is }), listens: Some(who), ..Street::default() });
        press(&mut app, &[]);
        assert_eq!(app.world().resource::<Prompt>().text, HINT);
        press(&mut app, &[Action::Interact]);
        assert_eq!(app.world().resource::<Menu>().owner, OWNER);
        (app, who)
    }

    #[test]
    fn a_talk_ends_when_the_police_come() {
        let (mut app, who) = talks();
        press(&mut app, &[]);
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu, "they go on talking");
        app.world_mut().resource_mut::<Wanted>().stars = 1;
        press(&mut app, &[]);
        assert!(app.world().resource::<Menu>().owner.is_empty());
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game, "the player has the keys again");
        let bids: Vec<Bid> = app.world_mut().resource_mut::<Messages<Bid>>().drain().collect();
        assert_eq!(bids, [Bid { who, order: Order::Flee }]);
    }

    #[test]
    fn clicking_goodbye_ends_the_conversation() {
        let (mut app, who) = talks();
        app.world_mut().resource_mut::<Menu>().chosen = Ask::ALL.len() - 1;
        press(&mut app, &[Action::Accept]);
        assert!(app.world().resource::<Menu>().owner.is_empty());
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
        let bids: Vec<Bid> = app.world_mut().resource_mut::<Messages<Bid>>().drain().collect();
        // The last wish is the one that counts.
        assert_eq!(bids.last(), Some(&Bid { who, order: Order::Leave }));
    }

    #[test]
    fn every_other_hint_goes_before_a_talk() {
        for talk_first in [true, false] {
            let mut prompt = Prompt::default();
            for talk in [talk_first, !talk_first] {
                if talk { prompt.offer(RANK, HINT) } else { prompt.offer(2, "Space  CLIMB") }
            }
            assert_eq!(prompt.text, "Space  CLIMB");
        }
    }
}
