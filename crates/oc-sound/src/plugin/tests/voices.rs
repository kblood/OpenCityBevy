//! Who is heard speaking, and when. Muted like everything here: the names of the sounds are the words.

use super::*;
use crate::plugin::voices::Talk;
use crate::voices::Rank;
use crate::wants::Speaks;

fn uniform(game: &mut Game, at: Vec3, owner: &'static str) -> Entity {
    let looks = Speaks { woman: false, old: false, build: 0.4, size: 1.0 };
    game.0.world_mut().spawn((Body { at, ..default() }, Person { role: Role::Officer, seed: 3 }, Act::Move, Owner(owner), looks)).id()
}
fn say(game: &mut Game, who: &str, text: &str, kind: Spoken) {
    game.tell(Say { who: who.into(), text: text.into(), seconds: 2.0, kind });
}
fn speaking(game: &Game) -> Vec<(Entity, &'static str, Cue)> {
    let speeches = &game.0.world().resource::<Talk>().floor.speeches;
    speeches.iter().map(|s| (Entity::from_bits(s.wish.who), s.text(), s.wish.cue)).collect()
}
fn hurt(game: &mut Game, who: Entity) {
    game.tell(Hurt { who, by: None, amount: 10.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
}

#[test]
fn an_order_on_the_screen_comes_from_the_nearest_officer() {
    let mut game = Game::new();
    game.player();
    let (_, soldier) = (uniform(&mut game, Vec3::Z * 30.0, "police"), uniform(&mut game, Vec3::Z * -5.0, "army"));
    let near = uniform(&mut game, Vec3::Z * -12.0, "police");
    say(&mut game, "Officer", "Drop the weapon!", Spoken::Warning);
    assert!(game.hear(2).contains("Drop the weapon!"));
    assert_eq!(speaking(&game), [(near, "Drop the weapon!", Cue::Drop)]);
    // They walk on, and their voice with them.
    game.0.world_mut().get_mut::<Body>(near).unwrap().at = Vec3::X * 6.0;
    game.hear(1);
    let at = game.0.world().resource::<Talk>().floor.speeches[0].wish.at;
    assert!(at.distance(Vec3::X * 6.0) < 2.0 && at.y > 1.4, "{at}");
    // A soldier is not the police.
    say(&mut game, "Soldier", "Halt!", Spoken::Warning);
    game.hear(2);
    let (who, text, _) = *speaking(&game).last().unwrap();
    assert!(who == soldier && !text.contains("Police"), "{text}");
    // It is over by itself, and the radio of the police stays a beep.
    game.hear(200);
    say(&mut game, "Dispatch", "Drop the weapon! He said it twice.", Spoken::Street);
    game.hear(2);
    assert!(speaking(&game).is_empty(), "{:?}", speaking(&game));
}

#[test]
fn pain_comes_from_whoever_is_hurt_and_the_dead_say_no_more() {
    let mut game = Game::new();
    let me = game.player();
    let (one, other) = (game.person(Vec3::X * 4.0), game.person(Vec3::X * -4.0));
    say(&mut game, "Passer-by", "Hey! Watch it!", Spoken::Street);
    game.tell(Utter { who: other, what: Cue::Bumped });
    game.hear(2);
    // Whoever is named speaks, and the caption beside it is not spoken again by somebody else.
    assert_eq!(speaking(&game).iter().map(|s| (s.0, s.2)).collect::<Vec<_>>(), [(other, Cue::Bumped)]);
    hurt(&mut game, one);
    hurt(&mut game, me);
    game.hear(2);
    let cues: HashSet<_> = speaking(&game).iter().map(|s| (s.0, s.2)).collect();
    assert_eq!(cues, HashSet::from([(other, Cue::Bumped), (one, Cue::Pain), (me, Cue::Pain)]));
    game.0.world_mut().entity_mut(other).insert(Dead { since: 0.0, by: None });
    game.hear(1);
    assert!(speaking(&game).iter().all(|s| s.0 != other));
    game.hear(200);
    game.0.world_mut().resource_mut::<Clock>().seconds = 60.0;
    game.tell(Utter { who: other, what: Cue::Help });
    hurt(&mut game, other);
    game.hear(2);
    assert!(speaking(&game).is_empty(), "{:?}", speaking(&game));
}

#[test]
fn whoever_is_named_has_the_caption_beside_it_and_all_its_weight() {
    let ranks = |game: &Game| {
        let speeches = &game.0.world().resource::<Talk>().floor.speeches;
        speeches.iter().map(|s| (Entity::from_bits(s.wish.who), s.wish.cue, s.wish.rank)).collect::<Vec<_>>()
    };
    let mut game = Game::new();
    game.player();
    let (_, far) = (uniform(&mut game, Vec3::Z * 5.0, "police"), uniform(&mut game, Vec3::Z * 15.0, "police"));
    // To a crook: it does not drown what is meant for the player.
    say(&mut game, "Officer", "[To a crook] Get on the ground!", Spoken::Street);
    game.tell(Utter { who: far, what: Cue::Ground });
    game.hear(2);
    assert_eq!(ranks(&game), [(far, Cue::Ground, Rank::Shout)]);
    game.hear(300);
    say(&mut game, "Officer", "Stop running! Stunner!", Spoken::Force);
    game.tell(Utter { who: far, what: Cue::Stop });
    game.hear(2);
    assert_eq!(ranks(&game), [(far, Cue::Stop, Rank::Force)]);
    game.hear(300);
    // A patrol car has a voice, and nobody guesses at one when it says nothing.
    let car = game.car("police_saloon", Vec3::X * 12.0);
    say(&mut game, "Patrol", "For the last time: stop the car!", Spoken::Warning);
    game.hear(2);
    assert!(ranks(&game).is_empty());
    say(&mut game, "Patrol", "You in the car in front: to the side, please!", Spoken::Warning);
    game.tell(Utter { who: car, what: Cue::Stop });
    game.hear(2);
    assert_eq!(ranks(&game), [(car, Cue::Stop, Rank::Order)]);
    assert!(game.0.world().resource::<Talk>().floor.speeches[0].wish.loudspeaker);
}

#[test]
fn a_friend_of_a_group_is_greeted_and_not_threatened() {
    let mut game = Game::new();
    game.player();
    let mut guard = |at: Vec3| {
        let who = game.person(at);
        game.0.world_mut().entity_mut(who).insert((Person { role: Role::Criminal, seed: 1 }, Owner("hideouts")));
        who
    };
    let (_, first) = (guard(Vec3::Z * 4.0), guard(Vec3::Z * 6.0));
    say(&mut game, "The Courtesy", "Our favourite customer!", Spoken::Street);
    game.tell(Utter { who: first, what: Cue::Hello });
    game.hear(2);
    assert_eq!(speaking(&game).iter().map(|s| (s.0, s.2)).collect::<Vec<_>>(), [(first, Cue::Hello)]);
}

#[test]
fn films_are_silent_and_on_the_phone_only_orders_are_heard() {
    let mut game = Game::new();
    game.player();
    let (walker, officer) = (game.person(Vec3::X * 4.0), uniform(&mut game, Vec3::Z * 10.0, "police"));
    let all = |game: &mut Game| {
        game.tell(Utter { who: walker, what: Cue::Help });
        game.tell(Utter { who: officer, what: Cue::Hands });
        game.hear(3);
        speaking(game).into_iter().map(|s| s.0).collect::<HashSet<_>>()
    };
    game.0.insert_resource(Filming { on: true, live: false });
    assert_eq!(all(&mut game), HashSet::new());
    game.0.insert_resource(Filming::default());
    game.hear(3);
    assert!(speaking(&game).is_empty(), "{:?}", speaking(&game));
    game.0.world_mut().resource_mut::<Menu>().owner = "phone".into();
    assert_eq!(all(&mut game), HashSet::from([officer]));
    game.hear(300);
    game.0.world_mut().resource_mut::<Menu>().owner.clear();
    assert_eq!(all(&mut game), HashSet::from([officer, walker]));
}

#[test]
fn the_one_the_player_talks_with_answers() {
    let mut game = Game::new();
    game.player();
    let (partner, _) = (game.person(Vec3::Z * 1.5), game.person(Vec3::Z * 4.0));
    let note = |game: &mut Game, text: &str| {
        let mut menu = game.0.world_mut().resource_mut::<Menu>();
        (menu.owner, menu.note) = ("chat".into(), text.into());
        game.hear(2);
        speaking(game).into_iter().map(|s| (s.0, s.2)).collect::<Vec<_>>()
    };
    assert_eq!(note(&mut game, "Good day. Can I help you?"), [(partner, Cue::Yes)]);
    game.hear(200);
    assert_eq!(note(&mut game, "No idea. I only came here for the parking."), [(partner, Cue::NoIdea)]);
    // A story of their own has no recording.
    game.hear(200);
    assert!(note(&mut game, "My landlord raised the rent and painted the door.").is_empty());
    *game.0.world_mut().resource_mut::<Menu>() = Menu::default();
    say(&mut game, "Passer-by", "See you around!", Spoken::Street);
    game.hear(2);
    assert_eq!(speaking(&game).iter().map(|s| (s.0, s.2)).collect::<Vec<_>>(), [(partner, Cue::Goodbye)]);
}

#[test]
fn people_scream_at_shots_shout_at_cars_and_greet_who_comes_in_peace() {
    let mut game = Game::new();
    game.player();
    // Both look at each other.
    let friend = game.person(Vec3::Z * 3.0);
    game.0.world_mut().get_mut::<Body>(friend).unwrap().yaw = std::f32::consts::PI;
    let mut greetings = 0;
    for _ in 0..1200 {
        let before = speaking(&game).len();
        game.hear(1);
        greetings += (speaking(&game).len() > before && speaking(&game)[0].2 == Cue::Hello) as usize;
    }
    assert_eq!(greetings, 1, "in 24 seconds");
    // Shots: whoever cowers screams, whoever stands there does not.
    for i in 0..8 {
        let who = game.person(Vec3::new(i as f32 - 4.0, 0.0, 8.0));
        game.0.world_mut().entity_mut(who).insert(Act::Cower);
    }
    game.tell(Alarm { at: Vec3::Z * 12.0, kind: AlarmKind::Gunshot, by: None, reach: 90.0 });
    let mut screams = HashSet::new();
    for _ in 0..100 {
        game.hear(1);
        assert!(speaking(&game).len() <= crate::voices::MOST);
        screams.extend(speaking(&game).into_iter().filter(|s| matches!(s.2, Cue::Panic | Cue::Help)).map(|s| s.0));
    }
    assert!((1..8).contains(&screams.len()) && !screams.contains(&friend), "{screams:?}");
    // A car goes by an arm's length away.
    let mut game2 = Game::new();
    let me2 = game2.player();
    let (car, walker) = (game2.car("mote_hatch", Vec3::new(0.0, 0.0, -20.0)), game2.person(Vec3::X * 2.0));
    game2.enter(me2, car);
    game2.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 15.0;
    for i in 0..60 {
        game2.0.world_mut().get_mut::<Body>(car).unwrap().at.z = -20.0 + i as f32 * 0.6;
        game2.hear(1);
    }
    assert_eq!(speaking(&game2).iter().map(|s| (s.0, s.2)).collect::<Vec<_>>(), [(walker, Cue::NearMiss)]);
}

#[test]
fn a_helicopter_and_a_patrol_boat_have_loudspeakers() {
    let mut game = Game::new();
    game.player();
    let hum = Hum { sound: "rotor", volume: 1.0, pitch: 1.0 };
    let air = game.0.world_mut().spawn((Body { at: Vec3::new(0.0, 40.0, 90.0), ..default() }, hum)).id();
    say(&mut game, "Air unit", "This is the police! Stop the vehicle and get out!", Spoken::Warning);
    game.hear(2);
    assert_eq!(speaking(&game).iter().map(|s| s.0).collect::<Vec<_>>(), [air]);
    game.hear(200);
    let boat = game.car("harbour_patrol", Vec3::new(0.0, 0.0, 80.0));
    game.0.world_mut().get_mut::<Vehicle>(boat).unwrap().keeper = Keeper::Police;
    say(&mut game, "Patrol boat", "This is the police! Stop your engine, or we open fire!", Spoken::Warning);
    game.hear(2);
    let speeches = &game.0.world().resource::<Talk>().floor.speeches;
    assert!(speeches.len() == 1 && speeches[0].wish.who == boat.to_bits() && speeches[0].wish.rank == Rank::Order);
}

#[test]
fn the_slider_for_voices_turns_down_nothing_else() {
    let mut game = Game::new();
    game.player();
    uniform(&mut game, Vec3::Z * 5.0, "police");
    game.0.insert_resource(Volumes { voices: 0.0, ..default() });
    say(&mut game, "Officer", "Drop the weapon!", Spoken::Warning);
    game.tell(PlaySound { name: "scanner".into(), at: None, volume: 1.0, pitch: 1.0 });
    game.tell(PlaySound { name: "police_whistle".into(), at: Some(Vec3::Z * 5.0), volume: 1.0, pitch: 1.0 });
    let heard = game.hear(3);
    assert!(heard.contains("scanner") && heard.contains("police_whistle") && !heard.contains("Drop the weapon!"), "{heard:?}");
    game.0.insert_resource(Volumes { effects: 0.0, ..default() });
    assert!(game.hear(1).contains("Drop the weapon!"));
}

#[test]
fn a_car_thief_speaks_and_the_owner_at_the_window_is_only_read() {
    let mut game = Game::new();
    game.player();
    let (near, thief) = (game.person(Vec3::Z * 4.0), game.person(Vec3::Z * 9.0));
    let guard = game.person(Vec3::Z * 5.0);
    game.0.world_mut().entity_mut(guard).insert((Person { role: Role::Criminal, seed: 1 }, Owner("hideouts")));
    say(&mut game, "Car owner", "Hey! Come back with my car!", Spoken::Street);
    game.hear(2);
    assert!(speaking(&game).is_empty(), "{:?}", speaking(&game));
    say(&mut game, "Car thief", "Walk on. This is not your car.", Spoken::Street);
    game.tell(Utter { who: thief, what: Cue::Threat });
    game.hear(2);
    let heard: Vec<_> = speaking(&game).iter().map(|s| (s.0, s.2)).collect();
    assert_eq!(heard, [(thief, Cue::Threat)], "{near} and {guard} said nothing");
}
