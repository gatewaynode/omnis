//! What a member bears (universal hooks, step 7; `tasks/plans/character-hooks.md`): the hooks of
//! the items they wear, the conditions upon them and the features of their race, background
//! and class. They are heard on their bearer's own topic and answer only what that member does
//! or meets; a worn item's answers its own putting on and taking off, a condition's or a
//! feature's every one of its bearer's.
//!
//! The asks are here: before a member wears a thing or takes one off, before the last of a
//! worn item leaves their kit by their own hand, and before they cast. A death's burial is not
//! asked.

use super::{HookOwner, Source, ask, list};
use crate::bus::Subscriber;
use crate::combat::state::is_dead;
use crate::command::Rejection;
use crate::deed::{Act, Actor};
use crate::items::count_of;
use crate::world::World;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{BackgroundId, CharacterId, ClassId, ItemId, RaceId, SpellId};
use omnis_data::{Data, EquipSlot, Hook, HookOn};

/// A feature, by what gives it and its row there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureAt {
    /// The race's feature in this row.
    Race(RaceId, u8),
    /// The background's one feature.
    Background(BackgroundId),
    /// The class's feature in this row.
    Class(ClassId, u8),
}

/// Add the hooks `member` bears, in call order: those of what they wear, by slot; of the
/// conditions upon them; of their race's features, their background's and their class's at
/// their level. The item or the condition the deed is about is heard with them when the deed
/// is its putting on or its taking away.
pub(super) fn listen(
    heard: &mut Vec<Subscriber>,
    world: &World,
    data: &Data,
    member: CharacterId,
    source: &Source,
) {
    let Some(bearer) = world.party.members.iter().find(|m| m.id == member) else {
        return;
    };
    // The dead hear nothing.
    if is_dead(bearer, data) {
        return;
    }
    let map = world.position.map;
    let mut add = |owner: HookOwner| {
        if let Some(hooks) = hooks_of(data, owner) {
            list(heard, map, owner, hooks, |_| true);
        }
    };
    let mut worn: Vec<ItemId> = bearer.equipped.values().copied().collect();
    worn.extend(source.item.filter(|item| !worn.contains(item)));
    for item in worn {
        add(HookOwner::Item(member, item));
    }
    let mut upon = bearer.conditions.clone();
    upon.extend(source.condition.filter(|c| !upon.contains(c)));
    for condition in upon {
        add(HookOwner::Condition(member, condition));
    }
    let rows = |count: usize| (0..count).filter_map(|row| u8::try_from(row).ok());
    if let Some(race) = data.races.get(&bearer.race) {
        for row in rows(race.features.len()) {
            add(HookOwner::Feature(
                member,
                FeatureAt::Race(bearer.race, row),
            ));
        }
    }
    let background = FeatureAt::Background(bearer.background);
    add(HookOwner::Feature(member, background));
    if let Some(class) = data.classes.get(&bearer.class) {
        for row in rows(class.features.len()) {
            if class.features[usize::from(row)].level <= bearer.level {
                add(HookOwner::Feature(
                    member,
                    FeatureAt::Class(bearer.class, row),
                ));
            }
        }
    }
}

/// The hooks of what a member bears; none for a thing's or a cell's owner.
pub(super) fn hooks_of(data: &Data, owner: HookOwner) -> Option<&[Hook]> {
    Some(match owner {
        HookOwner::Item(_, item) => &data.items.get(&item)?.hooks,
        HookOwner::Condition(_, condition) => &data.conditions.get(&condition)?.hooks,
        HookOwner::Feature(_, FeatureAt::Race(race, row)) => {
            &data.races.get(&race)?.features.get(usize::from(row))?.hooks
        }
        HookOwner::Feature(_, FeatureAt::Background(background)) => {
            &data.backgrounds.get(&background)?.feature.hooks
        }
        HookOwner::Feature(_, FeatureAt::Class(class, row)) => {
            &data
                .classes
                .get(&class)?
                .features
                .get(usize::from(row))?
                .hooks
        }
        HookOwner::Thing(_) | HookOwner::Kind(_) | HookOwner::Cell(..) => return None,
    })
}

