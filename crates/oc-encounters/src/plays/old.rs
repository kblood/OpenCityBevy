//! People from before.

use super::{beaten, brawl};
use crate::{
    memory::Feeling,
    show::{Beat, Does, Pose, Scene, Show, Sign},
    tale::Tale,
};

/// What somebody remembers with pleasure.
fn thanks_for(tale: Option<Tale>) -> &'static str {
    match tale {
        Some(Tale::Purse) => "You ran after my bag! I still have it. And the cheese was very good.",
        Some(Tale::Stranded) => "My car! You woke it! It has started every day since. Out of fear.",
        Some(Tale::Thief) => "You saved my car, and my lunch in it. I have never forgotten that lunch.",
        Some(Tale::Quarrel) => "The two with the dent, you remember? We play chess now. Badly.",
        Some(Tale::Hitcher) => "You drove me once. I told everybody. All four of them.",
        Some(Tale::Late) => "My ghost was a success! One person fainted! Because of you!",
        Some(Tale::Drunk) => "They say you took me home. I remember only that you were two.",
        Some(Tale::Shoplifter) => "You brought the coat back! I sold it the same day. To a thief, I think.",
        Some(Tale::Parcel) => "Number forty! It was a clock. The people cried. I cried too.",
        Some(Tale::Adrift) => "My boat is still there, every morning! Two knots!",
        Some(Tale::Shakedown) => "Nobody has asked me for fifty dollars since. Here, no, take it. Take it!",
        Some(Tale::Busker) => "Your five dollars were the first that day. Then it rained coins.",
        Some(Tale::Cashpoint) => "You! At the cash machine! I only take out small notes now. Slowly. Here.",
        Some(Tale::Ferry) => "I caught that boat! We played all night. Nobody listened. It was wonderful.",
        Some(Tale::Bag) => "You brought my bag back! My whole life was in it. And a sandwich.",
        Some(Tale::Wallet) => "The honest one! My wallet and I have talked about you.",
        _ => "I know you! You once did something good for me.",
    }
}
fn grudge_for(tale: Option<Tale>) -> &'static str {
    match tale {
        Some(Tale::Purse) => "Remember my bag? I remember your face.",
        Some(Tale::Cashpoint) => "The bank said you were not a withdrawal. I say you were.",
        Some(Tale::Racer) => "You won my money. I would like it back, with interest.",
        Some(Tale::Quarrel) => "The honest witness! I have brought another witness.",
        Some(Tale::Bag) => "Nice driving, that evening. And then you drove off with my bag.",
        Some(Tale::Drunk) => "I was drunk, not blind. That was my wallet.",
        Some(Tale::Shakedown) => "We had an insurance talk, and you interrupted.",
        Some(Tale::Cups) => "The one with the quick fingers. Let us look in YOUR sleeve.",
        Some(Tale::Busker) => "I wrote the song about you. My friend here plays drums.",
        Some(Tale::Stranded | Tale::Thief | Tale::Adrift) => "What I had was worth more than this. But this will feel good.",
        _ => "You do not know me any more? I know you.",
    }
}

pub fn thanks(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    w.point(s.person(0).at, Sign::Someone);
    match w.beat {
        Beat::Open => {
            w.does[0] = Does::Follow { gap: 2.2, speed: 1.9, sway: false };
            if s.off(0) < 12.0 {
                w.say(s, 0, thanks_for(w.old.map(|k| k.tale)));
                w.to(s, Beat::Ask);
            } else if t > 70.0 {
                w.finish("did not catch up");
            }
        }
        _ => {
            w.does[0] = Does::Follow { gap: 2.0, speed: 2.2, sway: false };
            let near = s.close(0, 4.0);
            if near && w.tap(s, "TAKE THE THANKS") {
                let gift = w.dice.dollars(45, 120);
                w.say(s, 0, "It is not much. It is quite a lot, in fact.");
                w.pay(gift, "From somebody who remembers");
                w.finish("took the thanks");
            } else if near && w.hold(s, "KEEP YOUR MONEY") {
                w.say(s, 0, "Too proud for money! Then take advice: keep your eyes open just now.");
                w.finish_with("asked for nothing", 0, Feeling::Thanks, 0.5);
                if let Some(end) = &mut w.end {
                    end.tip = true;
                }
            } else if t > 45.0 || s.off(0) > 45.0 {
                w.say(s, 0, "In a hurry. The good ones always are.");
                w.finish("no time for thanks");
            }
        }
    }
}

const PEACE: i64 = 60;

pub fn grudge(w: &mut Show, s: &Scene) {
    let t = w.t(s);
    match w.beat {
        Beat::Open | Beat::Ask => {
            w.does[0] = Does::Follow { gap: 2.4, speed: 2.6, sway: false };
            w.does[1] = Does::Follow { gap: 3.2, speed: 2.6, sway: false };
            w.point(s.person(0).at, Sign::Foe);
            if beaten(s, 0) || beaten(s, 1) {
                return w.to(s, Beat::Fight);
            }
            if w.beat == Beat::Open {
                if s.off(0) < 11.0 {
                    w.say(s, 0, grudge_for(w.old.map(|k| k.tale)));
                    w.to(s, Beat::Ask);
                } else if t > 70.0 {
                    w.finish("did not catch up");
                }
                return;
            }
            let near = s.close(0, 5.0);
            if near && s.hero.cash >= PEACE && w.tap(s, format!("SAY SORRY  ${PEACE}")) {
                w.pay(-PEACE, "Sorry");
                w.stand(0, s.hero.at, Pose::Talk);
                w.say(s, 0, "Sorry and sixty. That is all I wanted. The sixty, mostly.");
                w.finish("made up for it");
            } else if t > 7.0 {
                w.say(s, 0, "Then we do it the other way.");
                w.to(s, Beat::Fight);
            }
        }
        _ => {
            if brawl(w, s, &[0, 1], 0.42) {
                let left = w.dice.dollars(25, 60);
                w.pay(left, "They left it lying");
                w.finish("settled it");
            } else if s.off(0) > 60.0 && s.off(1) > 60.0 || t > 90.0 {
                // It is not over. They will be back.
                w.finish_with("the player ran", 0, Feeling::Grudge, 0.5);
            }
        }
    }
}
