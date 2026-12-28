//! People who want to get somewhere.

use super::{Trip, boards, brawl, trip};
use crate::{
    memory::Feeling,
    place::QUAYS,
    show::{Beat, Does, HERO, Lines, Pose, Scene, Seat, Show, Sign, Who, Wrong},
};

const STORIES: [Lines; 3] = [
    &[
        (0, "I walked here from the other side of the water. It took a year."),
        (HERO, "There is a bridge."),
        (0, "Nobody told me until I was halfway round."),
        (0, "I saw a town with eleven people and twelve mayors."),
        (HERO, "Who did they rule?"),
        (0, "Each other. It did not work. This works. You drive, I talk."),
    ],
    &[
        (0, "I used to count birds for a living. For an office."),
        (HERO, "How many were there?"),
        (0, "They fired me at nine thousand. I had only one eye open."),
        (0, "Now I count cars. Yours is a good one. Yours is four thousand and six."),
        (HERO, "Is that far from done?"),
        (0, "I stop when one of them stops for me. So I am done."),
    ],
    &[
        (0, "Nice car. Is it insured?"),
        (HERO, "Why?"),
        (0, "I like to know people. Your wallet, is it insured?"),
        (HERO, "You could get out and walk."),
        (0, "I could. But I have a good feeling about you."),
    ],
];
/// The one who asks for money at the end.
const GREEDY: i64 = 2;
const TOLL: i64 = 60;

pub fn hitcher(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    match w.beat {
        Beat::Open => {
            w.stand(0, s.hero.at, Pose::Talk);
            w.point(s.person(0).at, Sign::Someone);
            if !w.flag && s.off(0) < 26.0 {
                w.flag = true;
                w.say(s, 0, "Going anywhere? I am going there too!");
            }
            if boards(w, s, 0, "GIVE THEM A LIFT") {
                w.flag = false;
                w.sum = w.dice.below(STORIES.len()) as i64;
                w.say(s, 0, "A person with a heart and four wheels!");
            } else if w.flag && s.off(0) > 90.0 {
                w.finish("drove past");
            }
        }
        Beat::Ride => {
            if !w.flag && t > 5.0 && s.person(0).seat == Seat::Guest {
                w.flag = true;
                w.chat(s, STORIES[w.sum as usize]);
            }
            let slow = s.person(0).seat == Seat::Guest && s.hero.speed < 3.0 && t > 6.0;
            match trip(w, s, 0) {
                Trip::There if w.sum == GREEDY => {
                    w.hush();
                    w.set.people[0].mild = false;
                    w.say(s, 0, "Here we are. And now sixty dollars, for my company.");
                    w.to(s, Beat::Ask);
                }
                Trip::There => {
                    w.hush();
                    w.say(s, 0, "This is the place. It was a short year with you. Here.");
                    w.pay(24, "From a hitchhiker");
                    w.finish_with("brought them there", 0, Feeling::Thanks, 0.7);
                }
                Trip::Shaken => {
                    w.say(s, 0, "I will walk. It takes a year, but one arrives.");
                    w.finish("drove badly");
                }
                Trip::Left => w.finish("left them"),
                Trip::On if slow => {
                    if w.hold(s, "THROW THEM OUT") {
                        w.hush();
                        w.say(s, 0, "Here? There is nothing here! Not even a mayor!");
                        w.finish_with("threw them out", 0, Feeling::Grudge, 0.6);
                    }
                }
                Trip::On => {}
            }
        }
        Beat::Ask => {
            w.does[0] = Does::Ride;
            w.point(s.person(0).at, Sign::Foe);
            if s.hero.cash >= TOLL && w.tap(s, format!("HAND OVER ${TOLL}")) {
                w.pay(-TOLL, "For somebody's company");
                w.say(s, 0, "I said it: a good feeling.");
                w.finish("paid the toll");
            } else if w.hold(s, "LAUGH") || t > 12.0 {
                if w.dice.chance(0.5) {
                    w.say(s, 0, "It was worth a try. Honestly, does that ever work?");
                    w.finish("laughed it off");
                } else {
                    w.say(s, 0, "People laugh until I get out.");
                    w.to(s, Beat::Fight);
                }
            } else if s.person(0).seat == Seat::None {
                w.to(s, Beat::Fight);
            }
        }
        _ => {
            if brawl(w, s, &[0], 0.34) {
                w.notice("They dropped what the last driver paid.");
                w.pay(TOLL, "The last driver's toll");
                w.finish("won the argument");
            } else if s.off(0) > 45.0 || t > 60.0 {
                w.finish("drove away from it");
            }
        }
    }
}

/// Seconds until the curtain goes up, for somebody who drives well.
pub fn curtain(metres: f32) -> f32 {
    30.0 + metres * 1.4 / 9.5
}

