//! Every text of the feed and of the people who are filmed. All of it is our own.
//!
//! `{place}` becomes the street, `[a|b]` one of its variants. A post has at most [`LONGEST`] letters.

use crate::{luck::Luck, scene::Sight};

pub const FEED: &str = "Windowsill";
/// So that a post fits the three lines under a list in the smallest picture.
pub const LONGEST: usize = 100;

/// What strangers post about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    Chase,
    Escape,
    Arrest,
    Hospital,
    Crash,
    Blast,
    Shots,
    Robbery,
    CarTaken,
    /// Somebody filmed what the player did.
    Filmed,
    Rain,
    Storm,
    Fog,
    Clear,
    Dawn,
    Dusk,
    Night,
    Blackout,
    LightBack,
    Animal,
    /// Nothing happened. People post anyway.
    Idle,
}

impl Topic {
    pub const ALL: [Topic; 21] = [
        Topic::Chase,
        Topic::Escape,
        Topic::Arrest,
        Topic::Hospital,
        Topic::Crash,
        Topic::Blast,
        Topic::Shots,
        Topic::Robbery,
        Topic::CarTaken,
        Topic::Filmed,
        Topic::Rain,
        Topic::Storm,
        Topic::Fog,
        Topic::Clear,
        Topic::Dawn,
        Topic::Dusk,
        Topic::Night,
        Topic::Blackout,
        Topic::LightBack,
        Topic::Animal,
        Topic::Idle,
    ];

    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Topic::Chase => &[
                "Four police cars just went down {place}. My soup is still shaking.",
                "Whoever is driving on {place}: your indicator is broken. Also everything else.",
                "Chase on {place}! I opened a [window|bag of crisps]. This is my evening now.",
                "The sirens on {place} are in tune today. Somebody has been practising.",
                "That car took the corner at {place} on [two wheels|one wheel and a prayer].",
                "To the driver on {place}: the speed limit is a number, not a dare.",
                "My driving teacher lives on {place}. I heard them scream from here.",
                "They passed me twice on {place}. Either a chase or somebody missed the exit.",
                "Blue lights on my ceiling. Cheaper than a disco.",
                "I waved at the police on {place}. They were busy. Rude, but fair.",
                "Somebody is late for something on {place}. Very, very late.",
                "If the chase could go round {place} once more, my battery is at 80 per cent.",
                "The bus on {place} let the chase go first. That bus lets nobody go first.",
                "Nine sirens and not one of them was the ice cream van.",
            ],
            Topic::Escape => &[
                "Police are looking behind the same bin on {place} for the third time.",
                "They lost them. On {place}. It has two ends.",
                "The sirens stopped. Either it is over or they stopped for lunch.",
                "An officer just asked me which way. I said 'yes'. We were both nervous.",
                "Whoever got away on {place}: you owe me a flower pot.",
                "All quiet on {place}. I put the chair back in the kitchen.",
                "The police drove past slowly, looking [sad|hungry|under a bench].",
                "Gone! Like my deposit.",
            ],
            Topic::Arrest => &[
                "They got them on {place}. Very polite handcuffs.",
                "Arrest on {place}. The police car needed three tries to park for it.",
                "Somebody on {place} is getting a free ride and will not enjoy it.",
                "Got them! says the officer. By the sleeve! says the sleeve.",
                "Caught on {place}, two steps from the bus. The bus was late. Of course it was.",
                "And that is why I [jog|own running shoes|never steal anything].",
                "The end of a chase is mostly paperwork, says the officer on {place}.",
            ],
            Topic::Hospital => &[
                "Ambulance on {place}. Get well soon, whoever you are.",
                "The ambulance crew on {place} are the only calm people in this city.",
                "Bringing soup to the hospital. For everyone. It is a large pot.",
                "To the person from {place}: the nurse says you will walk. Look left first.",
                "Shout-out to the nurse who parks an ambulance better than I park a chair.",
                "If you hear this from a hospital bed: the jelly on Tuesdays is good.",
            ],
            Topic::Crash => &[
                "Big bang on {place}. Everybody out, everybody shouting, everybody fine.",
                "Two cars became one on {place}. Congratulations to the happy couple.",
                "Crash on {place}. The lamp post was [parked legally|innocent].",
                "Somebody braked on {place}. Just a bit later than planned.",
                "They are swapping addresses on {place}. One of them forgot theirs.",
                "New bumper for sale on {place}. Come quickly, it is in the road.",
                "The horn still works. That is about all that works.",
                "I heard it from the third floor. My cat heard it from the bath.",
                "It is [early|not even noon|Tuesday, says the kiosk] and {place} has eaten a car.",
                "'It came out of nowhere,' said the driver, about a building.",
                "If you own a grey door: it is on {place}. The car is further down.",
                "The insurance people on {place} are already smiling.",
                "Everybody on {place} is a crash expert now. We need a bigger pavement.",
                "Do not drive down {place}. Walk. Slowly. Bring a broom.",
            ],
            Topic::Blast => &[
                "WHAT was that. The windows on {place} want to know too.",
                "Boom on {place}. All the car alarms are singing.",
                "My ears are still on {place}. I am home.",
                "Smoke over {place}. Stay away, let the fire crew work.",
                "That was not thunder. Thunder does not smell like tyres.",
                "Everyone on {place} is all right. The bin is not.",
                "I spilled a whole coffee. Is this what they mean by impact?",
                "Dear {place}: once is a surprise, twice is a habit.",
            ],
            Topic::Shots => &[
                "That was not a car door. Stay inside, people of {place}.",
                "Loud bangs near {place}. I am under the table. The dog was here first.",
                "If you are near {place}: go somewhere else. Anywhere. Fast.",
                "Shots on {place}. Shop is shut, lights are off, kettle is on.",
                "I counted the bangs. Then I counted my children. All here.",
                "Keep away from {place}, please. And from my hedge.",
                "Police are on the way to {place}. For once I like the noise.",
            ],
            Topic::Robbery => &[
                "Shop on {place} was robbed. They also took the pen on the string.",
                "Robbery on {place}. The cashier asked if they wanted a receipt.",
                "Somebody robbed the place on {place} and held the door for me on the way out.",
                "The till on {place} is empty. So is mine, but nobody posts about that.",
                "Who robs a shop on {place} before the bread delivery? Amateurs.",
                "They ran out of the shop with a bag. I ran out with an unpaid sandwich. Sorry.",
                "To the robber on {place}: nice [shoes|walk]. We all saw both.",
                "The alarm on {place} has rung since. I know the tune now. I hum it.",
                "The shop on {place} opens again in five minutes. Prices went up in three.",
                "I was in the queue! I had been in the queue for ages!",
                "I dropped my shopping on {place}. The eggs did not make it.",
                "Everybody is fine. The [gum rack|cardboard footballer] is not.",
            ],
            Topic::CarTaken => &[
                "Somebody took a car on {place}. Good luck with the second gear.",
                "Car gone from {place}. There was half a sandwich in it. I want the sandwich.",
                "Has anybody seen a car? It was on {place}. I was in it.",
                "They stole a car on {place} and adjusted the mirror first. A professional.",
                "To whoever took my neighbour's car: it pulls to the left. So does my neighbour.",
                "Stolen on {place}: one car, one umbrella, one library book. Bring the book back.",
                "I left it for one minute. One! All right, twenty.",
                "A thief on {place} just stalled three times. We nearly helped.",
            ],
            Topic::Filmed => &[
                "I filmed it. All of it. Mostly my thumb, but also all of it.",
                "Filmed this on {place}. The police have it already. You are welcome.",
                "I have the face! Well. I have the [back of the head|elbow]. It is a clear elbow.",
                "This just happened on {place}. My hand was shaking. So was the rest of me.",
                "Dear police: see picture. Dear mother: I am fine, I was across the road.",
                "Everybody ran away. I held up my phone. We all have our talents.",
                "Caught on camera on {place}. Does anybody know this coat?",
                "Sent this to the police. They asked for it the right way up.",
            ],
            Topic::Rain => &[
                "Rain. My umbrella is [at work|inside out|with somebody who has a car].",
                "It is raining on {place} only. I checked. I am on {place}.",
                "The sky is doing the dishes.",
                "Free car wash on {place}!",
                "Puddle on {place} has reached the size of my first flat.",
                "Rain again. The pigeons are holding a meeting under my window.",
                "I bought sun cream this morning. You are all welcome.",
                "There are two kinds of people: wet and lying.",
                "My shoes say 'splash' now. They used to say 'water-resistant'.",
                "The gutter on {place} is louder than my upstairs neighbour. I prefer the gutter.",
            ],
            Topic::Storm => &[
                "Thunder! The dog is in the wardrobe. The wardrobe is full. I am in it too.",
                "That lightning hit something. I hope it was my homework.",
                "Got the lightning on the first try. All right, on the fortieth.",
                "The sky has a [loose cable|temper]. Unplug the toaster.",
                "Storm over {place}. My plants have moved in with me.",
                "One, two, thr- okay, that was close.",
                "Whoever is on a roof right now: down. Please.",
                "Every car alarm on {place} says hello to the thunder.",
            ],
            Topic::Fog => &[
                "Fog. I said good morning to a post box on {place}. It was colder than usual.",
                "Somebody has rubbed out the other side of {place}.",
                "Cannot see the tower. Has anyone checked it is still there?",
                "I am at the bus stop. I think. It might be a hedge.",
                "This is a picture of the view. You will have to trust me.",
                "The fog came for a day and is looking at flats.",
                "Drive slowly on {place}. The corners come without warning today.",
            ],
            Topic::Clear => &[
                "The rain has stopped. Everybody pretend to like jogging.",
                "Dry again! I hung up my washing. See you all at the next rain.",
                "Sun is out, and so are the pale legs on {place}.",
                "Everything smells like wet road and good intentions.",
                "The puddles on {place} are the best mirrors I can afford.",
                "Blue sky. Took a picture for the next eleven grey weeks.",
            ],
            Topic::Dawn => &[
                "Good morning from {place}. Only me and the street sweeper. We nodded.",
                "The sun is up. That makes one of us.",
                "Baker on {place} has the lights on. I have a nose. Do the sums.",
                "Early shift. The city looks nice when it is not talking.",
                "Dawn. The gulls have opinions and no volume knob.",
                "If you are up now you are either a baker or in trouble. Good luck to both.",
            ],
            Topic::Dusk => &[
                "The sky over {place} is showing off again.",
                "Orange sky. Orange river. Orange me, but that is the crisps.",
                "The street lights came on one by one. I clapped for each.",
                "Everybody on {place} stopped for the sunset. A car horn counted us in.",
                "Going home time. {place} is full of people who all left early.",
                "Tonight's sunset was free. Quick, before somebody notices.",
            ],
            Topic::Night => &[
                "Cannot sleep. The fridge and I are having a talk.",
                "Midnight on {place}. Someone is learning the trumpet. Someone else is learning to shout.",
                "The last bus has gone. So has my [plan|other shoe].",
                "From up here the city looks like somebody spilled the lights.",
                "Night shift says hello. Day shift says nothing, it is asleep.",
                "Who else is awake? And who ate the good yoghurt?",
                "The fox went over {place} like it pays rent.",
            ],
            Topic::Blackout => &[
                "Power is out on {place}. My neighbours have faces! Who knew.",
                "Everything is dark. I walked into the only door I own.",
                "Blackout! The lift is stuck, I took the stairs, I regret the stairs.",
                "No light on {place}. Ice cream must be eaten NOW. Third floor. Bring a spoon.",
                "I can see stars over {place}. Real ones. There are too many, please check.",
                "Whoever plugged in that [heater|electric organ]: we know.",
                "Candle one: lit. Candle two: is a crayon.",
                "The traffic lights are off and everybody is suddenly polite.",
                "This is a picture of my flat. Use your imagination.",
                "Battery at 9 per cent and I am using it to tell you that.",
            ],
            Topic::LightBack => &[
                "Light is back! Everybody on {place} cheered. The fridge joined in.",
                "Power is back. So is the neighbour's radio. Can we vote on it?",
                "And there was light. And there was my kitchen. Oh no, my kitchen.",
                "All the clocks on {place} say 00:00. I am early for everything.",
                "Electricity is back. Sorry about the ice cream party. No refunds.",
            ],
            Topic::Animal => &[
                "There is {what} on {place}. No, I have not been drinking. Look!",
                "I just saw {what}. It saw me too. We both pretended not to.",
                "{what} on {place}! It crossed at the lights. Better than most of you.",
                "Whose is this? {what}, on {place}, no collar, good posture.",
                "Hello, is that the zoo? Count again.",
                "{what} on {place}, looking for a flat like everybody else.",
                "Nobody will believe me, so here is a picture. You are welcome, science.",
                "Everyone be quiet. {what}. On {place}. I am whispering with my thumbs.",
                "Saw {what} today. It had right of way and it knew it.",
            ],
            Topic::Idle => &[
                "Found one glove on {place}. Left hand. If you have only a right one, call.",
                "The pedestrian button on {place} does nothing. I have been friends with it for years.",
                "Day 41 of asking the kiosk for a bigger cup.",
                "My sourdough is alive. It wants its own room.",
                "Lost: patience. Last seen in the queue on {place}.",
                "Somebody parked across two spaces on {place}. Thinking about it at night.",
                "Reminder: the bench on {place} is freshly painted. Do not ask how I know.",
                "Pigeon stole my chips. Made eye contact. I respect it now.",
                "New sign on {place}. It says 'Sign'. I feel seen.",
                "To the busker on {place}: you know a second song. We believe in you.",
                "My flat has a view of the sea if you remove eleven buildings.",
                "Is it a [cafe|barber shop] or a furniture store? The chairs on {place} will not say.",
                "Selling a bicycle, ridden once, downhill, by accident.",
                "The lift at work said 'please wait'. I felt that.",
                "I pay rent, so technically {place} is a subscription.",
                "Whoever waters the plastic plants on {place}: they look great.",
                "I said 'you too' to a parking meter.",
                "Looking for a flat. Needs: walls. Budget: hope.",
                "The weather lady said 'maybe'. Finally somebody honest.",
                "Three people on {place} just waved at the same taxi. I sell popcorn.",
                "Asked for the bill, got the life story of the fish. Good fish.",
                "My neighbour vacuums at the same time each day. I have set my watch by it.",
                "There is a chair on the pavement on {place}. We take turns. Nobody asks.",
                "If your dog can open doors, please teach it to close them. {place}, number 9.",
            ],
        }
    }
}

