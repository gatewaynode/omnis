//! `party.get`: the party as a client sees it, each member's sheet with the derived numbers, the
//! kits and the stores as rows the item commands take.

use crate::command::Rejection;
use crate::names::id_of;
use crate::party;
use crate::rest;
use crate::tactics::answers;
use crate::world::World;
use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{CharacterId, ItemId};
use omnis_data::{Ability, Alignment, Cost, Data, EquipSlot, Proficiency, Skill};
use omnis_rules::{
    ActionRef, ActiveEffect, Character, Criteria, DeathSaves, Equipped, Expiry, Ids, Named, Naming,
    Trigger, casting_ability, condition_id, modifier, proficiency_bonus, skill_bonus,
};
use serde::{Deserialize, Serialize};

/// One party member as a client sees it: the sheet plus the derived numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberView {
    /// The member's identity: what every command and event names it by. `PartyView.members`
    /// is in marching order.
    pub member: CharacterId,
    /// Display name.
    pub name: String,
    /// Race id.
    pub race: String,
    /// Class id.
    pub class: String,
    /// Level.
    pub level: u8,
    /// Experience.
    pub xp: u32,
    /// Hit points.
    pub hp: i32,
    /// Hit point maximum.
    pub hp_max: i32,
    /// Spell points.
    pub spell_points: u32,
    /// Spell point maximum.
    pub spell_points_max: u32,
    /// Armor class.
    pub ac: i64,
    /// The six scores in SRD order.
    pub scores: [u8; 6],
    /// In the front row.
    pub in_front: bool,
    /// Condition ids in effect.
    pub conditions: Vec<String>,
    /// At zero hit points.
    pub down: bool,
    /// Dead: carries the pack's `dead` condition.
    pub dead: bool,
    /// Can still take part in a fight: up, alive and not incapacitated.
    #[serde(default)]
    pub can_fight: bool,
    /// Death saving throws in progress.
    pub death_saves: DeathSaves,
    /// Spell ids known, in the order the caster learned them.
    #[serde(default)]
    pub spells: Vec<String>,
    /// The kit, in the order it was filled.
    #[serde(default)]
    pub equipment: Vec<ItemView>,
    /// What is worn and wielded, by slot.
    #[serde(default)]
    pub worn: Vec<(EquipSlot, String)>,
    /// The effects on the member.
    #[serde(default)]
    pub effects: Vec<EffectView>,
    /// Hit dice in all: one per level.
    #[serde(default)]
    pub hit_dice: u8,
    /// Hit dice not yet spent on short rests.
    #[serde(default)]
    pub hit_dice_left: u8,
    /// Spells owed by levels and not yet chosen at a trainer.
    #[serde(default)]
    pub spell_picks: u8,
    /// The experience has reached a level a trainer has not granted.
    #[serde(default)]
    pub ready: bool,
    /// The declared reactions and what could be declared.
    #[serde(default)]
    pub tactics: TacticsView,
    /// Background id.
    #[serde(default)]
    pub background: String,
    /// Alignment.
    pub alignment: Alignment,
    /// Age in years: the age at creation plus the years the party has lived since.
    #[serde(default)]
    pub age_years: i64,
    /// Proficiency bonus.
    #[serde(default)]
    pub proficiency: i64,
    /// The experience the next level needs, when there is one.
    #[serde(default)]
    pub next_xp: Option<i64>,
    /// Faces of the class's hit die.
    #[serde(default)]
    pub hit_die: u8,
    /// The class's saving throws with their bonus.
    #[serde(default)]
    pub saves: Vec<(Ability, i64)>,
    /// The proficient skills with their bonus, in SRD order.
    #[serde(default)]
    pub skills: Vec<(Skill, i64)>,
    /// The ability the member casts with, when the class casts.
    #[serde(default)]
    pub casting: Option<Ability>,
    /// Each score's modifier, in score order (M8 step 8d).
    #[serde(default)]
    pub modifiers: [i64; 6],
    /// The known spells with what each costs, in `spells` order (parity P6).
    #[serde(default)]
    pub known_spells: Vec<KnownSpellView>,
    /// The tools the member is proficient with, by item id (their class's and background's).
    #[serde(default)]
    pub tools: Vec<String>,
    /// What the member is expert in: proficiency counts twice there.
    #[serde(default)]
    pub expertise: Vec<Proficiency>,
    /// How many expertise picks the member owes (`PartyCommand::Pick`).
    #[serde(default)]
    pub expertise_owed: usize,
    /// What a pick may be made in; empty when nothing is owed.
    #[serde(default)]
    pub expertise_open: Vec<Proficiency>,
}

