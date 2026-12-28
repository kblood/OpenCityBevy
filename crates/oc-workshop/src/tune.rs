//! What can be fitted, what it costs and what it does.

use serde::{Deserialize, Serialize};

/// Letters on a plate.
pub const PLATE: usize = 7;
/// Letters of a name on the sides.
pub const NAME: usize = 12;
/// What a plate can say: the first is a gap.
pub use oc_city::lettering::LETTERS;

/// What is fitted to one car. Each number is a choice of [`Slot::choices`]; 0 is what the works fitted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub engine: u8,
    pub brakes: u8,
    pub tyres: u8,
    pub suspension: u8,
    pub armour: u8,
    pub smoke: u8,
    /// 0 none, else a colour of [`COLOURS`], counted from 1.
    pub second: u8,
    pub pattern: u8,
    #[serde(default, deserialize_with = "read_finish")]
    pub finish: u8,
    #[serde(default, deserialize_with = "crate::decal::read")]
    pub decals: crate::decal::Prints,
    pub wheels: u8,
    pub spoiler: u8,
    pub windows: u8,
    pub horn: u8,
    pub boost: u8,
    pub bumpers: u8,
    pub bonnet: u8,
    pub skirts: u8,
    pub exhaust: u8,
    /// Light under the car: 0 none, else a colour of [`GLOWS`], counted from 1.
    pub glow: u8,
    /// The seats: 0 the works' own, else a colour of [`HIDES`], counted from 1.
    pub interior: u8,
    /// Empty without plates of his own.
    pub plate: String,
    /// His own name on both sides of a van or a lorry, or empty.
    pub name: String,
}

fn read_finish<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(match value.as_u64() {
        Some(1) => 1,
        Some(2) => 2,
        _ => 0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Engine,
    Brakes,
    Tyres,
    Suspension,
    Armour,
    Smoke,
    Paint,
    Second,
    Pattern,
    Wheels,
    Spoiler,
    Windows,
    Plate,
    Horn,
    Finish,
    Decals,
    Boost,
    Bumpers,
    Bonnet,
    Skirts,
    Exhaust,
    Glow,
    Interior,
    Name,
}
/// In the order of the page: how it drives, its colours, its body, and the rest.
pub const SLOTS: [Slot; 24] = [
    Slot::Engine,
    Slot::Boost,
    Slot::Brakes,
    Slot::Tyres,
    Slot::Suspension,
    Slot::Armour,
    Slot::Paint,
    Slot::Finish,
    Slot::Second,
    Slot::Pattern,
    Slot::Decals,
    Slot::Name,
    Slot::Bumpers,
    Slot::Bonnet,
    Slot::Skirts,
    Slot::Spoiler,
    Slot::Exhaust,
    Slot::Wheels,
    Slot::Windows,
    Slot::Glow,
    Slot::Interior,
    Slot::Smoke,
    Slot::Plate,
    Slot::Horn,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Car,
    /// Too tall for a spoiler.
    Lorry,
    Bike,
}

/// What stands on the lift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    pub kind: Kind,
    /// Its colours are not paint: a taxi stays yellow.
    pub livery: bool,
    pub convertible: bool,
    /// The works gave it a wing.
    pub winged: bool,
    /// It has sides that a name can stand on.
    pub sides: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub name: &'static str,
    pub price: i64,
    pub note: &'static str,
}
const fn choice(name: &'static str, price: i64, note: &'static str) -> Choice {
    Choice { name, price, note }
}

const PAINT_PRICE: i64 = 120;
const SECOND_PRICE: i64 = 80;
pub const PLATE_PRICE: i64 = 50;
pub const NAME_PRICE: i64 = 60;

