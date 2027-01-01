//! The player's look: the shops and homes open the wardrobe, the figures draw what is worn, the HUD shows the mirror, and the
//! police, the people, the shops and the hideouts hear what there is to see.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::{Clock, Player};
use oc_economy::wants as economy;
use oc_figures::{
    looks::{Cut, Hat, HatShape, Kind, Legs, Looks, Top},
    mirror::{View, picture},
    more::{Beard, Feet, Frames, Mask, More, Tattoo},
    sculpt::{Shape, shade},
    wants::Wears,
};
use oc_hideouts::{groups::GROUPS, wants::Disguise};
use oc_hud::{pages::Picture, party::INKS, wants as hud};
use oc_net::seam::Side;
use oc_wardrobe::wants::{self as wardrobe, Cloth, Ink, Sewn, Shown};
use std::sync::Arc;

pub struct WardrobeJoin;
impl Plugin for WardrobeJoin {
    fn build(&self, app: &mut App) {
        let group = |g: &oc_hideouts::groups::Group| wardrobe::Livery { id: g.id, name: g.name, top: g.top, legs: g.legs, hat: g.hat };
        app.insert_resource(wardrobe::Liveries(GROUPS.iter().map(group).collect()));
        app.add_systems(Update, (ask, part, wear, impress, glass).in_set(Between::Begin));
    }
}

fn ask(mut asked: MessageReader<economy::Dress>, mut open: MessageWriter<wardrobe::Open>) {
    open.write_batch(asked.read().map(|d| match d {
        economy::Dress::Clothes => wardrobe::Open::Shop,
        economy::Dress::Barber => wardrobe::Open::Barber,
        economy::Dress::Home => wardrobe::Open::Home,
        economy::Dress::Unmask => wardrobe::Open::Unmask,
    }));
}

fn part(step: Res<oc_missions::wants::Step>, mut part: ResMut<wardrobe::Part>) {
    if part.mission != step.mission || part.goal != step.goal {
        *part = wardrobe::Part { mission: step.mission.clone(), goal: step.goal };
    }
}

fn wear(mut commands: Commands, worn: Res<wardrobe::Worn>, side: Res<Side>, players: Query<(Entity, Option<&Wears>), With<Player>>) {
    for (player, wears) in &players {
        if wears.is_none() || worn.is_changed() || side.is_changed() {
            commands.entity(player).try_insert(Wears(told_apart(&worn.0, *side)));
        }
    }
}

/// Among friends, whoever still has the top and jacket they began with wears a jacket in the colour of their name and map mark, so
/// that they can be told apart. Chosen clothes stay as they are, and so does everything when playing alone.
fn told_apart(s: &Shown, side: Side) -> Looks {
    let number = match side {
        Side::Alone => return looks(s),
        Side::Host => 0,
        Side::Guest(n) => usize::from(n),
    };
    let first = wardrobe::Worn::default().0;
    let mut out = looks(s);
    if (s.top, s.over) == (first.top, first.over) {
        let [r, g, b, _] = INKS[number % INKS.len()];
        out.cloth = u32::from_be_bytes([0, r, g, b]);
    }
    out
}

fn impress(
    made: Res<wardrobe::Impression>,
    mut police: ResMut<oc_police::wants::Appearance>,
    mut people: ResMut<oc_people::wants::Masked>,
    mut shops: ResMut<economy::Masked>,
    mut gangs: ResMut<Disguise>,
) {
    if !made.is_changed() {
        return;
    }
    let m = made.marks;
    police.0 = Some(oc_police::wants::Clothes { top: m.top, legs: m.legs, head: m.head, masked: m.masked });
    people.0 = m.masked;
    shops.0 = m.masked;
    gangs.0 = made.guise;
}

/// Pictures a second in the mirror, and seconds for one turn.
const RATE: f64 = 12.0;
const TURN: f64 = 9.0;

/// The body in the mirror, sewn once for each thing tried on.
#[derive(Default)]
struct Sewing {
    of: Option<(wardrobe::Tried, Shape)>,
    since: f64,
    drawn: f64,
}

