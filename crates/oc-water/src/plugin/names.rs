//! A name stays with a boat when it leaves its berth, loses its skipper or changes hands.

use super::*;
use oc_city::lettering::{EditLine, LETTERS};

const LENGTH: usize = 12;
const MENU: &str = "boat-name";

#[rustfmt::skip]
const NAMES: [&str; 96] = [
    "BLUE RECEIPT", "LAST FERRY", "HALF A KNOT", "PAY LATER", "SALT MONEY", "NIGHT JAR",
    "TWO FOR TEA", "BAY LEAF", "DEEP POCKET", "HIGH WATER", "SECOND WIND", "SUN TAX",
    "SOFT LANDING", "SLOW MAIL", "RED LANTERN", "LITTLE LESS", "FREE REFILL", "AFT HOURS",
    "BENT SPOON", "MUD LARK", "NO FIXED FEE", "OFF DUTY", "TIDE TABLE", "ODD SOCK",
    "TIN WHISTLE", "WET INK", "LUCKY BREAK", "DUE SOUTH", "GREY MULLET", "SPARE CHANGE",
    "BACK PAY", "AFTER LUNCH", "DARK HORSE", "PIER REVIEW", "SHOAL MATE", "HIGH HOPES",
    "LAZY REEF", "PAPER TIGER", "FOG BANK", "OPEN TAB", "OLD HABIT", "SILVER WAKE",
    "MOON MILK", "LAST WORD", "TAX RETURN", "WIDE BERTH", "DECK CHAIR", "WRONG WAY",
    "LATE AGAIN", "WARM RAIN", "HUSH MONEY", "SIDE BET", "LOW HUM", "FINE PRINT",
    "SOFT SELL", "BANANA PEEL", "NARROW MISS", "ALL CLEAR", "ON CREDIT", "HEAVY DEW",
    "LOOSE ENDS", "CALM CLAIM", "TIN ROOF", "HALF PRICE", "SEVEN BELLS", "WILD MINT",
    "DRY SPELL", "HUSH HUSH", "NO RUSH", "MORNING FOG", "STILL HERE", "SMALL HOURS",
    "SOUR LIME", "LIGHT BILL", "TALL TALE", "ONE MORE", "BAY WINDOW", "BLUE THREAD",
    "SUNDAY BEST", "NO FORWARD", "OLD OAR", "SHORT NOTICE", "SALT SHAKER", "BIG MAYBE",
    "CASH ONLY", "DUSK PATROL", "NORTH STAR", "COLD TEA", "MISSING LINK", "LAST STRAW",
    "WATER BILL", "STRAW HAT", "QUIET PLEASE", "FAIR SHARE", "EARLY BIRD", "ODD TIDE",
];

/// 37 and 96 are coprime. Every regular berth and route gets a different name.
/// A route may start at any waypoint, so never use its position as a seed.
pub(super) fn regular(seed: usize) -> String {
    NAMES[(seed * 37 + 7) % NAMES.len()].into()
}

/// For broker, mission and staged boats without a fleet slot, use the original launch,
/// never a moving position, entity number or the game's random sequence.
pub(super) fn launch(model: &str, at: Vec2, paint: u32) -> String {
    let seed = model
        .bytes()
        .chain(at.x.to_le_bytes())
        .chain(at.y.to_le_bytes())
        .chain(paint.to_le_bytes())
        .fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    regular((seed as usize) % NAMES.len())
}

pub(super) fn valid(name: &str) -> bool {
    !name.is_empty() && name.len() <= LENGTH && name.trim() == name && name.chars().all(|c| LETTERS.contains(c))
}

#[derive(Resource, Default)]
pub(super) struct Editor(Option<Draft>);

struct Draft {
    boat: Entity,
    line: EditLine<LENGTH>,
}

impl Editor {
    pub(super) fn open(&mut self, boat: Entity, name: &str, menu: &mut Menu, pressed: &mut Pressed, writing: &mut Writing) {
        if !menu.owner.is_empty() || !valid(name) {
            return;
        }
        let draft = Draft { boat, line: EditLine::new(name) };
        writing.owner = MENU;
        pressed.focus = Focus::Menu;
        pressed.just.clear();
        menu.owner = MENU.into();
        menu.chosen = 0;
        draft.draw(menu);
        self.0 = Some(draft);
    }
}

