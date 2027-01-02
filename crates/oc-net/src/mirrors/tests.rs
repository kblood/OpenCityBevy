//! Two and three games in one process. A stand-in for the wire carries words and copies mirrors, and one for the puppets part makes a
//! puppet for each copy and enters it in [`Known`].

use super::*;
use crate::{
    protocol::{Friend, ShownThing, ThingKind, Word},
    seam::{HeardWord, Leave, SendWord},
};
use bevy::ecs::message::MessageCursor;
use oc_contract::{Keeper, Pedals, Stalled, Unstarted};
use std::{collections::BTreeMap, time::Duration};

const FRAME: Duration = Duration::from_micros(16_667);

struct Machine {
    app: App,
    me: Entity,
    said: MessageCursor<SendWord>,
    /// The copies here, by who sent them and the number.
    copies: BTreeMap<(u8, NetId), Entity>,
}

struct Net(Vec<Machine>, bool);

fn game(number: u8) -> App {
    let mut app = App::new();
    app.add_plugins(MirrorsPlugin).init_resource::<Time<Real>>();
    app.insert_resource(if number == 0 { Side::Host } else { Side::Guest(number) });
    app
}

fn person(app: &mut App, at: Vec3) -> Entity {
    let body = Body { at, ..Body::default() };
    app.world_mut().spawn((Person { role: Role::Civilian, seed: 7 }, body, Owner("people"), Motion::Free, Act::Move)).id()
}

fn car(app: &mut App, at: Vec3) -> Entity {
    let body = Body { at, ..Body::default() };
    let vehicle = Vehicle { model: "mote_hatch".into(), shape: 1.0, ..Vehicle::default() };
    app.world_mut().spawn((vehicle, body, Owner("core"), Motion::Still, Pedals::default())).id()
}

fn sit(app: &mut App, who: Entity, car: Entity, seat: u8) {
    app.world_mut().entity_mut(who).insert((Seated { car, seat }, Act::Sit));
    app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[seat as usize] = Some(who);
}

fn put(app: &mut App, what: Entity, at: Vec3) {
    app.world_mut().get_mut::<Body>(what).unwrap().at = at;
}

fn x(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, 0.0)
}

use oc_contract::Role;

impl Net {
    /// One game for each place: the host and the guests, with their own players there.
    fn new(players: &[Vec3]) -> Net {
        let mut net = Net(Vec::new(), false);
        for (n, &at) in players.iter().enumerate() {
            let mut app = game(n as u8);
            let me = person(&mut app, at);
            app.world_mut().entity_mut(me).insert((Player, Owner("core")));
            net.0.push(Machine { app, me, said: MessageCursor::default(), copies: BTreeMap::new() });
        }
        net
    }
    fn app(&mut self, n: usize) -> &mut App {
        &mut self.0[n].app
    }
    fn friends(&mut self) {
        let together = self.1;
        let all: Vec<Friend> = (self.0.iter())
            .enumerate()
            .map(|(n, m)| {
                let at = m.app.world().get::<Body>(m.me).unwrap().at;
                Friend { number: n as u8, name: String::new(), ping: 0, at, yaw: 0.0, group: if together { 0 } else { n as u8 }, look: 0.0 }
            })
            .collect();
        for m in &mut self.0 {
            m.app.world_mut().resource_mut::<Friends>().0.clone_from(&all);
        }
    }
    fn tick(&mut self) {
        self.friends();
        for m in &mut self.0 {
            m.app.world_mut().resource_mut::<Time<Real>>().advance_by(FRAME);
            m.app.update();
        }
        self.carry();
    }
    fn run(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.tick());
    }
    fn carry(&mut self) {
        for from in 0..self.0.len() {
            let m = &mut self.0[from];
            let words: Vec<SendWord> = m.said.read(m.app.world().resource::<Messages<SendWord>>()).cloned().collect();
            let mut query =
                m.app
                    .world_mut()
                    .query::<(&NetId, &Kept, &Place, Option<&ShownPerson>, Option<&ShownVehicle>, Option<&ShownThing>, &SeenBy)>();
            let mirrors: Vec<_> = (query.iter(m.app.world()))
                .map(|(id, kept, place, p, v, t, seen)| (*id, *kept, *place, p.cloned(), v.cloned(), t.cloned(), *seen))
                .collect();
            for word in words {
                for to in 0..self.0.len() {
                    if to != from && word.to.is_none_or(|t| t as usize == to) {
                        self.0[to].app.world_mut().write_message(HeardWord { from: from as u8, what: word.what.clone() });
                    }
                }
            }
            for (to, there) in self.0.iter_mut().enumerate() {
                if to == from {
                    continue;
                }
                let mut left: Vec<(u8, NetId)> = there.copies.keys().filter(|k| k.0 == from as u8).copied().collect();
                for (id, kept, place, p, v, t, seen) in &mirrors {
                    if seen.0 & (1 << to) == 0 {
                        continue;
                    }
                    let key = (from as u8, *id);
                    left.retain(|k| *k != key);
                    let world = there.app.world_mut();
                    let copy = *there.copies.entry(key).or_insert_with(|| world.spawn_empty().id());
                    let mut e = world.entity_mut(copy);
                    e.insert((*id, *kept, *place));
                    if let Some(p) = p {
                        e.insert(p.clone());
                    }
                    if let Some(v) = v {
                        e.insert(v.clone());
                    }
                    if let Some(t) = t {
                        e.insert(t.clone());
                    }
                    if world.resource::<Known>().entity(*id).is_none() {
                        let puppet = match (v, t) {
                            (Some(_), _) => car(&mut there.app, place.at),
                            (_, Some(_)) => there
                                .app
                                .world_mut()
                                .spawn(Body { at: place.at, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::splat(0.5) })
                                .id(),
                            _ => person(&mut there.app, place.at),
                        };
                        let world = there.app.world_mut();
                        world.entity_mut(puppet).insert(Owner(NET));
                        // A thing's puppet has no `Motion`.
                        if t.is_none() {
                            world.entity_mut(puppet).insert(Motion::Guided);
                        }
                        world.resource_mut::<Known>().enter(*id, puppet);
                    }
                }
                for key in left {
                    let copy = there.copies.remove(&key).unwrap();
                    there.app.world_mut().despawn(copy);
                }
            }
        }
    }
    fn id(&mut self, n: usize, entity: Entity) -> NetId {
        self.app(n).world().resource::<Known>().id(entity).expect("no number")
    }
    /// The other's puppet of it.
    fn puppet(&mut self, n: usize, id: NetId) -> Entity {
        self.app(n).world().resource::<Known>().entity(id).expect("no puppet")
    }
    fn say(&mut self, from: usize, to: u8, what: Word) {
        self.app(from).world_mut().write_message(SendWord { to: Some(to), what });
    }
    /// Everything `n` has heard from now on.
    fn refused(&mut self, n: usize) -> Vec<String> {
        let world = self.app(n).world();
        let messages = world.resource::<Messages<HeardWord>>();
        (messages.get_cursor().read(messages))
            .filter_map(|h| match &h.what {
                Word::Refused { why, .. } => Some(why.clone()),
                _ => None,
            })
            .collect()
    }
}

