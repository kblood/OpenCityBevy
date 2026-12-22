//! How a soldier of the Coastal Reserve looks: colours and pieces for the figures. No insignia, only a level dash and a dot.

/// The words are those of the figures: `Top::Vest` over long sleeves, `HatShape::Helmet`, `Extra::Backpack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uniform {
    /// Round, low over the ears, with a cloth cover and a dark band.
    pub helmet: u32,
    pub helmet_band: u32,
    /// Padded and sleeveless, with pouches.
    pub vest: u32,
    /// Field shirt and trousers.
    pub shirt: u32,
    pub trousers: u32,
    pub trim: u32,
    pub boots: u32,
    pub soles: u32,
    pub pack: Option<u32>,
    pub goggles: Option<u32>,
}

/// Soldiers from a truck: sand and olive. Nobody mistakes them for the dark blue of the police.
pub const RIFLEMAN: Uniform = Uniform {
    helmet: 0x6B7350,
    helmet_band: 0x3A3F2C,
    vest: 0x565E40,
    shirt: 0x9A9468,
    trousers: 0x8A855C,
    trim: 0xC9B98A,
    boots: 0x4A3B2A,
    soles: 0x1F1B16,
    pack: Some(0x4C5338),
    goggles: None,
};
/// Drivers and gunners: no pack, and goggles.
pub const CREWMAN: Uniform = Uniform { vest: 0x474E36, pack: None, goggles: Some(0x2C3A3E), ..RIFLEMAN };
/// Guards of the depot: a sand-coloured cover on the helmet.
pub const GUARD: Uniform = Uniform { helmet: 0xB5A678, pack: None, ..RIFLEMAN };

/// What a soldier takes, and what armour is worth. An officer has 100 and none.
pub const HEALTH: f32 = 130.0;
pub const ARMOUR: f32 = 50.0;
