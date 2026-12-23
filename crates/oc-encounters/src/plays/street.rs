//! Thieves, collectors and a photographer.

use super::{beaten, brawl, held_up};
use crate::{
    memory::Feeling,
    show::{Beat, Does, HERO, Order, Pose, Scene, Show, Sign, Who, Wrong},
};

/// Something was taken from the first by the second, who runs.
struct Loot {
    item: &'static str,
    found: &'static str,
    drops: &'static str,
    lost: &'static str,
    thanks: &'static str,
    kept: &'static str,
    reward: (i64, i64),
    worth: (i64, i64),
}
const VICTIM: usize = 0;
const THIEF: usize = 1;

const PURSE: Loot = Loot {
    item: "BAG",
    found: "You have the bag. Take it back to its owner, or keep it.",
    drops: "Take it! There is only a brick of cheese in it anyway!",
    lost: "Gone. My keys, my cards, my good cheese.",
    thanks: "My whole life is in there. And the cheese. Please, take this.",
    kept: "Two thieves in one day. The city is getting organised.",
    reward: (35, 60),
    worth: (22, 70),
};
const COAT: Loot = Loot {
    item: "COAT",
    found: "You have the coat. The shop wants it back, or it is yours.",
    drops: "Keep it! It never fitted me!",
    lost: "There goes the winter collection. On foot, at least.",
    thanks: "The coat, and not a button gone. The house says thank you.",
    kept: "Now I need a second thief to catch the first.",
    reward: (30, 45),
    worth: (40, 60),
};
const CASH: Loot = Loot {
    item: "CASH",
    found: "You have the money from the machine. Take it back to its owner, or keep it.",
    drops: "Fine! Have it! The machine keeps giving, you know!",
    lost: "Gone. And the machine wants to know if I need a receipt.",
    thanks: "Every note! Here, some for you. The machine never thanks anybody.",
    kept: "So that was a joint account.",
    reward: (30, 50),
    worth: (60, 100),
};

pub fn purse(w: &mut Show, s: &Scene) {
    let (way, start) = (w.spot.way, w.spot.at);
    match w.beat {
        Beat::Open => {
            w.does[VICTIM] = Does::Go { to: start + way * 6.0, speed: 0.8 };
            w.does[THIEF] = Does::Go { to: s.person(VICTIM).at - way * 5.0, speed: 1.0 };
            if s.off(VICTIM) < 34.0 {
                w.to(s, Beat::Work);
            }
        }
        Beat::Work => {
            let at = s.person(VICTIM).at;
            w.stand(VICTIM, at + w.spot.road, Pose::Plain);
            w.does[THIEF] = Does::Go { to: at, speed: 4.0 };
            if beaten(s, THIEF) {
                w.say(s, VICTIM, "You saw that before I did! Here, for your eyes.");
                w.pay(25, "For quick eyes");
                w.does[THIEF] = Does::Flee { speed: 4.2 };
                w.finish_with("prevented", VICTIM, Feeling::Thanks, 0.6);
            } else if s.person(THIEF).at.distance(at) < 1.1 {
                w.sound("whoosh", at);
                w.crime(Wrong::Robbery, Who::One(THIEF), Some(VICTIM));
                w.say(s, VICTIM, "My bag! Stop that one! My bag!");
                w.to(s, Beat::Chase);
            } else if w.t(s) > 15.0 {
                w.finish("nothing came of it");
            }
        }
        _ => chase(w, s, &PURSE),
    }
}

/// How long somebody with their hands up looks for the right pocket. Whoever wants to step in has this long.
const HANDS_UP: f32 = 4.5;

pub fn cashpoint(w: &mut Show, s: &Scene) {
    let (start, road) = (w.spot.at, w.spot.road);
    // In the way back to the street, and never in the booth itself.
    let before = start + road * 1.5;
    match w.beat {
        Beat::Open => {
            w.stand(VICTIM, start - road * 2.0, Pose::Plain);
            w.stand(THIEF, start, Pose::Phone);
            if s.off(VICTIM) < 30.0 {
                w.to(s, Beat::Work);
            }
        }
        Beat::Work | Beat::Wait => {
            let there = w.beat == Beat::Wait;
            let robber = s.person(THIEF).at;
            if there {
                w.stand(VICTIM, robber, Pose::HandsUp);
                w.stand(THIEF, s.person(VICTIM).at, Pose::Plain);
                w.point(robber, Sign::Foe);
            } else {
                w.does[THIEF] = Does::Go { to: before, speed: 2.4 };
            }
            if beaten(s, THIEF) {
                w.hush();
                w.say(s, VICTIM, "It was about to ask for my number! Take this. You earned interest.");
                w.pay(25, "For stepping in");
                w.does[THIEF] = Does::Flee { speed: 4.2 };
                w.finish_with("prevented", VICTIM, Feeling::Thanks, 0.6);
            } else if there && w.t(s) > HANDS_UP {
                w.sound("coins", robber);
                w.crime(Wrong::Robbery, Who::One(THIEF), Some(VICTIM));
                w.say(s, VICTIM, "My money! It was mine for four seconds! Stop that one!");
                w.to(s, Beat::Chase);
            } else if !there && robber.distance(before) < 1.0 {
                w.chat(s, &[(THIEF, "All of it. And no sudden receipts."), (VICTIM, "It only gave me twenties!")]);
                w.to(s, Beat::Wait);
            } else if w.t(s) > 15.0 {
                w.finish("nothing came of it");
            }
        }
        _ => chase(w, s, &CASH),
    }
}