/// The mirror this game has made of an entity.
fn mirror_of(app: &mut App, entity: Entity) -> Option<Entity> {
    let id = app.world().resource::<Known>().id(entity)?;
    let mut all = app.world_mut().query_filtered::<(Entity, &NetId), With<SeenBy>>();
    all.iter(app.world()).find(|m| *m.1 == id).map(|m| m.0)
}
fn part<T: Component + Clone>(app: &mut App, entity: Entity) -> T {
    let mirror = mirror_of(app, entity).expect("no mirror");
    app.world().get::<T>(mirror).unwrap().clone()
}
fn seen(app: &mut App, entity: Entity) -> Option<u8> {
    mirror_of(app, entity).map(|m| app.world().get::<SeenBy>(m).unwrap().0)
}
fn of<T: Component + Clone>(app: &App, entity: Entity) -> T {
    app.world().get::<T>(entity).unwrap().clone()
}

#[test]
fn mirrors_are_made_for_who_is_near_enough_and_do_not_flicker() {
    let mut net = Net::new(&[x(0.0), x(-1000.0)]);
    let me = net.0[0].me;
    let walker = person(net.app(0), x(10.0));
    let parked = car(net.app(0), x(20.0));
    net.run(3);
    // The own player always has one, the others only when somebody needs them.
    assert_eq!(seen(net.app(0), me), Some(0));
    assert_eq!(part::<ShownPerson>(net.app(0), me).player, Some(0));
    assert_eq!((seen(net.app(0), walker), seen(net.app(0), parked)), (None, None));

    let guest = net.0[1].me;
    put(net.app(1), guest, x(10.0 - 235.0));
    net.run(3);
    assert_eq!((seen(net.app(0), walker), seen(net.app(0), parked)), (None, Some(0b10)), "235 m and 245 m");
    put(net.app(1), guest, x(10.0 - 229.0));
    net.run(3);
    assert_eq!((seen(net.app(0), walker), seen(net.app(0), me)), (Some(0b10), Some(0b10)));
    assert_eq!(part::<ShownPerson>(net.app(0), walker).player, None);
    put(net.app(1), guest, x(10.0 - 240.0));
    net.run(3);
    assert_eq!(seen(net.app(0), walker), Some(0b10), "stays a little farther");
    put(net.app(1), guest, x(10.0 - 255.0));
    net.run(3);
    assert_eq!(seen(net.app(0), walker), None);
    assert!(net.0[1].copies.keys().all(|k| k.1 != net.0[0].app.world().resource::<Known>().id(walker).unwrap()));
    put(net.app(1), guest, x(20.0 - 372.0));
    net.run(3);
    assert_eq!(seen(net.app(0), parked), Some(0b10), "was near, so it stays to 375 m");
    put(net.app(1), guest, x(20.0 - 380.0));
    net.run(3);
    assert_eq!(seen(net.app(0), parked), None);
}

#[test]
fn whoever_sits_in_a_car_goes_with_it() {
    let mut net = Net::new(&[x(0.0), x(300.0)]);
    let me = net.0[0].me;
    let parked = car(net.app(0), x(0.0));
    let driver = person(net.app(0), x(0.0));
    sit(net.app(0), driver, parked, 1);
    sit(net.app(0), me, parked, 0);
    net.run(3);
    let id = net.id(0, parked);
    for who in [me, driver] {
        assert_eq!(seen(net.app(0), who), Some(0b10), "as far as the car");
    }
    assert_eq!(part::<ShownPerson>(net.app(0), me).seat, Some((id, 0)));
    assert_eq!(part::<ShownPerson>(net.app(0), driver).seat, Some((id, 1)));
}

#[test]
fn three_players_each_see_what_is_near_them() {
    let mut net = Net::new(&[x(0.0), x(100.0), x(-150.0)]);
    let walker = person(net.app(0), x(90.0));
    let guests_own = person(net.app(1), x(20.0));
    net.run(3);
    assert_eq!(seen(net.app(0), walker), Some(0b010), "not to the one 240 m off");
    assert_eq!(seen(net.app(1), guests_own), Some(0b101));
    let (a, b) = (net.id(0, walker), net.id(1, guests_own));
    assert_eq!((a.maker, b.maker), (0, 1));
    // Puppets are known by number on the others' machines, and get no mirror of their own there.
    let puppet = net.puppet(1, a);
    assert_eq!(seen(net.app(1), puppet), None);
    assert_eq!(net.app(1).world().resource::<Known>().id(puppet), Some(a));
    assert!(net.app(2).world().resource::<Known>().entity(a).is_none());
    assert!(net.app(2).world().resource::<Known>().entity(b).is_some());
    // What is gone is forgotten on both sides.
    net.app(0).world_mut().despawn(walker);
    net.run(3);
    assert!(net.app(0).world().resource::<Known>().entity(a).is_none());
    assert!(net.0[1].copies.keys().all(|k| k.1 != a));
}

/// How often a mirror's place changes while its person walks for a second.
fn written(net: &mut Net, who: Entity, walking: bool) -> usize {
    let mut last = part::<Place>(net.app(0), who);
    let mut count = 0;
    for _ in 0..60 {
        if walking {
            net.app(0).world_mut().get_mut::<Body>(who).unwrap().at.z += 0.02;
        }
        net.tick();
        let now = part::<Place>(net.app(0), who);
        count += usize::from(now != last);
        last = now;
    }
    count
}