pub fn late(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    if w.beat != Beat::Ride {
        w.stand(0, s.hero.at, Pose::Talk);
        w.point(s.person(0).at, Sign::Someone);
        if !w.flag && s.off(0) < 28.0 {
            w.flag = true;
            w.say(s, 0, "Stop! I am the ghost in the first act, and it has begun!");
        }
        if boards(w, s, 0, "DRIVE THEM TO THE THEATRE") {
            let metres = w.goal.map_or(0.0, |g| g.distance(s.hero.at));
            w.work = curtain(metres);
            w.sum = i64::MAX;
            w.flag = false;
            w.say(s, 0, "Drive like a villain! But arrive like a hero!");
        } else if w.flag && s.off(0) > 90.0 {
            w.finish("drove past");
        }
        return;
    }
    if s.person(0).seat == Seat::Guest {
        w.work -= s.dt;
        if w.sum == i64::MAX {
            w.notice(format!("Curtain in {} seconds.", w.work as i64));
            w.sum = 30;
        } else if w.work < w.sum as f32 && w.sum > 0 {
            let line = if w.sum == 30 { "Half a minute! I can hear them cough!" } else { "Ten seconds! I shall haunt you!" };
            w.say(s, 0, line);
            w.sum = if w.sum == 30 { 10 } else { 0 };
        }
        if t > 7.0 && !w.flag && w.work > 40.0 {
            w.flag = true;
            w.chat(
                s,
                &[
                    (0, "I have one line. \"Beware.\" I have practised it for a month."),
                    (HERO, "Say it."),
                    (0, "Beware... that lorry! BEWARE!"),
                ],
            );
        }
    }
    match trip(w, s, 0) {
        Trip::On => {}
        Trip::There if w.work > 0.0 => {
            w.say(s, 0, "In time! Beware! No, that was for the audience. Thank you!");
            w.pay(40 + (w.work as i64).min(40), "Curtain up");
            w.finish_with("in time", 0, Feeling::Thanks, 0.7);
        }
        Trip::There => {
            w.say(s, 0, "They began without a ghost. Nobody was afraid. Ten dollars.");
            w.pay(10, "Too late for the ghost");
            w.finish("too late");
        }
        Trip::Shaken => {
            w.say(s, 0, "I play a ghost! I do not want to become one!");
            w.finish("drove badly");
        }
        Trip::Left => w.finish("left them"),
    }
}

/// What the drive to the boat is worth, and what each knock takes off it: a guitar hears everything.
pub const BOAT: i64 = 70;
pub const BUMP: i64 = 12;
/// In [`Show::sum`]: the boat has gone, and it is the other quay now.
const OTHER: i64 = 1;

pub fn ferry(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    let quay = w.goal.map_or(0, |g| usize::from(QUAYS[1].distance(g) < QUAYS[0].distance(g)));
    match w.beat {
        Beat::Open => {
            w.stand(0, s.hero.at, if s.off(0) < 26.0 { Pose::Talk } else { Pose::Guitar });
            w.point(s.person(0).at, Sign::Someone);
            if !w.flag && s.off(0) < 28.0 {
                w.flag = true;
                w.say(s, 0, "Stop! The band is on the ferry, and I am the band!");
            }
            if boards(w, s, 0, "DRIVE THEM TO THE FERRY") {
                let needs = curtain(w.goal.map_or(0.0, |g| g.distance(s.hero.at)));
                // The boat that one can still catch.
                w.work = s.lay.leaves[quay];
                if s.lay.round <= 0.0 {
                    w.work = needs + 10.0;
                }
                while w.work < needs {
                    w.work += s.lay.round.max(1.0);
                }
                w.flag = false;
                w.notice(format!("The ferry leaves in {} seconds. Mind the guitar.", w.work as i64));
                w.say(s, 0, "Fast, but gently! She is from 1961 and hears everything!");
            } else if w.flag && s.off(0) > 90.0 {
                w.finish("drove past");
            }
        }
        Beat::Ride => {
            if s.person(0).seat == Seat::Guest {
                w.work -= s.dt;
                if s.hero.knocks > w.count + w.bumps {
                    w.bumps = s.hero.knocks - w.count;
                    let line = ["That was the G string!", "She is out of tune now. So am I.", "Do you hear that? That is a crack!"];
                    w.say(s, 0, line[w.bumps as usize % 3]);
                }
                if !w.flag && t > 8.0 {
                    w.flag = true;
                    w.chat(
                        s,
                        &[
                            (0, "Every evening we play on the last boats. For the commuters."),
                            (HERO, "Do they like it?"),
                            (0, "They cannot get off. It is the best audience there is."),
                        ],
                    );
                }
                if w.work < 0.0 && w.sum != OTHER {
                    w.hush();
                    w.say(s, 0, "There she goes. With my drummer on her.");
                    return w.to(s, Beat::Ask);
                }
            }
            let pay = |full: i64, bump: i64| (full - bump * i64::from(w.bumps)).max(5);
            let (first, second) = (pay(BOAT, BUMP), pay(BOAT / 2, BUMP / 2));
            match trip(w, s, 0) {
                Trip::On => {}
                Trip::There if w.sum == OTHER => {
                    w.say(s, 0, "That one with the beard looks as if he likes music. Thank you!");
                    w.pay(second, "Another skipper");
                    w.to(s, Beat::Round);
                }
                Trip::There => {
                    let line = if w.bumps == 0 { "In time, and in tune!" } else { "In time! In tune is something else." };
                    w.say(s, 0, line);
                    w.pay(first, "In time for the ferry");
                    w.to(s, Beat::Round);
                }
                Trip::Shaken => {
                    w.say(s, 0, "She has no strings left! Let us out, both of us!");
                    w.finish("drove badly");
                }
                Trip::Left => w.finish("left them"),
            }
        }
        // The boat has gone.
        Beat::Ask => {
            w.does[0] = Does::Ride;
            if w.tap(s, "LOOK FOR ANOTHER SKIPPER") {
                let other = s.ways.lane(QUAYS[1 - quay], None).map(|on| on.at);
                w.goal = other.or(w.goal);
                w.sum = OTHER;
                w.notice("There are more boats at the other pier.");
                // The knocks so far still count.
                w.to(s, Beat::Ride);
            } else if w.hold(s, "LEAVE THEM HERE") || t > 25.0 {
                w.say(s, 0, "I shall play for the gulls, then. They pay in fish.");
                w.finish("missed the boat");
            } else if s.person(0).seat != Seat::Guest && t > 4.0 {
                w.finish("left them");
            }
        }
        // Out, and down to the water with it.
        _ => {
            w.does[0] = Does::Go { to: QUAYS[quay], speed: 2.6 };
            if t > 14.0 || s.person(0).at.distance(QUAYS[quay]) < 3.0 {
                w.finish_with(if w.sum == OTHER { "found another boat" } else { "caught the ferry" }, 0, Feeling::Thanks, 0.7);
            }
        }
    }
}

