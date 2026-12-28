//! Things that are lost, found, given and wagered.

use super::{beaten, brawl};
use crate::{
    left,
    memory::Feeling,
    show::{Beat, Does, HERO, Order, Pose, Scene, Show, Sign, Who, Wrong},
};

pub fn parcel(w: &mut Show, s: &Scene) {
    let (t, me) = (w.t(s), s.person(0).at);
    let Some(lies) = w.goal else { return w.finish("no parcel") };
    if matches!(w.beat, Beat::Open | Beat::Ask) {
        w.stand(0, s.hero.at, Pose::Phone);
        if w.beat == Beat::Open {
            w.point(me, Sign::Someone);
            if s.off(0) < 20.0 {
                w.chat(
                    s,
                    &[
                        (0, "Forty parcels on the bike, thirty-nine at the end."),
                        (HERO, "Where did you count last?"),
                        (0, "Round the corner. A brown box. I cannot leave the others!"),
                    ],
                );
                w.to(s, Beat::Ask);
            }
        } else {
            w.point(lies, Sign::Goal);
            if t > 180.0 {
                w.finish("nobody looked");
            }
        }
        if s.hero.on_foot() && s.hero.at.distance(lies) < 2.0 {
            w.met = true;
            let takes = w.tap(s, "PICK UP THE PARCEL");
            let opens = w.hold(s, "OPEN IT");
            if takes || opens {
                w.sound("rustle", lies);
                w.loose(Vec::new());
                w.to(s, Beat::Carry);
            }
            if opens {
                unpack(w, s);
            }
        }
        return;
    }
    w.stand(0, s.hero.at, Pose::Talk);
    w.point(me, Sign::Goal);
    let near = s.close(0, 3.4);
    w.aside = !near;
    if near && w.tap(s, "HAND OVER THE PARCEL") {
        w.say(s, 0, "Forty! You are the fortieth wonder of this street! Here.");
        w.pay(40, "Finder's reward");
        w.finish_with("brought it back", 0, Feeling::Thanks, 0.6);
    } else if s.off(0) > 9.0 && w.hold(s, "OPEN THE PARCEL") || t > 200.0 {
        unpack(w, s);
    }
}
fn unpack(w: &mut Show, s: &Scene) {
    let (worth, what) = match w.dice.below(3) {
        0 => (80, "A clock that runs backwards. Somebody gives you $80 for it."),
        1 => (5, "Socks. Forty pairs. You keep $5 worth."),
        _ => (45, "A jar of old coins, $45 in all."),
    };
    w.notice(what);
    w.sound("coins", s.hero.at);
    w.pay(worth, "Somebody else's parcel");
    w.finish_with("opened it", 0, Feeling::Grudge, 0.4);
}

const INSIDE: i64 = 45;

pub fn wallet(w: &mut Show, s: &Scene) {
    let (t, me) = (w.t(s), s.person(0).at);
    let Some(lies) = w.goal else { return w.finish("no wallet") };
    if w.beat == Beat::Open {
        w.stand(0, me + w.spot.way, Pose::Plain);
        let off = s.hero.at.distance(lies);
        if off < 32.0 {
            w.point(lies, Sign::Someone);
        }
        if s.hero.on_foot() && off < 1.9 && w.tap(s, "PICK UP THE WALLET") {
            w.met = true;
            w.sound("rustle", lies);
            w.loose(Vec::new());
            let name = w.name(0);
            w.notice(format!("${INSIDE} and a card: {name}. Somebody up the street is turning out their pockets."));
            w.to(s, Beat::Carry);
        }
        return;
    }
    w.stand(0, s.hero.at, Pose::Phone);
    w.point(me, Sign::Goal);
    let near = s.close(0, 3.2);
    w.aside = !near;
    if near && w.tap(s, "GIVE THE WALLET BACK") {
        w.say(s, 0, "With the money in it? Are you ill? Here, take thirty. Get well.");
        w.pay(30, "Finder's reward");
        w.finish_with("gave it back", 0, Feeling::Thanks, 0.6);
    } else if w.hold(s, format!("KEEP THE ${INSIDE}")) || t > 200.0 {
        if s.off(0) < 14.0 {
            w.say(s, 0, "Is that... that is MINE! I know that wallet!");
            w.crime(Wrong::Robbery, Who::Hero, Some(0));
        }
        w.pay(INSIDE, "Somebody else's wallet");
        w.finish_with("kept it", 0, Feeling::Grudge, if s.off(0) < 14.0 { 0.8 } else { 0.25 });
    }
}

/// What the owner of a bag gives for it.
pub const FOUND: i64 = 40;

