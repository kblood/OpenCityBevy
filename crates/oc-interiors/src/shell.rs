//! What closes a room: the ceiling with its lamps, the floor, and the lining of the walls.

use crate::{
    Piece, Skin,
    lifts::{DEEP, FRONT},
    rooms::{Kind, Room, side},
};

/// The colours of a kind of room.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// From the floor to the ceiling.
    pub height: f32,
    /// The lamps, as the shader takes them.
    pub light: [f32; 3],
    pub floor: (u32, Skin),
    pub wall: (u32, Skin),
    /// The lower part of the walls, and the strips along them.
    pub dado: (u32, Skin),
    pub trim: u32,
    pub ceiling: (u32, Skin),
}

/// Light of bulbs, of white tubes, and between them.
const WARM: [f32; 3] = [1.0, 0.86, 0.64];
const COOL: [f32; 3] = [0.86, 0.96, 1.0];
const WHITE: [f32; 3] = [1.0, 0.95, 0.85];

impl Kind {
    #[rustfmt::skip]
    pub fn style(self) -> Style {
        use Skin::*;
        let s = |height, light, floor, wall, dado, trim, ceiling| Style { height, light, floor, wall, dado, trim, ceiling };
        let (plates, white) = ((0xc9c8bf, Plates), (0xd2cdbd, Plaster));
        match self {
            Kind::Market => s(4.2, WHITE, (0xa8906a, Boards), (0xcfc39c, Plaster), (0x55764f, Boards), 0x3d5539, white),
            Kind::Guns => s(3.54, WHITE, (0x6e6a60, Concrete), (0x7f8468, Plaster), (0x4b4a3c, Boards), 0x2e2d26, plates),
            Kind::Clothes => s(3.54, WHITE, (0xb09470, Boards), (0xd9cdbd, Plaster), (0x7b5a6b, Plaster), 0x4c3743, white),
            Kind::Barber => s(3.54, WARM, (0xc2bcae, Checker), (0xb9cdc4, Plaster), (0xd6d6cc, Tiles), 0x9c3b34, white),
            Kind::Bank => s(3.54, WHITE, (0xb8b0a0, Tiles), (0xd3cbb2, Plaster), (0x5b4432, Boards), 0x3a2b20, white),
            Kind::Burgers => s(3.54, WARM, (0xc6b9a4, Checker), (0xe0c06a, Plaster), (0xb23f30, Tiles), 0x7c2a22, plates),
            Kind::Diner => s(3.54, WARM, (0xc4c0b8, Checker), (0x9fc4bd, Plaster), (0xc24b46, Tiles), 0xd8d6cf, white),
            Kind::Liquor => s(3.54, WARM, (0x8a6a4a, Boards), (0xa98a62, Plaster), (0x4e3526, Boards), 0x33221a, white),
            Kind::Pawn => s(3.54, WHITE, (0x7c7466, Tiles), (0xa9a27f, Plaster), (0x5f5136, Boards), 0x3e3524, plates),
            Kind::Pizza => s(3.54, WARM, (0xa9583f, Tiles), (0xe3d2a6, Plaster), (0x3f6b45, Tiles), 0x2d4d32, white),
            Kind::Electronics => s(3.54, COOL, (0x5b6470, Tiles), (0xb4c0cc, Plaster), (0x35506e, Plaster), 0x22344a, plates),
            Kind::Fuel => s(3.7, COOL, (0xa9aca8, Tiles), (0xcfd2c6, Plaster), (0x3f7f86, Tiles), 0x2a575c, plates),
            Kind::Grocer => s(4.7, COOL, (0xb4b5ac, Tiles), (0xc9cdbf, Plaster), (0x5c8a58, Plaster), 0x3d5f3b, plates),
            Kind::Pharmacy => s(4.2, COOL, (0xbfc4c0, Tiles), (0xd8dfd9, Plaster), (0x4f9a83, Plaster), 0x32685a, plates),
            Kind::Arms => s(4.2, WHITE, (0x8d8f88, Checker), (0x8f9a86, Plaster), (0xc9cdc6, Tiles), 0x2e3a36, plates),
            Kind::Gunsmith => s(3.54, WHITE, (0x6a5a48, Boards), (0x8f8a72, Plaster), (0x4a3d2e, Boards), 0x2f2a20, plates),
            Kind::Jeweller => s(4.2, WARM, (0x8c7a5e, Boards), (0xd8cfc0, Plaster), (0x3c4a5c, Plaster), 0x2a3342, white),
            Kind::Police => s(3.54, COOL, (0x8f979b, Tiles), (0xc2c8c4, Plaster), (0x43597a, Plaster), 0x2c3b52, plates),
            Kind::Respray => s(3.54, COOL, (0x7e7d78, Concrete), (0xb3ab9a, Block), (0xb8742f, Plaster), 0x2f2f30, plates),
            Kind::Garage => s(2.85, WARM, (0x807c74, Concrete), (0xa89e8c, Block), (0x6e675b, Block), 0x4b463e, (0xa39b8c, Boards)),
            Kind::Store => s(2.85, WARM, (0x8a6f50, Boards), (0xb7a98d, Plaster), (0x6d5941, Boards), 0x4a3c2c, (0xbcb29e, Plaster)),
            Kind::Cabin => s(2.7, WARM, (0x9a7650, Boards), (0xb08a5c, Boards), (0x7d5d3c, Boards), 0x4f3b28, (0xa88a62, Boards)),
            Kind::House => s(2.7, WARM, (0xa98863, Boards), (0xd8cdb6, Plaster), (0x7f9088, Plaster), 0x5b4a39, white),
            Kind::Motel => s(3.33, WARM, (0x8c5a45, Boards), (0xd1b98d, Plaster), (0x6a4a35, Boards), 0x46301f, white),
            Kind::Flats => s(4.0, WARM, (0xa59d8c, Checker), (0xc5b591, Plaster), (0x6f7f6d, Tiles), 0x4a5648, white),
            Kind::Tower => s(5.2, WHITE, (0xada79b, Tiles), (0xb8b0a2, Plaster), (0x5e4c3c, Boards), 0x8a7440, white),
            Kind::Landing => s(2.9, WARM, (0xa59d8c, Checker), (0xc5b591, Plaster), (0x6f7f6d, Tiles), 0x4a5648, white),
            Kind::Apartment => s(2.9, WARM, (0x9c7a52, Boards), (0xdcd2bc, Plaster), (0x8a9a94, Plaster), 0x55483a, white),
            Kind::Roof => s(2.45, WHITE, (0x55524c, Plain), (0xa9adae, Plain), (0xa9adae, Plain), 0x6f7476, (0x8f9496, Plain)),
        }
    }
}

