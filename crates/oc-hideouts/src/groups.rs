//! The groups that own the hideouts: how they look, how they talk and how they fight. All of them are invented.

/// A group and its temper.
#[derive(Debug)]
pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether the name stands for many: the Stewards are, the Tide is.
    pub many: bool,
    pub top: u32,
    pub legs: u32,
    pub hat: Option<u32>,
    /// Seconds they talk to a stranger who does nothing before they fight.
    pub patience: f32,
    /// How well they shoot and strike, 0 to 1.
    pub skill: f32,
    /// Seconds they look for somebody they have lost.
    pub search: f32,
    /// How long they remember: days until half of a grudge is gone.
    pub memory: f32,
    pub lines: Lines,
}

/// What they say. A few of each, so that it does not become a song.
#[derive(Debug)]
pub struct Lines {
    pub curious: &'static [&'static str],
    pub nothing: &'static [&'static str],
    /// To a stranger, one after the other, while the patience lasts.
    pub warn: &'static [&'static str],
    pub seen: &'static [&'static str],
    pub lost: &'static [&'static str],
    pub body: &'static [&'static str],
    pub call: &'static [&'static str],
    pub dark: &'static [&'static str],
    pub hunt: &'static [&'static str],
    /// A rumour about a place, sent to the player's phone. `{}` is the name of the place.
    pub rumour: &'static str,
}

pub static GROUPS: [Group; 3] = [
    Group {
        id: "courtesy",
        name: "The Courtesy",
        many: false,
        top: 0xc9b78f,
        legs: 0x5b4c3c,
        hat: None,
        patience: 3.0,
        skill: 0.35,
        search: 32.0,
        memory: 4.0,
        lines: Lines {
            curious: &["Hello? How may I help you?", "One moment, please.", "Is that a customer?"],
            nothing: &["Nobody. I shall note it down.", "Our mistake. Carry on."],
            warn: &["Good evening. We are closed.", "Kindly leave, with our compliments."],
            seen: &["We have a complaint!", "Colleagues! A difficult customer!"],
            lost: &["Please stay where you are, wherever that is.", "We only want your feedback!"],
            body: &["Colleague down! That is not courteous!"],
            call: &["Yes, hello, we need more staff."],
            dark: &["Who turned the lights off? Politely, please."],
            hunt: &["About your visit. We have some follow-up questions."],
            rumour: "They say the Courtesy keeps its collection money at {}. Bring gloves, not flowers.",
        },
    },
    Group {
        id: "tide",
        name: "The Tide",
        many: false,
        top: 0x2c3e5a,
        legs: 0x30343a,
        hat: Some(0x1f2a3c),
        patience: 0.0,
        skill: 0.5,
        search: 45.0,
        memory: 8.0,
        lines: Lines {
            curious: &["Quiet.", "Something moved.", "Wait."],
            nothing: &["A gull.", "Back to work. We are late."],
            warn: &[],
            seen: &["There.", "Company. Finish it quietly."],
            lost: &["Spread out. No shouting.", "Check the crates."],
            body: &["One of ours is down."],
            call: &["Send the van. Now, not at ten."],
            dark: &["Light is gone. Somebody look."],
            hunt: &["You owe the harbour something."],
            rumour: "A load came in for the Tide. It sleeps at {} until the next boat.",
        },
    },
    Group {
        id: "stewards",
        name: "The Civic Stewards",
        many: true,
        top: 0xe8e8e2,
        legs: 0x2f4a38,
        hat: Some(0x4f8a57),
        patience: 6.0,
        skill: 0.6,
        search: 38.0,
        memory: 6.0,
        lines: Lines {
            curious: &["Is there a visitor?", "Do you have an appointment?", "I heard something without a permit."],
            nothing: &["No visitor. I will file it.", "All in order."],
            warn: &["Please fill in form one.", "And this is form two.", "This is the third form."],
            seen: &["Trespasser! Section four!", "Non-compliance! Non-compliance!"],
            lost: &["You are only making the form longer!", "Search by the plan, please."],
            body: &["A steward is down! Everybody up!"],
            call: &["Requesting additional stewards. Yes, I have the number."],
            dark: &["The lamps are off. Was that scheduled?"],
            hunt: &["You left without signing out."],
            rumour: "The Stewards count their money at {}. They count it twice, so there must be a lot.",
        },
    },
];

impl Group {
    pub fn index(&self) -> usize {
        GROUPS.iter().position(|g| g.id == self.id).unwrap_or(0)
    }

    /// What the player reads on finding a place of theirs.
    pub fn found_at(&self, place: &str) -> String {
        format!("{place}: {} {} here", self.name, if self.many { "are" } else { "is" }).to_uppercase()
    }
}
/// One of a list, by any number.
pub fn pick(lines: &[&'static str], n: u32) -> Option<&'static str> {
    (!lines.is_empty()).then(|| lines[n as usize % lines.len()])
}
