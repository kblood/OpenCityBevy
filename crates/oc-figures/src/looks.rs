//! Who a person is to the eye: size, age, hair and clothes, all from the role and a seed. Soldiers and gangs bring their own colours.

use crate::{
    more::{Feet, More},
    sculpt::{rgb, shade},
};

/// The roles of the contract, as far as clothes know them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Player,
    Civilian,
    Officer,
    Criminal,
    Medic,
    Firefighter,
    Shopkeeper,
    Builder,
}
impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Player, Kind::Civilian, Kind::Officer, Kind::Criminal, Kind::Medic, Kind::Firefighter, Kind::Shopkeeper, Kind::Builder];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Cut {
    Bald,
    Buzz,
    Short,
    Quiff,
    Bob,
    Long,
    Ponytail,
    Bun,
    Afro,
    /// A crest from the brow to the neck.
    Mohawk,
    /// Shaved over one ear, long over the other.
    Sidecut,
    Braids,
    Topknot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HatShape {
    Cap,
    Beanie,
    /// Stiff, with a band and a peak.
    Peaked,
    Helmet,
    /// Round and low over the ears, with a cloth cover and a band.
    Field,
    Sun,
    Bucket,
    /// Wide and flat with a short peak.
    Flat,
    /// Felt, with a brim all round.
    Brimmed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hat {
    pub shape: HatShape,
    pub colour: u32,
    pub band: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Top {
    Tee,
    /// A tee with a collar.
    Polo,
    Sweater,
    /// Thin and close, with long sleeves.
    Swim,
    Tank,
    /// Tucked in, long sleeves, a collar.
    Shirt,
    /// Open over a shirt.
    Jacket,
    Hoodie,
    Suit,
    /// Sleeveless and padded, over a shirt.
    Vest,
    Coat,
    Dress,
    /// A shirt with shoulder tabs, a tie and a belt with a holster.
    Uniform,
    /// A work jacket with bright bands.
    Turnout,
    /// A closed padded vest with pouches over a field shirt, and high boots.
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Legs {
    Trousers,
    Shorts,
    Skirt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Extra {
    Backpack,
    /// Large, with a roll on top.
    Pack,
    Apron,
    Satchel,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Looks {
    /// 1 is 1.78 m.
    pub size: f32,
    pub woman: bool,
    /// 0 thin, 0.4 ordinary, 1 heavy.
    pub build: f32,
    /// How bent an old back is, 0 to 1.
    pub stoop: f32,
    pub skin: u32,
    pub hair: u32,
    pub cut: Cut,
    pub beard: bool,
    pub glasses: Option<u32>,
    /// Over the eyes, instead of glasses.
    pub goggles: Option<u32>,
    pub hat: Option<Hat>,
    pub top: Top,
    pub cloth: u32,
    /// The shirt under a jacket, and collars.
    pub under: u32,
    /// Stripes, bands, ties and tabs.
    pub trim: u32,
    pub legs: Legs,
    pub leg_cloth: u32,
    pub shoe: u32,
    pub sole: u32,
    pub extra: Option<(Extra, u32)>,
    /// Steps a little longer or shorter than others.
    pub gait: f32,
    pub more: More,
}

/// On whoever wears diving gear: over any clothes, on land and in boats as well, but not in cars. The mask is on the face under water
/// and on the forehead otherwise. With nothing in it nothing is worn. **Core** writes it for the player from the water crate's `Dive`.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Diver {
    /// One tank with its straps, or two, and the mask.
    pub tank: bool,
    pub twins: bool,
    /// Instead of the clothes.
    pub suit: bool,
    pub fins: bool,
    /// On the band of the mask, over the right temple.
    pub lamp: bool,
}

/// What a soldier wears, on whoever has it. All colours are `0xrrggbb`; there is no insignia, only a dash and a dot in `trim`.
/// **Core** copies it from the army's `Soldier::uniform`, field by field: the names are the same.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldDress {
    pub helmet: u32,
    pub helmet_band: u32,
    pub vest: u32,
    pub shirt: u32,
    pub trousers: u32,
    pub trim: u32,
    pub boots: u32,
    pub soles: u32,
    pub pack: Option<u32>,
    pub goggles: Option<u32>,
}

/// SplitMix64, so that a seed always gives the same person.
struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1u32 << 24) as f32
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    fn odds(&mut self, chance: f32) -> bool {
        self.unit() < chance
    }
    fn of<T: Copy>(&mut self, list: &[T]) -> T {
        list[(self.roll() >> 8) as usize % list.len()]
    }
}

const SKINS: [u32; 9] = [0xf0c8a8, 0xe6b594, 0xdca47e, 0xc98f6b, 0xb67b55, 0x9c6644, 0x7d4f34, 0x613c29, 0x4a2e22];
const HAIRS: [u32; 7] = [0x1d1a1c, 0x2c2019, 0x3a2a22, 0x573a24, 0x7a5130, 0xa9743a, 0xcfa75c];
const GREYS: [u32; 3] = [0x8b8a88, 0xb4b2ae, 0xd6d4cf];
const DYES: [u32; 4] = [0x9c3b2e, 0x3f6fae, 0xc05a8a, 0x3f9a78];
const CLOTHS: [u32; 16] = [
    0xb8453a, 0xd98a2b, 0xe2c04c, 0x6f9a4a, 0x2f7f6b, 0x3f86a8, 0x3c5a99, 0x6a4f9a, 0xb06a93, 0x8a5a3c, 0xe9e2cf, 0xc9ccd0, 0x7c8590,
    0x46505c, 0x2c323c, 0x9a3550,
];
const LIGHTS: [u32; 6] = [0xe9e2cf, 0xdfe6ec, 0xf0ead8, 0xc7d8e6, 0xe8d3c6, 0xcfe0cb];
const DARKS: [u32; 6] = [0x2c323c, 0x3a3430, 0x33405a, 0x3d3a45, 0x29423f, 0x4a2f33];
const DENIMS: [u32; 4] = [0x35496b, 0x4a648c, 0x26334b, 0x5e7694];
const PLAINS: [u32; 6] = [0x35496b, 0x26334b, 0x4b4a46, 0x7a6a50, 0x2a2b30, 0x5a5f52];
const SHOES: [(u32, u32); 6] =
    [(0x2a2b30, 0xd8d4c8), (0xe4e1d8, 0xf2efe6), (0x5a3b28, 0x2a1d16), (0xa8433a, 0xe9e2cf), (0x3c5a99, 0xe9e2cf), (0x1c1c20, 0x1c1c20)];
/// The yellow of uniforms and bands in this city.
pub const PALE_YELLOW: u32 = 0xe8d98a;

impl Looks {
    pub fn new(kind: Kind, seed: u32) -> Looks {
        let mut d = Dice(u64::from(seed) << 8 | kind as u64);
        if kind == Kind::Player {
            return player(seed, &mut d);
        }
        let mut l = anybody(&mut d);
        match kind {
            Kind::Player | Kind::Civilian => {}
            Kind::Officer => {
                (l.top, l.cloth, l.under, l.trim) = (Top::Uniform, 0x5a7896, 0x23283a, PALE_YELLOW);
                (l.legs, l.leg_cloth, l.shoe, l.sole) = (Legs::Trousers, 0x23283a, 0x1c1c20, 0x1c1c20);
                l.hat = d.odds(0.75).then_some(Hat { shape: HatShape::Peaked, colour: 0x23283a, band: PALE_YELLOW });
                working(&mut l, &mut d);
            }
            Kind::Medic => {
                (l.top, l.cloth, l.under, l.trim) = (Top::Turnout, 0x2f8f8a, 0xf0ead8, 0xf2efe6);
                (l.legs, l.leg_cloth, l.shoe, l.sole) = (Legs::Trousers, 0x24504f, 0x1c1c20, 0xd8d4c8);
                l.hat = d.odds(0.3).then_some(Hat { shape: HatShape::Cap, colour: 0x24504f, band: 0xf2efe6 });
                working(&mut l, &mut d);
            }
            Kind::Firefighter => {
                (l.top, l.cloth, l.under, l.trim) = (Top::Turnout, 0x8a6a3e, 0x2a2b30, 0xe9dc4a);
                (l.legs, l.leg_cloth, l.shoe, l.sole) = (Legs::Trousers, 0x6e5432, 0x1c1c20, 0x3a3a3e);
                l.hat = Some(Hat { shape: HatShape::Helmet, colour: 0xb5372a, band: 0xe9dc4a });
                working(&mut l, &mut d);
            }
            Kind::Builder => {
                // A hi-vis vest over a plain shirt, a yellow hard hat, ordinary trousers and boots.
                (l.top, l.cloth, l.under, l.trim) = (Top::Vest, 0xf08a1e, d.of(&LIGHTS), 0xe9e2cf);
                (l.legs, l.leg_cloth, l.shoe, l.sole) = (Legs::Trousers, d.of(&PLAINS), 0x3a2a1c, 0x1c1c20);
                l.hat = Some(Hat { shape: HatShape::Helmet, colour: 0xf2c230, band: 0xf2c230 });
                working(&mut l, &mut d);
            }
            Kind::Shopkeeper => {
                (l.top, l.cloth, l.under) = (d.of(&[Top::Shirt, Top::Tee]), d.of(&LIGHTS), d.of(&LIGHTS));
                (l.legs, l.leg_cloth) = (Legs::Trousers, d.of(&PLAINS));
                l.extra = Some((Extra::Apron, d.of(&[0x2f5d4a, 0x7a2f38, 0x2e3e60, 0x4a4038])));
                l.hat = None;
            }
            Kind::Criminal => {
                l.top = d.of(&[Top::Hoodie, Top::Hoodie, Top::Jacket, Top::Tank, Top::Vest]);
                (l.cloth, l.under) = (d.of(&[0x2c2b30, 0x3a2f3f, 0x4a2a2a, 0x2f3a34, 0x24262c]), d.of(&[0x8b8a88, 0x5a2320, 0x1c1c20]));
                l.trim = l.cloth;
                (l.legs, l.leg_cloth) = (Legs::Trousers, d.of(&[0x26334b, 0x2a2b30, 0x3a3f38]));
                (l.stoop, l.extra) = (0.0, None);
                l.hat = match d.unit() {
                    u if u < 0.35 => Some(Hat { shape: HatShape::Beanie, colour: d.of(&[0x1c1c20, 0x5a2320, 0x2f3a34]), band: 0x1c1c20 }),
                    u if u < 0.55 => Some(Hat { shape: HatShape::Cap, colour: 0x1c1c20, band: 0x5a2320 }),
                    _ => None,
                };
            }
        }
        l
    }
}

impl Looks {
    /// The same person as a soldier.
    pub fn in_field_dress(self, d: &FieldDress) -> Looks {
        Looks {
            stoop: 0.0,
            build: self.build.min(0.7),
            hat: Some(Hat { shape: HatShape::Field, colour: d.helmet, band: d.helmet_band }),
            goggles: d.goggles,
            top: Top::Field,
            cloth: d.vest,
            under: d.shirt,
            trim: d.trim,
            legs: Legs::Trousers,
            leg_cloth: d.trousers,
            shoe: d.boots,
            sole: d.soles,
            extra: d.pack.map(|colour| (Extra::Pack, colour)),
            ..self
        }
    }

    /// The same person in a diver's suit. What they had on their back stays ashore, and so does the hat.
    pub fn in_diving_suit(self) -> Looks {
        const RUBBER: u32 = 0x2a3135;
        Looks {
            build: self.build.min(0.7),
            hat: None,
            goggles: None,
            glasses: None,
            top: Top::Swim,
            cloth: RUBBER,
            under: RUBBER,
            trim: 0xe3b32a,
            legs: Legs::Trousers,
            leg_cloth: RUBBER,
            shoe: 0x1d2225,
            sole: 0x15191b,
            extra: None,
            ..self
        }
    }

    /// The same person dressed to run: a shirt in their colour, shorts and bright shoes, nothing on the back and the hair tied.
    pub fn in_running_clothes(self) -> Looks {
        let pick = (self.cloth ^ (self.cloth >> 9)) as usize;
        Looks {
            build: self.build.min(0.7),
            stoop: 0.0,
            cut: if matches!(self.cut, Cut::Long | Cut::Bob) { Cut::Ponytail } else { self.cut },
            hat: self.hat.filter(|h| h.shape == HatShape::Cap),
            top: if self.woman { Top::Tank } else { Top::Tee },
            trim: self.cloth,
            legs: Legs::Shorts,
            leg_cloth: [0x23262e, 0x33405a, 0x4b4a46][pick % 3],
            shoe: [0xe2653a, 0x3fb8a0, 0xe9dc4a, 0xd84f7a][pick % 4],
            sole: 0xf2efe6,
            extra: None,
            ..self
        }
    }

    /// The same person dressed for snow: thin things and suits make room for a coat, a jacket, a hood or wool, nobody shows a leg, and
    /// most have bright wool on the head and round the neck, which one sees from across the street.
    pub fn in_winter_clothes(self) -> Looks {
        const WOOL: [u32; 7] = [0xc23b32, 0xe0b23c, 0x2f7fa0, 0xe9e2cf, 0x3f8a55, 0x8a4a86, 0x2c323c];
        const WARM: [u32; 8] = [0x8a6f4c, 0x46505c, 0x2c323c, 0x7a3b3b, 0x55614a, 0xc2b08c, 0x33405a, 0x9a3550];
        let pick = (self.cloth ^ (self.cloth >> 9) ^ (self.leg_cloth >> 3)) as usize;
        let thin = matches!(self.top, Top::Tee | Top::Polo | Top::Tank | Top::Swim | Top::Shirt | Top::Dress);
        let top = match self.top {
            _ if thin => [Top::Coat, Top::Jacket, Top::Coat, Top::Hoodie, Top::Sweater, Top::Coat, Top::Jacket][pick % 7],
            Top::Suit => Top::Coat,
            other => other,
        };
        // Wool and hoods come in the colour they had on; over a coat's collar that shows as the shirt.
        let cloth = if thin && matches!(top, Top::Coat | Top::Jacket) { WARM[pick / 5 % WARM.len()] } else { self.cloth };
        let wool = |k: usize| WOOL[(pick / 7 + k) % WOOL.len()];
        let hat = match self.hat {
            Some(h) if h.shape == HatShape::Beanie => Some(h),
            _ if !(pick / 49).is_multiple_of(8) => Some(Hat { shape: HatShape::Beanie, colour: wool(0), band: wool(0) }),
            _ => None,
        };
        Looks {
            hat,
            top,
            cloth,
            under: if thin { self.cloth } else { self.under },
            trim: if thin { cloth } else { self.trim },
            legs: Legs::Trousers,
            leg_cloth: if self.legs == Legs::Trousers { self.leg_cloth } else { PLAINS[pick % PLAINS.len()] },
            more: More {
                feet: Feet::default(),
                scarf: (!(pick / 11).is_multiple_of(4)).then(|| wool(3)),
                gloves: Some(0x2a2b30),
                ..self.more
            },
            ..self
        }
    }

    /// The same person in the colours of a gang, all of a gang alike: bare heads go with a jacket and tie, a bright hat is the cap
    /// to a work shirt, a dark one the beanie to a hood.
    pub fn in_colours(self, top: u32, legs: u32, hat: Option<u32>) -> Looks {
        let bright = |c: u32| rgb(c).iter().map(|v| u32::from(*v)).sum::<u32>() > 3 * 90;
        let (cut, under, shape) = match hat {
            None => (Top::Suit, 0xf0ead8, HatShape::Cap),
            Some(c) if bright(c) => (Top::Shirt, top, HatShape::Cap),
            Some(_) => (Top::Hoodie, top, HatShape::Beanie),
        };
        Looks {
            stoop: 0.0,
            hat: hat.map(|colour| Hat { shape, colour, band: shade(colour, 0.8) }),
            top: cut,
            cloth: top,
            under,
            trim: if hat.is_none() { legs } else { top },
            legs: Legs::Trousers,
            leg_cloth: legs,
            shoe: shade(legs, 0.6),
            sole: 0x1c1c20,
            extra: None,
            ..self
        }
    }
}

/// At work nobody is old, and hair is tied or cut and not dyed.
fn working(l: &mut Looks, d: &mut Dice) {
    l.stoop = 0.0;
    l.extra = None;
    l.build = l.build.min(0.7);
    if DYES.contains(&l.hair) {
        l.hair = d.of(&HAIRS[..3]);
    }
    if matches!(l.cut, Cut::Long | Cut::Afro | Cut::Quiff) {
        l.cut = if l.woman { d.of(&[Cut::Ponytail, Cut::Bun]) } else { Cut::Short };
    }
}

fn anybody(d: &mut Dice) -> Looks {
    let woman = d.odds(0.5);
    let age = 18.0 + 62.0 * d.unit().powf(1.4);
    let size = if woman { d.between(0.88, 0.985) } else { d.between(0.945, 1.065) } - 0.02 * ((age - 60.0) / 20.0).max(0.0);
    let skin = d.of(&SKINS);
    let hair = if age > 62.0 || age > 45.0 && d.odds(0.5) {
        d.of(&GREYS)
    } else if d.odds(0.03) {
        d.of(&DYES)
    } else if SKINS[4..].contains(&skin) {
        d.of(&HAIRS[..3])
    } else {
        d.of(&HAIRS)
    };
    let cut = if woman {
        d.of(&[Cut::Bob, Cut::Long, Cut::Long, Cut::Ponytail, Cut::Bun, Cut::Short, Cut::Afro])
    } else if age > 40.0 && d.odds(0.3) {
        Cut::Bald
    } else {
        d.of(&[Cut::Short, Cut::Short, Cut::Buzz, Cut::Quiff, Cut::Short, Cut::Afro])
    };
    let top = if woman {
        d.of(&[Top::Tee, Top::Shirt, Top::Jacket, Top::Dress, Top::Dress, Top::Hoodie, Top::Coat, Top::Tank, Top::Suit])
    } else {
        d.of(&[Top::Tee, Top::Tee, Top::Shirt, Top::Jacket, Top::Hoodie, Top::Suit, Top::Vest, Top::Coat, Top::Jacket])
    };
    let mut l = Looks {
        size,
        woman,
        build: (0.35 + 0.35 * (d.unit() + d.unit() - 1.0) + 0.3 * d.unit() * (age / 60.0)).clamp(0.0, 1.0),
        stoop: ((age - 62.0) / 16.0).clamp(0.0, 1.0),
        skin,
        hair,
        cut,
        beard: !woman && !DYES.contains(&hair) && d.odds(0.25),
        glasses: d.odds(if age > 50.0 { 0.35 } else { 0.12 }).then_some(0x1c1c20),
        goggles: None,
        hat: None,
        top,
        cloth: d.of(&CLOTHS),
        under: d.of(&LIGHTS),
        trim: 0,
        legs: Legs::Trousers,
        leg_cloth: if d.odds(0.6) { d.of(&DENIMS) } else { d.of(&PLAINS) },
        shoe: 0,
        sole: 0,
        extra: None,
        gait: d.between(0.94, 1.06),
        more: More::default(),
    };
    (l.shoe, l.sole) = d.of(&SHOES);
    match top {
        Top::Suit => {
            l.cloth = d.of(&DARKS);
            (l.leg_cloth, l.trim) = (l.cloth, d.of(&CLOTHS));
            (l.shoe, l.sole) = d.of(&[SHOES[2], SHOES[5]]);
        }
        Top::Coat => l.cloth = d.of(&[0x8a6f4c, 0x46505c, 0x2c323c, 0x7a3b3b, 0x55614a, 0xc2b08c]),
        Top::Dress => l.legs = Legs::Skirt,
        Top::Tee | Top::Tank if d.odds(0.35) => {
            l.legs = if woman && d.odds(0.5) { Legs::Skirt } else { Legs::Shorts };
            l.leg_cloth = d.of(&CLOTHS);
        }
        Top::Shirt if woman && d.odds(0.4) => l.legs = Legs::Skirt,
        _ => {}
    }
    if l.trim == 0 {
        l.trim = if d.odds(0.25) { d.of(&LIGHTS) } else { l.cloth };
    }
    if top != Top::Suit && d.odds(0.16) {
        let shape = d.of(&[HatShape::Cap, HatShape::Cap, HatShape::Beanie, HatShape::Sun]);
        let colour = if shape == HatShape::Sun { 0xd9c48f } else { d.of(&CLOTHS) };
        l.hat = Some(Hat { shape, colour, band: d.of(&DARKS) });
    }
    if d.odds(0.2) {
        l.extra = Some(if woman || top == Top::Suit {
            (Extra::Satchel, d.of(&[0x5a3b28, 0x2c323c, 0x9a3550]))
        } else {
            (Extra::Backpack, d.of(&CLOTHS))
        });
    }
    l
}

/// One fixed face; the seed picks the clothes. Seed 0 is how the game starts.
fn player(seed: u32, d: &mut Dice) -> Looks {
    let mut l = Looks {
        size: 0.99,
        woman: false,
        build: 0.4,
        stoop: 0.0,
        skin: 0xc98f6b,
        hair: 0x3a2a22,
        cut: Cut::Short,
        beard: false,
        glasses: None,
        goggles: None,
        hat: None,
        top: Top::Jacket,
        cloth: 0xd98a2b,
        under: 0x2f4b57,
        trim: 0xe9e2cf,
        legs: Legs::Trousers,
        leg_cloth: 0x35496b,
        shoe: 0x2a2b30,
        sole: 0xd8d4c8,
        extra: None,
        gait: 1.0,
        more: More::default(),
    };
    if seed != 0 {
        l.top = d.of(&[Top::Jacket, Top::Tee, Top::Hoodie, Top::Shirt, Top::Suit, Top::Vest, Top::Coat, Top::Tank]);
        l.cloth = if l.top == Top::Suit { d.of(&DARKS) } else { d.of(&CLOTHS) };
        (l.under, l.trim) = (d.of(&LIGHTS), if d.odds(0.5) { d.of(&LIGHTS) } else { l.cloth });
        l.leg_cloth = if l.top == Top::Suit { l.cloth } else { d.of(&[DENIMS, [0x4b4a46, 0x7a6a50, 0x2a2b30, 0x5a5f52]].concat()) };
        (l.shoe, l.sole) = d.of(&SHOES);
        if l.top == Top::Tee && d.odds(0.4) {
            l.legs = Legs::Shorts;
        }
        if l.top != Top::Suit && d.odds(0.35) {
            let shape = d.of(&[HatShape::Cap, HatShape::Beanie]);
            l.hat = Some(Hat { shape, colour: d.of(&CLOTHS), band: d.of(&DARKS) });
        }
        l.glasses = d.odds(0.25).then_some(0x1c1c20);
    }
    l
}