/// The names people use on Windowsill.
pub const NAMES: [&str; 40] = [
    "Third Floor Left",
    "Nan Pigeon",
    "Bus Stop Bo",
    "Half a Sandwich",
    "Mostly Awake",
    "The Real Doris",
    "Kettle Whisperer",
    "Quiet Trombone",
    "Lamp Post Fan",
    "Olive from 9B",
    "Wet Socks",
    "Captain Balcony",
    "Two Left Feet",
    "Late Again Lou",
    "Crumb Inspector",
    "Night Baker",
    "Mild Peril",
    "Madam Static",
    "Umbrella Lender",
    "Gull Hater 3",
    "A. Bench",
    "Ask Me About Moss",
    "Roof Ravi",
    "Slow Walker",
    "Puddle Critic",
    "Lost Glove Office",
    "Tuesday Person",
    "Marmalade Dept.",
    "Stairs, Not Lift",
    "Uncle Subwoofer",
    "Fern Mother",
    "Seat 14F",
    "Loud Curtains",
    "Not a Tourist",
    "Tram Romantic",
    "Biscuit Witness",
    "Window Wanda",
    "Kerb Appeal",
    "Third Umbrella",
    "Just Passing",
];

/// Under a posted picture of the player: what the player wrote, and what a stranger answers.
pub fn about(sight: Sight) -> (&'static [&'static str], &'static [&'static str]) {
    match sight {
        Sight::Animal => (
            &["Look who is out for a walk.", "It would not sign a model release."],
            &["Is it somebody's?", "Best thing on here all week.", "It has better hair than me."],
        ),
        Sight::Chase => (
            &["Just another day on {place}.", "They do this every time I go out."],
            &["How are you THIS close?", "Zoom out! Run! Then zoom in again!", "My mother drives like that."],
        ),
        Sight::Lightning => (
            &["Got it!", "One in a million. I took a million."],
            &["Wow. And also: go inside.", "I blinked at the same time. This helps."],
        ),
        Sight::Fire => (
            &["Warm evening on {place}.", "Somebody call somebody."],
            &["Step back! Further! Nice light though.", "I hope everybody got out. And the plants."],
        ),
        Sight::Police => (
            &["Blue is my colour.", "Not for me this time."],
            &["What did you do?", "The light suits {place}."],
        ),
        Sight::Flyer => (
            &["Going up.", "Not a bird."],
            &["I heard that one through two pillows.", "Wave! They like that."],
        ),
        Sight::Wreck => (
            &["Needs a little polish.", "Runs on memories."],
            &["I had one like that. Exactly like that.", "Is the radio for sale?"],
        ),
        Sight::High => (
            &["You can see my rent from here.", "The lift was broken. Worth it."],
            &["My knees went soft looking at this.", "I can see my washing!"],
        ),
        Sight::Sunrise => (
            &["Up before the pigeons.", "The good hour."],
            &["So that is what mornings are for.", "I will see this one at noon."],
        ),
        Sight::Sunset => (
            &["No filter. Well.", "The sky over {place} worked late."],
            &["I was looking at my shoes. Thank you.", "Framed. In my heart. Frames cost money."],
        ),
        Sight::Crowd => (
            &["Everybody came.", "Find the one who is not on the phone."],
            &["I am behind the tall one!", "What are they queueing for? I want it."],
        ),
        Sight::Boat => (
            &["Floats. So far.", "Quay life."],
            &["I get seasick from pictures.", "That boat has seen things. Mostly water."],
        ),
        Sight::Own => (
            &["Me, being here.", "They said show your good side. This is the only one."],
            &["You look like your own lawyer.", "Coat of the week.", "I sat behind you on the bus once."],
        ),
        Sight::Portrait => (
            &["Met this one on {place}.", "A face with a story. I did not ask."],
            &["That is my dentist!", "They look like they know where the good soup is."],
        ),
        Sight::Car => (
            &["Parked with confidence.", "Not mine. Yet."],
            &["My cousin had one. It had my cousin, really.", "That colour is a decision."],
        ),
        Sight::Fog => (
            &["{place}, probably.", "Portrait of nothing much."],
            &["My screen is clean, I checked twice.", "Deep."],
        ),
        Sight::Rain => (
            &["Wet, but with style.", "{place} is having a bath."],
            &["I can hear this picture.", "Your lens is crying."],
        ),
        Sight::Night => (
            &["The city, with the lights left on.", "Late, but so is everybody."],
            &["Go to bed. After one more.", "I think that window is mine. Hello!"],
        ),
        Sight::Street => (
            &["A street. It does its best.", "{place}, as it is."],
            &["I tripped there once.", "Nice kerb.", "Finally somebody shows the drain."],
        ),
    }
}