pub fn shoplifter(w: &mut Show, s: &Scene) {
    match w.beat {
        Beat::Open => {
            if s.off(THIEF) < 32.0 {
                w.crime(Wrong::Robbery, Who::One(THIEF), Some(VICTIM));
                w.say(s, VICTIM, "That coat has a price! Stop! The door is not the till!");
                w.to(s, Beat::Chase);
            }
        }
        _ => chase(w, s, &COAT),
    }
}

/// The run, and what becomes of the loot.
fn chase(w: &mut Show, s: &Scene, loot: &Loot) {
    let t = w.t(s);
    if w.beat == Beat::Chase {
        let thief = s.person(THIEF);
        // Faster than a walk, a little slower than a player who runs, and soon out of breath.
        w.does[THIEF] = Does::Flee { speed: if t < 7.0 { 4.2 } else { 3.6 } };
        w.stand(VICTIM, thief.at, Pose::Plain);
        w.point(thief.at, Sign::Foe);
        let grabs = s.close(THIEF, 1.8) && w.tap(s, format!("GRAB THE {}", loot.item));
        if grabs || beaten(s, THIEF) {
            w.say(s, THIEF, loot.drops);
            w.sound("body", thief.at);
            w.notice(loot.found);
            w.does[THIEF] = Does::Flee { speed: 4.2 };
            w.to(s, Beat::Carry);
        } else if thief.gone || s.off(THIEF) > 85.0 || t > 70.0 {
            w.say(s, VICTIM, loot.lost);
            w.finish("got away");
        }
        return;
    }
    let victim = s.person(VICTIM).at;
    w.point(victim, Sign::Goal);
    w.stand(VICTIM, s.hero.at, Pose::Plain);
    if t > 7.0 {
        w.leave(THIEF);
    }
    let near = s.close(VICTIM, 3.2);
    w.aside = !near;
    if near && w.tap(s, format!("GIVE THE {} BACK", loot.item)) {
        w.say(s, VICTIM, loot.thanks);
        let reward = w.dice.dollars(loot.reward.0, loot.reward.1);
        w.pay(reward, "Reward");
        w.finish_with("gave it back", VICTIM, Feeling::Thanks, 0.6);
        return;
    }
    let keeps = (near || t < 9.0) && w.hold(s, format!("KEEP THE {}", loot.item));
    if keeps || t > 150.0 {
        if near {
            w.say(s, VICTIM, loot.kept);
            w.crime(Wrong::Robbery, Who::Hero, Some(VICTIM));
        }
        let worth = w.dice.dollars(loot.worth.0, loot.worth.1);
        w.pay(worth, "Somebody else's things");
        w.finish_with("kept it", VICTIM, Feeling::Grudge, if near { 0.8 } else { 0.35 });
    }
}

const SELLER: usize = 0;
const DUES: i64 = 50;

