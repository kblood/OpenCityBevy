//! Cars that will not start, cars that start for the wrong one, a race, and a boat.

use super::{Trip, beaten, boards, brawl, drive_off, drive_to, held_up, trip};
use crate::{
    forward,
    memory::Feeling,
    set::somewhere,
    show::{Beat, Does, Drives, HERO, Pose, Scene, Seat, Show, Sign, Who, Wrong},
    tale::Tale,
};
use glam::Vec2;

/// Metres that a dead car has to roll until it lives.
pub const ROLL: f32 = 13.0;

/// The player pushes the first car, whose driver sits in it. True once it lives.
pub(super) fn push(w: &mut Show, s: &Scene) -> bool {
    let car = s.car(0);
    let rear = car.at - forward(car.yaw) * 3.1;
    w.point(rear, Sign::Goal);
    if s.hero.on_foot() && s.hero.at.distance(rear) < 1.7 {
        w.hold(s, "PUSH");
        if s.hero.holding {
            w.drives[0] = Drives::Pushed;
            w.work += car.speed.max(0.0) * s.dt;
        }
    }
    let lives = w.work > ROLL;
    if lives {
        w.sound("starter", car.at);
    }
    lives
}

pub fn stranded(w: &mut Show, s: &Scene) {
    let (car, t) = (s.car(0), w.t(s));
    let me = s.person(0).at;
    if car.hero && w.beat != Beat::Ride {
        w.hush();
        w.say(s, 0, "It starts for YOU? That is MY car! Come back!");
        return w.finish_with("took the car", 0, Feeling::Grudge, 0.7);
    }
    w.drives[0] = Drives::Hazard;
    match w.beat {
        Beat::Open => {
            w.stand(0, car.at, Pose::Plain);
            w.point(me, Sign::Someone);
            if s.off(0) < 24.0 {
                w.chat(s, &[(0, "It coughed twice, and then it gave me a look."), (0, "A push would wake it. Or a lift. Or a priest.")]);
                w.to(s, Beat::Ask);
            }
        }
        Beat::Ask => {
            w.stand(0, s.hero.at, Pose::Talk);
            w.point(me, Sign::Someone);
            if s.close(0, 3.6) && w.tap(s, "PUSH THE CAR") {
                w.say(s, 0, "You push, I hope.");
                w.notice("Stand behind the car, hold the key and walk.");
                w.to(s, Beat::Work);
            } else if boards(w, s, 0, "OFFER A LIFT") {
                w.goal = somewhere(s.ways, me, (260.0, 560.0), &mut w.dice);
                w.say(s, 0, "Bless you. To my cousin, who understands cars.");
            } else if t > 160.0 {
                w.say(s, 0, "I see my cousin coming. Good evening.");
                w.set.people[0].home = None;
                w.finish("waited for a cousin");
            }
        }
        Beat::Work => {
            w.does[0] = Does::Sit { car: 0, seat: 0 };
            w.point(car.at - forward(car.yaw) * 3.1, Sign::Goal);
            if s.person(0).seat != Seat::Own(0, 0) {
                w.clock += s.dt;
                if w.clock > 14.0 {
                    w.to(s, Beat::Ask);
                }
                return;
            }
            if push(w, s) {
                w.say(s, 0, "It lives! Here, for your poor back!");
                w.pay(30, "For a push");
                drive_off(w, s, (150.0, 600.0), 10.0, false);
                w.finish_with("pushed it", 0, Feeling::Thanks, 0.6);
            } else if t > 100.0 {
                w.say(s, 0, "Leave it. It wants to stay here.");
                w.set.people[0].home = None;
                w.finish("gave up");
            }
        }
        _ => match trip(w, s, 0) {
            Trip::On => {
                if t > 6.0 && !w.flag && s.person(0).seat == Seat::Guest {
                    w.flag = true;
                    w.chat(
                        s,
                        &[(0, "I talk to it, you know. The car."), (HERO, "Does it help?"), (0, "It listens better than my cousin.")],
                    );
                }
            }
            Trip::There => {
                w.say(s, 0, "Here it is. Take this, and never buy a used car.");
                w.pay(40, "For a lift");
                w.finish_with("gave a lift", 0, Feeling::Thanks, 0.6);
            }
            Trip::Shaken => {
                w.say(s, 0, "Let me out. My car is dead, but it was kind.");
                w.finish("drove badly");
            }
            Trip::Left => w.finish("left them"),
        },
    }
}