/// Whether `hook`, which `bearer` bears through `owner`, is about `act`: the deed is its
/// bearer's own, and a worn item's hook on a putting on or a taking off is about that item.
pub(super) fn about(hook: &Hook, owner: HookOwner, bearer: CharacterId, act: &Act) -> bool {
    let own = |of: ItemId| match owner {
        HookOwner::Item(_, item) => item == of,
        _ => true,
    };
    match (hook.on, act) {
        (HookOn::Equip, Act::Equipped { member, item, .. })
        | (HookOn::Unequip, Act::Unequipped { member, item, .. }) => {
            *member == bearer && own(*item)
        }
        (HookOn::Cast, Act::Cast { caster, .. }) => *caster == bearer,
        (HookOn::Healed, Act::Healed { member, .. })
        | (HookOn::Hurt, Act::Hurt { member, .. })
        | (HookOn::Down, Act::Down { member })
        | (HookOn::Up, Act::Up { member }) => *member == bearer,
        (
            HookOn::Condition { set },
            Act::Condition {
                member,
                condition,
                applied,
            },
        ) => {
            let own = match owner {
                HookOwner::Condition(_, own) => own == *condition,
                _ => true,
            };
            *member == bearer && set == *applied && own
        }
        _ => false,
    }
}

/// The mark a hook of `owner` that answers once leaves on its bearer
/// (`Character::hooked`): what bears it, by its id in the packs, and the hook's id.
fn mark_of(data: &Data, owner: HookOwner, hook: &str) -> Option<String> {
    let names = &data.registry;
    Some(match owner {
        HookOwner::Item(_, item) => format!("item:{}/{hook}", names.items.name(item)?),
        HookOwner::Condition(_, condition) => {
            format!("condition:{}/{hook}", names.conditions.name(condition)?)
        }
        HookOwner::Feature(_, FeatureAt::Race(race, row)) => {
            format!("race:{}#{row}/{hook}", names.races.name(race)?)
        }
        HookOwner::Feature(_, FeatureAt::Background(background)) => {
            format!("background:{}/{hook}", names.backgrounds.name(background)?)
        }
        HookOwner::Feature(_, FeatureAt::Class(class, row)) => {
            format!("class:{}#{row}/{hook}", names.classes.name(class)?)
        }
        HookOwner::Thing(_) | HookOwner::Kind(_) | HookOwner::Cell(..) => return None,
    })
}

/// Whether `hook`, which answers once, has answered for `bearer`.
pub(super) fn spent(
    world: &World,
    data: &Data,
    owner: HookOwner,
    bearer: CharacterId,
    hook: &str,
) -> bool {
    let member = world.party.members.iter().find(|m| m.id == bearer);
    let mark = mark_of(data, owner, hook);
    member
        .zip(mark)
        .is_some_and(|(m, mark)| m.hooked.contains(&mark))
}

/// Mark `hook`, which answers once, as having answered for `bearer`.
pub(super) fn mark(
    world: &mut World,
    data: &Data,
    owner: HookOwner,
    bearer: CharacterId,
    hook: &str,
) {
    let member = world.party.members.iter_mut().find(|m| m.id == bearer);
    if let Some((member, mark)) = member.zip(mark_of(data, owner, hook)) {
        member.hooked.insert(mark);
    }
}

/// Ask before `member` takes `item` out of `slot`.
pub(crate) fn before_unequip(
    world: &World,
    data: &Data,
    member: CharacterId,
    slot: EquipSlot,
    item: ItemId,
) -> Result<(), Rejection> {
    let act = Act::Unequipped { member, slot, item };
    ask(world, data, Actor::Member(member), act).map(|_| ())
}

/// Ask before `member` wears or wields `item` in `slot`.
pub(crate) fn before_equip(
    world: &World,
    data: &Data,
    member: CharacterId,
    slot: EquipSlot,
    item: ItemId,
) -> Result<(), Rejection> {
    let act = Act::Equipped { member, slot, item };
    ask(world, data, Actor::Member(member), act).map(|_| ())
}

/// Ask before `caster` casts `spell` for `points`.
pub(crate) fn before_cast(
    world: &World,
    data: &Data,
    caster: CharacterId,
    spell: SpellId,
    points: u32,
) -> Result<(), Rejection> {
    let act = Act::Cast {
        caster,
        spell,
        points,
    };
    ask(world, data, Actor::Member(caster), act).map(|_| ())
}

/// Ask before `count` of `item` leave the kit of the member in slot `own` by their own hand:
/// when the last of a worn item would go, its taking off is asked first.
pub(crate) fn before_leaving(
    world: &World,
    data: &Data,
    own: usize,
    item: ItemId,
    count: u16,
) -> Result<(), Rejection> {
    let Some(member) = world.party.members.get(own) else {
        return Ok(());
    };
    if count_of(&member.equipment, item) > count {
        return Ok(());
    }
    for (slot, worn) in &member.equipped {
        if *worn == item {
            before_unequip(world, data, member.id, *slot, item)?;
        }
    }
    Ok(())
}