const ENGINE: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Street kit", 140, "Filter and exhaust: 12 % more power"),
    choice("Race kit", 280, "Camshafts and injection: 25 % more power"),
    choice("Full build", 480, "Everything inside is new: 40 % more power"),
];
const BRAKES: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Sport pads", 80, "Stops 8 % harder"),
    choice("Big discs", 150, "Stops 16 % harder"),
    choice("Race brakes", 240, "Stops 25 % harder"),
];
const TYRES: [Choice; 4] = [
    choice("Standard", 0, "Good for every day"),
    choice("Sport", 90, "7 % more grip"),
    choice("Slicks", 160, "15 % more grip when dry, worse than any in the rain"),
    choice("Rain", 90, "Hardly slips on a wet road"),
];
const SUSPENSION: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Lowered", 70, "Sits lower, leans less"),
    choice("Sport", 130, "Low and stiff, turns in quicker"),
    choice("Race", 200, "As low and as stiff as it goes"),
];
const ARMOUR: [Choice; 4] = [
    choice("None", 0, "Bare metal"),
    choice("Door plates", 120, "A fifth less damage, a little slower"),
    choice("Half cage", 240, "A third less damage, slower"),
    choice("Full plating", 400, "Half the damage, and heavy"),
];
const SMOKE: [Choice; 8] = [
    choice("Plain", 0, "What every tyre does"),
    choice("White", 40, "Thick white tyre smoke"),
    choice("Red", 40, "Red tyre smoke"),
    choice("Blue", 40, "Blue tyre smoke"),
    choice("Green", 40, "Green tyre smoke"),
    choice("Amber", 40, "Amber tyre smoke"),
    choice("Violet", 40, "Violet tyre smoke"),
    choice("Black", 40, "Black tyre smoke"),
];
const SMOKES: [u32; 7] = [0xf2f2ee, 0xc23a34, 0x3a68c4, 0x3f9a4e, 0xe0a03a, 0x8a4ab8, 0x26262a];

/// Colours for the body and for the second coat.
/// A save counts them: new ones go to the end.
pub const COLOURS: [(&str, u32); 24] = [
    ("Chalk", 0xe6e2d6),
    ("Graphite", 0x3a3d42),
    ("Midnight", 0x17191e),
    ("Signal red", 0xb3262a),
    ("Rust", 0x9a4a28),
    ("Marigold", 0xd9942a),
    ("Lemon", 0xd8c43c),
    ("Lime", 0x7ea63a),
    ("Pine", 0x24523c),
    ("Lagoon", 0x2c8a96),
    ("Royal", 0x2a4690),
    ("Orchid", 0x8c4a86),
    ("Vanilla", 0xe6d6a4),
    ("Sand", 0xb8a078),
    ("Cocoa", 0x4e3629),
    ("Burgundy", 0x5a1a26),
    ("Coral", 0xd9694f),
    ("Tangerine", 0xd8641e),
    ("Blush", 0xd8a0a6),
    ("Olive", 0x5e6136),
    ("Mint", 0x9ccab0),
    ("Sky", 0x7fb2d2),
    ("Steel", 0x7d8791),
    ("Violet", 0x4f3a86),
];
pub const FADE: u8 = 8;
const PATTERN: [Choice; 9] = [
    choice("Top", 0, "The roof in the second colour"),
    choice("Sills", 40, "The lower half in the second colour"),
    choice("Stripes", 40, "Two stripes from nose to tail"),
    choice("Two tone", 40, "A clean cut across the waist"),
    choice("Offset stripe", 40, "A wide stripe and a thin one on the left"),
    choice("Chequers", 40, "A chequered band on each side"),
    choice("Flames", 40, "Flames licking back from the nose"),
    choice("Camouflage", 40, "Broken patches over the whole car"),
    choice("Fade", 40, "From the first colour at the nose to the second at the tail"),
];
const FINISH: [Choice; 3] = [
    choice("Standard", 0, "Factory polish"),
    choice("Matt", 60, "A soft finish with no reflections"),
    choice("Metallic", 90, "A bright glint in the sun"),
];
const WHEELS: [Choice; 7] = [
    choice("Standard", 0, "As it left the works"),
    choice("Five spokes", 90, "Light alloy, five broad spokes"),
    choice("Black steel", 90, "Plain and tough"),
    choice("Whitewalls", 110, "White rings and chrome caps"),
    choice("Gold mesh", 130, "Fine gold spokes"),
    choice("Deep chrome", 150, "Big and bright"),
    choice("Turbines", 160, "Blades with a coloured edge"),
];
const SPOILER: [Choice; 4] = [
    choice("None", 0, "Clean tail"),
    choice("Lip", 70, "A small edge on the tail"),
    choice("Wing", 100, "Helps the rear wheels hold on"),
    choice("Big wing", 130, "Presses the tail down at speed"),
];
const WINDOWS: [Choice; 3] =
    [choice("Clear", 0, "As it left the works"), choice("Tinted", 50, "Hard to look in"), choice("Limousine", 70, "Nobody looks in")];