const OWNER: usize = 1;

pub fn thief(w: &mut Show, s: &Scene) {
    let (car, t) = (s.car(0), w.t(s));
    if car.hero {
        w.say(s, OWNER, "Not one thief but two! That is my car!");
        return w.finish_with("took the car", OWNER, Feeling::Grudge, 0.7);
    }
    match w.beat {
        Beat::Open => {
            w.stand(0, car.at, Pose::Cower);
            if s.off(0) < 32.0 {
                w.sound("glass_small", car.at);
                w.to(s, Beat::Work);
            }
        }
        Beat::Work => {
            w.stand(0, car.at, Pose::Cower);
            w.point(s.person(0).at, Sign::Foe);
            w.drives[0] = if t > 2.5 { Drives::Howl } else { Drives::Rest };
            if t > 6.0 {
                w.does[OWNER] = Does::Go { to: w.spot.walk - w.spot.way * 5.0, speed: 3.4 };
                if !w.flag {
                    w.flag = true;
                    w.say(s, OWNER, "That is my car! Why is it screaming?");
                }
            }
            let near = s.close(0, 3.2);
            let stops = near && w.tap(s, "STOP THIS");
            let shares = near && w.hold(s, "ASK FOR A SHARE");
            if stops || beaten(s, 0) {
                caught(w, s);
            } else if shares {
                w.pay(60, "For looking away");
                w.say(s, 0, "Sixty, and you never saw me.");
                w.count = 1;
                w.to(s, Beat::Round);
            } else if t > 16.0 {
                w.to(s, Beat::Round);
            }
        }
        // Gets in.
        Beat::Round => {
            w.does[0] = Does::Sit { car: 0, seat: 0 };
            w.point(s.person(0).at, Sign::Foe);
            if s.person(0).seat == Seat::Own(0, 0) {
                w.crime(Wrong::CarTheft, Who::One(0), Some(OWNER));
                w.sound("starter", car.at);
                w.say(s, OWNER, "Stop it! Somebody! It has my lunch in it!");
                let goes = drive_off(w, s, (450.0, 950.0), 15.5, false);
                if w.count == 1 {
                    w.finish_with("shared with the thief", OWNER, Feeling::Grudge, 0.6);
                } else if !goes {
                    w.finish("got away");
                } else {
                    w.to(s, Beat::Chase);
                }
            } else if w.count == 0 && beaten(s, 0) {
                caught(w, s);
            } else if t > 12.0 {
                w.does[0] = Does::Flee { speed: 4.0 };
                w.finish("the thief gave up");
            }
        }
        Beat::Chase => {
            w.point(car.at, Sign::Foe);
            let halted = t > 3.0 && car.speed.abs() < 1.6 && car.at.distance(s.hero.at) < 11.0;
            w.clock = if halted { w.clock + s.dt } else { 0.0 };
            let done = w.clock > 1.2 || car.shape < 0.5 || s.out(0) || t > 2.0 && s.person(0).seat == Seat::None;
            if done || held_up(s, 0) && car.speed < 3.0 {
                w.say(s, 0, "All right! It smells of lunch anyway!");
                w.does[0] = Does::Flee { speed: 4.2 };
                w.drives[0] = Drives::Hazard;
                w.notice("The thief is out of the car. Tell the owner where it is.");
                w.to(s, Beat::Carry);
            } else if car.gone || car.at.distance(s.hero.at) > 190.0 || car.left < 6.0 && t > 5.0 {
                w.finish("got away");
            }
        }
        Beat::Fight => {
            w.drives[0] = Drives::Howl;
            if brawl(w, s, &[0], 0.34) {
                w.to(s, Beat::Carry);
            } else if s.off(0) > 45.0 || t > 45.0 {
                w.finish("the thief gave up");
            }
        }
        _ => {
            w.drives[0] = Drives::Hazard;
            if t > 6.0 {
                w.leave(0);
            }
            if s.off(OWNER) < 40.0 {
                w.does[OWNER] = Does::Go { to: s.hero.at, speed: 3.0 };
                if s.off(OWNER) < 3.4 {
                    w.say(s, OWNER, "You did that? For a car like mine? Here. Please.");
                    w.pay(45, "For a car that stayed");
                    w.finish_with("saved the car", OWNER, Feeling::Thanks, 0.6);
                }
            } else {
                w.point(car.at, Sign::Goal);
                let near = s.hero.on_foot() && s.hero.at.distance(car.at) < 4.5;
                if near && w.tap(s, "CALL THE OWNER") {
                    w.say(s, HERO, "Your car is safe. So is most of your lunch.");
                    w.pay(90, "The owner's reward");
                    w.finish_with("saved the car", OWNER, Feeling::Thanks, 0.7);
                }
            }
            if t > 70.0 {
                w.finish("left the car");
            }
        }
    }
}

