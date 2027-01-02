//! The one ring (Tab, the pad's ring button, or the weapon wheel's key): what it shows is built from what systems offer it, and
//! it hands back the key of what was chosen. The ring knows nothing about guns, cars or phones. See `docs/RING.md`.
//!
//! Every frame, while the game runs, providers push their entries into [`RingOffers`] in the `Offer` set, which runs after
//! `RingSet::Clear` and before `RingSet::Show`. The ring reads them, draws them, and writes a [`Chose`] message when the player
//! takes a leaf. A provider that does not offer an entry does not show it: nothing is greyed out that was never offered.

use bevy_ecs::prelude::*;

/// The order of the ring in the `Update` schedule. `Input` decides whether the ring is open ([`RingOpen`]); `Clear` empties
/// [`RingOffers`]; providers push into it in `Offer`; `Tidy` sorts it and adds the standard groups; the HUD reads it in `Show`.
/// Providers go `.in_set(RingSet::Offer).run_if(ring_open)`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RingSet {
    Input,
    Clear,
    Offer,
    Tidy,
    Show,
}

/// The one ring (F6) is switched on for a trial with the environment variable `OC_ONE_RING`. Off: the old rings work as before.
/// Removed with step 4 of F6, when the old rings are gone.
pub fn trial() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OC_ONE_RING").is_some())
}

/// Whether the ring is open this frame, or opens this frame. Written by the HUD in [`RingSet::Input`], before any provider runs,
/// so the first frame of a ring is already filled. Providers must only build their strings when this is true:
/// `.run_if(ring_open)`. The ring is closed when the game is paused or the player is not in a place that has a ring.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingOpen(pub bool);

/// Run condition for providers: builds their entries only while the ring is open.
pub fn ring_open(open: Res<RingOpen>) -> bool {
    open.0
}

/// The standard groups, in the order the ring shows them. A leaf goes to a group by `place`; the ring adds the group itself (as an
/// entry that opens it) when something sits in it. Providers only offer leaves.
pub const GROUP_GUNS: &str = "group:guns";
pub const GROUP_LARGE: &str = "group:large";
pub const GROUP_MELEE: &str = "group:melee";
pub const GROUP_THROW: &str = "group:throw";
pub const GROUP_TOOLS: &str = "group:tools";
pub const GROUP_FOOD: &str = "group:food";
pub const GROUP_CLOTHES: &str = "group:clothes";
pub const PHONE: &str = "phone";
pub const GROUP_RADIO: &str = "group:radio";
pub const GROUP_CONTROLS: &str = "group:controls";
pub const GROUP_MATE: &str = "group:mate";

/// Every standard key in the order the ring shows them, so things keep their place. Groups and the phone share this list.
pub const ORDER: [&str; 11] = [
    GROUP_GUNS,
    GROUP_LARGE,
    GROUP_MELEE,
    GROUP_THROW,
    GROUP_TOOLS,
    GROUP_FOOD,
    GROUP_CLOTHES,
    PHONE,
    GROUP_RADIO,
    GROUP_CONTROLS,
    GROUP_MATE,
];

/// The words on a standard group's plate.
pub fn group_label(key: &str) -> &'static str {
    match key {
        GROUP_GUNS => "Guns",
        GROUP_LARGE => "Large guns",
        GROUP_MELEE => "Melee",
        GROUP_THROW => "Throwables",
        GROUP_TOOLS => "Tools",
        GROUP_FOOD => "Food and drink",
        GROUP_CLOTHES => "Clothes",
        PHONE => "Phone",
        GROUP_RADIO => "Radio",
        GROUP_CONTROLS => "Controls",
        GROUP_MATE => "Mate",
        _ => "",
    }
}

fn order_of(key: &str) -> usize {
    ORDER.iter().position(|k| *k == key).unwrap_or(ORDER.len())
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
    /// Offers an entry. A key offered twice: the first one wins, and a debug build says so. Returns whether it was taken.
    pub fn offer(&mut self, entry: Entry) -> bool {
        if self.find(&entry.key).is_some() {
            #[cfg(debug_assertions)]
            eprintln!("ring: key {:?} offered twice; the first one wins", entry.key);
            return false;
        }
        self.0.push(entry);
        true
    }
    /// Sorts the top ring into [`ORDER`] (unknown keys last, in the order they came), and adds a group entry for each standard group
    /// that has something in it. Run once per frame in [`RingSet::Tidy`], after every provider.
    pub fn tidy(&mut self) {
        let mut groups = Vec::new();
        for key in ORDER {
            if key.starts_with("group:") && self.in_place(key).next().is_some() {
                groups.push(Entry::group(key, group_label(key)));
            }
        }
        self.0.retain(|e| !(e.opens && e.place == TOP && ORDER.contains(&e.key.as_str())));
        self.0.extend(groups);
        // Stable sort: entries keep the order they were offered in, inside the same place.
        self.0.sort_by_key(|e| if e.place == TOP { order_of(&e.key) } else { ORDER.len() + 1 });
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

/// What a take of `key` gives: a [`Chose`] for an enabled leaf that was offered, and nothing for a group, a disabled entry, or a key
/// that is not on the ring. The HUD calls this; a disabled leaf never gives one.
pub fn choose(offers: &RingOffers, key: &str) -> Option<Chose> {
    let e = offers.find(key)?;
    (e.enabled && !e.opens).then(|| Chose { key: e.key.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::system::RunSystemOnce;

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
    fn a_key_offered_twice_keeps_the_first_and_a_disabled_leaf_gives_no_choice() {
        let mut o = RingOffers::default();
        assert!(o.offer(Entry::top("phone", "Phone")));
        assert!(!o.offer(Entry::top("phone", "Second phone")));
        assert_eq!(o.find("phone").map(|e| e.label.as_str()), Some("Phone"));
        assert!(choose(&o, "phone").is_some());
        o.offer(Entry::within(GROUP_FOOD, "food:sandwich", "Sandwich").disabled());
        assert_eq!(choose(&o, "food:sandwich"), None);
        assert_eq!(choose(&o, "nothing:here"), None);
    }

    #[test]
    fn tidy_puts_the_standard_groups_in_their_order_and_hides_empty_ones() {
        let mut o = RingOffers::default();
        o.offer(Entry::within(GROUP_FOOD, "food:sandwich", "Sandwich"));
        o.offer(Entry::top(PHONE, "Phone"));
        o.offer(Entry::within(GROUP_GUNS, "weapon:pistol", "Pistol"));
        o.tidy();
        let top: Vec<&str> = o.in_place(TOP).map(|e| e.key.as_str()).collect();
        assert_eq!(top, [GROUP_GUNS, GROUP_FOOD, PHONE]);
        assert!(o.find(GROUP_LARGE).is_none());
        assert!(o.find(GROUP_GUNS).expect("group").opens);
        // Tidy twice changes nothing.
        let once = o.clone();
        o.tidy();
        assert_eq!(o, once);
    }

    #[test]
    fn providers_run_only_while_the_ring_is_open() {
        let mut world = World::new();
        world.insert_resource(RingOpen(false));
        assert!(!world.run_system_once(ring_open).unwrap());
        world.insert_resource(RingOpen(true));
        assert!(world.run_system_once(ring_open).unwrap());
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
