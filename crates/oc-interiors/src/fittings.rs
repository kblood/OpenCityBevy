//! What stands in each kind of room. The city's own counters and shelves stay where they are and get panels and goods; the rest is
//! new and keeps away from the ways and from the places of the missions, which the tests walk to.

use oc_economy::{
    house::{self, Does, Faces, HOUSES, House},
    money::dollars,
    shops::SHOPS,
};

use crate::{
    Piece, Skin,
    kit::{Kit, Looks::*, Perch, at},
    lifts::{self, DEEP, WINDOWS},
    rooms::{Kind, Room, side::*},
};

const WINE: u32 = 0x8a2f33;
const CREAM: u32 = 0xe8dcc0;
const WOOD: u32 = 0x7a5636;
const CLOTHES: [u32; 7] = [0x3f5f86, 0xa8423c, 0xd9c48f, 0x4f7a55, 0x6d4a72, 0xc77f3a, 0x40434a];

/// All the furniture of a room.
pub fn fittings(room: &Room) -> Vec<Piece> {
    furnish(room).0
}
/// And where one can sit on it.
pub fn furnish(room: &Room) -> (Vec<Piece>, Vec<Perch>) {
    let mut kit = Kit { room, style: room.kind.style(), all: Vec::new(), seats: Vec::new() };
    let k = &mut kit;
    // The inner side of the lining: right wall, left wall (as `-w`), back wall.
    let (w, back) = (room.half() - 0.05, room.depth() - 0.05);
    if room.depth() > 15.8 && room.depth() < 15.9 {
        street_shop(k);
    }
    match room.kind {
        Kind::Diner => {
            // Before the window on the right somebody of the story waits.
            for d in [9.2, 11.4] {
                k.booth(at(w, d, Left), 0xb8433e, 0xd9d6cc);
            }
            k.poster(at(w, 2.6, Left), 1.9, 0x9fc4bd, 0xb8433e);
            for d in [2.0, 9.2, 11.4] {
                k.booth(at(-w, d, Right), 0xb8433e, 0xd9d6cc);
            }
            for x in [-1.55, -0.9, 0.9, 1.55] {
                k.stool(at(x, 12.6, Out), 0xb8433e);
            }
            k.jukebox(at(w, 5.6, Left));
            k.neon(at(-w, 5.2, Right), 2.5, "PIE", 0.09, 0xff7a6a);
            k.menu(at(0.0, back, Out), 2.8, ["ALL DAY", "PIES", "DRINKS"], 0x2f5552);
            for x in [-3.4, -2.7, 3.0] {
                k.part(at(x, 15.0, Out), [-0.22, 0.22], [2.1, 2.5], [-0.65, -0.3], (0xa9adae, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
            }
            k.sign(at(w, 7.1, Left), 2.2, "PLEASE FINISH YOUR PLATE", 0.022, CREAM, WINE);
            k.plant(at(-4.9, 13.4, Out));
        }
        Kind::Burgers => {
            for (x, d) in [(-3.4, 2.6), (-3.4, 5.6), (-3.4, 9.6), (-3.4, 12.0)] {
                k.table(at(x, d, Out), 0.45, 0.4, 0xe2b13c);
                k.chair(at(x, d - 0.72, In), WINE);
                k.chair(at(x, d + 0.72, Out), WINE);
            }
            for d in [1.9, 7.2, 11.6] {
                k.booth(at(w, d, Left), 0xd9992e, 0xeadfc6);
            }
            k.menu(at(0.0, back, Out), 2.8, ["GULLETS", "WITH EGG", "WITH LESS"], 0x7c2a22);
            k.neon(at(-w, 7.1, Right), 2.5, "CHEW", 0.08, 0xffc04a);
            k.poster(at(-w, 3.4, Right), 1.9, 0xf0c25a, 0x9c5a2e);
            k.poster(at(w, 4.6, Left), 1.9, 0xd86b4a, 0xe8c27a);
        }
        Kind::Pizza => {
            for (x, d) in [(3.4, 2.6), (3.4, 5.6), (3.4, 8.8), (-3.9, 2.6), (-3.9, 9.9), (-3.9, 12.6)] {
                k.table(at(x, d, Out), 0.45, 0.45, 0xc8443a);
                k.part(at(x, d, Out), [-0.3, 0.3], [0.77, 0.782], [-0.3, 0.3], (CREAM, Skin::Checker), TOP);
                k.chair(at(x, d - 0.76, In), WOOD);
                k.chair(at(x, d + 0.76, Out), WOOD);
            }
            k.oven(at(w, 12.0, Left));
            k.menu(at(0.0, back, Out), 2.8, ["ROUND", "SQUARE", "FOLDED"], 0x2f5237);
            k.sign(at(-w, 5.6, Right), 2.2, "THE CELLAR IS FULL", 0.03, 0x2f5237, CREAM);
            k.poster(at(w, 7.2, Left), 1.9, 0x7fb0c2, 0xc8443a);
        }
        Kind::Liquor => {
            for d in [2.6, 5.2, 8.6, 11.2] {
                k.shelf(at(-w, d, Right), 2.3, 2.2, Skin::Bottles);
                k.shelf(at(w, d, Left), 2.3, 2.2, Skin::Bottles);
            }
            for (x, d) in [(2.6, 4.4), (-2.6, 4.4), (2.6, 9.6), (-2.6, 9.6)] {
                k.aisle(at(x, d, Right), 2.6, 1.3, Skin::Bottles);
            }
            k.crates(at(4.5, 14.3, Out), 0x9a7748);
            k.neon(at(0.0, back, Out), 2.75, neon(room, "CASK & CROWN"), 0.05, 0xffb45a);
            k.sign(at(-w, 7.0, Right), 2.6, "NO SIPPING", 0.03, 0x33221a, CREAM);
        }
        Kind::Pawn => {
            for d in [2.4, 4.8] {
                k.shelf(at(-w, d, Right), 2.2, 2.2, Skin::Gear);
            }
            for d in [9.4, 11.8] {
                k.shelf(at(-w, d, Right), 2.2, 2.2, Skin::Goods);
            }
            for d in [2.4, 5.0, 9.0, 11.6] {
                k.case(at(w - 0.35, d, Left), 2.2);
            }
            for d in [5.6, 9.4] {
                k.case(at(1.9, d, Left), 1.8);
            }
            for (i, d) in [2.2, 3.4, 4.6, 5.8].into_iter().enumerate() {
                k.poster(at(w, d + 3.6, Left), 2.0, [0x8a6a3a, 0x5a6f7a][i % 2], CLOTHES[i]);
                guitar(k, d - 0.8, [0xb5652e, 0x7a2f2a, 0xd0a04a, 0x2f3f55][i]);
            }
            k.neon(at(0.0, back, Out), 2.75, neon(room, "THREE RINGS"), 0.05, 0xf2c94a);
            k.sign(at(-w, 7.1, Right), 2.2, "WE REMEMBER WHOSE IT WAS", 0.02, CREAM, 0x3e3524);
        }
        Kind::Electronics => {
            for d in [2.4, 4.8] {
                k.shelf(at(-w, d, Right), 2.2, 2.2, Skin::Gear);
                k.shelf(at(w, d, Left), 2.2, 2.2, Skin::Gear);
            }
            k.screens(at(-w, 9.9, Right));
            k.screens(at(w, 9.9, Left));
            for (x, d) in [(3.0, 3.6), (3.0, 9.8), (-3.1, 10.0)] {
                k.case(at(x, d, Left), 2.0);
            }
            k.bench(at(-w, 9.9, Right), 3.6, 0x35506e);
            k.neon(at(0.0, back, Out), 2.75, "VOLT & WIRE", 0.055, 0x6ad0ff);
            k.sign(at(w, 7.1, Left), 2.2, "OFF MEANS OFF", 0.03, 0x22344a, CREAM);
        }
        Kind::Gunsmith => {
            for d in [2.4, 4.8] {
                k.shelf(at(-w, d, Right), 2.2, 2.2, Skin::Gear);
            }
            for d in [2.4, 5.0, 9.0, 11.6] {
                k.case(at(w - 0.35, d, Left), 2.2);
            }
            k.guns(at(-w, 9.9, Right), 5.0);
            k.crates(at(-3.4, 12.6, Out), 0x56603f);
            k.case(at(1.9, 6.4, Left), 1.8);
            k.neon(at(0.0, back, Out), 2.75, "BREECH & BOLT", 0.05, 0xff9a4a);
            k.poster(at(w, 7.0, Left), 2.0, CREAM, DARK_TARGET);
            k.sign(at(-w, 6.6, Right), 2.2, "UNLOAD IT BEFORE YOU LEAN IT", 0.02, CREAM, 0x2f2a20);
        }
        Kind::Bank => {
            // To the left stands whoever has business; the desks are on the right.
            k.panes(at(0.0, 13.5, Out), 1.8, 1.04, 2.2);
            // What the public sees; the money of the day is behind the staff's door.
            k.vault(at(-3.6, 15.3, Out));
            if let Some(b) = oc_economy::backroom::of(room.name) {
                k.back_room(b);
            }
            for d in [3.0, 6.0] {
                k.desk(at(3.7, d, Left), WOOD);
                k.chair(at(2.55, d, Right), 0x5b4a3c);
            }
            for x in [-1.05, 1.05] {
                k.rope(at(x, 11.0, Right), 1.7);
            }
            k.rug(at(0.0, 5.5, Out), 0.95, 4.2, 0x5a2f35, 0xb79a5c);
            for (x, d) in [(4.95, 8.6), (4.95, 1.2), (-4.95, 1.2), (-4.95, 12.9)] {
                k.plant(at(x, d, Out));
            }
            k.sign(at(-1.6, back, Out), 2.8, "QUAY CREDIT", 0.05, 0x3a2b20, 0xd9b95e);
            k.sign(at(w, 7.4, Left), 2.2, "INTEREST IS A FEELING", 0.024, CREAM, 0x3a2b20);
            k.poster(at(-w, 6.0, Right), 1.9, 0x7fa3b8, 0xd9b95e);
            k.clock(at(-w, 11.6, Right), 2.4);
        }
        Kind::Police => {
            k.case_board(at(-w, 6.18, Right));
            for d in [4.8, 7.6] {
                k.bench(at(w, d, Left), 2.2, 0x3f5470);
            }
            for d in [9.0, 9.52, 12.4, 12.92] {
                k.cabinet(at(-w, d, Right), 0x6d7a80);
            }
            k.desk(at(-5.2, 2.6, Out), 0x6d5a45);
            k.panes(at(0.0, 13.5, Out), 1.8, 1.04, 2.1);
            k.sign(at(0.0, back, Out), 2.75, "WREN POLICE", 0.06, 0x2c3b52, 0xe8e4d4);
            k.sign(at(w, 6.2, Left), 2.2, "TAKE A NUMBER. ANY NUMBER.", 0.022, CREAM, 0x2c3b52);
            for (i, d) in [10.4, 11.4, 12.4].into_iter().enumerate() {
                k.poster(at(w, d, Left), 1.8, 0xcfc3a0, [0x5a4a44, 0x4b5563, 0x6d5a45][i]);
            }
            k.clock(at(3.0, back, Out), 2.75);
            k.plant(at(6.3, 1.2, Out));
        }
        Kind::Respray => {
            k.paints(at(-w, 4.0, Right), 3.2);
            k.paints(at(-w, 8.4, Right), 3.2);
            k.tyres(at(6.2, 2.0, Out), 5);
            k.tyres(at(6.2, 2.9, Out), 3);
            k.tools(at(w, 7.5, Left), 3.0);
            k.shelf(at(w, 11.0, Left), 2.2, 1.8, Skin::Gear);
            k.bench(at(w, 4.8, Left), 1.8, 0xb8742f);
            for (i, colour) in [0xb23b2e, 0xd6a83a, 0x4f8a4a, 0x2f6f8f, 0x7a4a86, 0xe4ded0].into_iter().enumerate() {
                let r = -2.4 + i as f32 * 0.8;
                k.part(
                    at(-w, 12.2, Right),
                    [r * 0.4, r * 0.4 + 0.26],
                    [1.5, 2.2],
                    [0.0, 0.04],
                    (colour, Skin::Plain),
                    RIGHT | LEFT | TOP | FRONT,
                );
            }
            k.sign(at(0.0, back, Out), 2.75, "ANY COLOUR BUT YOURS", 0.055, 0x2f2f30, 0xe8a23c);
        }
        Kind::Barber => {
            k.counter([-5.75, 5.75], 0.88, [5.09, 5.29]);
            for x in [-4.8, -3.0, 2.7, 4.5] {
                k.mirror(at(x, back, Out), 1.0, 1.15, 2.35);
                if x > -4.0 {
                    k.barber_chair(at(x, 3.9, Out));
                }
                for (i, colour) in [0x4f9a83, 0xd9a03c, 0xb8d0da].into_iter().enumerate() {
                    let r = -0.3 + i as f32 * 0.12;
                    k.part(at(x, 5.12, Out), [r, r + 0.07], [0.92, 1.1], [-0.03, 0.04], (colour, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
                }
            }
            k.till(at(0.0, 5.12, In), 0.92);
            k.pole(at(-w, 1.6, Right), 1.5);
            k.pole(at(w, 1.6, Left), 1.5);
            // The left one is the seat of the city, which has no legs.
            for x in [-3.2, 3.2] {
                k.bench(at(x, 0.2, In), 2.46, 0x7a2a2a);
            }
            k.plant(at(5.4, 1.1, Out));
            k.sign(at(0.0, back, Out), 2.7, "HATS OFF", 0.05, 0x9c3b34, CREAM);
            for (i, x) in [-1.5, 1.4].into_iter().enumerate() {
                k.poster(at(x, back, Out), 1.75, [0xd9cda8, 0xb9cdc4][i], [0x4a3426, 0x8a5a34][i]);
            }
        }
        Kind::Clothes => {
            k.counter([-7.78, -6.68], 1.0, [3.97, 4.52]);
            k.till(at(-7.3, 4.25, In), 1.04);
            k.mirror(at(-7.8, 2.1, Right), 1.8, 0.2, 2.0);
            for (x, wide) in [(-3.4, 2.2), (2.6, 2.2), (5.2, 1.8)] {
                k.rail(at(x, 2.2, Out), wide, &CLOTHES);
            }
            for (x, wide) in [(-3.2, 2.6), (0.0, 2.6), (3.2, 2.6)] {
                k.rail(at(x, back - 0.32, Out), wide, &CLOTHES[2..]);
            }
            for (i, x) in [-5.6, -4.4, 1.7, 3.2, 4.7].into_iter().enumerate() {
                k.part(at(x, 0.5, In), [-0.3, 0.3], [0.0, 0.3], [-0.25, 0.25], (WOOD, Skin::Boards), RIGHT | LEFT | TOP | FRONT | BACK);
                k.dummy(at(x, 0.5, In), 0.3, CLOTHES[i], CLOTHES[(i + 3) % 7]);
            }
            k.stock([7.44, 7.89], [0.0, 2.2], [1.12, 4.19], Skin::Goods, LEFT);
            k.rug(at(0.0, 2.2, Out), 0.9, 1.6, 0x7b5a6b, 0xd9c48f);
            k.sign(at(0.0, back, Out), 2.6, "THREAD & TACK", 0.055, 0x4c3743, CREAM);
        }
        Kind::Guns => {
            k.counter([-2.82, 2.78], 0.53, [4.02, 4.82]);
            k.till(at(1.9, 4.45, In), 1.01);
            k.guns(at(0.0, back, Out), 6.6);
            k.shelf(at(-w, 3.4, Right), 3.4, 2.0, Skin::Goods);
            k.case(at(w - 0.35, 2.6, Left), 2.6);
            k.crates(at(-6.9, 6.3, Out), 0x56603f);
            for (i, x) in [-5.6, 5.4].into_iter().enumerate() {
                k.poster(at(x, back, Out), 2.0, CREAM, [0xa8322a, DARK_TARGET][i]);
            }
            k.poster(at(w, 5.0, Left), 1.9, CREAM, DARK_TARGET);
            k.sign(at(w, 2.6, Left), 2.4, "LATCH & LEAD", 0.04, 0x2e2d26, 0xd9b95e);
        }
        Kind::Market => {
            k.counter([-2.0, 2.0], 1.0, [3.04, 3.74]);
            k.till(at(-0.9, 3.4, In), 1.04);
            k.stock([-0.45, 0.45], [0.0, 1.5], [5.39, 16.27], Skin::Goods, LEFT | RIGHT);
            k.stock([-9.9, -9.2], [0.0, 2.3], [1.32, 17.77], Skin::Goods, RIGHT);
            k.stock([8.6, 9.5], [0.0, 1.6], [1.22, 16.97], Skin::Bottles, LEFT);
            k.stock([-8.9, 8.8], [0.0, 2.1], [17.37, 17.85], Skin::Goods, FRONT);
            k.counter([-9.1, -0.9], 0.84, [0.2, 0.6]);
            k.counter([0.75, 9.5], 0.84, [0.2, 0.6]);
            for (i, d) in [7.0, 9.6, 12.2, 14.8].into_iter().enumerate() {
                k.produce(at(-4.8, d, Out), HEAPS[i % 4]);
                // The back room is further in on this side.
                if d < 11.0 {
                    k.produce(at(4.9, d, Out), HEAPS[(i + 2) % 4]);
                }
            }
            k.back_room(oc_economy::backroom::of("market").expect("it has one"));
            for (x, name) in [(-4.8, "FRUIT"), (4.9, "ROOTS")] {
                hanging(k, x, 6.2, name);
            }
            k.sign(at(0.0, back, Out), 2.9, "WREN CORNER MARKET", 0.06, 0x3d5539, CREAM);
            k.plant(at(8.0, 2.0, Out));
        }
        Kind::Fuel => {
            k.counter([6.3, 9.7], 1.0, [1.78, 2.58]);
            k.till(at(7.2, 2.2, In), 1.04);
            // The city's shelf begins at the height of a knee.
            k.part(at(8.54, 3.59, Out), [-1.34, 1.34], [0.0, 0.56], [-0.2, 0.2], k.style.dado, RIGHT | LEFT | FRONT | BACK);
            k.stock([7.2, 9.88], [0.55, 2.35], [3.39, 3.79], Skin::Goods, FRONT);
            for x in [-6.65, -3.85, -1.05] {
                k.stock([x, x + 0.9], [0.0, 1.6], [3.19, 10.79], Skin::Goods, LEFT | RIGHT);
            }
            k.stock([-8.0, 5.0], [0.0, 2.3], [13.08, 13.78], Skin::Bottles, FRONT);
            k.part(at(-1.5, 13.0, Out), [-6.5, 6.5], [2.33, 2.6], [-0.05, 0.02], (0xcfeef4, Skin::Glow), FRONT);
            k.counter([-9.4, -8.4], 1.0, [2.19, 3.79]);
            for d in [2.6, 3.3] {
                k.part(at(-9.0, d, Right), [-0.2, 0.2], [1.04, 1.5], [-0.2, 0.2], (0x44484c, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
                k.part(at(-8.8, d, Right), [-0.05, 0.05], [1.36, 1.42], [0.0, 0.01], (0xe0524a, Skin::Glow), FRONT);
            }
            k.fridge(at(-w, 6.0, Right), 0x3f7f86);
            k.fridge(at(-w, 6.9, Right), 0xb23b2e);
            k.crates(at(2.6, 11.6, Out), 0x9a7748);
            k.sign(at(-w, 3.0, Right), 2.3, "COFFEE. HOT.", 0.03, 0x2a575c, CREAM);
            k.sign(at(w, 5.6, Left), 2.2, "NO CHANGE GIVEN OR FELT", 0.026, CREAM, 0x2a575c);
            k.rug(at(5.0, 1.2, Out), 0.9, 0.6, 0x4a4d52, 0x2f3236);
        }
        Kind::Grocer => grocer(k),
        Kind::Pharmacy => {
            k.counter([-2.5, 0.5], 1.1, [5.59, 6.39]);
            k.till(at(0.0, 6.0, In), 1.14);
            for d in [1.7, 3.9] {
                k.shelf(at(-w, d, Right), 1.9, 2.0, Skin::Goods);
                k.shelf(at(w, d, Left), 1.9, 2.0, Skin::Goods);
            }
            k.shelf(at(-1.5, 8.6, Out), 4.4, 2.3, Skin::Goods);
            let name = named(room);
            k.sign(at(-1.5, 8.15, Out), 2.8, &name, 0.035, 0x32685a, CREAM);
            for (w, h) in [(0.3, 0.1), (0.1, 0.3)] {
                k.part(at(2.6, back, Out), [-w, w], [2.6 - h, 2.6 + h], [0.0, 0.06], (0x6fe0a0, Skin::Glow), FRONT);
            }
            for d in [10.6, 12.2, 13.8] {
                k.crates(at(-2.8, d, Out), 0xb39a6d);
                k.shelf(at(w, d, Left), 1.4, 2.0, Skin::Goods);
            }
            k.bench(at(w, 6.9, Left), 1.6, 0x4f9a83);
        }
        Kind::Jeweller => {
            // The counter of the laundry, two of its machines, and the glass case one can break. The good things are in the back.
            let shop = oc_economy::backroom::of(room.name).expect("it has one");
            k.counter([-2.5, 0.5], 1.1, [5.59, 6.39]);
            k.till(at(0.1, 6.0, In), 1.14);
            k.back_room(shop);
            let case = shop.case.as_ref().expect("it has one").stand.hands;
            k.show_case(at(case.x, case.z, Left));
            k.case(at(w - 0.35, 1.5, Left), 1.6);
            k.case(at(-w + 0.35, 3.4, Right), 2.2);
            k.shelf(at(-1.6, 11.45, Out), 3.6, 1.1, Skin::Gear);
            for i in 0..5 {
                k.clock(at(-3.0 + i as f32 * 0.7, 11.48, Out), [1.9, 2.3, 1.8][i % 3]);
            }
            for i in 0..2 {
                k.washer(at(-w, 8.4 + i as f32 * 0.72, Right), false);
            }
            k.rug(at(0.6, 2.6, Out), 0.9, 1.7, 0x3c4a5c, 0xc9a94e);
            k.plant(at(-w + 0.4, 1.0, Out));
            k.sign(at(-1.0, 11.48, Out), 3.35, &named(room), 0.06, 0x2a3342, 0xe0b94e);
            k.sign(at(-w, 6.6, Right), 2.3, "RINGS LEAVE IN PAIRS ONLY", 0.026, CREAM, 0x2a3342);
            k.poster(at(w, 6.4, Left), 1.9, 0xe8dcc0, 0xd9a93a);
        }
        Kind::Arms => {
            // The counter of the laundry, some of its machines, and a wall of guns where the others were.
            k.counter([-2.5, 0.5], 1.1, [5.59, 6.39]);
            k.till(at(0.1, 6.0, In), 1.14);
            k.shelf(at(-1.0, 8.75, Out), 5.0, 1.1, Skin::Gear);
            k.guns(at(-1.0, 8.75, Out), 5.0);
            k.part(at(-1.0, 8.8, Out), [-2.55, 2.55], [0.0, 3.05], [0.0, 0.05], k.style.dado, RIGHT | LEFT | TOP | BACK);
            for d in [1.7, 3.9] {
                k.case(at(w - 0.35, d, Left), 1.9);
            }
            for i in 0..4 {
                k.washer(at(-w, 1.2 + i as f32 * 0.72, Right), i == 2);
            }
            for i in 0..5 {
                k.washer(at(-w, 11.0 + i as f32 * 0.72, Right), false);
            }
            k.crates(at(2.6, 12.0, Out), 0x56603f);
            k.crates(at(2.6, 14.2, Out), 0x9a7748);
            k.poster(at(w, 6.4, Left), 1.9, CREAM, DARK_TARGET);
            k.poster(at(-w, 5.6, Right), 1.9, 0x9fd0e0, 0xf0f0e8);
            let name = named(room);
            k.sign(at(-1.0, 8.6, Out), 3.35, &name, 0.045, 0x2e2d26, 0xd9b95e);
            k.sign(at(w, 2.8, Left), 2.2, "NO POWDER IN THE DRUMS", 0.026, CREAM, 0x2e3a36);
        }
        Kind::Motel => {
            k.counter([2.0, 6.0], 1.1, [4.97, 5.77]);
            k.till(at(3.0, 5.4, In), 1.14);
            k.keys(at(3.6, back, Out));
            k.sofa(at(-5.2, 1.97, In), 0.9, 0x4c6b78, false);
            k.table(at(-5.2, 3.4, Out), 0.5, 0.3, WOOD);
            k.rug(at(-4.6, 3.0, Out), 1.7, 1.5, 0x9a4a3a, 0xd9b95e);
            k.fridge(at(-w, 6.6, Right), 0xb23b2e);
            k.plant(at(-6.3, 8.6, Out));
            k.plant(at(6.3, 1.0, Out));
            k.clock(at(1.4, back, Out), 2.3);
            k.sign(at(-2.6, back, Out), 2.4, "YOU ARE EARLY OR LATE", 0.03, 0x46301f, CREAM);
            k.poster(at(-w, 5.0, Right), 1.8, 0x7fc0c8, 0xe8a23c);
        }
        Kind::Flats => {
            k.counter([1.0, 4.0], 1.1, [5.05, 5.95]);
            k.letter_boxes(at(-w, 3.4, Right), 6);
            k.rug(at(0.0, 2.6, Out), 1.0, 2.0, 0x5a6b58, 0xb7a37a);
            k.plant(at(5.4, 1.0, Out));
            k.plant(at(-5.4, 1.0, Out));
            k.bench(at(w, 3.2, Left), 1.8, 0x6f5a45);
            k.part(at(2.5, 5.2, Out), [-0.2, 0.2], [1.14, 1.17], [0.0, 0.25], (CREAM, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
            k.sign(at(2.6, back, Out), 2.4, "THE LIFT KNOWS", 0.035, 0x4a5648, CREAM);
            k.clock(at(0.2, back, Out), 2.6);
        }
        Kind::Tower => {
            k.counter([-2.5, 2.5], 1.1, [8.45, 9.55]);
            // In one of the towers a group has its planters before the sofas, a barrier across the hall at 6.8, and a lift of its own.
            for x in [-7.0, 8.0] {
                k.sofa(at(x, 3.5, In), 1.2, 0x4c6b78, false);
                k.rug(at(x, 4.9, Out), 1.9, 0.8, 0x6a3f3f, 0xb79a5c);
            }
            // One of them goes, and the two beside it are in the same wall.
            let wall = if room.cabin().is_some() { room.depth() - DEEP - lifts::FRONT } else { back };
            for (x, d) in [(-9.2, wall), (-4.8, wall), (7.0, back)] {
                k.lift(at(x, d, Out));
            }
            if room.cabin().is_none() {
                k.lift(at(-7.0, back, Out));
            }
            for (x, d) in [(-11.2, 1.0), (11.2, 1.0), (-11.2, 5.9), (11.2, 5.9), (-3.4, 9.0), (3.4, 9.0)] {
                k.plant(at(x, d, Out));
            }
            let name = room.name.to_uppercase();
            k.text(at(0.0, back, Out), 3.6, &name, 0.075, (0xe9c765, Skin::Glow));
            k.poster(at(-w, 4.0, Right), 2.0, 0x8fb0c0, 0xd9b95e);
            k.poster(at(w, 4.0, Left), 2.0, 0xc9a27a, 0x3f5f86);
        }
        Kind::Landing => {
            // The flat at the front is the only one with a real door, and only in one house.
            for d in lifts::neighbours(room) {
                let s = at(d.across, d.deep, d.looks);
                if d.real {
                    k.sign(at(d.across - 0.88, d.deep, d.looks), 1.6, d.number, 0.03, 0x4a5648, CREAM);
                    k.part(s, [-0.4, 0.4], [0.0, 0.015], [0.2, 0.7], (0x5a4430, Skin::Plain), TOP);
                } else {
                    k.flat_door(s, d.number);
                }
            }
            k.plant(at(3.9, back - 0.4, Out));
            k.bench(at(-1.2, 0.05, In), 1.3, 0x6f5a45);
            k.clock(at(-1.2, 0.05, In), 2.2);
            k.poster(at(w, 4.4, Left), 1.7, 0x7fc0c8, 0xe8a23c);
            k.sign(at(0.0, back, Out), 2.3, "5", 0.05, 0x4a5648, CREAM);
        }
        Kind::Apartment => {
            let Some(h) = house::find(room.name) else { return (kit.all, kit.seats) };
            // Each to their taste.
            let others = [(0x7a3f34, 0xb8a68c, 0x4f5f86), (0x4f6a3f, 0xd0c4a4, 0x8a6a2f), (0x5a4a78, 0xc4bcc8, 0x3f6a72)];
            let (cloth, wood, leather) =
                if h.id == house::ALDER { (0x3f6a72, 0xc9b48a, 0x9a5a3a) } else { others[h.front.x as usize % others.len()] };
            home(k, h, cloth, wood);
            k.rug(at(0.0, back - 1.75, Out), 1.7, 0.95, cloth, CREAM);
            k.table(at(2.0, 4.7, Out), 0.45, 0.75, WOOD);
            for (x, looks) in [(1.28, Right), (2.72, Left)] {
                k.chair(at(x, 4.7, looks), WOOD);
            }
            k.shelf(at(-w, 5.3, Right), 1.4, 1.9, Skin::Goods);
            k.settee(at(-w + 0.6, 7.6, Right), 0.7, leather);
            k.table(at(-w + 1.8, 7.6, Out), 0.3, 0.45, 0xd8d4c8);
            k.poster(at(-w, 7.6, Right), 1.8, 0xe8a23c, 0x8a2f33);
            k.poster(at(w, 7.7, Left), 1.7, 0x7fc0c8, 0x4f7a55);
            k.clock(at(1.4, 0.05, In), 2.2);
            k.plant(at(3.2, back - 0.35, Out));
            k.plant(at(1.0, 0.4, Out));
            // Drawn aside: from up here one sees the bay.
            for ([from, to], _) in WINDOWS {
                for x in [from - 0.12, to + 0.12] {
                    k.curtains(at(x, back, Out), 0.36, CREAM);
                }
            }
        }
        Kind::Roof => {}
        Kind::Garage => {
            // A car stands here, so the floor stays free.
            k.stock([-3.11, -2.61], [0.0, 2.0], [7.87, 11.87], Skin::Goods, RIGHT);
            k.counter([-1.21, 1.19], 0.9, [11.95, 12.7]);
            k.tools(at(0.0, back, Out), 2.4);
            k.poster(at(w, 6.0, Left), 1.7, 0xd86b4a, 0x3f5f86);
            k.sign(at(w, 9.0, Left), 1.9, "HOME", 0.05, 0x4b463e, CREAM);
        }
        Kind::Cabin => {
            let Some(h) = house::find(room.name) else { return (kit.all, kit.seats) };
            let sea = h.id == "gull-cabin";
            home(k, h, if sea { 0x3f7f96 } else { 0x7a3f34 }, if sea { 0xdfe6e4 } else { 0x8a6b45 });
            k.rug(at(0.0, 4.6, Out), 1.1, 0.8, if sea { 0x4c7f96 } else { 0x7a3f34 }, CREAM);
            for x in [-2.0, 2.0] {
                k.curtains(at(x, 0.0, In), 1.1, if sea { 0xe0d8b8 } else { 0x9a4a3a });
            }
            k.poster(at(-w, 4.6, Right), 1.8, 0x7fc0c8, if sea { 0xe9e5da } else { 0x4f7a55 });
            k.plant(at(-1.3, back - 0.35, Out));
        }
        Kind::House => {
            let Some(h) = house::find(room.name) else { return (kit.all, kit.seats) };
            let large = room.half() > 6.0;
            home(k, h, if large { 0x40506a } else { 0xb8693f }, if large { 0xe4e2da } else { 0xd9c48f });
            k.rug(at(0.0, back - 1.7, Out), 1.7, 0.95, if large { 0x40506a } else { 0x9a5a3a }, CREAM);
            // To eat at, before the kitchen.
            let (x, d) = (w - 2.6, 2.6);
            k.table(at(x, d, Out), 0.45, 0.75, WOOD);
            for side in [-0.4, 0.4] {
                k.chair(at(x - 0.72, d + side, Right), WOOD);
            }
            k.curtains(at(-w + 1.9, 0.0, In), 1.7, CREAM);
            k.curtains(at(w - 1.9, 0.0, In), 1.7, CREAM);
            k.shelf(at(1.9, back, Out), 1.3, 1.9, Skin::Goods);
            k.poster(at(-w, back - 0.9, Right), 1.8, 0x7fc0c8, 0xe8a23c);
            k.clock(at(-1.2, back, Out), 2.2);
            k.plant(at(-1.4, back - 0.4, Out));
            if large {
                // A second place to sit, clear of the weapons cabinet, and a desk.
                k.settee(at(-w + 3.3, 1.5, In), 1.1, 0x8a8f96);
                k.table(at(-w + 3.3, 2.75, Out), 0.6, 0.3, 0xd8d4c8);
                k.rug(at(-w + 3.3, 2.4, Out), 1.7, 1.3, 0x6a4a3f, CREAM);
                k.desk(at(w - 0.9, back - 2.6, Left), WOOD);
                k.plant(at(-w + 0.35, 2.4, Out));
            }
        }
        Kind::Store => {
            home(k, HOUSES.iter().find(|h| h.id == house::WREN).unwrap(), 0x4c6b78, 0xd8d0bc);
            k.shelf(at(-w, 9.6, Right), 2.0, 1.8, Skin::Goods);
            k.table(at(2.6, 6.6, Out), 0.5, 0.5, WOOD);
            k.chair(at(1.7, 6.6, Right), WOOD);
            k.rug(at(0.4, 8.4, Out), 1.1, 1.6, 0x9a4a3a, 0xd9c48f);
            k.poster(at(w, 6.6, Left), 1.7, 0x7fc0c8, 0xe8a23c);
            k.plant(at(2.9, 1.0, Out));
        }
    }
    on_the_shelves(k);
    (kit.all, kit.seats)
}

fn looks(faces: Faces) -> crate::kit::Looks {
    match faces {
        Faces::Door => Out,
        Faces::Right => Right,
        Faces::Back => In,
        Faces::Left => Left,
    }
}

/// What the packs of a good look like: their colour, and how wide and high one is.
fn pack(good: &str) -> (u32, f32, f32) {
    match good {
        "snack_bar" => (0x7a3f9a, 0.1, 0.05),
        "crisps" => (0xe8b23c, 0.13, 0.19),
        "sandwich" => (0xd9c08a, 0.13, 0.09),
        "bread_loaf" => (0xb9783a, 0.14, 0.12),
        "tin_beans" => (0x3f8f8a, 0.08, 0.11),
        "water_bottle" => (0x8fc4dc, 0.07, 0.24),
        "bandage" => (0xe9e4d4, 0.09, 0.08),
        "painkillers" => (0x4f6fb0, 0.1, 0.06),
        "antiseptic" => (0x5fa06a, 0.07, 0.17),
        "first_aid" => (0xc23a36, 0.14, 0.13),
        _ => (0xc8443a, 0.09, 0.09),
    }
}

/// The goods the player takes off the shelf: a few of each on a ledge, and their price below.
fn on_the_shelves(k: &mut Kit) {
    let Some(shop) = SHOPS.iter().find(|s| k.room.holds(s.counter)) else { return };
    let Some(floor) = shop.floor() else { return };
    for spot in floor.spots {
        let (good, s, up) = (shop.good(spot), at(spot.at.x, spot.at.y, looks(spot.faces)), spot.up);
        let heap = good.id == "apple";
        if !heap {
            k.part(s, [-0.36, 0.36], [up - 0.03, up], [0.0, 0.17], (k.style.trim, Skin::Plain), RIGHT | LEFT | TOP | UNDER | FRONT);
            let (colour, wide, high) = pack(good.id);
            for i in 0..4 {
                let r = -0.27 + i as f32 * 0.18;
                let whole = RIGHT | LEFT | TOP | FRONT;
                k.part(s, [r - wide / 2.0, r + wide / 2.0], [up, up + high], [0.03, 0.15], (colour, Skin::Plain), whole);
                k.part(s, [r - wide / 2.0, r + wide / 2.0], [up + high * 0.3, up + high * 0.6], [0.15, 0.154], (CREAM, Skin::Plain), FRONT);
            }
        }
        let label = format!("{} {}", good.name.to_uppercase(), dollars(good.price));
        k.sign(Kit::before(s, if heap { 0.0 } else { 0.13 }), up - if heap { 0.3 } else { 0.12 }, &label, 0.008, 0xf2e6b8, 0x2a2a2a);
    }
}

/// The name of the shop in this room, to be written on a sign.
/// What shines behind the counter of a shop of the rows: in the first city its own words, across the bay its name.
fn neon(room: &Room, words: &'static str) -> &'static str {
    match room.name {
        "liquor-2" => "DRY DOCK",
        "pawn-2" => "SECOND TIDE",
        _ => words,
    }
}
fn named(room: &Room) -> String {
    SHOPS.iter().find(|s| room.holds(s.counter)).map_or(room.name, |s| s.name).to_uppercase()
}

/// Everything one can use at home, from the list of the economy.
fn home(k: &mut Kit, h: &House, cloth: u32, kitchen: u32) {
    for t in h.things() {
        let looks = looks(t.faces);
        let s = at(t.at.x, t.at.y, looks);
        match t.does {
            Does::Bed => k.bed(s, cloth, if looks == In { t.at.x } else { -t.at.x }),
            Does::Wardrobe => k.wardrobe(s, 0x7a5a3c),
            Does::Fridge => k.icebox(s, 0xe2e2da),
            Does::Coffee => k.kitchen(s, kitchen),
            Does::Shower => k.shower(s),
            Does::Guns => k.gun_cabinet(s),
            Does::Eat | Does::Take => {}
            Does::Tv => {
                k.telly(s);
                let to = match looks {
                    Out => In,
                    In => Out,
                    Right => Left,
                    Left => Right,
                };
                k.settee(Kit::before(at(t.at.x, t.at.y, looks), house::WATCH).facing(to), 0.8, cloth);
            }
        }
    }
}

const DARK_TARGET: u32 = 0x26272a;
const HEAPS: [[u32; 3]; 4] =
    [[0xd8574a, 0xe8c23c, 0x7fae4a], [0xe08a34, 0x8fbf52, 0xb23b4a], [0xb0713c, 0xd9a05a, 0x6f8f45], [0x7a4a86, 0xc9d06a, 0xd86b3a]];

/// The seven shops of the High Street and the two of the service row are one building: a counter, a tall unit behind the keeper,
/// and a low one at each side of the door.
fn street_shop(k: &mut Kit) {
    let wide = k.room.half() - 0.38;
    k.counter([-1.8, 1.8], 1.0, [13.14, 13.79]);
    k.till(at(1.2, 13.5, In), 1.04);
    k.counter([-wide, -0.8], 0.8, [0.2, 0.6]);
    k.counter([0.8, wide], 0.8, [0.2, 0.6]);
    let (goods, front) = match k.room.kind {
        Kind::Liquor => (Skin::Bottles, 0xffffff),
        Kind::Electronics | Kind::Pawn | Kind::Gunsmith => (Skin::Gear, 0xffffff),
        Kind::Diner | Kind::Burgers => (Skin::Tiles, 0xb9bec0),
        Kind::Pizza => (Skin::Goods, 0xffffff),
        _ => (k.style.dado.1, k.style.dado.0),
    };
    let unit = k.room.half() - 0.39;
    let s = at(0.0, 15.61, Out);
    k.part(s, [-unit, unit], [0.0, 2.1], [0.0, 0.29], (front, goods), RIGHT | LEFT | FRONT);
    k.part(s, [-unit, unit], [2.08, 2.13], [-0.26, 0.31], (k.style.trim, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
}

fn guitar(k: &mut Kit, r: f32, colour: u32) {
    let s = at(-k.room.half() + 0.05, 7.1, Right);
    let r = (r - 2.9) * 0.45;
    for (w, u, h) in [(0.17, 2.62, 0.13), (0.13, 2.8, 0.1)] {
        k.part(s, [r - w, r + w], [u - h, u + h], [0.0, 0.07], (colour, Skin::Plain), RIGHT | LEFT | TOP | UNDER | FRONT);
    }
    k.part(s, [r - 0.03, r + 0.03], [2.85, 3.4], [0.0, 0.05], (0x3b2a1e, Skin::Plain), RIGHT | LEFT | TOP | FRONT);
}

/// A sign on two rods from the ceiling, to be read from both sides.
fn hanging(k: &mut Kit, x: f32, d: f32, text: &str) {
    let (s, top) = (at(x, d, Out), k.room.height());
    for looks in [Out, In] {
        k.sign(at(x, d, looks), 2.8, text, 0.05, k.style.trim, CREAM);
    }
    for r in [-0.5, 0.47] {
        k.part(s, [r, r + 0.03], [3.05, top], [0.0, 0.03], (0x6b6d70, Skin::Plain), RIGHT | LEFT | FRONT | BACK);
    }
}

fn grocer(k: &mut Kit) {
    // The halls of the plazas are two metres shallower behind the aisles.
    let deep = k.room.depth();
    for i in 0..16 {
        let x = -25.45 + i as f32 * 3.3;
        let goods = if i % 5 == 3 { Skin::Bottles } else { Skin::Goods };
        k.stock([x, x + 0.9], [0.0, 1.6], [13.99, deep - 11.84], goods, LEFT | RIGHT);
    }
    k.stock([-24.0, 24.0], [0.0, 2.3], [deep - 9.8, deep - 9.1], Skin::Bottles, FRONT);
    k.part(at(0.0, deep - 9.85, Out), [-24.0, 24.0], [2.33, 2.6], [0.0, 0.06], (0xcfeef4, Skin::Glow), FRONT);
    for i in 0..6 {
        let x = -22.4 + i as f32 * 3.8;
        k.counter([x, x + 0.8], 1.0, [3.89, 7.09]);
        k.till(at(x + 0.4, 5.6, Left), 1.04);
        k.part(at(x + 0.4, 4.0, Out), [-0.03, 0.03], [1.0, 2.2], [0.0, 0.06], (0x9aa0a3, Skin::Plain), RIGHT | LEFT | FRONT | BACK);
        k.part(at(x + 0.4, 4.0, Out), [-0.18, 0.18], [2.2, 2.5], [-0.05, 0.1], (0xf2d25a, Skin::Glow), RIGHT | LEFT | FRONT | BACK);
    }
    for i in 0..8 {
        k.produce(at(9.0 + (i % 4) as f32 * 4.2, 5.0 + (i / 4) as f32 * 3.4, Out), HEAPS[i % 4]);
    }
    for (x, name) in [(-20.0, "TINS"), (-10.0, "BREAD"), (0.0, "SOAP"), (10.0, "TEA"), (20.0, "OTHER")] {
        hanging(k, x, 13.6, name);
    }
    for x in [-28.6, -27.0, 26.6, 28.2] {
        k.crates(at(x, 20.0, Out), 0xb39a6d);
        k.crates(at(x, 34.0, Out), 0x9a7748);
    }
    for x in [-29.0, 29.0] {
        k.plant(at(x, 1.2, Out));
    }
}