/// The player has the thief by the collar.
fn caught(w: &mut Show, s: &Scene) {
    let fights = !s.out(0) && s.hero.aims != Some(0) && w.dice.chance(0.5);
    if fights {
        w.say(s, 0, "Wrong evening for that, friend.");
        w.to(s, Beat::Fight);
    } else {
        w.say(s, 0, "Fine! It pulls to the left anyway!");
        w.does[0] = Does::Flee { speed: 4.2 };
        w.to(s, Beat::Carry);
    }
}

const DENT: i64 = 30;

pub fn quarrel(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    for i in [0, 1] {
        w.drives[i] = Drives::Hazard;
        if s.car(i).hero {
            w.hush();
            w.say(s, i, "And now somebody steals it! Is this a full moon?");
            return w.finish_with("took a car", i, Feeling::Grudge, 0.7);
        }
    }
    let nearer = if s.off(0) <= s.off(1) { 0 } else { 1 };
    let (a, b) = (s.person(0).at, s.person(1).at);
    match w.beat {
        Beat::Open | Beat::Ask => {
            w.stand(0, b, Pose::Talk);
            w.stand(1, a, Pose::Talk);
            w.point(a, Sign::Someone);
            if w.beat == Beat::Open {
                if s.off(nearer) < 24.0 {
                    w.chat(
                        s,
                        &[
                            (0, "You drove into the back of a standing car!"),
                            (1, "It stood very suddenly!"),
                            (0, "It was parked!"),
                            (1, "Suddenly parked!"),
                            (0, "Ask anybody! Ask that one!"),
                        ],
                    );
                    w.to(s, Beat::Ask);
                }
                return;
            }
            let near = s.close(nearer, 4.5);
            if near && w.tap(s, format!("SIDE WITH {}", w.name(nearer).to_uppercase())) {
                let other = 1 - nearer;
                w.hush();
                w.say(s, nearer, "At last, a witness with eyes! For your trouble.");
                w.pay(20, "For an honest witness");
                if w.dice.chance(0.4) {
                    w.say(s, other, "Bought! I saw that! Come here!");
                    w.set.people[other].mild = false;
                    w.count = other as u32;
                    w.to(s, Beat::Fight);
                } else {
                    w.say(s, other, "I know where you walk, witness.");
                    w.finish_with("took a side", other, Feeling::Grudge, 0.5);
                }
            } else if near && s.hero.cash >= DENT && w.hold(s, format!("PAY FOR THE DENT  ${DENT}")) {
                w.hush();
                w.pay(-DENT, "Somebody else's dent");
                w.say(s, 0, "You pay? For us? Now I feel silly.");
                w.finish_with("paid for the dent", 0, Feeling::Thanks, 0.8);
            } else if t > 40.0 {
                w.say(s, 0, "That does it! Hold my glasses!");
                w.to(s, Beat::Work);
            }
        }
        Beat::Work => {
            w.does[0] = Does::Brawl { with: 1 };
            w.does[1] = Does::Brawl { with: 0 };
            w.point(a, Sign::Foe);
            if s.close(nearer, 3.0) && w.tap(s, "PULL THEM APART") {
                w.say(s, nearer, "You are right. It is only a car. It is only MY car.");
                w.pay(25, "For keeping the peace");
                w.finish_with("made peace", nearer, Feeling::Thanks, 0.6);
            } else if s.out(0) || s.out(1) || t > 18.0 {
                let up = if s.out(0) { 1 } else { 0 };
                w.say(s, up, "And that was about the dent!");
                w.finish("fought it out");
            }
        }
        _ => {
            let foe = w.count as usize;
            w.stand(1 - foe, s.person(foe).at, Pose::Plain);
            if brawl(w, s, &[foe], 0.3) {
                w.say(s, 1 - foe, "Remind me to agree with you.");
                w.finish("took a side and won");
            } else if s.off(foe) > 40.0 || t > 45.0 {
                w.finish("took a side and ran");
            }
        }
    }
}