fn glass(
    clock: Res<Clock>,
    mirror: Res<wardrobe::Mirror>,
    screen: Res<hud::HudPicture>,
    mut shown: ResMut<hud::Mirror>,
    mut sewing: Local<Sewing>,
) {
    let Some(tried) = mirror.0 else {
        if shown.0.is_some() {
            (shown.0, *sewing) = (None, Sewing::default());
        }
        return;
    };
    let s = &mut *sewing;
    let new = s.of.as_ref().is_none_or(|(t, _)| *t != tried);
    if new {
        if s.of.is_none() {
            s.since = clock.seconds;
        }
        s.of = Some((tried, oc_figures::body::near(&looks(&tried.shown))));
    }
    if !new && (clock.seconds - s.drawn).abs() < 1.0 / RATE {
        return;
    }
    s.drawn = clock.seconds;
    let Some((_, body)) = &s.of else { return };
    let high = (screen.size.y.max(180) as usize - 16).min(216);
    let wide = high * 9 / 16;
    let time = clock.seconds - s.since;
    // A head sways, as the back of it says little; a body goes round, beginning a little from the side.
    let (yaw, view) = if tried.near {
        ((time * 0.9).sin() * 0.95, View::Head)
    } else {
        ((time / TURN).fract() * std::f64::consts::TAU + 0.35, View::Whole)
    };
    shown.0 = Some(Arc::new(Picture { wide, high, dots: picture(body, yaw as f32, wide, high, view) }));
}

