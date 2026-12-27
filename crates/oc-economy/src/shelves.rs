//! Goods one takes off the shelf: where they lie in each kind of shop. The insides of the buildings show them there, with a price.

use crate::{
    goods::{self, Goods},
    house::{Faces, ahead},
    shops::{Kind, Shop},
};
use glam::Vec2;

/// One sort of goods: where its front is, across to the right and in from the front wall as in [`crate::house::Thing`].
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub good: &'static str,
    pub at: Vec2,
    pub faces: Faces,
    /// Over the floor.
    pub up: f32,
}
const fn spot(good: &'static str, across: f32, deep: f32, faces: Faces) -> Spot {
    Spot { good, at: Vec2::new(across, deep), faces, up: 1.12 }
}
/// On a stand of fruit.
const fn heap(good: &'static str, across: f32, deep: f32) -> Spot {
    Spot { up: 0.93, ..spot(good, across, deep, Faces::Door) }
}

/// A sales floor. Shops of one kind are all alike, so it is written down once.
#[derive(Debug)]
pub struct Floor {
    /// Where the customer stands at the counter: across and deep.
    counter: Vec2,
    pub spots: &'static [Spot],
}
const fn floor(across: f32, deep: f32, spots: &'static [Spot]) -> Floor {
    Floor { counter: Vec2::new(across, deep), spots }
}

/// Wren Corner Market.
static CORNER: Floor = floor(
    0.0,
    2.641,
    &[
        heap("apple", -4.8, 6.55),
        spot("bread_loaf", -9.165, 4.0, Faces::Right),
        spot("first_aid", -9.165, 9.0, Faces::Right),
        spot("snack_bar", 0.485, 8.0, Faces::Right),
        spot("tin_beans", -0.485, 8.0, Faces::Left),
        spot("sandwich", 8.565, 5.0, Faces::Left),
        spot("water_bottle", 8.565, 8.0, Faces::Left),
    ],
);
/// The large grocers.
static HALL: Floor = floor(
    -22.0,
    3.385,
    &[
        heap("apple", 9.0, 4.55),
        spot("bread_loaf", -8.015, 16.0, Faces::Right),
        spot("snack_bar", 5.185, 16.0, Faces::Right),
        spot("tin_beans", -17.915, 16.0, Faces::Right),
        spot("water_bottle", -14.615, 16.0, Faces::Right),
        spot("first_aid", -1.415, 16.0, Faces::Right),
        spot("sandwich", 0.915, 16.0, Faces::Left),
    ],
);
static STATION: Floor = floor(
    8.0,
    1.193,
    &[
        spot("crisps", -0.115, 4.4, Faces::Right),
        spot("snack_bar", -0.115, 6.4, Faces::Right),
        spot("tin_beans", -2.915, 5.0, Faces::Right),
        spot("bandage", -2.915, 7.4, Faces::Right),
        spot("sandwich", 0.4, 13.045, Faces::Door),
        spot("water_bottle", -1.6, 13.045, Faces::Door),
    ],
);
static CHEMIST: Floor = floor(
    -1.0,
    3.885,
    &[
        spot("bandage", -3.63, 1.7, Faces::Right),
        spot("painkillers", -3.63, 3.9, Faces::Right),
        spot("antiseptic", 3.63, 1.7, Faces::Left),
        spot("first_aid", 3.63, 3.9, Faces::Left),
    ],
);
static CELLAR: Floor = floor(
    0.0,
    12.716,
    &[
        spot("crisps", -4.93, 2.6, Faces::Right),
        spot("water_bottle", -4.93, 5.2, Faces::Right),
        spot("snack_bar", 4.93, 2.6, Faces::Left),
        spot("sandwich", 4.93, 5.2, Faces::Left),
    ],
);

/// How far from the goods one stands to take them.
const STANDS: f32 = 0.62;

impl Shop {
    /// The sales floor of a shop where one takes things oneself.
    pub fn floor(&self) -> Option<&'static Floor> {
        Some(match self.kind {
            Kind::Market if self.id == "market" => &CORNER,
            Kind::Market => &HALL,
            Kind::Corner | Kind::Fuel => &STATION,
            Kind::Pharmacy => &CHEMIST,
            Kind::Liquor => &CELLAR,
            _ => return None,
        })
    }
    /// 1 when the front looks to +z, -1 when it looks to -z: the keeper stands further in than the customer.
    pub(crate) fn out(&self) -> f32 {
        if self.keeper.y > self.counter.y { -1.0 } else { 1.0 }
    }
    /// A place in the world, as across and deep.
    pub fn inside(&self, p: Vec2) -> Option<Vec2> {
        let out = self.out();
        self.floor().map(|f| f.counter + (p - self.counter) * Vec2::new(out, -out))
    }
    fn place(&self, f: &Floor, p: Vec2) -> Vec2 {
        let out = self.out();
        self.counter + (p - f.counter) * Vec2::new(out, -out)
    }
    /// Where one stands to take this, and the way one looks then, as a yaw.
    pub fn stand(&self, f: &Floor, s: &Spot) -> (Vec2, f32) {
        let ahead = ahead(s.faces);
        let look = Vec2::new(-ahead.x, ahead.y) * self.out();
        (self.place(f, s.at + ahead * STANDS), look.x.atan2(look.y))
    }
    /// What lies at a spot, with this shop's price.
    pub fn good(&self, s: &Spot) -> &'static Goods {
        goods::sold_at(self.kind).iter().find(|g| g.id == s.good).expect("a shop sells what lies on its shelves")
    }
}