impl Draft {
    fn draw(&self, menu: &mut Menu) {
        let name = self.line.text();
        menu.title = format!("Boat name   {name}");
        menu.note = "Type or use the arrows to change letters".into();
        menu.rows = self
            .line
            .letters
            .iter()
            .enumerate()
            .map(|(i, &c)| MenuRow {
                text: format!("Letter {}", i + 1),
                right: if c == b' ' { "< gap >".into() } else { format!("< {} >", char::from(c)) },
                greyed: false,
            })
            .collect();
        menu.rows.push(MenuRow { text: "Name the boat".into(), right: "Free".into(), greyed: name.is_empty() });
        menu.rows.push(MenuRow { text: "Cancel".into(), ..default() });
    }
    // Like a number plate. The HUD can also point straight at a row with the mouse.
    fn change(&mut self, pressed: &Pressed, row: &mut usize) {
        let count = LENGTH + 2;
        if pressed.now(Action::Up) {
            *row = (*row + count - 1) % count;
        } else if pressed.now(Action::Down) || pressed.now(Action::Accept) {
            *row = (*row + 1) % count;
        } else if *row < LENGTH && (pressed.now(Action::Left) || pressed.now(Action::Right)) {
            self.line.step(*row, pressed.now(Action::Right));
        }
    }
}

pub(super) fn edit(
    mut editor: ResMut<Editor>,
    mut writing: ResMut<Writing>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    me: Me,
    yard: Res<Yard>,
    mut boats: Query<(&mut Craft, &Vehicle)>,
    mut save: MessageWriter<SaveRequest>,
) {
    let Some(draft) = &mut editor.0 else { return };
    if writing.owner == MENU {
        writing.owner = "";
    }
    if menu.owner != MENU {
        editor.0 = None;
        return;
    }
    let nearby = |craft: &Craft| {
        me.single().is_ok_and(|(_, body, seat, swimmer)| {
            seat.is_none() && swimmer.is_none() && craft.boat.gap(&yard.0[craft.kind].model, body.at) < REACH + 0.5
        })
    };
    if let Ok((mut craft, vehicle)) = boats.get_mut(draft.boat)
        && vehicle.keeper == Keeper::Player
        && vehicle.seats[0].is_none()
        && craft.down == 0.0
        && nearby(&craft)
        && !pressed.now(Action::Back)
    {
        let accept = pressed.now(Action::Accept);
        if !accept || menu.chosen < LENGTH {
            if !writing.typed.is_empty() {
                draft.line.enter(&mut menu.chosen, &writing.typed);
                draft.draw(&mut menu);
            } else if !pressed.just.is_empty() {
                if accept && draft.line.typing {
                    menu.chosen = LENGTH;
                } else {
                    draft.change(&pressed, &mut menu.chosen);
                }
                draft.draw(&mut menu);
            }
            writing.owner = MENU;
            return;
        }
        if menu.chosen == LENGTH {
            let name = draft.line.text();
            if !valid(&name) {
                writing.owner = MENU;
                return;
            }
            if craft.name != name {
                craft.name = name;
                save.write(SaveRequest { load: false });
            }
        }
    }
    editor.0 = None;
    *menu = Menu::default();
    pressed.focus = Focus::Game;
    pressed.just.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn register_fits_the_lettering_and_has_no_repeats() {
        let mut names = NAMES;
        names.sort_unstable();
        assert!(names.iter().all(|s| valid(s)));
        assert!(names.windows(2).all(|p| p[0] != p[1]));
        let regulars: std::collections::BTreeSet<_> = (0..BERTHS.len() + ROUTES.len()).map(regular).collect();
        assert_eq!(regulars.len(), BERTHS.len() + ROUTES.len());
    }

    #[test]
    fn a_launch_has_a_repeatable_name() {
        let at = Vec2::new(700.0, 300.0);
        let name = launch("tern_sloop", at, 0x123456);
        assert!(valid(&name));
        assert_eq!(name, launch("tern_sloop", at, 0x123456));
        assert_ne!(name, launch("tern_sloop", at + Vec2::X, 0x123456));
    }
}