#[test]
fn places_are_written_when_they_change_and_less_often_far_away() {
    for (far, rate) in [(25.0, 20), (50.0, 10), (90.0, 7), (140.0, 5), (170.0, 3)] {
        let mut net = Net::new(&[x(0.0), x(far)]);
        let walker = person(net.app(0), x(0.0));
        net.run(30);
        assert_eq!(written(&mut net, walker, false), 0, "standing is sent once");
        let count = written(&mut net, walker, true);
        assert!((rate - 1..=rate + 1).contains(&count), "{count} a second at {far} m");
    }
}

#[test]
fn small_changes_wait_and_the_clock_is_written() {
    let mut net = Net::new(&[x(0.0), x(30.0)]);
    let walker = person(net.app(0), x(0.0));
    net.run(30);
    let was = part::<Place>(net.app(0), walker);
    let body = |net: &mut Net, f: fn(&mut Body)| {
        f(&mut net.app(0).world_mut().get_mut::<Body>(walker).unwrap());
        net.run(30);
        part::<Place>(net.app(0), walker)
    };
    assert_eq!(body(&mut net, |b| (b.at.x, b.yaw) = (0.005, 0.005)), was);
    let turned = body(&mut net, |b| b.yaw = 0.02);
    assert!(turned.yaw == 0.02 && turned.when > was.when);
    let fast = body(&mut net, |b| b.velocity.x = 1.0);
    assert_eq!(fast.velocity.x, 1.0);
    assert_eq!(body(&mut net, |b| b.velocity.x = 0.0).velocity, Vec3::ZERO);
    let aim = |net: &mut Net, pitch| {
        net.app(0).world_mut().entity_mut(walker).insert(Act::Aim(pitch));
        net.tick();
        part::<ShownPerson>(net.app(0), walker).act
    };
    assert_eq!((aim(&mut net, 0.5), aim(&mut net, 0.51), aim(&mut net, 0.6)), (Act::Aim(0.5), Act::Aim(0.5), Act::Aim(0.6)));
}

/// A host with a car, and a guest beside it who has a puppet of it.
fn two_and_a_car() -> (Net, Entity, NetId, Entity) {
    let mut net = Net::new(&[x(0.0), x(4.0)]);
    let parked = car(net.app(0), x(8.0));
    net.run(3);
    let id = net.id(0, parked);
    let theirs = net.puppet(1, id);
    (net, parked, id, theirs)
}

fn dented(app: &mut App) {
    #[derive(Component)]
    struct Dents(u64);
    app.world_mut().resource_mut::<Baggage>().add(
        "dents",
        |world, e| world.get::<Dents>(e).map(|d| d.0.into()),
        |world, e, value| {
            if let Some(n) = value.and_then(|v| v.as_u64()) {
                world.entity_mut(e).insert(Dents(n));
            }
        },
    );
}

#[test]
fn a_wanted_car_changes_hands_with_all_that_belongs_to_it() {
    let (mut net, parked, id, theirs) = two_and_a_car();
    dented(net.app(0));
    dented(net.app(1));
    let rider = person(net.app(0), x(8.0));
    sit(net.app(0), rider, parked, 2);
    net.run(3);
    let rider_id = net.id(0, rider);
    let their_rider = net.puppet(1, rider_id);
    net.app(0).world_mut().entity_mut(parked).insert((Stalled, Unstarted));
    net.app(1).world_mut().entity_mut(theirs).insert(Spared);
    net.say(1, 0, Word::Want { what: id });
    net.run(4);
    let host = net.0[0].app.world();
    assert_eq!((host.get::<Owner>(parked).unwrap().0, *host.get::<Motion>(parked).unwrap()), (NET, Motion::Guided));
    assert_eq!(host.get::<Owner>(rider).unwrap().0, NET, "the passenger goes along");
    assert_eq!(host.resource::<Known>().entity(id), Some(parked), "the same entity, now a puppet");
    assert_eq!((of::<Owner>(net.app(1), theirs).0, of::<Motion>(net.app(1), theirs)), ("core", Motion::Free));
    assert!(guest_has::<Stalled>(&mut net, theirs) && guest_has::<Unstarted>(&mut net, theirs));
    assert!(!guest_has::<Spared>(&mut net, theirs), "it was not on the host's");
    assert_eq!(of::<Owner>(net.app(1), their_rider).0, "core");
    assert_eq!(part::<Kept>(net.app(1), theirs), Kept(1));
    assert_eq!(part::<NetId>(net.app(1), theirs), id, "the number stays");
    assert_eq!(mirror_of(net.app(0), parked), None);
}

fn guest_has<T: Component>(net: &mut Net, entity: Entity) -> bool {
    net.app(1).world().get::<T>(entity).is_some()
}

#[test]
fn registered_extras_travel() {
    #[derive(Component)]
    struct Litres;
    let (mut net, parked, id, theirs) = two_and_a_car();
    for n in 0..2 {
        net.app(n).world_mut().resource_mut::<Baggage>().add(
            "litres",
            |world, e| world.get::<Litres>(e).map(|_| true.into()),
            |world, e, value| {
                if value.is_some() {
                    world.entity_mut(e).insert(Litres);
                }
            },
        );
    }
    net.app(0).world_mut().entity_mut(parked).insert(Litres);
    net.say(1, 0, Word::Want { what: id });
    net.run(4);
    assert!(guest_has::<Litres>(&mut net, theirs));
}

#[test]
fn a_car_with_somebody_else_at_the_wheel_is_refused() {
    let (mut net, parked, id, _) = two_and_a_car();
    let me = net.0[0].me;
    sit(net.app(0), me, parked, 0);
    net.say(1, 0, Word::Want { what: id });
    net.run(3);
    assert_eq!(net.refused(1), ["Somebody else is at the wheel."]);
    assert_eq!(of::<Owner>(net.app(0), parked).0, "core");

    // The guest's own person has pulled the host out and sits there: now it is theirs.
    let guest = net.0[1].me;
    let guest_id = net.id(1, guest);
    let puppet = net.puppet(0, guest_id);
    net.app(0).world_mut().entity_mut(me).remove::<Seated>();
    sit(net.app(0), puppet, parked, 0);
    net.say(1, 0, Word::Want { what: id });
    net.run(3);
    assert_eq!(of::<Owner>(net.app(0), parked).0, NET);
    assert_eq!(of::<Owner>(net.app(0), me).0, "core", "a player never changes hands");
}

