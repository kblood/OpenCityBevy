//! The words. Whoever speaks picks by their seed, so that the same person never answers the same question in two ways.

use crate::talk::Kind;

/// Four answers, by the kind of person: careful, curious, bold, timid.
type ByKind = [&'static [&'static str]; 4];

pub static HELLO: ByKind = [
    &["Yes? I have two minutes.", "Good day. Can I help you?", "If it is quick, yes."],
    &["Oh, hi! What's up?", "Hey. Nice shoes. What is it?", "Hi! Are you from here?"],
    &["What.", "You want something?", "Go on, then."],
    &["Oh! You startled me. Yes?", "Hello... do I know you?", "Yes, dear?"],
];
pub static PRAISED: ByKind = [
    &["That is kind. Nobody says that before lunch.", "Thank you. I ironed it myself."],
    &["Ha! You too. That made my day.", "Aw, thanks! I'm telling everyone."],
    &["Hm. You're all right.", "Flattery. Keep going."],
    &["Oh, how nice of you! People are nicer than the news says.", "Me? Oh. Thank you, dear."],
];
pub static PRAISED_AGAIN: ByKind = [
    &["Yes, you said. Are you selling something?"],
    &["Okay, now it's getting weird."],
    &["Enough. What do you want?"],
    &["That's very kind. I should be going, though."],
];
pub static INSULTED: ByKind = [
    &["I will not listen to that. Good day.", "How rude. I have a train to miss."],
    &["Wow. Who hurt you?", "That's going in my diary. Bye."],
    &["Say that again. Slowly.", "You picked the wrong pavement."],
    &["Oh! There is no need for that!", "Please, just leave me alone!"],
];
pub static CROSS: &[&str] = &["After what you just said? No.", "I don't think we are talking any more."];
pub static WANTED: &[&str] = &["You're the one the police want! Stay away!", "I saw nothing. I know nothing. Goodbye!"];
pub static LOST: &[&str] = &["No idea. I only came here for the parking.", "Couldn't say. I follow the person in front of me."];
pub static NO_NEWS: &[&str] =
    &["That's all I know.", "Nothing more. I don't work for the paper.", "Ask somebody with a dog. They know everything."];
pub static BYE: ByKind = [&["Good day."], &["See you around!"], &["Right."], &["Goodbye, dear. Mind the traffic."]];

/// Small talk that fits any day.
pub static SMALL: &[&str] = &[
    "They fined my neighbour for a hedge. It was not even his hedge.",
    "I signed something last week. I hope it was the gas bill.",
    "Best pie in town is at the Marrow Diner. Don't tell them I counted the cherries.",
    "Everybody in Midrise seems to owe somebody money this year.",
    "I bought a car once. It was repossessed before it was delivered.",
    "My landlord raised the rent and painted the door. I liked the old door.",
    "The Stewards measured my balcony. Twice.",
    "I keep every receipt. You never know who asks.",
    "If you want to feel rich, look at the boats. If you want to feel poor, too.",
    "There used to be a cinema there. Now there is a sign about a cinema.",
    "My sister works at the bank. She says the pens are the best part.",
    "I have lived here twenty years and the lift has worked for nine.",
];
pub static SMALL_RAIN: &[&str] = &[
    "Lovely weather. For the lake.",
    "The forecast said dry. The forecast lives indoors.",
    "Mind the cars, they slide about like soap in this.",
];
pub static SMALL_NIGHT: &[&str] = &[
    "Late, isn't it? I like the city better when it is quiet.",
    "I only came out for milk. That was three hours ago.",
    "Walk where the lamps are. That's what I do.",
];
pub static SMALL_MORNING: &[&str] = &["Too early for me. I am only awake on the outside.", "If I miss this bus I shall call it a walk."];

/// Said to somebody who stays close behind: the first word, and the last.
pub static BEHIND: ByKind = [
    &["Excuse me, are you following me?"],
    &["Hey, do we know each other?"],
    &["You're walking on my shadow, friend."],
    &["Is... is somebody there?"],
];
pub static BEHIND_LAST: ByKind = [
    &["That's enough. I'm crossing the street."],
    &["Okay, not funny. I'm off."],
    &["Right. Let's talk about it."],
    &["Leave me alone! Help!"],
];

/// What two people say to each other, turn by turn.
pub static OVERHEARD: &[&[&str]] = &[
    &["They took his car back at breakfast.", "Did he owe much?", "Eleven dollars. And the toast."],
    &["The Courtesy sent me a birthday card.", "That's nice!", "It had an invoice in it."],
    &["I'm never lending him money again.", "You said that in March.", "I meant it in March as well."],
    &["Is it true about the bank?", "What about the bank?", "I hoped you would know."],
    &["She bought a boat.", "Can she sail?", "She can wave."],
    &["The Stewards want a permit for my window box.", "How big is it?", "It's a mug."],
    &["Did you hear the sirens last night?", "Every night. I sleep badly without them."],
    &["I've started running.", "Where to?", "Away, mostly."],
    &["He parks like he's angry with the kerb.", "He is. They have history."],
    &["My loan has a loan now.", "They grow up so fast."],
    &["I saw lights under the water off the beach.", "Fish?", "Fish don't use torches."],
    &["Never pay for parking at the lock-ups.", "Why, is it free?", "No. You just never see the car again."],
    &["What does Fairweather actually build?", "Models of buildings."],
    &["My therapist says I should talk more.", "And?", "And nothing."],
    &["I'd leave this town.", "You've been saying that since school.", "The traffic is terrible."],
    &["They say there's money hidden all over town.", "Then why are you out here with me?"],
];