const HORN: [Choice; 6] = [
    choice("Standard", 0, "As it left the works"),
    choice("Squeak", 30, "High and silly"),
    choice("Twin tone", 30, "Two notes at once"),
    choice("Low twin", 40, "Two notes, deeper"),
    choice("Lorry", 50, "Makes people jump"),
    choice("Freighter", 60, "Heard across the bay"),
];
const BOOST: [Choice; 4] = [
    choice("None", 0, "Nothing but the engine"),
    choice("One bottle", 120, "Hold {boost}: two seconds of far more power"),
    choice("Two bottles", 220, "Hold {boost}: three and a half seconds"),
    choice("Race system", 350, "Hold {boost}: five seconds, and stronger"),
];
const BUMPERS: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Splitter", 80, "A flat blade under the nose"),
    choice("Street kit", 130, "Deep bumpers in front and behind"),
    choice("Bull bar", 110, "Steel tubes before the nose"),
];
const BONNET: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Vents", 60, "Slots that let the heat out"),
    choice("Scoop", 80, "A wide mouth for cold air"),
    choice("Blower", 140, "The engine looks out of it"),
];
const SKIRTS: [Choice; 3] = [
    choice("Standard", 0, "As it left the works"),
    choice("Blades", 70, "Thin edges between the wheels"),
    choice("Deep", 110, "Hardly a hand of air under the doors"),
];
const EXHAUST: [Choice; 4] = [
    choice("Standard", 0, "As it left the works"),
    choice("Twin pipes", 60, "One on each side"),
    choice("Four pipes", 110, "Two on each side"),
    choice("Side pipes", 90, "Along the sills, before the rear wheels"),
];
const GLOW: [Choice; 8] = [
    choice("None", 0, "Dark under the car"),
    choice("White", 60, "Seen at night"),
    choice("Red", 60, "Seen at night"),
    choice("Blue", 60, "Seen at night"),
    choice("Green", 60, "Seen at night"),
    choice("Amber", 60, "Seen at night"),
    choice("Violet", 60, "Seen at night"),
    choice("Ice", 60, "Seen at night"),
];
const GLOWS: [u32; 7] = [0xf0f0ff, 0xff2a20, 0x2a50ff, 0x28e050, 0xff9a20, 0xb030ff, 0x30e0ff];
const INTERIOR: [Choice; 7] = [
    choice("Standard", 0, "Grey cloth"),
    choice("Black hide", 90, "Smells new"),
    choice("Red hide", 90, "Like a sports car"),
    choice("Tan hide", 90, "Warm and old-fashioned"),
    choice("Cream hide", 90, "Do not eat in here"),
    choice("Blue cloth", 60, "Easy to clean"),
    choice("Green check", 60, "From somebody's sofa"),
];
const HIDES: [u32; 6] = [0x1c1c1f, 0x8c2420, 0x9a6a3c, 0xd8cfb8, 0x2c4478, 0x3c5a40];
const PRINTS: [Choice; 2] = [choice("None", 0, "Remove the decal"), choice("Decal", crate::decal::PRICE, "One design per panel")];
const PLATES: [Choice; 1] = [choice("Plates", PLATE_PRICE, "Up to seven letters and numbers")];

const NAMES: [Choice; 1] = [choice("Name", NAME_PRICE, "Up to twelve letters and numbers on both sides")];