#[test]
fn what_is_not_ours_or_not_a_car_is_refused_and_two_cannot_both_have_it() {
    let mut net = Net::new(&[x(0.0), x(4.0), x(-4.0)]);
    let parked = car(net.app(0), x(8.0));
    let walker = person(net.app(0), x(9.0));
    net.run(3);
    let (car_id, walker_id) = (net.id(0, parked), net.id(0, walker));
    net.say(1, 0, Word::Want { what: walker_id });
    net.say(1, 0, Word::Want { what: NetId { maker: 0, count: 999 } });
    net.run(3);
    assert_eq!(net.refused(1).len(), 2);
    net.say(1, 0, Word::Want { what: car_id });
    net.say(2, 0, Word::Want { what: car_id });
    net.run(3);
    assert_eq!((net.refused(1).len(), net.refused(2)), (0, vec!["It is not here to be had.".to_string()]));
}

#[test]
fn what_is_left_behind_goes_to_the_one_who_still_looks() {
    let mut net = Net::new(&[x(0.0), x(100.0)]);
    let parked = car(net.app(0), x(20.0));
    let traffic = car(net.app(0), x(21.0));
    net.app(0).world_mut().entity_mut(traffic).insert(Motion::Guided);
    let lent = car(net.app(0), x(22.0));
    net.app(0).world_mut().get_mut::<Vehicle>(lent).unwrap().keeper = Keeper::Story;
    net.run(3);
    let id = net.id(0, parked);
    let theirs = net.puppet(1, id);
    let me = net.0[0].me;
    for step in [-60.0, -120.0] {
        put(net.app(0), me, x(step));
        net.run(5);
    }
    assert_eq!(of::<Owner>(net.app(0), parked).0, "core", "140 m is still ours");
    put(net.app(0), me, x(-140.0));
    net.run(5);
    assert_eq!(of::<Owner>(net.app(0), parked).0, NET);
    assert_eq!((of::<Owner>(net.app(1), theirs).0, part::<Kept>(net.app(1), theirs)), ("core", Kept(1)));
    for stays in [traffic, lent] {
        assert_eq!(of::<Owner>(net.app(0), stays).0, "core");
    }
}

#[test]
fn whoever_asks_for_a_car_that_is_already_on_its_way_to_them_is_not_refused() {
    let (mut net, parked, id, theirs) = two_and_a_car();
    net.say(1, 0, Word::Want { what: id });
    net.run(1);
    // Asked again before the answer is there, as after a gift nobody asked for.
    net.say(1, 0, Word::Want { what: id });
    // An answer is only there for a frame or two.
    let mut refused = Vec::new();
    for _ in 0..5 {
        net.tick();
        refused.extend(net.refused(1));
    }
    assert_eq!(refused, Vec::<String>::new());
    assert_eq!((of::<Owner>(net.app(0), parked).0, of::<Owner>(net.app(1), theirs).0), (NET, "core"));
}

#[test]
fn a_car_that_has_come_back_is_given_again_at_once() {
    let (mut net, parked, id, theirs) = two_and_a_car();
    net.say(1, 0, Word::Want { what: id });
    net.run(4);
    assert_eq!(of::<Owner>(net.app(1), theirs).0, "core");
    // Back it goes, and well within the three seconds it is wanted again.
    net.say(0, 1, Word::Want { what: id });
    net.run(4);
    assert_eq!(of::<Owner>(net.app(0), parked).0, "core");
    net.say(1, 0, Word::Want { what: id });
    net.run(4);
    assert_eq!((of::<Owner>(net.app(0), parked).0, of::<Owner>(net.app(1), theirs).0), (NET, "core"));
}

#[test]
fn a_guest_who_leaves_hands_over_the_empty_cars_that_are_seen() {
    let mut net = Net::new(&[x(0.0), x(200.0)]);
    let parked = car(net.app(1), x(100.0));
    let driven = car(net.app(1), x(110.0));
    let me = net.0[1].me;
    sit(net.app(1), me, driven, 0);
    let unseen = car(net.app(1), x(600.0));
    net.run(3);
    let (id, driven_id) = (net.id(1, parked), net.id(1, driven));
    net.app(1).world_mut().write_message(Leave);
    net.run(4);
    let theirs = net.puppet(0, id);
    assert_eq!(of::<Owner>(net.app(0), theirs).0, "core");
    assert_eq!(of::<Owner>(net.app(1), parked).0, NET);
    assert_eq!(of::<Owner>(net.app(1), driven).0, "core");
    assert_eq!(of::<Owner>(net.app(1), unseen).0, "core");
    let puppet = net.puppet(0, driven_id);
    assert_eq!(of::<Owner>(net.app(0), puppet).0, NET);
}

#[test]
fn a_car_on_the_move_keeps_its_speed_only_when_somebody_steers_it_after_the_hand_over() {
    let speed = Vec3::new(0.0, 0.0, 9.0);
    // Who it was made for, whether somebody of the city sits at the wheel, and whether it drives on.
    let cases = [
        ("mote_hatch", Keeper::Civilian, true, true),
        ("police_saloon", Keeper::Police, true, false),
        ("osprey_heli", Keeper::Civilian, false, false),
    ];
    for (model, keeper, driven, on) in cases {
        let (mut net, parked, id, theirs) = two_and_a_car();
        net.app(0).world_mut().get_mut::<Body>(parked).unwrap().velocity = speed;
        net.run(2);
        let driver = driven.then(|| person(net.app(1), x(8.0)));
        let mut vehicle = net.app(1).world_mut().get_mut::<Vehicle>(theirs).unwrap();
        (vehicle.model, vehicle.keeper, vehicle.seats[0]) = (model.into(), keeper, driver);
        // As the puppet of one whose keeper sends nothing more.
        net.app(1).world_mut().get_mut::<Body>(theirs).unwrap().velocity = Vec3::ZERO;
        net.say(1, 0, Word::Want { what: id });
        net.run(4);
        assert_eq!(of::<Owner>(net.app(1), theirs).0, "core", "{model}");
        assert_eq!(of::<Body>(net.app(1), theirs).velocity, if on { speed } else { Vec3::ZERO }, "{model}");
    }
}