/// It lies on the player's back seat, and its owner has got out.
pub fn bag(w: &mut Show, s: &Scene) {
    let (t, me, name) = (w.t(s), s.person(0).at, w.name(0));
    if w.beat == Beat::Open {
        w.stand(0, me + w.spot.road, Pose::Plain);
        if !w.flag && t > 1.5 {
            w.flag = true;
            w.notice(format!("Something slides about on the back seat: a bag. The tag says {name}."));
        }
        w.aside = true;
        if t > 2.0 && w.tap(s, format!("RING {}", name.to_uppercase())) {
            w.sound("phone", s.hero.at);
            w.notice(format!("{name}: \"My bag! Do not look in it! I have not moved from the spot!\""));
            w.to(s, Beat::Carry);
        } else if t > 2.0 && w.hold(s, "KEEP THE BAG") {
            let inside = w.dice.between(60.0, 180.0) as i64;
            w.pay(inside, "A forgotten bag");
            w.notice(format!("${inside}, a sandwich and a photograph of somebody's dog."));
            w.finish_with("kept the bag", 0, Feeling::Grudge, 0.8);
        } else if t > 120.0 {
            w.finish_with("left it lying", 0, Feeling::Grudge, 0.25);
        }
        return;
    }
    let pose = if s.off(0) < 25.0 { Pose::Talk } else { Pose::Phone };
    w.stand(0, s.hero.at, pose);
    w.point(me, Sign::Goal);
    // Through the window will do.
    let near = s.off(0) < if s.hero.on_foot() { 3.2 } else { 6.5 } && s.hero.speed < 2.0;
    w.aside = !near;
    if near && w.tap(s, "HAND OVER THE BAG") {
        w.say(s, 0, "And the sandwich is still in it! Here. No, take it. You are a saint with a meter.");
        w.pay(FOUND, "Finder's reward");
        w.finish_with("brought the bag", 0, Feeling::Thanks, 0.8);
    } else if t > 400.0 {
        w.finish_with("kept the bag", 0, Feeling::Grudge, 0.8);
    }
}

const COIN: i64 = 5;

pub fn busker(w: &mut Show, s: &Scene) {
    let me = s.person(0).at;
    w.stand(0, me + w.spot.road, Pose::Guitar);
    if s.off(0) < 45.0 {
        w.point(me, Sign::Someone);
    }
    if w.beat == Beat::Open {
        if s.off(0) < 11.0 {
            w.say(s, 0, "This one is about a bridge. It is long, and it goes over water.");
            w.to(s, Beat::Ask);
        }
        return;
    }
    let near = s.close(0, 3.6);
    if near && s.hero.cash >= COIN && w.tap(s, format!("GIVE ${COIN}")) {
        w.pay(-COIN, "For a song");
        w.sound("coins", me);
        w.sound("clapping", me);
        w.say(s, 0, "Bless you! Stay a while. On this street something always happens.");
        w.finish_with("gave a coin", 0, Feeling::Thanks, 0.35);
        if let Some(end) = &mut w.end {
            end.tip = true;
        }
    } else if near && w.hold(s, "TAKE THE HAT") {
        w.loose(Vec::new());
        w.sound("coins", me);
        w.crime(Wrong::Robbery, Who::Hero, Some(0));
        let found = w.dice.dollars(18, 35);
        w.pay(found, "Somebody's whole day");
        w.say(s, 0, "I will write a song about you! A bad one!");
        w.does[0] = Does::Leave;
        w.finish_with("took the hat", 0, Feeling::Grudge, 0.7);
    } else if s.off(0) > 65.0 {
        w.finish("walked on");
    }
}

/// How long two cups take to change places, and how often they do.
const SWAP: f32 = 0.55;
const SWAPS: u32 = 7;
/// The pea starts here every time. What the con man does later is another matter.
const PEA: usize = 1;
const MOST: i64 = 5;

/// What a round costs.
pub fn bet(round: i64) -> i64 {
    match round {
        0 => 20,
        1 | 2 => 40,
        _ => 60,
    }
}

/// Which cup the player stands before: 0 left, 1 middle, 2 right.
fn before(w: &Show, s: &Scene, table: glam::Vec2) -> usize {
    let side = (s.hero.at - table).dot(left(-w.spot.road));
    if side > 0.32 {
        0
    } else if side < -0.32 {
        2
    } else {
        1
    }
}

