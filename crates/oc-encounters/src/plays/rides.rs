//! People who want to get somewhere.

use super::{Trip, boards, brawl, trip};
use crate::{
    memory::Feeling,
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
                return pockets(w, s);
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