impl Slot {
    pub fn name(self) -> &'static str {
        match self {
            Slot::Engine => "Engine",
            Slot::Brakes => "Brakes",
            Slot::Tyres => "Tyres",
            Slot::Suspension => "Suspension",
            Slot::Armour => "Armour",
            Slot::Smoke => "Tyre smoke",
            Slot::Paint => "Paint",
            Slot::Second => "Second colour",
            Slot::Pattern => "Pattern",
            Slot::Wheels => "Wheels",
            Slot::Spoiler => "Spoiler",
            Slot::Windows => "Windows",
            Slot::Plate => "Number plates",
            Slot::Horn => "Horn",
            Slot::Decals => "Decals",
            Slot::Finish => "Finish",
            Slot::Boost => "Boost",
            Slot::Bumpers => "Bumpers",
            Slot::Bonnet => "Bonnet",
            Slot::Skirts => "Side skirts",
            Slot::Exhaust => "Exhaust",
            Slot::Glow => "Light under the car",
            Slot::Interior => "Seats",
            Slot::Name => "Name on the sides",
        }
    }
    pub fn note(self) -> &'static str {
        match self {
            Slot::Engine => "More power",
            Slot::Brakes => "Stops shorter",
            Slot::Tyres => "Grip, dry or wet",
            Slot::Suspension => "Lower, stiffer, flatter in the bends",
            Slot::Armour => "Crashes and shots do less",
            Slot::Smoke => "The colour of a burnout",
            Slot::Paint => "The whole body",
            Slot::Second => "Choose a colour, then a pattern",
            Slot::Pattern => "Where the second colour goes",
            Slot::Wheels => "Seven sorts of rims",
            Slot::Spoiler => "Holds the tail down at speed",
            Slot::Windows => "Darker glass",
            Slot::Plate => "Your own words",
            Slot::Horn => "Sound it here and hear it",
            Slot::Decals => "Numbers, drawings and your own words",
            Slot::Finish => "How the paint catches the light",
            Slot::Boost => "More power for a few seconds. It fills itself again",
            Slot::Bumpers => "What meets the wall first",
            Slot::Bonnet => "Vents, a scoop or a blower",
            Slot::Skirts => "Makes it look lower",
            Slot::Exhaust => "Bright pipes",
            Slot::Glow => "Colours the road at night",
            Slot::Interior => "What you sit on",
            Slot::Name => "Whose van it is, for all to read",
        }
    }
    /// Whether it can be fitted to this one.
    pub fn fits(self, to: Subject) -> bool {
        let bike = to.kind == Kind::Bike;
        match self {
            Slot::Suspension | Slot::Armour | Slot::Wheels | Slot::Windows | Slot::Boost | Slot::Glow | Slot::Interior => !bike,
            Slot::Bumpers | Slot::Bonnet | Slot::Skirts | Slot::Exhaust => to.kind == Kind::Car,
            Slot::Decals => to.kind == Kind::Car && !to.livery,
            Slot::Pattern | Slot::Finish => !bike && !to.livery,
            Slot::Paint | Slot::Second => !to.livery,
            Slot::Name => to.sides,
            Slot::Spoiler => to.kind == Kind::Car && !to.winged,
            _ => true,
        }
    }
    /// Without its paints, which are [`COLOURS`].
    fn table(self) -> &'static [Choice] {
        match self {
            Slot::Engine => &ENGINE,
            Slot::Brakes => &BRAKES,
            Slot::Tyres => &TYRES,
            Slot::Suspension => &SUSPENSION,
            Slot::Armour => &ARMOUR,
            Slot::Smoke => &SMOKE,
            Slot::Pattern => &PATTERN,
            Slot::Wheels => &WHEELS,
            Slot::Spoiler => &SPOILER,
            Slot::Windows => &WINDOWS,
            Slot::Plate => &PLATES,
            Slot::Horn => &HORN,
            Slot::Decals => &PRINTS,
            Slot::Finish => &FINISH,
            Slot::Boost => &BOOST,
            Slot::Bumpers => &BUMPERS,
            Slot::Bonnet => &BONNET,
            Slot::Skirts => &SKIRTS,
            Slot::Exhaust => &EXHAUST,
            Slot::Glow => &GLOW,
            Slot::Interior => &INTERIOR,
            Slot::Name => &NAMES,
            Slot::Paint | Slot::Second => &[],
        }
    }
    /// All that can be chosen, for paint in the order of [`COLOURS`].
    pub fn choices(self) -> Vec<Choice> {
        let colours = |price, note| COLOURS.iter().map(move |c| choice(c.0, price, note));
        match self {
            Slot::Paint => colours(PAINT_PRICE, "The whole body").collect(),
            Slot::Second => {
                let mut all = vec![choice("None", 0, "One colour is enough")];
                all.extend(colours(SECOND_PRICE, "Over the first colour"));
                all
            }
            _ => self.table().to_vec(),
        }
    }
    fn count(self) -> u8 {
        match self {
            Slot::Second => COLOURS.len() as u8 + 1,
            _ => self.table().len() as u8,
        }
    }
}