pub fn cups(w: &mut Show, s: &Scene) {
    let (t, me) = (w.t(s), s.person(0).at);
    let Some(table) = w.goal else { return w.finish("no table") };
    let near = s.hero.on_foot() && s.hero.at.distance(table) < 2.6;
    if w.beat != Beat::Fight {
        w.stand(0, table, Pose::Talk);
        w.stand(1, table, Pose::Plain);
        w.point(table, Sign::Someone);
        if beaten(s, 0) || beaten(s, 1) {
            w.hush();
            w.say(s, 0, "Now that is cheating!");
            return w.to(s, Beat::Fight);
        }
        // There is something in that sleeve, and it is round.
        if w.sum > 0 && near && w.hold(s, "LOOK IN THE SLEEVE") {
            w.say(s, HERO, "Look. A pea. It must have grown there.");
            w.sound("coins", table);
            w.pay(60, "Out of a con man's sleeve");
            if w.dice.chance(0.5) {
                w.say(s, 0, "Hold that one! That one is bad for business!");
                w.to(s, Beat::Fight);
            } else {
                w.say(s, 0, "How did that get in there? Look, the police! Run!");
                w.does[0] = Does::Flee { speed: 4.0 };
                w.does[1] = Does::Flee { speed: 4.0 };
                w.finish_with("found the pea", 0, Feeling::Grudge, 0.6);
            }
            return;
        }
        if w.beat != Beat::Open && s.off(0) > 28.0 {
            w.say(s, 0, "Come back when you are richer!");
            return w.finish("walked away");
        }
    }
    match w.beat {
        Beat::Open => {
            if s.off(0) < 18.0 {
                w.chat(
                    s,
                    &[
                        (0, "Three cups, one pea! My grandmother can do it, and she is blind!"),
                        (1, "I won forty dollars! I do not know this person at all!"),
                    ],
                );
                w.to(s, Beat::Ask);
            } else if t > 160.0 {
                w.finish("nobody played");
            }
        }
        Beat::Ask => {
            let stake = bet(w.sum);
            if near && s.hero.cash >= stake && w.tap(s, format!("BET ${stake}")) {
                w.hush();
                w.pay(-stake, "A bet on a pea");
                w.sound("coins", table);
                w.say(s, 0, "Watch the pea, not my hands!");
                w.count = 0;
                w.to(s, Beat::Work);
            } else if t > 120.0 {
                w.finish("nobody played");
            }
        }
        Beat::Work => {
            if t >= w.count as f32 * SWAP {
                if w.count > 0 {
                    w.places.swap(w.pair.0, w.pair.1);
                }
                if w.count == SWAPS {
                    let places = w.places.map(|p| p as f32);
                    w.loose(w.cup_bricks(places, None));
                    w.say(s, 0, "And stop. Where is it? Stand before the one you want.");
                    return w.to(s, Beat::Wait);
                }
                w.pair = [(0, 1), (1, 2), (0, 2)][w.dice.below(3)];
                w.count += 1;
                w.sound("whoosh", table);
            }
            // Drawn anew eight times a second: that is quick enough for hands like these.
            w.clock += s.dt;
            if w.clock > 0.125 {
                w.clock = 0.0;
                let done = (t / SWAP - (w.count - 1) as f32).clamp(0.0, 1.0);
                let mut places = w.places.map(|p| p as f32);
                let (a, b) = (places[w.pair.0], places[w.pair.1]);
                places[w.pair.0] = a + (b - a) * done;
                places[w.pair.1] = b + (a - b) * done;
                w.loose(w.cup_bricks(places, None));
            }
        }
        Beat::Wait => {
            let place = before(w, s, table);
            let which = ["LEFT", "MIDDLE", "RIGHT"][place];
            if near && w.tap(s, format!("THE {which} CUP")) {
                turn_over(w, s, place);
            } else if t > 40.0 {
                w.say(s, 0, "Too slow! The pea went home. The money stays.");
                w.finish("never chose");
            }
        }
        _ => {
            w.point(me, Sign::Foe);
            if brawl(w, s, &[0, 1], 0.32) {
                w.notice("The cash box is still under the table. $80.");
                w.pay(80, "A con man's cash box");
                w.finish("broke the bank");
            } else if s.off(0) > 45.0 || t > 70.0 {
                w.finish("the player ran");
            }
        }
    }
}

fn turn_over(w: &mut Show, s: &Scene, place: usize) {
    let stake = bet(w.sum);
    // He lets everybody win once. After that the pea is wherever the guest did not look.
    let honest = w.sum == 0 || w.sum == 1 && w.dice.chance(0.5);
    let right = w.places[PEA] == place;
    if right && !honest {
        let other = [0, 2][w.dice.below(2)];
        w.places.swap(PEA, other);
    }
    let table = w.goal.unwrap_or(w.spot.at);
    let places = w.places.map(|p| p as f32);
    w.out.push(Order::Loose(w.cup_bricks(places, Some(PEA))));
    if right && honest {
        w.pay(stake * 2, "Found the pea");
        w.sound("won", table);
        w.say(s, 0, "An eagle's eye! Double it, eagle?");
    } else {
        w.sound("lost", table);
        w.say(s, 0, if right { "Ah! So close! It was next door!" } else { "Not there! The pea sends its regards!" });
    }
    w.sum += 1;
    if w.sum >= MOST {
        w.say(s, 0, "Enough for today. My grandmother is waiting.");
        w.finish("played to the end");
    } else {
        w.to(s, Beat::Ask);
    }
}