/// A known spell as the sheet shows it: its price in points and in the turn's budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownSpellView {
    /// The spell's id.
    pub spell: String,
    /// Text key of the spell's name.
    pub name: String,
    /// Spell level; 0 is a cantrip.
    pub level: u8,
    /// Spell points a cast charges: the `spell_points.cost` slot, as the cast evaluates it.
    pub cost: u32,
    /// What a cast spends of the turn: an action, a bonus action, a reaction, or nothing.
    pub pay: Cost,
}

/// One effect in force.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectView {
    /// The spell that made it.
    pub spell: String,
    /// Who cast it.
    pub caster: CharacterId,
    /// Minutes on the party clock before it ends; `None` when it ends at the bearer's next turn.
    pub minutes_left: Option<i64>,
}

/// A member's tactics as a client sees them (ARCHITECTURE.md §4.7).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticsView {
    /// The in-fight switch: off, no reaction fires.
    pub reactions_on: bool,
    /// The runbook takes the member's turns (stored; not built).
    pub auto: bool,
    /// The default runbook's entries, in the order they are tried.
    pub reactions: Vec<ReactionView>,
    /// The actions the member could declare, each with the triggers it answers.
    pub answers: Vec<AnswerView>,
}

/// One declared reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionView {
    /// Its entry in the default runbook, the `entry` that `PutReaction` and `RemoveReaction`
    /// take.
    pub entry: u8,
    /// The criteria set's name.
    pub name: String,
    /// The action as the commands carry it.
    pub action: ActionRef<Named>,
    /// The action's id (`attack` for the weapon).
    pub action_name: String,
    /// What raises it.
    pub trigger: Trigger,
    /// The criteria that must hold.
    pub when: Criteria<Named>,
}

/// An action a member could declare as a reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerView {
    /// The action as the commands carry it.
    pub action: ActionRef<Named>,
    /// The action's id (`attack` for the weapon).
    pub name: String,
    /// The triggers it can answer.
    pub triggers: Vec<Trigger>,
}

/// One row of a kit or the stores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemView {
    /// Item id, the `item` the item commands take.
    pub item: String,
    /// Text key of the item's name.
    pub name: String,
    /// How many.
    pub count: u16,
    /// The slot it equips into, if any.
    pub slot: Option<EquipSlot>,
    /// Whether Use does something with it.
    pub usable: bool,
    /// Whether a use spends one.
    pub consumable: bool,
    /// Worn or wielded by the kit's owner.
    pub equipped: bool,
}

/// The party as a client sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyView {
    /// Members in marching order.
    pub members: Vec<MemberView>,
    /// Slots the rules allow.
    pub slots: usize,
    /// Members in the front row.
    pub front_row: usize,
    /// The purse in copper pieces (100 to the gold piece).
    pub gold: u32,
    /// Gems.
    pub gems: u32,
    /// Food units.
    pub food: u32,
    /// The stores, in the order they were filled.
    #[serde(default)]
    pub inventory: Vec<ItemView>,
    /// The effects on the whole party.
    #[serde(default)]
    pub effects: Vec<EffectView>,
    /// Copper in the bank.
    #[serde(default)]
    pub bank: u32,
    /// The party clock's `elapsed` when the last long rest ended.
    #[serde(default)]
    pub last_long_rest: Option<i64>,
    /// Minutes before a long rest may begin; 0 when it may.
    #[serde(default)]
    pub long_rest_wait: u32,
}