/// How somebody takes it when a phone points at them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Temper {
    Friendly,
    Shy,
    Grumpy,
    Busy,
    Vain,
    Officer,
    Criminal,
}

impl Temper {
    pub const ALL: [Temper; 7] =
        [Temper::Friendly, Temper::Shy, Temper::Grumpy, Temper::Busy, Temper::Vain, Temper::Officer, Temper::Criminal];

    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Temper::Friendly => &[
                "Hello, Windowsill!",
                "Is this live? Hello, mum!",
                "Do I say cheese? I will say soup.",
                "Send me that one, will you?",
                "Hold on, let me finish the bun.",
            ],
            Temper::Shy => &[
                "Oh no. Please, not the face.",
                "I am not here. You did not see me.",
                "Could you film the pigeon instead?",
                "My hair is not ready for this.",
                "Is there not a wall you can film?",
            ],
            Temper::Grumpy => &[
                "Put that thing away.",
                "Did I say you could film me?",
                "Do I come to your work and film you?",
                "Your arm must be tired. Rest it.",
                "One heart from me: no hearts.",
            ],
            Temper::Busy => &[
                "Not now, I am late.",
                "If this is a survey: no.",
                "I am walking here. Film faster.",
                "Two seconds. That is all you get.",
            ],
            Temper::Vain => &[
                "From the left. My left.",
                "Wait. Chin. Now.",
                "Lower! No, higher! You are not good at this.",
                "Finally. What took you so long?",
                "Make me taller.",
            ],
            Temper::Officer => &[
                "Film all you like. From over there.",
                "Keep back and keep it steady.",
                "Yes, it is a real hat.",
                "I am working. You are in the way of it.",
            ],
            Temper::Criminal => &[
                "Lose that picture. Now.",
                "Point that at somebody else, friend.",
                "Nice phone. Shame if you dropped it.",
                "No pictures. I am camera shy.",
            ],
        }
    }
}

