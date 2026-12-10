//! Resolution of the character-facing content: races, classes, backgrounds, items, conditions,
//! spells, monsters, services, and rules. Cross-references are checked by id string while the file paths
//! are still known, then everything is interned and the rules are compiled.

use crate::biosphere::BiosphereDef;
use crate::character::{Background, Class, Race};
use crate::condition::Condition;
use crate::error::DataError;
use crate::flag::FlagDef;
use crate::item::Item;
use crate::loader::Data;
use crate::loot::LootTable;
use crate::monster::Monster;
use crate::object::{ObjectKind, check_objects};
use crate::region::RegionDef;
use crate::registry::Interner;
use crate::rules::{self, RulesFile};
use crate::service::ServiceDef;
use crate::spell::Spell;
use crate::tileset::Tileset;
use omnis_expr::Rules;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A data type the loader gathers one file per id: its id and its own checks.
pub(crate) trait Content {
    fn id(&self) -> &str;
    fn validate(&self, file: &Path, errors: &mut Vec<DataError>);
}

macro_rules! content {
    ($($t:ty),* $(,)?) => {$(
        impl Content for $t {
            fn id(&self) -> &str {
                &self.id
            }
            fn validate(&self, file: &Path, errors: &mut Vec<DataError>) {
                <$t>::validate(self, file, errors);
            }
        }
    )*};
}
content!(
    Tileset,
    Race,
    Class,
    Background,
    Item,
    Spell,
    Monster,
    RulesFile,
    ServiceDef,
    RegionDef,
    ObjectKind,
    LootTable,
    FlagDef,
    BiosphereDef
);

impl Content for Condition {
    fn id(&self) -> &str {
        &self.id
    }
    fn validate(&self, file: &Path, errors: &mut Vec<DataError>) {
        crate::hook::bearer::validate(&self.hooks, "", file, errors);
    }
}

/// Files of one type keyed by content id, so later packs override earlier ones.
pub(crate) type Files<T> = BTreeMap<String, (PathBuf, T)>;

/// Everything gathered from `data/` besides tiles and maps.
#[derive(Default)]
pub(crate) struct RawContent {
    pub races: Files<Race>,
    pub classes: Files<Class>,
    pub backgrounds: Files<Background>,
    pub items: Files<Item>,
    pub conditions: Files<Condition>,
    pub spells: Files<Spell>,
    pub monsters: Files<Monster>,
    pub rules: Files<RulesFile>,
    pub services: Files<ServiceDef>,
    pub regions: Files<RegionDef>,
    pub objects: Files<ObjectKind>,
    pub loot: Files<LootTable>,
    pub flags: Files<FlagDef>,
    pub biospheres: Files<BiosphereDef>,
}

/// Check references and text keys, compile the rules, intern everything.
pub(crate) fn resolve_content(mut raw: RawContent, data: &mut Data, errors: &mut Vec<DataError>) {
    check_references(&raw, errors);
    check_monster_spells(&raw, errors);
    check_text_keys(&raw, data, errors);
    (data.rules, data.standings) = rules::merge(&raw.rules, &data.sources, errors);
    check_component_threshold(&raw.spells, &data.rules, errors);
    check_objects(
        &raw.objects,
        &raw.items,
        &raw.conditions,
        &raw.spells,
        data,
        errors,
    );
    crate::hook::bearer::check(&raw, data, errors);
    data.rule_files = (raw.rules.into_iter())
        .map(|(id, (_, file))| (id, file))
        .collect();
    data.races = intern(raw.races, &mut data.registry.races);
    data.classes = intern(raw.classes, &mut data.registry.classes);
    data.backgrounds = intern(raw.backgrounds, &mut data.registry.backgrounds);
    data.items = intern(raw.items, &mut data.registry.items);
    data.conditions = intern(raw.conditions, &mut data.registry.conditions);
    data.spells = intern(raw.spells, &mut data.registry.spells);
    data.monsters = intern(raw.monsters, &mut data.registry.monsters);
    data.services = intern(raw.services, &mut data.registry.services);
    raw.objects.values_mut().for_each(|(_, kind)| kind.arm());
    data.objects = intern(raw.objects, &mut data.registry.objects);
    data.loot = intern(raw.loot, &mut data.registry.loot);
    // After `check_objects` interned the flags object kinds name, so a declaration never moves
    // the number of a flag a save already holds.
    data.flags = intern(raw.flags, &mut data.registry.flags);
    data.biospheres = (raw.biospheres.into_iter())
        .map(|(id, (_, biosphere))| (id, biosphere))
        .collect();
}

fn intern<I: Copy + Ord + From<u32> + Into<u32>, T>(
    files: Files<T>,
    interner: &mut Interner<I>,
) -> BTreeMap<I, T> {
    files
        .into_iter()
        .map(|(id, (_, value))| (interner.intern(&id), value))
        .collect()
}