/// What a tuned car does differently: factors to what its model does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub power: f32,
    /// Of the tyres, already with the rain.
    pub grip: f32,
    /// How hard it can brake.
    pub bite: f32,
    /// How quickly the tyres answer the steering.
    pub stiff: f32,
    /// How far the body leans.
    pub lean: f32,
}
impl Default for Drive {
    fn default() -> Drive {
        Drive { power: 1.0, grip: 1.0, bite: 1.0, stiff: 1.0, lean: 1.0 }
    }
}

/// How much grip every tyre loses on a road under water: core takes this off for all cars.
pub const WET_LOSS: f32 = 0.3;

impl Tune {
    /// The number fitted in a slot. Paint and plates have none.
    pub fn get(&self, slot: Slot) -> u8 {
        self.field(slot).copied().unwrap_or(0)
    }
    pub fn set(&mut self, slot: Slot, to: u8) {
        if let Some(field) = self.field_mut(slot) {
            *field = to.min(slot.count().saturating_sub(1));
        }
    }
    fn field(&self, slot: Slot) -> Option<&u8> {
        Some(match slot {
            Slot::Engine => &self.engine,
            Slot::Brakes => &self.brakes,
            Slot::Tyres => &self.tyres,
            Slot::Suspension => &self.suspension,
            Slot::Armour => &self.armour,
            Slot::Smoke => &self.smoke,
            Slot::Second => &self.second,
            Slot::Pattern => &self.pattern,
            Slot::Wheels => &self.wheels,
            Slot::Spoiler => &self.spoiler,
            Slot::Windows => &self.windows,
            Slot::Horn => &self.horn,
            Slot::Finish => &self.finish,
            Slot::Boost => &self.boost,
            Slot::Bumpers => &self.bumpers,
            Slot::Bonnet => &self.bonnet,
            Slot::Skirts => &self.skirts,
            Slot::Exhaust => &self.exhaust,
            Slot::Glow => &self.glow,
            Slot::Interior => &self.interior,
            Slot::Paint | Slot::Plate | Slot::Name | Slot::Decals => return None,
        })
    }
    fn field_mut(&mut self, slot: Slot) -> Option<&mut u8> {
        Some(match slot {
            Slot::Engine => &mut self.engine,
            Slot::Brakes => &mut self.brakes,
            Slot::Tyres => &mut self.tyres,
            Slot::Suspension => &mut self.suspension,
            Slot::Armour => &mut self.armour,
            Slot::Smoke => &mut self.smoke,
            Slot::Second => &mut self.second,
            Slot::Pattern => &mut self.pattern,
            Slot::Wheels => &mut self.wheels,
            Slot::Spoiler => &mut self.spoiler,
            Slot::Windows => &mut self.windows,
            Slot::Horn => &mut self.horn,
            Slot::Finish => &mut self.finish,
            Slot::Boost => &mut self.boost,
            Slot::Bumpers => &mut self.bumpers,
            Slot::Bonnet => &mut self.bonnet,
            Slot::Skirts => &mut self.skirts,
            Slot::Exhaust => &mut self.exhaust,
            Slot::Glow => &mut self.glow,
            Slot::Interior => &mut self.interior,
            Slot::Paint | Slot::Plate | Slot::Name | Slot::Decals => return None,
        })
    }
    pub fn is_standard(&self) -> bool {
        *self == Tune::default()
    }
    /// A loaded one: nothing that does not exist.
    pub fn tidy(mut self) -> Tune {
        if self.finish >= Slot::Finish.count() {
            self.finish = 0;
        }
        if self.pattern >= Slot::Pattern.count() {
            self.pattern = 0;
        }
        for slot in SLOTS {
            self.set(slot, self.get(slot));
        }
        self.plate = plate(&self.plate);
        self.name = inscription(&self.name, NAME);
        self
    }