/// Said to the phone while filming a crime.
pub const WITNESS: [&str; 8] = [
    "I am filming this! Everybody can see you!",
    "This is going on Windowsill. And to the police.",
    "Smile! The police will want a good one.",
    "Oh, this is going up. All of it.",
    "Are you seeing this? I am seeing this. Hello, police?",
    "Got it! Got the whole thing!",
    "I have your face, you know! And your shoes!",
    "Hold still, it is blurry! No, do not hold still! Run!",
];

/// Fills the holes and picks the variants. The first letter becomes a capital.
pub fn fill(line: &str, place: &str, what: &str, luck: &mut Luck) -> String {
    let mut out = String::with_capacity(line.len() + place.len());
    let mut rest = line;
    while let Some(at) = rest.find(['{', '[']) {
        out.push_str(&rest[..at]);
        let close = if rest.as_bytes()[at] == b'{' { '}' } else { ']' };
        let end = rest[at..].find(close).map_or(rest.len(), |e| at + e);
        let inside = &rest[at + 1..end];
        match inside {
            "place" => out.push_str(if place.is_empty() { "our street" } else { place }),
            "what" => out.push_str(if what.is_empty() { "something wild" } else { what }),
            _ => {
                let choices = inside.split('|').count();
                out.push_str(inside.split('|').nth(luck.below(choices)).unwrap_or_default());
            }
        }
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    match out.chars().next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().chain(out.chars().skip(1)).collect(),
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Every variant of a line, one after the other.
    fn variants(line: &str) -> BTreeSet<String> {
        (0..40).map(|n| fill(line, "Ledger High Street", "a very small deer", &mut Luck(n))).collect()
    }

    #[test]
    fn about_two_hundred_lines_all_different_that_fit_and_can_be_drawn() {
        let mut all: Vec<&str> = Topic::ALL.iter().flat_map(|t| t.lines()).copied().collect();
        assert!(all.len() >= 180, "{}", all.len());
        for s in Sight::ALL {
            all.extend(about(s).0.iter().chain(about(s).1));
        }
        Temper::ALL.iter().for_each(|t| all.extend(t.lines()));
        all.extend(WITNESS);
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len(), "a line is there twice");
        for line in all {
            for text in variants(line) {
                assert!(text.chars().count() <= LONGEST, "{} letters: {text}", text.chars().count());
                let ok = |c: char| c.is_ascii_alphanumeric() || " .,:;!?'-".contains(c);
                assert!(text.chars().all(ok), "a letter the screen does not know: {text}");
                assert!(!text.starts_with(char::is_lowercase), "{text}");
            }
        }
        assert!(NAMES.iter().all(|n| n.chars().count() <= 18));
    }

    #[test]
    fn holes_are_filled_and_both_variants_come() {
        assert_eq!(fill("On {place}: {what}", "", "", &mut Luck(1)), "On our street: something wild");
        assert_eq!(variants("It is [red|blue]."), BTreeSet::from(["It is red.".into(), "It is blue.".into()]));
        assert_eq!(fill("{what} here.", "", "a goat", &mut Luck(1)), "A goat here.");
        // A forgotten bracket is no reason to fall over.
        assert_eq!(fill("Broken [a|a", "", "", &mut Luck(1)), "Broken a");
    }
}
