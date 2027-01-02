# The ring

Tab opens one ring, everywhere: on foot, in a car, in a boat, on a bike. What is on it is built from the situation, and it knows
nothing of what it shows. Every system offers its entries, and the ring hands back the key of the one that was chosen.

The types are in `crates/oc-contract/src/ring.rs`: `Entry`, `RingOffers`, `RingSet`, `Chose`.

## The contract

- **Offer.** In each frame, a system that has something to show pushes `Entry` values into `RingOffers` in `RingSet::Offer`.
  `RingSet::Clear` runs first and empties it; `RingSet::Tidy` runs after the providers; the HUD reads it in `RingSet::Show`.
  A system that offers nothing shows nothing.
- **Entry.** `place` (`TOP` or the key of a group), `key` (namespaced: `weapon:pistol`, `car:lights`, `food:sandwich`,
  `group:guns`), `label` (the words on the plate), `state` (short words for the middle: `12 rounds`, `on`, `KISS FM`), `picture`
  (an id the HUD knows, or empty), `enabled` (false greys it), `opens` (a group: taking it opens the ring of that group), `lit`
  (it is on now, shown without pointing).
- **Groups.** An entry with `opens: true` is a group. It is shown only when at least one entry sits in it; a group with nothing
  is not shown. Inside a group, taking a leaf chooses it; a group never chooses.
- **Choice.** When the player takes a leaf, the ring writes `Chose { key }`. The system that offered the key reads the message
  and acts on it. The ring never acts on a key itself.
- **Nothing else.** Keys and pad are the ring's business; the ring does not know a weapon from a car. Providers do not read the
  ring's state to decide what to offer, except through the situation they already know (what the player has, where the player is).

## Standard groups, order and cost

- The ring owns the groups. `oc-contract::ring` has the keys in `ORDER`: `group:guns`, `group:large`, `group:melee`, `group:throw`,
  `group:tools`, `group:food`, `group:clothes`, `phone`, `group:radio`, `group:controls`, `group:mate`. Providers put a leaf in a
  group by `place`, and never offer a group themselves. `RingOffers::tidy()` (in `RingSet::Tidy`) adds each standard group that
  has something in it, and sorts the top ring into `ORDER`, so things keep their place.
- Cost: providers run `.run_if(ring_open)`. `RingOpen` is written by the HUD in `RingSet::Input`, so a ring that opens this frame is
  filled in its first frame. While the ring is closed nobody builds a string.
- Two entries with one key: the first one offered wins; a debug build prints the second one.
- `choose(offers, key)` gives the `Chose` only for an enabled leaf. A disabled entry, a group, or an unknown key gives nothing.

## Who offers what

| Provider | Keys | Notes |
|---|---|---|
| Weapons (`oc-hud`) | `weapon:<id>`, groups `group:guns`, `group:large`, `group:melee`, `group:throw` | Today's weapons ring, as groups. |
| Vehicle controls (`oc-hud`) | `car:<id>`, group `group:controls` when more than about four | Today's car ring, in the same ring. |
| Food and drink | `food:<id>` | Only what the player carries. |
| Radio | `radio:<id>` | On foot with headphones, in a car always. |
| Phone | `phone:open` | Disabled when there is no signal. |
| Mate's orders | `mate:<id>` | Only when a mate is along. |
| Clothes (`fb-wear`) | `wear:<id>` | Hats, glasses, masks, vests. |
| Tools (`fb-tools`) | `tool:<id>` | Tools for break-ins, the flashlight. |

Entries are offered by their own crate: the ring does not list them.

## Keys and pictures

- Tab opens the ring; point and click (or point and let go of Tab) takes or opens; right mouse, Esc or the middle goes back.
- Arrow keys, WASD and the pad work too. The ring opens in under 0.1 s. Time slows as today. The number keys and the wheel of the mouse keep working.
- A group's second ring shows its entries with picture, name, and count or state.

## Adding an entry

1. In your crate's system, `.in_set(RingSet::Offer)`.
2. When the situation holds, `offers.offer(Entry::top("car:lights", "Headlights").lit(car.lights))`.
3. Read `Chose` in a system of yours, and act only on the keys you offered.

Tests of the contract: `cargo test -p oc-contract --lib ring`.