pub fn drunk(w: &mut Show, s: &Scene) {
    let (t, me) = (w.t(s), s.person(0).at);
    let Some(home) = w.goal else { return w.finish("no home") };
    let near = s.close(0, 3.2);
    match w.beat {
        Beat::Open => {
            w.stand(0, s.hero.at, Pose::Talk);
            w.point(me, Sign::Someone);
            if !w.flag && s.off(0) < 16.0 {
                w.flag = true;
                w.say(s, 0, "You there! Both of you! Which way is my bed?");
            }
            if near && w.tap(s, "TAKE THEM HOME") {
                w.flag = false;
                w.say(s, 0, "You know the way? I only know the bed.");
                w.notice("Walk ahead, slowly. Or fetch a car.");
                w.to(s, Beat::Carry);
            } else if near && w.hold(s, "TAKE THE WALLET") {
                pockets(w, s);
            } else if boards(w, s, 0, "DRIVE THEM HOME") {
                w.flag = false;
            } else if w.flag && (s.off(0) > 70.0 || t > 200.0) {
                w.finish("walked past");
            }
        }
        Beat::Carry => {
            w.does[0] = Does::Follow { gap: 1.8, speed: 1.35, sway: true };
            w.point(home, Sign::Goal);
            if t > 5.0 && !w.flag {
                w.flag = true;
                w.chat(
                    s,
                    &[
                        (0, "The street is moving. Do they always move it at night?"),
                        (HERO, "Left foot. Now the other one."),
                        (0, "Which other one? There are so many."),
                        (0, "You are a good friend. What are your names?"),
                    ],
                );
            }
            w.clock = if s.off(0) > 40.0 { w.clock + s.dt } else { 0.0 };
            if me.distance(home) < 15.0 {
                goodnight(w, s);
            } else if w.clock > 12.0 {
                w.finish("lost them on the way");
            } else if near && w.hold(s, "TAKE THE WALLET") {
                pockets(w, s);
            } else {
                boards(w, s, 0, "DRIVE THEM HOME");
            }
        }
        _ => match trip(w, s, 0) {
            Trip::On => {
                if t > 6.0 && w.count < 100 && s.person(0).seat == Seat::Guest && !w.chatting() && !w.flag {
                    w.flag = true;
                    w.chat(s, &[(0, "A car! With seats! I never want to get out."), (0, "Please, not so many corners.")]);
                }
            }
            Trip::There => goodnight(w, s),
            Trip::Shaken => {
                w.say(s, 0, "Stop. I have to be ill, and you have nice seats.");
                w.finish("drove badly");
            }
            Trip::Left => {
                // Still on the pavement: on foot, then.
                if s.person(0).seat == Seat::None && s.off(0) < 25.0 {
                    w.to(s, Beat::Carry);
                } else {
                    w.finish("left them");
                }
            }
        },
    }
}
fn goodnight(w: &mut Show, s: &Scene) {
    w.hush();
    w.say(s, 0, "My door! It is still here! Take this. Buy yourself a bed.");
    let thanks = w.dice.dollars(25, 40);
    w.pay(thanks, "Brought somebody home");
    w.finish_with("home safe", 0, Feeling::Thanks, 0.7);
}
fn pockets(w: &mut Show, s: &Scene) {
    w.hush();
    w.crime(Wrong::Robbery, Who::Hero, Some(0));
    w.say(s, 0, "Are you looking for my bed in there?");
    let found = w.dice.dollars(25, 60);
    w.pay(found, "Somebody else's evening");
    w.finish_with("took the wallet", 0, Feeling::Grudge, 0.6);
}