#[test]
fn yours_waits_for_a_puppet_that_is_still_to_come() {
    let mut app = game(1);
    let id = NetId { maker: 0, count: 5 };
    app.world_mut().write_message(HeardWord { from: 0, what: Word::Yours { what: id, more: None } });
    app.update();
    let late = car(&mut app, x(0.0));
    app.world_mut().entity_mut(late).insert((Owner(NET), crate::puppets::Puppet { id }));
    app.world_mut().resource_mut::<Known>().enter(id, late);
    app.update();
    assert_eq!(of::<Owner>(&app, late).0, "core");
    assert!(app.world().get::<crate::puppets::Puppet>(late).is_none());
}

#[test]
fn alone_nothing_is_made_and_after_the_game_with_friends_nothing_stays() {
    let mut app = game(0);
    app.insert_resource(Side::Alone);
    let parked = car(&mut app, x(0.0));
    let me = person(&mut app, x(0.0));
    app.world_mut().entity_mut(me).insert(Player);
    let mirrors = |app: &mut App| app.world_mut().query::<&NetId>().iter(app.world()).count();
    app.update();
    assert_eq!(mirrors(&mut app), 0);
    assert!(app.world().resource::<Known>().is_empty());
    app.insert_resource(Side::Host);
    app.update();
    assert_eq!(mirrors(&mut app), 1);
    app.insert_resource(Side::Alone);
    app.update();
    assert_eq!(mirrors(&mut app), 0);
    assert!(app.world().resource::<Known>().is_empty());
    assert_eq!(of::<Owner>(&app, parked).0, "core");
}

/// The frame of a host with 200 walking people and 150 driving cars round three guests, with and without this part.
#[test]
fn two_hundred_people_and_a_hundred_and_fifty_cars_cost_little() {
    let measure = |side: Side| {
        let mut app = game(0);
        app.insert_resource(side);
        let at = |n: usize| Vec3::new((n % 20) as f32 * 7.0, 0.0, (n / 20) as f32 * 7.0);
        let mut all: Vec<Entity> = (0..200).map(|n| person(&mut app, at(n))).collect();
        all.extend((0..150).map(|n| car(&mut app, at(n) + x(2.0))));
        app.world_mut().resource_mut::<Friends>().0 = (1..4)
            .map(|n| Friend { number: n, name: String::new(), ping: 0, at: x(f32::from(n) * 30.0), yaw: 0.0, group: n, look: 0.0 })
            .collect();
        let mut times = Vec::new();
        for frame in 0..400 {
            for &e in &all {
                let mut body = app.world_mut().get_mut::<Body>(e).unwrap();
                body.at.z += 0.05;
                body.velocity = Vec3::new(0.0, 0.0, 3.0);
            }
            app.world_mut().resource_mut::<Time<Real>>().advance_by(FRAME);
            let begin = std::time::Instant::now();
            app.update();
            if frame >= 100 {
                times.push(begin.elapsed());
            }
        }
        times.sort();
        (times[times.len() / 2], app.world_mut().query::<&SeenBy>().iter(app.world()).count())
    };
    let (without, none) = measure(Side::Alone);
    let (with, made) = measure(Side::Host);
    assert_eq!((none, made), (0, 350));
    let cost = with.saturating_sub(without);
    println!("mirrors: {cost:?} a frame (whole update {with:?}, without {without:?}), median of 300");
    assert!(cost < Duration::from_micros(300), "{cost:?}");
}

#[test]
fn a_players_clothes_go_over_and_change_with_them() {
    use oc_figures::looks::{Kind, Looks};
    let mut net = Net::new(&[x(0.0), x(10.0)]);
    let me = net.0[0].me;
    let mut looks = Looks::new(Kind::Player, 0);
    looks.cloth = 0x2233aa;
    net.app(0).world_mut().entity_mut(me).insert(Wears(looks));
    net.tick();
    assert_eq!(part::<ShownPerson>(net.app(0), me).wears.as_deref(), Some(&looks));
    looks.cloth = 0xaa3322;
    net.app(0).world_mut().entity_mut(me).insert(Wears(looks));
    net.tick();
    assert_eq!(part::<ShownPerson>(net.app(0), me).wears.as_deref(), Some(&looks));
}

#[test]
fn a_cars_dents_go_over_when_they_change_and_only_then() {
    let mut net = Net::new(&[x(0.0), x(10.0)]);
    let car = car(net.app(0), x(20.0));
    let mut marks = crate::protocol::Marks { glass: [true, false, false, false], held: 1, ..default() };
    net.app(0).world_mut().entity_mut(car).insert(Marked(marks.clone()));
    net.tick();
    net.tick();
    assert_eq!(part::<ShownVehicle>(net.app(0), car).marks.as_deref(), Some(&marks));
    marks.held = 0;
    net.app(0).world_mut().entity_mut(car).insert(Marked(marks.clone()));
    net.tick();
    assert_eq!(part::<ShownVehicle>(net.app(0), car).marks.as_deref(), Some(&marks));
}

/// A walker, a car with a driver of the city and a car nobody else is near, all the host's, with a guest beside the first two.
fn a_street() -> (Net, [Entity; 4]) {
    let mut net = Net::new(&[x(0.0), x(30.0)]);
    let walker = person(net.app(0), x(20.0));
    let driven = car(net.app(0), x(25.0));
    let driver = person(net.app(0), x(25.0));
    sit(net.app(0), driver, driven, 0);
    net.app(0).world_mut().entity_mut(driven).insert(Motion::Guided);
    let unseen = car(net.app(0), x(-600.0));
    net.run(3);
    (net, [walker, driven, driver, unseen])
}

/// What the game was told of the things `n` has from another.
fn released(app: &App) -> Vec<(Entity, &'static str)> {
    let messages = app.world().resource::<Messages<Release>>();
    messages.get_cursor().read(messages).map(|r| (r.entity, r.to)).collect()
}