/// How far the lining stands off the bare wall. The corners of both jump from pixel to pixel by themselves, so a hair's breadth
/// would let the wall show through.
const OFF: f32 = 0.04;
/// The height of the lower part of the walls.
const DADO: f32 = 1.05;

/// The ceiling, the floor, the walls and the lamps.
pub fn shell(room: &Room) -> Vec<Piece> {
    // The hut on a roof is all lift.
    if room.kind == Kind::Roof {
        return Vec::new();
    }
    let style = room.kind.style();
    let (half, deep, top) = (room.half(), room.depth(), room.height());
    let mut all = vec![
        room.piece([-half, top, 0.0], [half, top + 0.14, deep], style.ceiling.0, style.ceiling.1, side::UNDER),
        room.piece([-half, -0.1, 0.0], [half, 0.01, deep], style.floor.0, style.floor.1, side::TOP),
    ];
    all[0].solid = true;

    // In the halls the walls are far away and full of shelves.
    if room.kind != Kind::Grocer {
        // From, to, colour, how far off the wall, and whether its upper edge shows.
        let bands = [
            (0.0, DADO, style.dado, OFF, 0),
            (DADO, DADO + 0.09, (style.trim, Skin::Plain), OFF + 0.03, side::TOP | side::UNDER),
            (DADO + 0.09, top, style.wall, OFF, 0),
            (0.0, 0.14, (style.trim, Skin::Plain), OFF + 0.02, side::TOP),
        ];
        for (low, high, (colour, skin), off, edge) in bands {
            all.push(room.piece([-half, low, 0.0], [-half + off, high, deep], colour, skin, side::RIGHT | edge));
            all.push(room.piece([half - off, low, 0.0], [half, high, deep], colour, skin, side::LEFT | edge));
            // There the flat has its windows.
            if room.kind != Kind::Apartment {
                all.push(room.piece([-half, low, deep - off], [half, high, deep], colour, skin, side::FRONT | edge));
            }
        }
    }

    let [across, along] = room.lamps();
    let bulbs = style.light == WARM;
    for i in 0..across {
        for k in 0..along {
            let x = -half + (i as f32 + 0.5) * half * 2.0 / across as f32;
            let z = (k as f32 + 0.5) * deep / along as f32;
            if room.cabin().is_some_and(|a| (x - a).abs() < 2.0 && z > deep - DEEP - FRONT - 0.3) {
                continue;
            }
            let sides = side::RIGHT | side::LEFT | side::FRONT | side::BACK;
            if bulbs {
                // A round shade would cost more than it shows at this size.
                all.push(room.piece([x - 0.09, top - 0.2, z - 0.09], [x + 0.09, top, z + 0.09], style.trim, Skin::Plain, sides));
                all.push(room.piece([x - 0.24, top - 0.34, z - 0.24], [x + 0.24, top - 0.2, z + 0.24], 0xffffff, Skin::Lamp, crate::ALL));
            } else {
                let box_ = ([x - 0.75, top - 0.08, z - 0.2], [x + 0.75, top, z + 0.2]);
                all.push(room.piece(box_.0, box_.1, 0xffffff, Skin::Lamp, sides | side::UNDER));
            }
        }
    }
    all
}