/// The wardrobe's words in cloth of the figures. The body, the face and the size are the player's own and stay.
fn looks(s: &Shown) -> Looks {
    let outer = s.over.unwrap_or(s.top);
    let top = match outer.sewn {
        Sewn::Sleeveless => Top::Tank,
        Sewn::Polo => Top::Polo,
        Sewn::Shirt => Top::Shirt,
        Sewn::Sweater => Top::Sweater,
        Sewn::Hoodie => Top::Hoodie,
        Sewn::Dress | Sewn::LongDress => Top::Dress,
        Sewn::Jacket => Top::Jacket,
        Sewn::Suit => Top::Suit,
        Sewn::Vest => Top::Vest,
        Sewn::Coat => Top::Coat,
        Sewn::Swim => Top::Swim,
        _ => Top::Tee,
    };
    let legs = match s.legs.sewn {
        Sewn::Shorts => Legs::Shorts,
        Sewn::Skirt | Sewn::LongSkirt => Legs::Skirt,
        _ => Legs::Trousers,
    };
    let hat = |c: Cloth| {
        let shape = match c.sewn {
            Sewn::Beanie => HatShape::Beanie,
            Sewn::Bucket => HatShape::Bucket,
            Sewn::Straw => HatShape::Sun,
            Sewn::Flat => HatShape::Flat,
            Sewn::Felt => HatShape::Brimmed,
            _ => HatShape::Cap,
        };
        Hat { shape, colour: c.main, band: c.second }
    };
    let mask = s.mask.map(|c| {
        let mask = match c.sewn {
            Sewn::Knitted => Mask::Knitted,
            Sewn::Painted => Mask::Painted,
            _ => Mask::Cloth,
        };
        (mask, c.main)
    });
    let frames = s.glasses.map(|c| {
        let frames = match c.sewn {
            Sewn::Round => Frames::Round,
            Sewn::Dark => Frames::Dark,
            Sewn::Wide => Frames::Wide,
            _ => Frames::Reading,
        };
        (frames, c.main)
    });
    // A knitted hood lies close: no hair and no beard under it.
    let hood = matches!(mask, Some((Mask::Knitted, _)));
    let (beard, more_beard) = match s.beard {
        _ if hood => (false, None),
        wardrobe::Beard::None => (false, None),
        wardrobe::Beard::Stubble => (false, Some(Beard::Stubble)),
        wardrobe::Beard::Moustache => (false, Some(Beard::Moustache)),
        wardrobe::Beard::Goatee => (false, Some(Beard::Goatee)),
        wardrobe::Beard::Full => (true, None),
        wardrobe::Beard::Long => (true, Some(Beard::Long)),
    };
    let cut = match s.cut {
        _ if hood => Cut::Bald,
        wardrobe::Cut::Short => Cut::Short,
        wardrobe::Cut::Buzz => Cut::Buzz,
        wardrobe::Cut::Shaved => Cut::Bald,
        wardrobe::Cut::Quiff => Cut::Quiff,
        wardrobe::Cut::Bob => Cut::Bob,
        wardrobe::Cut::Long => Cut::Long,
        wardrobe::Cut::Ponytail => Cut::Ponytail,
        wardrobe::Cut::Bun => Cut::Bun,
        wardrobe::Cut::Afro => Cut::Afro,
        wardrobe::Cut::Mohawk => Cut::Mohawk,
        wardrobe::Cut::Sidecut => Cut::Sidecut,
        wardrobe::Cut::Braids => Cut::Braids,
        wardrobe::Cut::Topknot => Cut::Topknot,
    };
    let more = More {
        mask,
        frames,
        feet: match s.shoes.sewn {
            Sewn::HighShoe => Feet::High,
            Sewn::Boots => Feet::Boots,
            Sewn::Sandals => Feet::Sandals,
            _ => Feet::Plain,
        },
        beard: more_beard,
        tattoos: s.arms.map(|ink| match ink {
            Ink::None => None,
            Ink::Bands => Some(Tattoo::Bands),
            Ink::Waves => Some(Tattoo::Waves),
            Ink::Checks => Some(Tattoo::Checks),
            Ink::Vine => Some(Tattoo::Vine),
            Ink::Full => Some(Tattoo::Full),
        }),
        stripes: outer.striped.then_some(outer.second),
        long: s.legs.sewn == Sewn::LongSkirt,
        pockets: s.legs.sewn == Sewn::Cargo,
        bib: s.legs.sewn == Sewn::Bib,
        ..More::default()
    };
    Looks {
        hair: s.hair,
        cut,
        beard,
        glasses: None,
        hat: s.hat.map(hat),
        top,
        cloth: outer.main,
        under: if s.over.is_some() { s.top.main } else { shade(outer.main, 0.85) },
        trim: outer.second,
        legs,
        leg_cloth: s.legs.main,
        shoe: s.shoes.main,
        sole: s.shoes.second,
        more,
        ..Looks::new(Kind::Player, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friends_in_the_clothes_they_began_with_get_a_jacket_of_their_own_colour() {
        let first = wardrobe::Worn::default().0;
        let alone = told_apart(&first, Side::Alone);
        assert_eq!(alone, looks(&first));
        let cloths = [Side::Host, Side::Guest(1), Side::Guest(2), Side::Guest(3)].map(|side| told_apart(&first, side).cloth);
        for (n, cloth) in cloths.iter().enumerate() {
            assert!(!cloths[n + 1..].contains(cloth));
        }
        let mut chosen = first;
        chosen.top.main ^= 0x101010;
        assert_eq!(told_apart(&chosen, Side::Guest(1)), looks(&chosen));
    }

    #[test]
    fn the_first_clothes_are_the_look_the_game_always_began_with() {
        assert_eq!(looks(&wardrobe::Worn::default().0), Looks::new(Kind::Player, 0));
    }

    #[test]
    fn the_wardrobe_and_the_police_count_a_likeness_alike() {
        let parts = [(0xd98a2b, 3), (0xcf8230, 3), (0xcf8230, 1), (0x35496b, 3), (0x35496b, 100)];
        let all = || parts.into_iter().flat_map(|top| parts.into_iter().map(move |legs| (top, legs)));
        for ((top, legs), (head, old)) in all().flat_map(|a| all().map(move |b| (a, b))) {
            let (a, b) =
                (wardrobe::Marks { top, legs, head, masked: false }, wardrobe::Marks { top: old, legs: old, head: old, masked: true });
            let theirs = |m: wardrobe::Marks| oc_police::wants::Clothes { top: m.top, legs: m.legs, head: m.head, masked: m.masked };
            assert_eq!(a.like(&b), theirs(a).like(&theirs(b)));
        }
        assert_eq!(oc_wardrobe::codes::FITS, oc_police::likeness::FITS);
    }
}
