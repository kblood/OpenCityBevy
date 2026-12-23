//! Paints the game's texts, bars and map, which it notes down order by order, into the renderer's overlay.

use oc_amiga_render::overlay::{self, Overlay, Plan};
use oc_hud::{canvas, canvas::Order, city_map::COLOURS, plugin::HudNotes};

fn area(a: canvas::Area) -> overlay::Area {
    overlay::Area::new(a.x, a.y, a.w, a.h)
}

pub fn paint(notes: &mut HudNotes, on: &mut Overlay) {
    // What comes before a wipe of everything is never seen.
    let whole = |o: &Order| matches!(o, Order::Wipe(a) if a.w >= on.width && a.h >= on.height);
    let from = notes.orders.iter().rposition(whole).unwrap_or(0);
    for order in notes.orders.drain(..).skip(from) {
        match order {
            Order::Wipe(a) => on.wipe(area(a)),
            Order::Rect(a, ink) => on.rect(area(a), ink),
            Order::Text { x, y, text, scale, ink, grow, room } => on.text(x, y, &text, scale, ink, grow, area(room)),
            Order::Plan { y, from, to, copy, at, step } => {
                if let Some(l) = notes.levels.get(copy as usize) {
                    let plan = Plan { width: l.width as i32, height: l.height as i32, dots: &l.dots, inks: &COLOURS };
                    on.plan(y, from, to, at.into(), step.into(), &plan);
                }
            }
        }
    }
    // A map over the whole screen needs many for a moment.
    if notes.orders.capacity() > 2048 {
        notes.orders.shrink_to(512);
    }
}