    /// `wet` is how wet the road is, 0 to 1; `speed` in m/s, for what the air does to a wing.
    pub fn drive(&self, wet: f32, speed: f32) -> Drive {
        let pick = |table: [f32; 4], i: u8| table[i.min(3) as usize];
        let (dry, loss) = [(1.0, WET_LOSS), (1.07, WET_LOSS), (1.15, 0.52), (1.02, 0.1)][self.tyres.min(3) as usize];
        let wet = wet.clamp(0.0, 1.0);
        // A wing adds nothing at a crawl and all it can at 180 km/h.
        let wing = pick([0.0, 0.01, 0.03, 0.05], self.spoiler) * (speed.abs() / 50.0).min(1.0);
        Drive {
            power: pick([1.0, 1.12, 1.25, 1.4], self.engine) * pick([1.0, 0.98, 0.96, 0.93], self.armour),
            grip: dry * (1.0 - loss * wet) / (1.0 - WET_LOSS * wet) + wing,
            bite: pick([1.0, 1.08, 1.16, 1.25], self.brakes),
            stiff: pick([1.0, 1.08, 1.18, 1.3], self.suspension),
            lean: pick([1.0, 0.8, 0.6, 0.45], self.suspension),
        }
    }
    /// What is left of the damage of a crash or a shot.
    pub fn plating(&self) -> f32 {
        [1.0, 0.8, 0.66, 0.5][self.armour.min(3) as usize]
    }
    /// How much lower the body sits, metres.
    pub fn drop(&self) -> f32 {
        [0.0, 0.03, 0.045, 0.06][self.suspension.min(3) as usize]
    }
    pub fn smoke_colour(&self) -> Option<u32> {
        SMOKES.get((self.smoke as usize).checked_sub(1)?).copied()
    }
    /// What a boost gives while it burns: for how many seconds, and times the engine's force.
    pub fn boost(&self) -> Option<(f32, f32)> {
        [(2.0, 1.6), (3.5, 1.6), (5.0, 1.85)].get((self.boost as usize).checked_sub(1)?).copied()
    }
    pub fn glow_colour(&self) -> Option<u32> {
        GLOWS.get((self.glow as usize).checked_sub(1)?).copied()
    }
    pub fn hide(&self) -> Option<u32> {
        HIDES.get((self.interior as usize).checked_sub(1)?).copied()
    }
    pub fn second_colour(&self) -> Option<u32> {
        COLOURS.get((self.second as usize).checked_sub(1)?).map(|c| c.1)
    }
    /// Name of the loop, pitch and loudness.
    pub fn horn_sound(&self) -> Option<(&'static str, f32, f32)> {
        const HORNS: [(&str, f32, f32); 5] = [
            ("horn_high", 1.5, 0.8),
            ("horn_dual", 1.12, 0.95),
            ("horn_dual", 0.8, 1.0),
            ("horn_deep", 0.8, 1.1),
            ("horn_deep", 0.56, 1.2),
        ];
        HORNS.get((self.horn as usize).checked_sub(1)?).copied()
    }
}

/// What the stamping machine makes of a text: capitals and numbers, seven at most, no gaps at the ends.
pub fn plate(text: &str) -> String {
    inscription(text, PLATE)
}
fn inscription(text: &str, most: usize) -> String {
    let letters = text.chars().map(|c| c.to_ascii_uppercase()).filter(|c| LETTERS.contains(*c));
    letters.take(most).collect::<String>().trim().to_string()
}
/// The place of a colour in [`COLOURS`].
pub fn colour_index(paint: u32) -> Option<usize> {
    COLOURS.iter().position(|c| c.1 == paint)
}