#[test]
fn whoever_is_moved_far_leaves_the_street_to_whoever_still_sees_it() {
    let (mut net, [walker, driven, driver, unseen]) = a_street();
    let ids = [walker, driven, driver].map(|e| net.id(0, e));
    let theirs = ids.map(|id| net.puppet(1, id));
    // The puppets part, which this pair of games has none of, sits the driver at the wheel.
    sit(net.app(1), theirs[2], theirs[1], 0);
    let me = net.0[0].me;
    put(net.app(0), me, x(2000.0));
    let mut told = Vec::new();
    for _ in 0..4 {
        net.tick();
        told.extend(released(&net.0[1].app));
    }
    for e in [walker, driven, driver] {
        assert_eq!(of::<Owner>(net.app(0), e).0, NET);
        assert_eq!(mirror_of(net.app(0), e), None);
    }
    for (e, id) in theirs.into_iter().zip(ids) {
        assert_eq!(of::<Owner>(net.app(1), e).0, "core");
        // Nobody else is left near it, so the guest makes no mirror of it yet; the number stays.
        assert_eq!((net.id(1, e), mirror_of(net.app(1), e)), (id, None));
    }
    assert!(told.contains(&(theirs[0], "people")) && told.contains(&(theirs[1], "traffic")), "{told:?}");
    assert!(told.contains(&(theirs[2], "traffic")), "the driver goes with the car, or traffic lets go of it: {told:?}");
    assert_eq!(of::<Owner>(net.app(0), unseen).0, "core", "what nobody sees is left to the game");
    assert_eq!(of::<Owner>(net.app(0), me).0, "core");
}

#[test]
fn whoever_leaves_hands_over_the_people_and_the_traffic_too() {
    let (mut net, [walker, driven, ..]) = a_street();
    let ids = [walker, driven].map(|e| net.id(0, e));
    let theirs = ids.map(|id| net.puppet(1, id));
    net.app(0).world_mut().write_message(Leave);
    net.run(4);
    for e in theirs {
        assert_eq!(of::<Owner>(net.app(1), e).0, "core");
    }
}

#[test]
fn what_drifts_out_of_its_keepers_care_goes_to_the_one_it_is_near() {
    let mut net = Net::new(&[x(0.0), x(20.0)]);
    let walker = person(net.app(0), x(80.0));
    net.run(4);
    let id = net.id(0, walker);
    let theirs = net.puppet(1, id);
    // The friend goes away past the walker: still near enough to the keeper, nothing changes.
    let friend = net.0[1].me;
    put(net.app(1), friend, x(230.0));
    net.run(4);
    assert_eq!(of::<Owner>(net.app(0), walker).0, "people");
    // Far from the keeper and near the friend: it is the friend's now, and stays so when the keeper comes back a little.
    put(net.app(0), walker, x(200.0));
    net.run(4);
    assert_eq!((of::<Owner>(net.app(0), walker).0, of::<Owner>(net.app(1), theirs).0), (NET, "core"));
    let me = net.0[0].me;
    put(net.app(0), me, x(30.0));
    net.run(4);
    assert_eq!(of::<Owner>(net.app(0), walker).0, NET);
}

#[test]
fn players_who_are_together_leave_the_street_to_one_master() {
    // The guest has a walker and a car in the traffic of its own, right beside the host.
    let mut net = Net::new(&[x(0.0), x(20.0)]);
    let walker = person(net.app(1), x(30.0));
    let driven = car(net.app(1), x(35.0));
    let driver = person(net.app(1), x(35.0));
    sit(net.app(1), driver, driven, 0);
    net.app(1).world_mut().get_mut::<Vehicle>(driven).unwrap().keeper = Keeper::Civilian;
    net.app(1).world_mut().entity_mut(driven).insert((Motion::Guided, Owner("traffic")));
    net.run(4);
    // Apart, as the list of friends has it here, each keeps what it made.
    assert_eq!((of::<Owner>(net.app(1), walker).0, of::<Owner>(net.app(1), driven).0), ("people", "traffic"));
    let ids = [walker, driven, driver].map(|e| net.id(1, e));
    let theirs = ids.map(|id| net.puppet(0, id));
    net.1 = true;
    net.run(6);
    for (mine, theirs) in [walker, driven, driver].into_iter().zip(theirs) {
        assert_eq!((of::<Owner>(net.app(1), mine).0, of::<Owner>(net.app(0), theirs).0), (NET, "core"));
    }
    // And the host does not give it back, however near the guest is to it.
    net.run(20);
    assert_eq!(of::<Owner>(net.app(1), walker).0, NET);
}

#[test]
fn a_car_in_a_junction_changes_hands_when_it_is_through() {
    let mut net = Net::new(&[x(0.0), x(20.0)]);
    let driven = car(net.app(1), x(35.0));
    let driver = person(net.app(1), x(35.0));
    sit(net.app(1), driver, driven, 0);
    net.app(1).world_mut().get_mut::<Vehicle>(driven).unwrap().keeper = Keeper::Civilian;
    net.app(1).world_mut().entity_mut(driven).insert((Motion::Guided, Owner("traffic"), oc_contract::Crossing));
    net.run(4);
    net.1 = true;
    net.run(8);
    assert_eq!(of::<Owner>(net.app(1), driven).0, "traffic");
    net.app(1).world_mut().entity_mut(driven).remove::<oc_contract::Crossing>();
    net.run(6);
    assert_eq!(of::<Owner>(net.app(1), driven).0, NET);
}

#[test]
fn far_things_are_told_less_often_and_players_closely() {
    let others = [(1, x(0.0))];
    let every = |d: f32, player| interval(&others, x(d), 0b10, player);
    assert_eq!([every(20.0, false), every(50.0, false), every(90.0, false), every(140.0, false)], [0.05, 0.1, 0.15, 0.2]);
    assert_eq!([every(50.0, true), every(140.0, true)], [0.05, 0.1]);
    assert!(every(220.0, false) < 0.4, "a longer gap is taken for standing still");
}

#[test]
fn what_is_sudden_does_not_wait_for_its_turn() {
    let mut net = Net::new(&[x(0.0), x(170.0)]);
    let walker = person(net.app(0), x(0.0));
    net.run(30);
    let mut step = |at: f32, velocity: f32, act: Act| {
        {
            let mut e = net.app(0).world_mut().entity_mut(walker);
            e.insert(act);
            let mut body = e.get_mut::<Body>().unwrap();
            (body.at.x, body.velocity.x) = (at, velocity);
        }
        net.run(4);
        part::<Place>(net.app(0), walker).at.x
    };
    assert_eq!(step(0.1, 3.0, Act::Move), 0.1);
    assert_eq!(step(0.2, 3.0, Act::Move), 0.1, "it waits for its turn");
    assert_eq!(step(0.3, -3.0, Act::Move), 0.3, "turned round");
    assert_eq!(step(0.4, -3.0, Act::Aim(0.0)), 0.4, "and did something");
}