/// The stake of the first race, and how it grows.
pub fn stake(times: u32) -> i64 {
    (100 + 50 * i64::from(times)).min(300)
}

/// In [`Show::sum`]: nobody pays.
const HONOUR: i64 = 1;
/// So far from where one stood is a false start, and so near is back at the line.
const JUMP: f32 = 2.0;
const BACK: f32 = 4.5;

/// Whether a finish is worth the race.
fn worth(from: Vec2, to: &Vec2) -> bool {
    (250.0..1600.0).contains(&from.distance(*to))
}

pub fn racer(w: &mut Show, s: &Scene) {
    // Whoever lost the last one names the finish; the money stays the same.
    let last = w.old.filter(|_| w.tale == Tale::Rematch);
    let (car, t, stake) = (s.car(0), w.t(s), stake(w.times.saturating_sub(u32::from(last.is_some()))));
    let honour = w.sum == HONOUR;
    if car.hero {
        w.say(s, 0, "That is not how one wins a race!");
        return w.finish_with("took the car", 0, Feeling::Grudge, 0.7);
    }
    let broken = car.gone || car.shape < 0.4 || s.person(0).seat == Seat::None && w.beat != Beat::Open;
    match w.beat {
        Beat::Open => {
            w.point(car.at, Sign::Someone);
            if s.hero.drives() && s.off(0) < 17.0 && s.hero.speed < 10.0 {
                w.sound("honk", car.at);
                let line = match last.map(|k| k.feeling) {
                    Some(Feeling::Victor) => "Back for more? You name the finish. Put a mark on your map. I name the winner.",
                    Some(_) => "You! I have slept badly since. Same finish, and this time I know the corners.",
                    None if w.times == 0 => "Does that thing have a second gear?",
                    None => "You again! This time with luck?",
                };
                w.say(s, 0, line);
                w.to(s, Beat::Ask);
            }
        }
        Beat::Ask => {
            w.point(car.at, Sign::Someone);
            let ready = s.hero.drives() && s.off(0) < 16.0;
            let money = ready && s.hero.cash >= stake && w.tap(s, format!("RACE FOR ${stake}"));
            let proud = ready && last.is_some() && w.hold(s, "RACE FOR THE HONOUR");
            if money || proud {
                w.sum = if proud { HONOUR } else { 0 };
                let mine = s.lay.marker.filter(|_| last.is_some_and(|k| k.feeling == Feeling::Victor));
                let named = mine.or(last.and_then(|k| k.place)).filter(|p| worth(car.at, p));
                if named.is_some_and(|to| drive_to(w, s, to, 0.0)) || drive_off(w, s, (420.0, 850.0), 0.0, true) {
                    w.drives[0] = Drives::Rest;
                    w.goal = w.line.last().copied();
                    w.notice(match named {
                        Some(_) if mine.is_some() => "Your mark is the finish. Any road you like.",
                        Some(_) => "The same finish as last time. You have seen which way they take.",
                        None => "First at the mark on the map wins. Any road you like.",
                    });
                    w.to(s, Beat::Wait);
                } else {
                    w.finish("no road");
                }
            } else if broken || s.off(0) > 50.0 || t > 45.0 {
                w.say(s, 0, "I thought so. Nice paint, though.");
                w.finish("declined");
            }
        }
        Beat::Wait => {
            if let Some(goal) = w.goal {
                w.point(goal, Sign::Goal);
            }
            // Whoever still rolls up to the line may stop first.
            if t < 1.0 {
                w.line_up = s.hero.at;
            } else if s.hero.at.distance(w.line_up) > JUMP {
                w.sound("honk", car.at);
                if w.flag {
                    w.say(s, 0, "Twice! Go and race a clock, it does not mind.");
                    return w.finish("jumped the start twice");
                }
                w.flag = true;
                w.say(s, 0, "Hey! I was still counting. Back to the line!");
                w.notice("False start. Back to where you stood. The next one ends it.");
                return w.to(s, Beat::Round);
            }
            let words = ["Three!", "Two!", "One!"];
            if let Some(word) = words.get(w.count as usize).filter(|_| t >= w.count as f32) {
                w.say(s, 0, *word);
                w.count += 1;
            }
            if t >= 3.0 {
                w.sound("honk", car.at);
                w.to(s, Beat::Race);
            }
        }
        Beat::Round => {
            w.point(w.line_up, Sign::Goal);
            if s.hero.drives() && s.hero.at.distance(w.line_up) < BACK && s.hero.speed < 1.5 {
                w.count = 0;
                w.to(s, Beat::Wait);
            } else if broken || s.off(0) > 90.0 || t > 45.0 {
                w.say(s, 0, "Then I win. That was easy.");
                w.finish("declined");
            }
        }
        _ => {
            let Some(goal) = w.goal else { return w.finish("no road") };
            w.drives[0] = Drives::Line { pace: 16.5 + w.times.min(4) as f32 * 0.8, stop: true };
            w.point(goal, Sign::Goal);
            w.clock = if s.hero.drives() { 0.0 } else { w.clock + s.dt };
            let gives_up = w.clock > 15.0 || t > 170.0 && s.hero.at.distance(goal) > car.at.distance(goal);
            if s.hero.drives() && s.hero.at.distance(goal) < 14.0 {
                w.sound("won", goal);
                if honour {
                    w.say(s, 0, "All right. You are faster. I shall tell everybody it was the tyres.");
                    w.notice("You won. For the honour.");
                } else {
                    w.pay(stake, "Won a race");
                    w.notice(format!("You won ${stake}."));
                }
                // A big stake may cost more than a race.
                let sore = !honour && stake >= 200 && w.dice.chance(0.25);
                w.finish_with("won", 0, if sore { Feeling::Grudge } else { Feeling::Rival }, if sore { 1.0 } else { 0.8 });
            } else if gives_up || !broken && car.left < 9.0 && t > 5.0 {
                let owed = if honour { 0 } else { stake.min(s.hero.cash) };
                w.pay(-owed, "Lost a race");
                w.sound("lost", s.hero.at);
                w.say(s, 0, "Second place! They give medals for that. I do not.");
                w.notice(if honour { "You lost. Only the honour.".into() } else { format!("You lost ${owed}.") });
                w.finish_with("lost", 0, Feeling::Victor, 0.7);
            } else if broken {
                w.notice("The other car is out. Nobody owes anybody.");
                w.finish("the other one broke down");
            }
        }
    }
}