/// `party.get`.
#[must_use]
pub fn party_view(world: &World, data: &Data) -> PartyView {
    let front_row = party::front_row(data);
    let now = world.party_clock().elapsed;
    let members = world
        .party
        .members
        .iter()
        .enumerate()
        .map(|(index, member)| member_view(world, data, now, member, index < front_row))
        .collect();
    PartyView {
        members,
        slots: party::slots(data),
        front_row,
        gold: world.party.gold,
        gems: world.party.gems,
        food: world.party.food,
        inventory: item_views(data, &world.party.inventory, None),
        effects: effect_views(data, &world.party.effects, now),
        bank: world.party.bank,
        last_long_rest: world.party.last_long_rest,
        long_rest_wait: match rest::too_soon(world, data, rest::long_rest_minutes(data)) {
            Err(Rejection::RestTooSoon { minutes }) => minutes,
            _ => 0,
        },
    }
}

fn member_view(
    world: &World,
    data: &Data,
    now: i64,
    member: &Character,
    in_front: bool,
) -> MemberView {
    let dead = condition_id(data, "dead");
    let class = data.classes.get(&member.class);
    let proficiency = proficiency_bonus(member.level, data).unwrap_or(2);
    let calendar = data.calendar();
    let year =
        i64::from(calendar.minutes_per_day.max(1)) * i64::from(calendar.days_per_year.max(1));
    MemberView {
        member: member.id,
        name: member.name.clone(),
        race: id_of(&data.registry.races, member.race),
        class: id_of(&data.registry.classes, member.class),
        level: member.level,
        xp: member.xp,
        hp: member.hp,
        hp_max: member.hp_max,
        spell_points: member.spell_points,
        spell_points_max: member.spell_points_max,
        ac: omnis_rules::armor_class(member, data),
        scores: member.scores,
        in_front,
        conditions: member
            .conditions
            .iter()
            .map(|c| id_of(&data.registry.conditions, *c))
            .collect(),
        down: member.is_down(),
        dead: dead.is_some_and(|d| member.conditions.contains(&d)),
        can_fight: crate::combat::state::can_fight(member, data),
        death_saves: member.death_saves,
        spells: member
            .known_spells
            .iter()
            .map(|s| id_of(&data.registry.spells, *s))
            .collect(),
        equipment: item_views(data, &member.equipment, Some(&member.equipped)),
        worn: member
            .equipped
            .iter()
            .map(|(slot, id)| (*slot, id_of(&data.registry.items, *id)))
            .collect(),
        effects: effect_views(data, &member.effects, now),
        hit_dice: member.level,
        hit_dice_left: member.level.saturating_sub(member.hit_dice_spent),
        spell_picks: member.spell_picks,
        ready: omnis_rules::ready(member, data).unwrap_or(false),
        tactics: tactics_view(data, member),
        background: id_of(&data.registry.backgrounds, member.background),
        alignment: member.alignment,
        age_years: i64::from(member.age_years) + (now - member.created_at).max(0) / year,
        proficiency,
        next_xp: data
            .rules
            .table("xp_thresholds")
            .and_then(|t| t.get(usize::from(member.level)).copied()),
        hit_die: class.map_or(8, |c| c.hit_die),
        saves: class.map_or_else(Vec::new, |c| {
            c.saving_throws
                .iter()
                .map(|a| (*a, modifier(member.scores[a.index()]) + proficiency))
                .collect()
        }),
        skills: Skill::ALL
            .iter()
            .filter(|s| member.skills.contains(s))
            .map(|s| (*s, skill_bonus(member, data, *s).unwrap_or(0)))
            .collect(),
        casting: casting_ability(member, data),
        modifiers: member.scores.map(modifier),
        known_spells: known_spells(world, data, member),
        tools: omnis_rules::tools(member, data).map(Into::into).collect(),
        expertise: member.expertise.iter().cloned().collect(),
        expertise_owed: omnis_rules::expertise_owed(member, data),
        expertise_open: omnis_rules::expertise_open(member, data),
    }
}