#[test]
fn a_police_car_that_is_handed_over_goes_to_the_police_with_its_officers() {
    let mut net = Net::new(&[x(0.0), x(50.0)]);
    let patrol = car(net.app(1), x(60.0));
    net.app(1).world_mut().get_mut::<Vehicle>(patrol).unwrap().keeper = Keeper::Police;
    let officers = [0, 1].map(|seat| {
        let officer = person(net.app(1), x(60.0));
        net.app(1).world_mut().get_mut::<Person>(officer).unwrap().role = Role::Officer;
        sit(net.app(1), officer, patrol, seat);
        officer
    });
    net.run(3);
    let (id, crew) = (net.id(1, patrol), officers.map(|o| net.id(1, o)));
    // As the game's own puppets are made: with the keeper of the car, the officers' role and their seats.
    let theirs = net.puppet(0, id);
    let crew = crew.map(|c| net.puppet(0, c));
    net.app(0).world_mut().get_mut::<Vehicle>(theirs).unwrap().keeper = Keeper::Police;
    for (seat, &officer) in crew.iter().enumerate() {
        net.app(0).world_mut().get_mut::<Person>(officer).unwrap().role = Role::Officer;
        sit(net.app(0), officer, theirs, seat as u8);
    }
    net.app(1).world_mut().write_message(Leave);
    net.run(4);
    let crew = crew.to_vec();
    let mut taken = MessageCursor::<oc_contract::TakeOver>::default();
    let mut all = Vec::new();
    for _ in 0..60 {
        net.tick();
        let messages = net.app(0).world().resource::<Messages<oc_contract::TakeOver>>();
        all.extend(taken.read(messages).cloned());
    }
    assert_eq!(all, [oc_contract::TakeOver { car: theirs, crew }]);
}

/// The host keeps a car of the services, if any, and its crew at the places given; the guest gets it all when the host leaves, and
/// a minute goes by on the guest's machine with a stand-in for core that walks and seats people. What the guest's game was told.
struct Orphaned {
    net: Net,
    car: Option<Entity>,
    crew: Vec<Entity>,
    told: Vec<(Entity, &'static str)>,
    taken: Vec<oc_contract::TakeOver>,
}

fn orphaned(role: Role, car_of: Option<(&str, Keeper)>, places: &[(Vec3, Option<u8>)], limp: Option<Vec3>) -> Orphaned {
    let mut net = Net::new(&[x(0.0), x(50.0)]);
    let parked = car_of.map(|(model, keeper)| {
        let parked = car(net.app(1), x(60.0));
        let mut world = net.app(1).world_mut().entity_mut(parked);
        let mut vehicle = world.get_mut::<Vehicle>().unwrap();
        (vehicle.model, vehicle.keeper) = (model.into(), keeper);
        (parked, model.to_string(), keeper)
    });
    let mut crew: Vec<Entity> = places
        .iter()
        .map(|&(at, seat)| {
            let one = person(net.app(1), at);
            net.app(1).world_mut().get_mut::<Person>(one).unwrap().role = role;
            if let Some(seat) = seat {
                sit(net.app(1), one, parked.as_ref().unwrap().0, seat);
            }
            one
        })
        .collect();
    let patient = limp.map(|at| {
        let patient = person(net.app(1), at);
        net.app(1).world_mut().entity_mut(patient).insert(Act::Limp);
        patient
    });
    crew.extend(patient);
    net.run(3);
    let car_id = parked.as_ref().map(|p| net.id(1, p.0));
    let ids: Vec<NetId> = crew.iter().map(|&c| net.id(1, c)).collect();
    // As the game's own puppets are made: keeper, model, roles, acts and seats.
    let theirs = car_id.map(|id| net.puppet(0, id));
    if let (Some(car), Some((_, model, keeper))) = (theirs, &parked) {
        let mut vehicle = net.app(0).world_mut().get_mut::<Vehicle>(car).unwrap();
        (vehicle.model, vehicle.keeper) = (model.clone(), *keeper);
    }
    let crew: Vec<Entity> = ids.iter().map(|&id| net.puppet(0, id)).collect();
    for (&one, &(_, seat)) in crew.iter().zip(places) {
        net.app(0).world_mut().get_mut::<Person>(one).unwrap().role = role;
        if let Some(seat) = seat {
            sit(net.app(0), one, theirs.unwrap(), seat);
        }
    }
    if limp.is_some() {
        net.app(0).world_mut().entity_mut(*crew.last().unwrap()).insert(Act::Limp);
    }
    net.app(1).world_mut().write_message(Leave);
    let (mut told, mut taken) = (Vec::new(), Vec::new());
    let mut releases = MessageCursor::<oc_contract::Release>::default();
    let mut takes = MessageCursor::<oc_contract::TakeOver>::default();
    let mut gets = MessageCursor::<oc_contract::GetIn>::default();
    for _ in 0..3600 {
        net.tick();
        let world = net.app(0).world_mut();
        told.extend(releases.read(world.resource::<Messages<oc_contract::Release>>()).map(|r| (r.entity, r.to)));
        taken.extend(takes.read(world.resource::<Messages<oc_contract::TakeOver>>()).cloned());
        let asked: Vec<oc_contract::GetIn> = gets.read(world.resource::<Messages<oc_contract::GetIn>>()).copied().collect();
        for g in asked {
            sit(net.app(0), g.who, g.car, g.seat);
        }
        let mut walking = net.app(0).world_mut().query_filtered::<(&mut Body, &oc_contract::Walk), Without<Seated>>();
        for (mut body, walk) in walking.iter_mut(net.app(0).world_mut()) {
            body.at += Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed * FRAME.as_secs_f32();
        }
    }
    Orphaned { net, car: theirs, crew, told, taken }
}

impl Orphaned {
    fn told(&self, entity: Entity) -> Option<&'static str> {
        self.told.iter().rev().find(|t| t.0 == entity).map(|t| t.1)
    }
    fn seated(&mut self, one: Entity) -> bool {
        self.net.app(0).world().get::<Seated>(one).is_some()
    }
}

