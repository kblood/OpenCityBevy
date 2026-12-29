//! Talking with people in the street: whom the crowd puts before the player, what they know of the city, and what comes of it.

use bevy::prelude::*;
use oc_chat::wants::{self as chat, Kind, Known, Order, Place, Someone, Stranger, Street, Tip};
use oc_economy::{garage::GARAGES, respray, shops};
use oc_hideouts::layout::LAYOUTS;
use oc_hud::wants::SetMarker;
use oc_people::wants::{How, Meeting, Met, Sort, Treat};

fn someone(m: Met) -> Someone {
    let kind = match m.sort {
        Sort::Commuter => Kind::Careful,
        Sort::Student => Kind::Curious,
        Sort::Regular => Kind::Bold,
        Sort::Shopper => Kind::Timid,
    };
    Someone { who: Entity::from_bits(m.id), is: Stranger { kind, nerve: m.nerve, seed: m.seed } }
}

/// Who is beside the player.
pub fn street(meeting: Res<Meeting>, mut street: ResMut<Street>) {
    let near = meeting.0;
    street.set_if_neq(Street {
        facing: near.facing.map(someone),
        listens: near.listens.map(Entity::from_bits),
        pair: near.pair.map(|(a, b)| (someone(a), someone(b))),
        ahead: near.ahead.map(someone),
    });
}

/// What they are to do, and the places they tell of.
pub fn outcome(
    mut bids: MessageReader<chat::Bid>,
    mut marks: MessageReader<chat::MarkMap>,
    mut treat: MessageWriter<Treat>,
    mut marker: MessageWriter<SetMarker>,
) {
    for b in bids.read() {
        let how = match b.order {
            Order::Listen(seconds) => How::Listen(seconds),
            Order::Leave => How::Leave,
            Order::StepBack => How::StepBack,
            Order::Flee => How::Flee,
            Order::ComeAt => How::ComeAt,
        };
        treat.write(Treat { who: b.who, how });
    }
    marker.write_batch(marks.read().map(|m| SetMarker(Some(m.0))));
}

/// What one can ask the way to, and what people have heard.
pub fn known() -> Known {
    use shops::Kind::*;
    let want = |kind| {
        Some(match kind {
            Burgers | Diner | Pizza => "Something to eat",
            Market | Corner => "A shop",
            Pharmacy => "A pharmacy",
            Clothes => "New clothes",
            Barber => "A haircut",
            Guns => "A gun shop",
            Pawn => "A pawnbroker",
            Jeweller => "A jeweller",
            Dealer => "A car to buy",
            Broker => "A boat or a plane",
            TowLot => "The tow lot",
            _ => return None,
        })
    };
    let shops = shops::SHOPS.iter().filter_map(|s| Some(Place { want: want(s.kind)?, name: s.name.into(), at: s.counter }));
    let garages = GARAGES.iter().filter(|g| !g.with_home).map(|g| Place { want: "A garage", name: g.name.into(), at: g.door });
    use oc_police::wants::{STATION, STATION_ACROSS};
    let station = |name: &str, at: Vec3| Place { want: "The police", name: name.into(), at: Vec2::new(at.x, at.z) };
    let stations = [station("The station downtown", STATION.0), station("The station at Harrow Point", STATION_ACROSS.0)];
    let hideouts = LAYOUTS.iter().map(|h| Tip {
        text: format!("People with bad manners meet at {}. {}. I walk round it.", h.name, h.group.name),
        at: Some(Vec2::new(h.at.x, h.at.z)),
    });
    let plain = |text: &str| Tip { text: text.into(), at: None };
    let more = [
        Tip { text: "They respray cars, no questions, and the police lose interest. I'll mark it.".into(), at: Some(respray::BAY.at) },
        Tip { text: "Slant is not the only one with a spray gun. There is a workshop in Midrise, one in the Corridor and one out in the Suburbs.".into(), at: None },
        plain("Parked cars: the quiet ones have no alarm. So I'm told. By a friend."),
        plain("If the police lose sight of you, stay out of it until they give up. I read that."),
        plain("Put on other clothes and nobody knows you. My uncle has done it for years."),
        Tip {
            text: "They rent horses by the day out south-west, at the Loose Rein. Mine brought itself back. I took the bus.".into(),
            at: Some(Vec2::new(oc_horses::places::GATE.x, oc_horses::places::GATE.z)),
        },
        plain("Tills are fullest late in the day. I used to work at one."),
    ];
    Known { places: shops.chain(garages).chain(stations).collect(), tips: hideouts.chain(more).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_know_the_city() {
        let known = known();
        assert_eq!(known.tips.len(), LAYOUTS.len() + 7);
        // Each tip fits the small picture's note.
        for t in &known.tips {
            assert!(t.text.len() < 130, "{t:?}");
        }
        let wants = oc_chat::talk::nearest(&known.places, Vec2::new(90.0, 100.0));
        // One row for each thing, and so few that the menu holds them.
        assert!((10..=13).contains(&wants.len()), "{}", wants.len());
        assert!(wants.iter().any(|p| p.want == "New clothes" && p.name == "Thread & Tack"));
        assert!(wants.iter().any(|p| p.want == "Something to eat" && p.at.x < 130.0));
    }
}