/// Farther out than this the boat is not on its way home any more.
const AWAY: f32 = 260.0;

pub fn adrift(w: &mut Show, s: &Scene) {
    let (boat, t) = (s.car(0), w.t(s));
    let shore = w.spot.at;
    let Some(home) = w.goal else { return w.finish("no home") };
    match w.beat {
        Beat::Open => {
            w.stand(0, boat.at, Pose::Talk);
            w.point(shore, Sign::Someone);
            if s.off(0) < 30.0 {
                w.chat(
                    s,
                    &[
                        (0, "My boat! I tied it with a perfect knot!"),
                        (HERO, "It does not look perfect."),
                        (0, "It is a perfect knot. It is still on the pole."),
                        (0, "Bring it back to the quay, and I will pay you."),
                    ],
                );
                w.to(s, Beat::Ask);
            }
            if boat.hero {
                w.to(s, Beat::Ride);
            }
        }
        Beat::Ask => {
            w.stand(0, boat.at, Pose::Talk);
            w.point(boat.at, Sign::Goal);
            if boat.hero {
                w.notice("Take the boat to the mark at the quay, or take it anywhere else.");
                w.to(s, Beat::Ride);
            } else if t > 220.0 {
                w.say(s, 0, "There it goes. Boats are like that.");
                w.finish("let it drift");
            }
        }
        _ => {
            w.stand(0, boat.at, Pose::Plain);
            w.point(home, Sign::Goal);
            w.clock = if boat.hero { 0.0 } else { w.clock + s.dt };
            if boat.at.distance(home) < 16.0 && boat.speed.abs() < 2.2 {
                w.say(s, 0, "You brought it home! This time I tie it with two knots!");
                w.pay(90, "For a boat that came back");
                w.finish_with("brought it back", 0, Feeling::Thanks, 0.7);
            } else if boat.at.distance(shore) > AWAY {
                w.crime(Wrong::CarTheft, Who::Hero, Some(0));
                w.notice("The boat is not going home. Its owner has seen it.");
                w.finish_with("kept the boat", 0, Feeling::Grudge, 0.7);
            } else if w.clock > 70.0 || boat.gone {
                w.finish("let it drift");
            }
        }
    }
}
