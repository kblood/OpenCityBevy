//! The one ring (Tab, the pad's ring button, or the weapon wheel's key): what it shows is built from what systems offer it, and
//! it hands back the key of what was chosen. The ring knows nothing about guns, cars or phones. See `docs/RING.md`.
//!
//! Every frame, while the game runs, providers push their entries into [`RingOffers`] in the `Offer` set, which runs after
//! `RingSet::Clear` and before `RingSet::Show`. The ring reads them, draws them, and writes a [`Chose`] message when the player
//! takes a leaf. A provider that does not offer an entry does not show it: nothing is greyed out that was never offered.

use bevy_ecs::prelude::*;

/// The order of the ring in the `Update` schedule. `Clear` empties [`RingOffers`], the providers push into it in `Offer`, and the
/// HUD reads it in `Show`. Providers go `.in_set(RingSet::Offer)`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RingSet {
    Clear,
    Offer,
    Show,
}

/// The place an entry sits in: [`TOP`] is the first ring, anything else is the id of a group that was offered at the top (or
/// inside another group).
pub const TOP: &str = "";

/// One thing on the ring.
///
/// - `place`: [`TOP`], or the `key` of the group entry it sits in.
/// - `key`: namespaced id (`"weapon:pistol"`, `"car:lights"`, `"food:sandwich"`, `"group:guns"`). It is what [`Chose`] hands back.
/// - `label`: the words on the plate, such as "Pistol" or "Radio: next station".
/// - `state`: short words for the middle of the ring, such as "12 rounds", "on", "off", "KISS FM". Empty when there is none.
/// - `picture`: the id of a picture the HUD knows (its own art), or empty for words only.
/// - `enabled`: false shows the entry greyed, for something one has but cannot use just now.
/// - `opens`: true makes this a group. Taking it opens the ring of the group, and does not emit [`Chose`].
/// - `lit`: it is on now (the lights are on, the radio plays), shown on its plate without pointing at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub place: String,
    pub key: String,
    pub label: String,
    pub state: String,
    pub picture: String,
    pub enabled: bool,
    pub opens: bool,
    pub lit: bool,
}

impl Entry {
    /// An entry that is on the top ring, enabled, with no picture.
    pub fn top(key: impl Into<String>, label: impl Into<String>) -> Self {
        Entry {
            place: TOP.into(),
            key: key.into(),
            label: label.into(),
            state: String::new(),
            picture: String::new(),
            enabled: true,
            opens: false,
            lit: false,
        }
    }
    /// A leaf in a group: `place` is the group's key.
    pub fn within(place: impl Into<String>, key: impl Into<String>, label: impl Into<String>) -> Self {
        Entry { place: place.into(), ..Entry::top(key, label) }
    }
    /// A group, on the top ring, that opens the ring with its entries in it.
    pub fn group(key: impl Into<String>, label: impl Into<String>) -> Self {
        Entry { opens: true, ..Entry::top(key, label) }
    }
    pub fn state(mut self, state: impl Into<String>) -> Self {
        self.state = state.into();
        self
    }
    pub fn picture(mut self, picture: impl Into<String>) -> Self {
        self.picture = picture.into();
        self
    }
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
}

/// Everything offered to the ring this frame. Cleared in `RingSet::Clear`; providers push in `RingSet::Offer`.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct RingOffers(pub Vec<Entry>);

impl RingOffers {
    pub fn offer(&mut self, entry: Entry) {
        self.0.push(entry);
    }
    /// The entries sitting in `place`, in the order they were offered.
    pub fn in_place<'a>(&'a self, place: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.0.iter().filter(move |e| e.place == place)
    }
    /// The groups that the ring shows: a group with nothing in it is not in the list, so it is not shown.
    pub fn groups(&self) -> impl Iterator<Item = &Entry> + '_ {
        self.0.iter().filter(|e| e.opens && self.0.iter().any(|c| c.place == e.key))
    }
    /// The entry with this key, if it was offered.
    pub fn find(&self, key: &str) -> Option<&Entry> {
        self.0.iter().find(|e| e.key == key)
    }
}

/// The player chose a leaf of the ring. Only leaves: a group opens, it is not chosen. The system that offered the key acts on it.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct Chose {
    pub key: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_with_nothing_in_it_is_not_shown() {
        let mut o = RingOffers::default();
        o.offer(Entry::group("group:guns", "Guns"));
        o.offer(Entry::group("group:food", "Food and drink"));
        o.offer(Entry::within("group:guns", "weapon:pistol", "Pistol").state("12 rounds"));
        let shown: Vec<&str> = o.groups().map(|g| g.key.as_str()).collect();
        assert_eq!(shown, ["group:guns"]);
    }

    #[test]
    fn a_disabled_entry_is_still_offered_and_is_found_by_its_key() {
        let mut o = RingOffers::default();
        o.offer(Entry::top("phone:open", "Phone").disabled());
        let e = o.find("phone:open").expect("offered");
        assert!(!e.enabled);
        assert!(o.find("car:lights").is_none());
    }

    #[test]
    fn the_top_ring_and_a_group_are_told_apart() {
        let mut o = RingOffers::default();
        o.offer(Entry::top("phone:open", "Phone"));
        o.offer(Entry::group("group:guns", "Guns"));
        o.offer(Entry::within("group:guns", "weapon:rifle", "Rifle"));
        assert_eq!(o.in_place(TOP).count(), 2);
        assert_eq!(o.in_place("group:guns").count(), 1);
    }
}