/// Each known spell with what a cast charges, worked out on a copy of the cast stream as the
/// road's rows are, so looking draws nothing.
fn known_spells(world: &World, data: &Data, member: &Character) -> Vec<KnownSpellView> {
    member
        .known_spells
        .iter()
        .filter_map(|id| {
            let def = data.spells.get(id)?;
            Some(KnownSpellView {
                spell: id_of(&data.registry.spells, *id),
                name: def.name.clone(),
                level: def.level,
                cost: crate::cast_view::cost(def, data, crate::cast_view::fresh(world)),
                pay: def.cost,
            })
        })
        .collect()
}

/// The default runbook's entries and the actions that could answer a trigger: the weapon and
/// each known spell (items and features answer nothing yet).
fn tactics_view(data: &Data, member: &Character) -> TacticsView {
    let tactics = &member.tactics;
    let reactions = tactics.active().map_or_else(Vec::new, |book| {
        book.entries
            .iter()
            .enumerate()
            .filter_map(|(row, (_, set))| {
                let set = tactics.library.get(usize::from(*set))?;
                let named = set.map(&Naming(data)).ok()?;
                Some(ReactionView {
                    entry: u8::try_from(row).ok()?,
                    name: set.name.clone(),
                    action_name: action_name(data, &set.action),
                    action: named.action,
                    trigger: set.trigger,
                    when: named.when,
                })
            })
            .collect()
    });
    let candidates = core::iter::once(ActionRef::<Ids>::Attack)
        .chain(member.known_spells.iter().map(|id| ActionRef::Spell(*id)));
    let answers = candidates
        .filter_map(|action| {
            let triggers: Vec<Trigger> = Trigger::ALL
                .into_iter()
                .filter(|t| answers(member, data, &action, *t))
                .collect();
            if triggers.is_empty() {
                return None;
            }
            Some(AnswerView {
                name: action_name(data, &action),
                action: action.map(&Naming(data)).ok()?,
                triggers,
            })
        })
        .collect();
    TacticsView {
        reactions_on: tactics.reactions_on,
        auto: tactics.auto,
        reactions,
        answers,
    }
}

/// An action's id as the packs name it.
fn action_name(data: &Data, action: &ActionRef) -> String {
    match action {
        ActionRef::Attack => "attack".to_owned(),
        ActionRef::Spell(id) => id_of(&data.registry.spells, *id),
        ActionRef::Item(id) => id_of(&data.registry.items, *id),
        ActionRef::Feature(name) => name.clone(),
    }
}

/// A counted list as rows; `equipped` marks the rows a kit's owner wears.
fn item_views(data: &Data, list: &[(ItemId, u16)], equipped: Option<&Equipped>) -> Vec<ItemView> {
    list.iter()
        .map(|(id, count)| {
            let def = data.items.get(id);
            ItemView {
                item: id_of(&data.registry.items, *id),
                name: def.map_or_else(|| "?".to_owned(), |d| d.name.clone()),
                count: *count,
                slot: def.and_then(|d| d.slot()),
                usable: def.is_some_and(|d| d.use_effect.is_some()),
                consumable: def.is_some_and(|d| d.consumable),
                equipped: equipped.is_some_and(|e| e.values().any(|worn| worn == id)),
            }
        })
        .collect()
}

fn effect_views(data: &Data, effects: &[ActiveEffect], now: i64) -> Vec<EffectView> {
    effects
        .iter()
        .map(|e| EffectView {
            spell: id_of(&data.registry.spells, e.source),
            caster: e.caster,
            minutes_left: match e.until {
                Expiry::Minute(m) => Some((m - now).max(0)),
                Expiry::NextTurn => None,
            },
        })
        .collect()
}