#[test]
fn officers_on_foot_go_back_to_their_car_and_leave() {
    let places = [(x(60.0), Some(0)), (x(75.0), None)];
    let mut left = orphaned(Role::Officer, Some(("police_saloon", Keeper::Police)), &places, None);
    let (car, crew) = (left.car.unwrap(), left.crew.clone());
    assert!(crew.iter().all(|&c| left.seated(c)));
    assert_eq!(left.taken, [oc_contract::TakeOver { car, crew }]);
}

#[test]
fn medics_drive_home_and_the_one_they_were_seeing_to_gets_up() {
    let places = [(x(75.0), None), (x(70.0), None)];
    let mut left = orphaned(Role::Medic, Some(("ambulance_van", Keeper::Civilian)), &places, Some(x(74.0)));
    let (car, crew) = (left.car.unwrap(), left.crew.clone());
    assert!(left.seated(crew[0]) && left.seated(crew[1]));
    assert_eq!([left.told(car), left.told(crew[0]), left.told(crew[1])], [Some("traffic"); 3]);
    assert_eq!(left.told(crew[2]), Some("people"));
    assert_eq!(of::<Act>(left.net.app(0), crew[2]), Act::Move);
}

#[test]
fn with_no_way_to_a_car_of_their_own_they_walk_off_among_the_rest() {
    // No engine at all, and one too far off to be looked for.
    for car_of in [None, Some(("fire_engine", Keeper::Civilian))] {
        let mut left = orphaned(Role::Firefighter, car_of, &[(x(160.0), None), (x(165.0), None)], None);
        assert_eq!([left.told(left.crew[0]), left.told(left.crew[1])], [Some("people"); 2]);
        assert!(left.crew.clone().into_iter().all(|one| left.net.app(0).world().get::<oc_contract::Strays>(one).is_some()));
    }
}

#[test]
fn a_stretcher_and_a_hose_go_to_the_new_keeper_with_their_people() {
    let mut net = Net::new(&[x(0.0), x(50.0)]);
    let ambulance = car(net.app(1), x(60.0));
    net.app(1).world_mut().get_mut::<Vehicle>(ambulance).unwrap().model = "ambulance_van".into();
    let medic = person(net.app(1), x(70.0));
    net.app(1).world_mut().get_mut::<Person>(medic).unwrap().role = Role::Medic;
    let mut thing = |kind, at: Vec3| {
        let body = Body { at, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::splat(0.5) };
        net.app(1).world_mut().spawn((body, Thing { at, yaw: 0.0, kind, tie: None })).id()
    };
    let stretcher = thing(ThingKind::Stretcher { covered: false }, x(71.0));
    let water = thing(ThingKind::Bar { of: 1, thick: 0.1, span: Vec3::X }, x(72.0));
    net.run(3);
    let (car_id, medic_id, on, wet) = (net.id(1, ambulance), net.id(1, medic), net.id(1, stretcher), net.id(1, water));
    let (theirs_car, theirs_medic) = (net.puppet(0, car_id), net.puppet(0, medic_id));
    let (theirs_on, theirs_wet) = (net.puppet(0, on), net.puppet(0, wet));
    net.app(0).world_mut().get_mut::<Vehicle>(theirs_car).unwrap().model = "ambulance_van".into();
    net.app(0).world_mut().get_mut::<Person>(theirs_medic).unwrap().role = Role::Medic;
    for (puppet, kind) in
        [(theirs_on, ThingKind::Stretcher { covered: false }), (theirs_wet, ThingKind::Bar { of: 1, thick: 0.1, span: Vec3::X })]
    {
        let at = of::<Body>(net.app(0), puppet).at;
        net.app(0).world_mut().entity_mut(puppet).insert((Owner(NET), Thing { at, yaw: 0.0, kind, tie: None }));
    }
    net.app(1).world_mut().write_message(Leave);
    net.run(60);
    assert!(net.app(0).world().get_entity(theirs_wet).is_err(), "nobody is left at the tap");
    assert_eq!(of::<Owner>(net.app(0), theirs_on).0, "core", "the stretcher is this game's now");
    // The medic walks back to the ambulance, pushing it ahead.
    net.app(0).world_mut().get_mut::<Body>(theirs_medic).unwrap().at = x(65.0);
    net.run(3);
    assert!(net.app(0).world().get::<Motion>(theirs_on).is_none());
    let (medic_at, pushed) = (of::<Body>(net.app(0), theirs_medic).at, of::<Body>(net.app(0), theirs_on).at);
    assert!((pushed.distance(medic_at) - 1.45).abs() < 0.1, "{pushed} {medic_at}");
    sit(net.app(0), theirs_medic, theirs_car, 0);
    net.run(3);
    assert!(net.app(0).world().get_entity(theirs_on).is_err(), "it went in with the medic");
}

#[test]
fn what_lies_about_goes_to_who_asks_first_and_the_second_gets_nothing() {
    let mut net = Net::new(&[x(0.0), x(5.0), x(10.0)]);
    let lies = |net: &mut Net, at: Vec3| {
        let thing = Thing { at, yaw: 0.0, kind: ThingKind::Loose("pistol".into()), tie: None };
        net.app(0).world_mut().spawn(thing).id()
    };
    let (gun, bag) = (lies(&mut net, x(2.0)), lies(&mut net, x(3.0)));
    net.app(0).world_mut().entity_mut(bag).insert(oc_contract::Cast);
    net.run(3);
    let (gun_id, bag_id) = (net.id(0, gun), net.id(0, bag));
    let theirs = net.puppet(1, gun_id);
    let body = of::<Body>(net.app(1), theirs);
    let copy = Thing { at: body.at, yaw: 0.0, kind: ThingKind::Loose("pistol".into()), tie: None };
    net.app(1).world_mut().entity_mut(theirs).insert((Owner(NET), copy));
    net.say(1, 0, Word::Want { what: gun_id });
    net.say(2, 0, Word::Want { what: gun_id });
    net.say(1, 0, Word::Want { what: bag_id });
    net.run(3);
    assert_eq!(net.refused(2), ["It is not here to be had."]);
    assert!(net.refused(1).contains(&"That cannot change hands.".to_string()), "the errand's bag stays its own player's");
    net.run(2);
    assert_eq!(of::<Owner>(net.app(0), gun).0, NET);
    assert_eq!(of::<Owner>(net.app(1), theirs).0, "core", "the first has it");
    assert_eq!(part::<Kept>(net.app(1), theirs), Kept(1));
}