pub fn shakedown(w: &mut Show, s: &Scene) {
    let seller = s.person(SELLER).at;
    let t = w.t(s);
    match w.beat {
        Beat::Open | Beat::Ask => {
            for i in [1, 2] {
                w.stand(i, seller, Pose::Talk);
            }
            w.stand(SELLER, s.person(1).at, Pose::Plain);
            w.point(seller, Sign::Someone);
            if w.beat == Beat::Open {
                if s.off(SELLER) < 26.0 {
                    w.chat(
                        s,
                        &[
                            (1, "Fifty a week, and nothing happens to your lemons."),
                            (0, "Nothing happened to them last week either."),
                            (2, "You see? It works."),
                            (0, "I sell fruit. I do not have fifty. I have plums."),
                            (1, "We do not take plums."),
                        ],
                    );
                    w.to(s, Beat::Ask);
                }
                return;
            }
            let near = s.close(SELLER, 5.5);
            let steps_in = near && w.tap(s, "STEP IN");
            let pays = near && s.hero.cash >= DUES && w.hold(s, format!("PAY THE ${DUES}"));
            let scared = held_up(s, 1) || held_up(s, 2);
            if scared {
                w.hush();
                w.say(s, 1, "No need for that! We were leaving. We are gone.");
                w.to(s, Beat::Carry);
            } else if steps_in || beaten(s, 1) || beaten(s, 2) {
                w.hush();
                w.say(s, 1, "This is a private talk about insurance.");
                w.to(s, Beat::Fight);
            } else if pays {
                w.hush();
                w.pay(-DUES, "Somebody else's insurance");
                w.say(s, SELLER, "You paid that? For lemons? I will not forget you.");
                w.finish_with("paid for them", SELLER, Feeling::Thanks, 0.9);
            } else if t > 42.0 {
                w.crime(Wrong::Robbery, Who::One(1), Some(SELLER));
                w.sound("coins", seller);
                w.say(s, SELLER, "Fifty. Take it. And a plum, may it be sour.");
                w.finish("they were paid");
            }
        }
        Beat::Fight => {
            w.stand(SELLER, s.person(1).at, Pose::Cower);
            let won = brawl(w, s, &[1, 2], 0.38);
            // One alone has no heart for it.
            let alone = (s.out(1) && s.person(2).hits > 0) || (s.out(2) && s.person(1).hits > 0);
            if won || alone {
                w.to(s, Beat::Carry);
            } else if s.off(SELLER) > 55.0 {
                w.finish("the player ran");
            }
        }
        _ => {
            for i in [1, 2] {
                w.does[i] = if t < 6.0 { Does::Flee { speed: 4.0 } } else { Does::Leave };
            }
            w.stand(SELLER, s.hero.at, Pose::Talk);
            w.point(seller, Sign::Goal);
            if s.close(SELLER, 6.0) && t > 1.5 {
                w.say(s, SELLER, "They ran! From my stall! Take this. Take plums, too.");
                w.pay(45, "From a grateful stall");
                if w.dice.chance(0.5) {
                    w.finish_with("chased them off", 1, Feeling::Grudge, 0.8);
                } else {
                    w.finish_with("chased them off", SELLER, Feeling::Thanks, 0.8);
                }
            } else if t > 40.0 {
                w.finish("chased them off");
            }
        }
    }
}

const PRICE: i64 = 80;

pub fn photo(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    match w.beat {
        Beat::Open => {
            w.does[0] = Does::Follow { gap: 2.2, speed: 2.8, sway: false };
            w.point(s.person(0).at, Sign::Someone);
            if !w.flag && s.off(0) < 16.0 {
                w.flag = true;
                w.say(s, 0, "Excuse me! You photograph so well!");
            }
            if s.off(0) < 3.6 {
                w.chat(
                    s,
                    &[(0, "You, the police, and a lovely evening light."), (HERO, "How much?"), (0, "Eighty, and it stays in the family.")],
                );
                w.to(s, Beat::Ask);
            }
        }
        Beat::Ask => {
            w.does[0] = Does::Follow { gap: 2.2, speed: 2.4, sway: false };
            w.point(s.person(0).at, Sign::Someone);
            let near = s.close(0, 4.0);
            if near && s.hero.cash >= PRICE && w.tap(s, format!("PAY ${PRICE}")) {
                w.pay(-PRICE, "A photograph");
                w.say(s, 0, "A pleasure. The other prints are only for me.");
                w.finish("bought the picture");
            } else if near && w.hold(s, "TAKE THE PHONE") {
                w.crime(Wrong::Robbery, Who::Hero, Some(0));
                w.sound("whoosh", s.person(0).at);
                w.say(s, 0, "My phone! My whole art is on it!");
                w.finish_with("took the phone", 0, Feeling::Grudge, 0.6);
            } else if t > 30.0 || s.off(0) > 28.0 {
                w.hush();
                w.say(s, 0, "Police? I have a very good likeness for you.");
                w.to(s, Beat::Work);
            }
        }
        _ => {
            w.stand(0, s.hero.at, Pose::Phone);
            w.point(s.person(0).at, Sign::Foe);
            if s.close(0, 3.2) && w.tap(s, "END THE CALL") {
                w.say(s, 0, "Wrong number, officer. Good evening.");
                w.finish_with("ended the call", 0, Feeling::Grudge, 0.3);
            } else if t > 8.0 {
                w.out.push(Order::Report);
                w.finish("rang the police");
            }
        }
    }
}
