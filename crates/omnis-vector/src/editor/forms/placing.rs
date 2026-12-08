//! The placement kinds of the palette and what a key names on the map: `Placing` with its
//! words, whether an id is taken in a kind's id space, and the placement a key finds. Moved out
//! of `editor/forms.rs` to keep that file well under a thousand lines. Bevy-free.

use omnis_sim::omnis_data::edit::Target;
use omnis_sim::omnis_data::encounter::FixedEncounter;
use omnis_sim::omnis_data::hook::CellHook;
use omnis_sim::omnis_data::lore::CellLore;
use omnis_sim::omnis_data::placement::{GroundDef, Placement};
use omnis_sim::omnis_data::rest_event::RestEventDef;
use omnis_sim::omnis_data::service::Site;
use omnis_sim::omnis_data::{MapDef, Portal};

/// Whether `id` names something of `kind`'s id space on the map: an encounter's or an object's
/// (one space, the loader's rule), a lore's, a cell hook's.
#[must_use]
pub fn id_taken(def: &MapDef, kind: Placing, id: &str) -> bool {
    match kind {
        Placing::Encounter | Placing::Object => {
            def.encounters.iter().any(|e| e.id == id) || def.objects.iter().any(|o| o.id == id)
        }
        Placing::Lore => def.lore.iter().any(|l| l.id == id),
        Placing::Hook => def.hooks.iter().any(|h| h.hook.id == id),
        Placing::Portal => def.portals.iter().any(|p| p.id == id),
        Placing::Activity | Placing::Ground => false,
    }
}

/// The placement kinds, in the palette's order: each is a stamp of the palette (the owner's
/// column, step 3, 2026-10-25; `super::stamp`), placed on a cell by a click with what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing {
    /// A portal to another map.
    Portal,
    /// A fixed encounter.
    Encounter,
    /// An activity (owner, 2026-10-24): what takes the party out of its stride into a decision;
    /// a town service's site today, more kinds as the engine gains their rules.
    Activity,
    /// A placed object.
    Object,
    /// A ground pile.
    Ground,
    /// A cell's lore.
    Lore,
    /// A cell's hook: what the cell does when something is done there.
    Hook,
}

impl Placing {
    /// Every kind, in the choice's order.
    pub const ALL: [Placing; 7] = [
        Placing::Portal,
        Placing::Encounter,
        Placing::Activity,
        Placing::Object,
        Placing::Ground,
        Placing::Lore,
        Placing::Hook,
    ];

    /// Its name in the palette.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Placing::Portal => "Portal",
            Placing::Encounter => "Encounter",
            Placing::Activity => "Activity",
            Placing::Object => "Object",
            Placing::Ground => "Ground pile",
            Placing::Lore => "Lore",
            Placing::Hook => "Hook",
        }
    }

    /// Its position in `ALL`.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The detail its stamp holds, as the choice under the palette names it.
    #[must_use]
    pub const fn detail(self) -> &'static str {
        match self {
            Placing::Portal => "link",
            Placing::Encounter => "monster",
            Placing::Activity => "service",
            Placing::Object => "kind",
            Placing::Ground => "item",
            Placing::Lore | Placing::Hook => "text",
        }
    }

    /// What the detail is one of, in a refusal ("the packs have no object kind").
    #[must_use]
    pub const fn what(self) -> &'static str {
        match self {
            Placing::Portal => "portal",
            Placing::Encounter => "monster",
            Placing::Activity => "service",
            Placing::Object => "object kind",
            Placing::Ground => "item",
            Placing::Lore | Placing::Hook => "text key",
        }
    }
}

/// The portal, encounter, site, rest event, object, pile, lore or cell hook of `def` that a key
/// names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found<'a> {
    /// A portal.
    Portal(&'a Portal),
    /// A fixed encounter.
    Encounter(&'a FixedEncounter),
    /// A service's site.
    Site(&'a Site),
    /// A rest event.
    RestEvent(&'a RestEventDef),
    /// A placed object.
    Object(&'a Placement),
    /// A ground pile.
    Ground(&'a GroundDef),
    /// A cell's lore.
    Lore(&'a CellLore),
    /// A cell's hook.
    Hook(&'a CellHook),
}

/// What `key` names in `def`, if it is there.
#[must_use]
pub fn find<'a>(def: &'a MapDef, key: &Target) -> Option<Found<'a>> {
    match key {
        Target::Portal { level, x, y } => def
            .portals
            .iter()
            .find(|p| p.level == *level && p.x == *x && p.y == *y)
            .map(Found::Portal),
        Target::Encounter { id } => def
            .encounters
            .iter()
            .find(|e| e.id == *id)
            .map(Found::Encounter),
        Target::Site { level, x, y } => def
            .sites
            .iter()
            .find(|s| s.level == *level && s.x == *x && s.y == *y)
            .map(Found::Site),
        Target::RestEvent { terrain, rest } => def
            .rest_events
            .iter()
            .find(|r| r.terrain == *terrain && r.rest == *rest)
            .map(Found::RestEvent),
        Target::Object { id } => def.objects.iter().find(|o| o.id == *id).map(Found::Object),
        Target::Ground { level, x, y } => def
            .ground
            .iter()
            .find(|g| g.level == *level && g.x == *x && g.y == *y)
            .map(Found::Ground),
        Target::Lore { id } => def.lore.iter().find(|l| l.id == *id).map(Found::Lore),
        Target::Hook { id } => def.hooks.iter().find(|h| h.hook.id == *id).map(Found::Hook),
    }
}