/// Every item, spell, and class another file names must be defined by some loaded pack.
fn check_references(raw: &RawContent, errors: &mut Vec<DataError>) {
    let mut require = |file: &Path, what: &str, id: &str, exists: bool| {
        if !exists {
            errors.push(DataError::new(
                file,
                format!("{what} '{id}' is not defined by any loaded pack"),
            ));
        }
    };
    for (file, class) in raw.classes.values() {
        for id in &class.weapon_ids {
            require(file, "weapon", id, raw.items.contains_key(id));
        }
        for id in &class.tools {
            require(file, "tool", id, raw.items.contains_key(id));
        }
        for (id, _) in &class.starting_equipment {
            require(file, "equipment", id, raw.items.contains_key(id));
        }
        if let Some(casting) = &class.casting {
            for id in &casting.list {
                require(file, "spell", id, raw.spells.contains_key(id));
            }
        }
    }
    for (file, background) in raw.backgrounds.values() {
        for id in &background.tools {
            require(file, "tool", id, raw.items.contains_key(id));
        }
        for (id, _) in &background.equipment {
            require(file, "equipment", id, raw.items.contains_key(id));
        }
    }
    for (file, spell) in raw.spells.values() {
        for id in &spell.classes {
            require(file, "class", id, raw.classes.contains_key(id));
        }
        for (id, _) in &spell.components {
            require(file, "component", id, raw.items.contains_key(id));
        }
    }
    for (file, monster) in raw.monsters.values() {
        for id in monster.casting.iter().flat_map(|c| &c.spells) {
            require(file, "spell", id, raw.spells.contains_key(id));
        }
        if let Some(id) = &monster.loot {
            require(file, "loot table", id, raw.loot.contains_key(id));
        }
    }
    for (file, table) in raw.loot.values() {
        for entry in &table.entries {
            require(
                file,
                "item",
                &entry.item,
                raw.items.contains_key(&entry.item),
            );
        }
    }
    for (file, service) in raw.services.values() {
        for id in &service.items {
            require(file, "item", id, raw.items.contains_key(id));
        }
        for id in &service.spells {
            require(file, "spell", id, raw.spells.contains_key(id));
        }
    }
}

/// Every spell a monster casts has an effect its casting resolves (M7c): damage at members,
/// and Shield.
fn check_monster_spells(raw: &RawContent, errors: &mut Vec<DataError>) {
    for (file, monster) in raw.monsters.values() {
        for id in monster.casting.iter().flat_map(|c| &c.spells) {
            if let Some((_, spell)) = raw.spells.get(id)
                && !monster_may_cast(spell)
            {
                errors.push(DataError::new(
                    file,
                    format!(
                        "spell '{id}': a monster casts only attack, auto-hit and save spells and an armor-bonus reaction"
                    ),
                ));
            }
        }
    }
}

/// The effects a monster's casting resolves.
fn monster_may_cast(spell: &crate::Spell) -> bool {
    use crate::SpellEffect;
    match spell.effect {
        Some(
            SpellEffect::Attack { .. } | SpellEffect::AutoHit { .. } | SpellEffect::Save { .. },
        ) => spell.cost == crate::Cost::Action,
        Some(SpellEffect::Reaction { .. }) => spell.cost == crate::Cost::Reaction,
        _ => false,
    }
}

/// Every display key must exist in at least one language.
fn check_text_keys(raw: &RawContent, data: &Data, errors: &mut Vec<DataError>) {
    let mut keys: Vec<(&Path, &str)> = Vec::new();
    for (file, biosphere) in raw.biospheres.values() {
        keys.push((file, &biosphere.name));
    }
    for (file, race) in raw.races.values() {
        keys.push((file, &race.name));
        keys.extend(
            race.features
                .iter()
                .map(|f| (file.as_path(), f.name.as_str())),
        );
    }
    for (file, class) in raw.classes.values() {
        keys.push((file, &class.name));
        keys.extend(
            class
                .features
                .iter()
                .map(|f| (file.as_path(), f.name.as_str())),
        );
    }
    for (file, background) in raw.backgrounds.values() {
        keys.push((file, &background.name));
        keys.push((file, &background.feature.name));
    }
    for (file, item) in raw.items.values() {
        keys.push((file, &item.name));
        if let Some(description) = &item.description {
            keys.push((file, description));
        }
    }
    for (file, condition) in raw.conditions.values() {
        keys.push((file, &condition.name));
        keys.push((file, &condition.description));
    }
    for (file, spell) in raw.spells.values() {
        keys.push((file, &spell.name));
        keys.push((file, &spell.description));
    }
    for (file, monster) in raw.monsters.values() {
        keys.push((file, &monster.name));
        keys.extend(
            monster
                .attacks
                .iter()
                .map(|a| (file.as_path(), a.name.as_str())),
        );
    }
    for (file, service) in raw.services.values() {
        keys.push((file, &service.name));
        keys.extend(
            service
                .rumors
                .iter()
                .map(|r| (file.as_path(), r.text.as_str())),
        );
    }
    for (file, key) in keys {
        if data.registry.text.get(key).is_none() {
            errors.push(DataError::new(
                file,
                format!("text key '{key}' is not defined in any language"),
            ));
        }
    }
}

/// Default for the `component_threshold` rules value (PRD D11).
pub const DEFAULT_COMPONENT_THRESHOLD: i64 = 5;

/// A spell at or above the component threshold must list what it consumes (PRD D11, §8.2:
/// "the list is data, never a single gem count").
fn check_component_threshold(spells: &Files<Spell>, rules: &Rules, errors: &mut Vec<DataError>) {
    let threshold = rules
        .value("component_threshold")
        .unwrap_or(DEFAULT_COMPONENT_THRESHOLD);
    for (file, spell) in spells.values() {
        if i64::from(spell.level) >= threshold && spell.components.is_empty() {
            errors.push(DataError::new(
                file,
                format!(
                    "level {} spells need a component list (component_threshold {threshold})",
                    spell.level
                ),
            ));
        }
    }
}
