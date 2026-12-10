//! A small JSON Schema builder. The tool arguments are built from their Rust types; the
//! `Command` schema is written by hand and held against the Rust types by `tests/schema_proof.rs`
//! (every variant validates and reads back, every branch and enum value is used), so it cannot
//! drift from what the protocol deserializes. No `schemars`.

use omnis_cli::omnis_sim::Command;
use omnis_cli::omnis_sim::omnis_data::{Alignment, Skill, Verb};
use omnis_cli::omnis_sim::omnis_rules::Draft;
use serde_json::{Value, json};

/// A type that can describe itself as JSON Schema.
pub trait Schema {
    /// The schema.
    fn schema() -> Value;
}

impl Schema for String {
    fn schema() -> Value {
        json!({"type": "string"})
    }
}

impl Schema for bool {
    fn schema() -> Value {
        json!({"type": "boolean"})
    }
}

impl Schema for usize {
    fn schema() -> Value {
        json!({"type": "integer", "minimum": 0})
    }
}

impl Schema for omnis_cli::omnis_sim::ops::ShotTarget {
    fn schema() -> Value {
        json!({"type": "string", "enum": ["canvas", "window"]})
    }
}

impl Schema for omnis_cli::omnis_sim::omnis_core::Level {
    fn schema() -> Value {
        json!({"type": "integer", "minimum": -128, "maximum": 127})
    }
}

impl<T: Schema> Schema for Option<T> {
    fn schema() -> Value {
        T::schema()
    }
}

impl<T: Schema> Schema for Vec<T> {
    fn schema() -> Value {
        json!({"type": "array", "items": T::schema()})
    }
}

impl Schema for Draft {
    fn schema() -> Value {
        let names = |list: &[&dyn std::fmt::Debug]| -> Vec<String> {
            list.iter().map(|v| format!("{v:?}")).collect()
        };
        let alignments: Vec<&dyn std::fmt::Debug> = Alignment::ALL
            .iter()
            .map(|a| a as &dyn std::fmt::Debug)
            .collect();
        let skills: Vec<&dyn std::fmt::Debug> = Skill::ALL
            .iter()
            .map(|s| s as &dyn std::fmt::Debug)
            .collect();
        json!({
            "description": "A character draft: ids as pack:type:name, six bought scores in SRD order (the range and points creation_get gives), and the class's skill picks.",
            "type": "object",
            "properties": {
                "name": {"type": "string", "minLength": 1, "maxLength": 32},
                "race": {"type": "string"},
                "class": {"type": "string"},
                "background": {"type": "string"},
                "alignment": {"type": "string", "enum": names(&alignments)},
                "scores": {"type": "array", "items": {"type": "integer", "minimum": 1, "maximum": 30}, "minItems": 6, "maxItems": 6},
                "skills": {"type": "array", "items": {"type": "string", "enum": names(&skills)}}
            },
            "required": ["name", "race", "class", "background", "alignment", "scores"],
            "additionalProperties": false
        })
    }
}

/// Something a member is proficient in: a skill, or a tool by its item id (`party_get` lists
/// what a member may still pick as `expertise_open`).
fn proficiency() -> Value {
    let skills: Vec<String> = Skill::ALL.iter().map(|s| format!("{s:?}")).collect();
    json!({"oneOf": [
        newtype("Skill", json!({"type": "string", "enum": skills})),
        newtype("Tool", String::schema()),
    ]})
}

/// A non-negative integer.
fn index() -> Value {
    json!({"type": "integer", "minimum": 0})
}

/// A member's identity (`CharacterId`, a `u32`), as `party_get` lists it: commands name members
/// by id, never by marching-order slot (protocol 2).
fn member_id() -> Value {
    json!({"type": "integer", "minimum": 0, "maximum": u32::MAX})
}

/// A member's identity, or null (the actor, or none).
fn member_or_null() -> Value {
    json!({"type": ["integer", "null"], "minimum": 0, "maximum": u32::MAX})
}

/// A list row, or null.
fn index_or_null() -> Value {
    json!({"type": ["integer", "null"], "minimum": 0})
}

/// A fight's target: a stack by index or a member by identity.
fn combatant() -> [Value; 2] {
    [
        json!({"type": "object", "properties": {"Stack": index()}, "required": ["Stack"], "additionalProperties": false}),
        json!({"type": "object", "properties": {"Member": member_id()}, "required": ["Member"], "additionalProperties": false}),
    ]
}

/// The road's target: a member (or a stack, which the road refuses), a door by a tile and the
/// edge of it the door stands on, an object by its placement's id, a group by its id.
fn target() -> Value {
    let cell = || json!({"type": "integer", "minimum": 0, "maximum": 65535});
    let text = || json!({"type": "string"});
    let facing = json!({"type": "string", "enum": ["North", "East", "South", "West"]});
    let [stack, member] = combatant();
    json!({"oneOf": [
        stack,
        member,
        variant("Door", &[("x", cell()), ("y", cell()), ("facing", facing)]),
        variant("Object", &[("object", text())]),
        variant("Being", &[("being", text())])
    ]})
}

/// The option whose targets are asked for (`targets.get`).
#[must_use]
pub fn chosen() -> Value {
    let text = || json!({"type": "string"});
    // `pay` and `exchange` may be left out: an action, and the feature's own use.
    let optional = |name: &str, key: &str, extra: &str, schema: Value| json!({"type": "object", "properties": {name: {"type": "object", "properties": {key: text(), extra: schema}, "required": [key], "additionalProperties": false}}, "required": [name], "additionalProperties": false});
    json!({"oneOf": [
        {"type": "string", "enum": ["Attack", "Exchange", "Repair"]},
        optional("Spell", "spell", "pay", json!({"type": "string", "enum": ["Action", "BonusAction"]})),
        variant("Item", &[("item", text())]),
        optional("Feature", "feature", "exchange", json!({"type": "boolean"}))
    ]})
}

/// One `{Variant: {fields}}` object.
fn variant(name: &str, fields: &[(&str, Value)]) -> Value {
    let properties: serde_json::Map<String, Value> = fields
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    let required: Vec<&str> = fields.iter().map(|(k, _)| *k).collect();
    json!({"type": "object", "properties": {name: {"type": "object", "properties": properties, "required": required, "additionalProperties": false}}, "required": [name], "additionalProperties": false})
}

/// `Teleport`: every field required but `level` (the ground when left out, M8.5 step 1b).
fn teleport(facing: Value) -> Value {
    let mut v = variant(
        "Teleport",
        &[
            ("map", String::schema()),
            ("level", omnis_cli::omnis_sim::omnis_core::Level::schema()),
            ("x", index()),
            ("y", index()),
            ("facing", facing),
        ],
    );
    v["properties"]["Teleport"]["required"] = json!(["map", "x", "y", "facing"]);
    v
}

/// The `Dev` command's variants: debugging edits, accepted only in a devtools world.
fn dev_schema() -> Value {
    let member = ("member", member_id());
    let abilities = json!({"type": "string", "enum": ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"]});
    let facing = json!({"type": "string", "enum": ["North", "East", "South", "West"]});
    json!({"oneOf": [
        variant("GiveItem", &[("member", member_or_null()), ("item", String::schema()), ("count", index())]),
        variant("SetHp", &[member.clone(), ("hp", json!({"type": "integer"}))]),
        variant("SetSpellPoints", &[member.clone(), ("points", index())]),
        variant("SetGold", &[("gold", index())]),
        variant("SetFood", &[("food", index())]),
        variant("SetXp", &[member.clone(), ("xp", index())]),
        variant("SetScore", &[member.clone(), ("ability", abilities), ("score", index())]),
        variant("SetCondition", &[member.clone(), ("condition", String::schema()), ("applied", bool::schema())]),
        variant("SetFlag", &[("flag", String::schema()), ("value", json!({"type": "integer"}))]),
        teleport(facing),
        variant("SetMonsterHp", &[("stack", index()), ("index", index()), ("hp", json!({"type": "integer"}))]),
        variant("KillStack", &[("stack", index())]),
        variant("Reconcile", &[("region", String::schema())]),
        json!({"type": "string", "enum": ["Fold"]}),
        variant("Pass", &[("minutes", index())]),
        variant("Link", &[member.clone(), ("target", target()), ("linked", json!({"type": "boolean"}))])
    ]})
}

/// The `Item` command's variants: every `item` is an item kind's string id that the kit, the
/// stores or the place it names holds.
fn item_schema() -> Value {
    let member = ("member", member_id());
    let item = ("item", String::schema());
    let count = ("count", json!({"type": "integer", "minimum": 1}));
    let object = ("object", String::schema());
    let slot = json!({"type": "string", "enum": ["MainHand", "OffHand", "Ranged", "Body"]});
    // Where `Stash` and `Destroy` take from: the ground in reach, or an open container by id.
    let from = (
        "from",
        json!({"oneOf": [
            {"type": "string", "enum": ["Ground"]},
            {"type": "object", "properties": {"Object": String::schema()}, "required": ["Object"], "additionalProperties": false}
        ]}),
    );
    json!({"oneOf": [
        variant("Equip", &[member.clone(), item.clone()]),
        variant("Unequip", &[member.clone(), ("slot", slot)]),
        variant("Give", &[("giver", member_id()), ("receiver", member_id()), item.clone(), count.clone()]),
        variant("Stow", &[member.clone(), item.clone(), count.clone()]),
        variant("Take", &[member.clone(), item.clone(), count.clone()]),
        variant("Use", &[member.clone(), item.clone(), ("receiver", member_or_null())]),
        variant("Drop", &[member.clone(), item.clone(), count.clone()]),
        variant("PickUp", &[member.clone(), item.clone(), count.clone()]),
        variant("TakeOut", &[member.clone(), object.clone(), item.clone(), count.clone()]),
        variant("PutIn", &[member, object, item.clone(), count.clone()]),
        variant("Stash", &[from.clone(), item.clone(), count.clone()]),
        variant("Destroy", &[from, item, count])
    ]})
}

/// The `Service` command's variants, inside a service only: `member` is a member's id, `Buy`'s
/// `item` a string id in the service's stock, `Sell`'s one in the stores; amounts are copper.
/// `Choose`'s `spell` is a string id on the member's class list, `Learn`'s one among the
/// service's spells. `Repair` is retired (no service does it; it is refused as `NotOffered`)
/// and stays in the schema because the engine still reads it from older saves: its `job` is an
/// object by its map's string id and its placement's id, or a door by its map, its level (the
/// ground when left out) and an edge of a tile.
fn service_schema() -> Value {
    let cell = || json!({"type": "integer", "minimum": 0, "maximum": 65535});
    let facing = json!({"type": "string", "enum": ["North", "East", "South", "West"]});
    let mut door = variant(
        "Door",
        &[
            ("map", String::schema()),
            ("level", omnis_cli::omnis_sim::omnis_core::Level::schema()),
            ("x", cell()),
            ("y", cell()),
            ("facing", facing),
        ],
    );
    door["properties"]["Door"]["required"] = json!(["map", "x", "y", "facing"]);
    let job = json!({"oneOf": [
        variant("Object", &[("map", String::schema()), ("object", String::schema())]),
        door
    ]});
    let member = ("member", member_id());
    let spell = ("spell", String::schema());
    let item = ("item", String::schema());
    let count = ("count", json!({"type": "integer", "minimum": 1}));
    let amount = ("amount", json!({"type": "integer", "minimum": 1}));
    json!({"oneOf": [
        {"type": "string", "enum": ["Leave", "Room", "Rumor"]},
        variant("BuyFood", std::slice::from_ref(&count)),
        variant("Heal", std::slice::from_ref(&member)),
        variant("Cure", std::slice::from_ref(&member)),
        variant("Raise", std::slice::from_ref(&member)),
        variant("Buy", &[item.clone(), count.clone()]),
        variant("Sell", &[item, count]),
        variant("Deposit", std::slice::from_ref(&amount)),
        variant("Withdraw", &[amount]),
        variant("Train", std::slice::from_ref(&member)),
        variant("Choose", &[member.clone(), spell.clone()]),
        variant("Learn", &[member, spell]),
        variant("Repair", &[("job", job)])
    ]})
}

/// A newtype variant `{name: value}`.
fn newtype(name: &str, value: Value) -> Value {
    json!({"type": "object", "properties": {name: value}, "required": [name], "additionalProperties": false})
}

/// The tactics commands (M7c): the reactions switch, any time; a declared reaction put in the
/// default runbook (`entry` replaces that entry, `null` appends) or removed, outside a fight.
/// Spells, items, monsters and conditions in an action or a predicate are string ids
/// (`base:spell:shield`), as `party_get` shows them. `when` is
/// `"Always"` or one object node, `{"All": [..]}`, `{"Any": [..]}` or `{"Is": predicate}`, the
/// simulation checking the whole tree (depth 4, 16 nodes, percentages 0..=100, known ids).
fn tactics_schema() -> Value {
    let member = ("member", member_id());
    let set = json!({"type": "object", "properties": {
        "name": {"type": "string", "minLength": 1, "maxLength": 32},
        "action": {"oneOf": [
            {"type": "string", "enum": ["Attack"]},
            newtype("Spell", String::schema()),
            newtype("Item", String::schema()),
            newtype("Feature", json!({"type": "string"}))
        ]},
        "trigger": {"type": "string", "enum": ["SpellCast", "Attacked", "MemberAttacked", "MemberWounded", "MemberDying", "EnemyFlees", "EnemyCasts", "OwnTurn"]},
        "when": {"oneOf": [
            {"type": "string", "enum": ["Always"]},
            {"type": "object", "description": "One node: All or Any with a list of trees, or Is with a predicate: MonsterCount {monster, cmp, n}, MonsterShare {monster, cmp, percent} (monster a string id), Hp or SpellPoints {who: Me|Subject, cmp, percent}, HasCondition {who, condition} (condition a string id), Row {who, row: Front|Back}, Round {cmp, n}, or \"WouldChangeOutcome\"; cmp is Lt, Le, Eq, Ge or Gt"}
        ]}
    }, "required": ["name", "action", "trigger", "when"], "additionalProperties": false});
    json!({"oneOf": [
        variant("SetReactions", &[member.clone(), ("on", bool::schema())]),
        variant("PutReaction", &[member.clone(), ("entry", index_or_null()), ("set", set)]),
        variant("RemoveReaction", &[member, ("entry", index())])
    ]})
}

/// The `Rest` command's variants, outside a service only: `Long` is the night (food, once a
/// day); `Short` is an hour, `spend` the hit dice each named member spends (members not named
/// spend none, a member named twice is refused), rolled in marching order.
fn rest_schema() -> Value {
    let entry = json!({"type": "object", "properties": {"member": member_id(), "count": {"type": "integer", "minimum": 0, "maximum": 255}}, "required": ["member", "count"], "additionalProperties": false});
    let spend = json!({"type": "array", "items": entry});
    json!({"oneOf": [
        {"type": "string", "enum": ["Long"]},
        variant("Short", &[("spend", spend)])
    ]})
}

impl Schema for Command {
    fn schema() -> Value {
        let verbs: Vec<String> = Verb::ALL.iter().map(|v| format!("{v:?}")).collect();
        let mut schema = json!({
            "description": "One player action: a step relative to the facing, a turn in place, Interact (use what is in reach: a service on the tile, else the one door, standing group or object interaction; several are refused with ChooseVerb listing them), Door (open or close the door on the faced edge), Search (the party's cell and the one it faces for hidden objects, ten minutes), DetectTraps (a look for hidden traps in the same two cells, nested ones too, by Perception; its own minutes), Clear (the rubble of a doorway on the faced edge that fell in when its door was broken: an hour, and the doorway stands open for good), Climb a ladder or shaft up or down one level to the same tile, a party change (create, reorder, Tactics: a member's reactions switch, any time, and declared reactions, outside a fight; or Pick: an expertise pick a member owes, for good, outside a fight), an Encounter choice before a fight, a Combat action on the acting member's turn, which takes commands until its budget has nothing left to pay for or EndTurn (attack, cast a known spell by its string id at a stack or a member by id with the action or the bonus action, use a carried item by its string id on a member, dodge, exchange with a member, run, a class feature by its name key with its choice, end the turn), a Cast outside a fight (healing, a buff, light, mage hand), an Item command outside a fight (equip, unequip, give, stow, take, use; drop on the ground of the party's cell and pick up from it or from the cell the party faces across an open edge; take out of and put into an open container in reach, by its placement id; items by string id as party_get lists them), a Service command inside a town service (leave, a room at the inn, food and rumors at the tavern, healing, curing and raising at the temple, buying from the smith's stock and selling from the stores, banking copper, a level at the trainer and the spell picks it owes, spells bought at a guild or a temple), a Rest outside a service (Short spends hit dice per named member for an hour, Long is the night for food, once a day; either may be ambushed), a Dev edit in a devtools world, Act on an object in the party's cell or the one it faces (a verb, and which of the verb's interactions when the object offers more than one), or Approach a group standing there (the encounter begins; Run puts the party back where it stands, facing away), or Attack one in sight with a member's weapon (the opening strike: the blow lands and the fight begins), or Repair a damaged or broken object or door in touch with a member's work (the party carries the tool of its material and, when it is broken, supplies by its size; a Dexterity check; the time and the supplies are spent pass or fail). A step onto a service's tile goes inside it; a step off leaves.",
            "oneOf": [
                {"type": "object", "properties": {"Step": {"type": "string", "enum": ["Forward", "Back", "Left", "Right"]}}, "required": ["Step"], "additionalProperties": false},
                {"type": "object", "properties": {"Turn": {"type": "string", "enum": ["Left", "Right", "Around"]}}, "required": ["Turn"], "additionalProperties": false},
                {"type": "string", "enum": ["Interact", "Door", "Search", "DetectTraps", "Clear"]},
                {"type": "object", "properties": {"Climb": {"type": "string", "enum": ["Up", "Down"]}}, "required": ["Climb"], "additionalProperties": false},
                {"type": "object", "properties": {"Party": {"oneOf": [
                    {"type": "object", "properties": {"Create": Draft::schema()}, "required": ["Create"], "additionalProperties": false},
                    {"type": "object", "properties": {"Reorder": {"type": "object", "properties": {"order": {"type": "array", "items": member_id()}}, "required": ["order"], "additionalProperties": false}}, "required": ["Reorder"], "additionalProperties": false},
                    newtype("Tactics", tactics_schema()),
                    variant("Pick", &[("member", member_id()), ("pick", newtype("Expertise", proficiency()))])
                ]}}, "required": ["Party"], "additionalProperties": false},
                {"type": "object", "properties": {"Encounter": {"type": "string", "enum": ["Attack", "Bribe", "Hide", "Run"]}}, "required": ["Encounter"], "additionalProperties": false},
                {"type": "object", "properties": {"Combat": {"oneOf": [
                    {"type": "object", "properties": {"Attack": {"type": "object", "properties": {"stack": {"type": "integer", "minimum": 0}}, "required": ["stack"], "additionalProperties": false}}, "required": ["Attack"], "additionalProperties": false},
                    {"type": "object", "properties": {"Cast": {"type": "object", "properties": {"spell": String::schema(), "target": json!({"oneOf": combatant()}), "pay": {"type": "string", "enum": ["Action", "BonusAction"], "description": "Paid with the action (the default) or, for a spell that allows it, the bonus action"}}, "required": ["spell", "target"], "additionalProperties": false}}, "required": ["Cast"], "additionalProperties": false},
                    variant("Use", &[("item", String::schema()), ("receiver", member_or_null())]),
                    {"type": "string", "enum": ["Dodge", "Advance", "Run", "EndTurn"]},
                    {"type": "object", "properties": {"Exchange": {"type": "object", "properties": {"with": member_id()}, "required": ["with"], "additionalProperties": false}}, "required": ["Exchange"], "additionalProperties": false},
                    {"type": "object", "properties": {"Feature": {"type": "object", "properties": {"feature": String::schema(), "choice": {"oneOf": [
                        {"type": "string", "enum": ["None", "Hide"]},
                        {"type": "object", "properties": {"Exchange": {"type": "object", "properties": {"with": member_id()}, "required": ["with"], "additionalProperties": false}}, "required": ["Exchange"], "additionalProperties": false}
                    ]}}, "required": ["feature"], "additionalProperties": false}}, "required": ["Feature"], "additionalProperties": false}
                ]}}, "required": ["Combat"], "additionalProperties": false},
                variant("Cast", &[("caster", member_id()), ("spell", String::schema()), ("target", target())]),
                {"type": "object", "properties": {"Item": item_schema()}, "required": ["Item"], "additionalProperties": false},
                {"type": "object", "properties": {"Service": service_schema()}, "required": ["Service"], "additionalProperties": false},
                {"type": "object", "properties": {"Rest": rest_schema()}, "required": ["Rest"], "additionalProperties": false},
                {"type": "object", "properties": {"Dev": dev_schema()}, "required": ["Dev"], "additionalProperties": false},
                {"type": "object", "properties": {"Act": {"type": "object", "properties": {
                    "object": {"type": "string", "description": "The object's id in the map, as viewport_get lists it"},
                    "verb": {"type": "string", "enum": verbs},
                    "option": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Which of the verb's offered interactions, from 0 (the default)"}
                }, "required": ["object", "verb"], "additionalProperties": false}}, "required": ["Act"], "additionalProperties": false},
                {"type": "object", "properties": {"Approach": {"type": "object", "properties": {
                    "being": {"type": "string", "description": "The standing group's id in the map, as viewport_get lists it under beings"}
                }, "required": ["being"], "additionalProperties": false}}, "required": ["Approach"], "additionalProperties": false},
                variant("Attack", &[("member", member_id()), ("target", target())])
            ]
        });
        // Past here the macro's depth is spent: a later variant is pushed.
        if let Some(branches) = schema["oneOf"].as_array_mut() {
            branches.push(variant(
                "Repair",
                &[("member", member_id()), ("target", target())],
            ));
        }
        schema
    }
}

/// One field of an object schema.
pub struct Field {
    /// The property name, as the protocol's serde field.
    pub name: &'static str,
    /// Its schema.
    pub schema: Value,
    /// Whether the caller must supply it.
    pub required: bool,
    /// What it is for.
    pub description: &'static str,
}

impl Field {
    /// A field of type `T`.
    #[must_use]
    pub fn new<T: Schema>(name: &'static str, required: bool, description: &'static str) -> Field {
        Field {
            name,
            schema: T::schema(),
            required,
            description,
        }
    }
}

/// An object schema from its fields; no other properties are allowed.
#[must_use]
pub fn object(fields: &[Field]) -> Value {
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for field in fields {
        let mut schema = field.schema.clone();
        if let Some(map) = schema.as_object_mut() {
            map.insert("description".into(), json!(field.description));
        }
        properties.insert(field.name.into(), schema);
        if field.required {
            required.push(json!(field.name));
        }
    }
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_list_their_required_fields() {
        let schema = object(&[
            Field::new::<String>("path", true, "where"),
            Field::new::<bool>("force", false, "skip the check"),
            Field::new::<Vec<Command>>("commands", true, "in order"),
        ]);
        assert_eq!(schema["required"], json!(["path", "commands"]));
        assert_eq!(schema["properties"]["path"]["type"], json!("string"));
        assert_eq!(
            schema["properties"]["force"]["description"],
            json!("skip the check")
        );
        assert_eq!(
            schema["properties"]["commands"]["items"]["oneOf"]
                .as_array()
                .unwrap()
                .len(),
            16,
            "step, turn, interact or door or search, climb, party, encounter, combat, cast, item, service, rest, dev, act, approach, attack, repair"
        );
        assert_eq!(dev_schema()["oneOf"].as_array().unwrap().len(), 16);
        assert_eq!(rest_schema()["oneOf"].as_array().unwrap().len(), 2);
        assert_eq!(service_schema()["oneOf"].as_array().unwrap().len(), 13);
        assert_eq!(item_schema()["oneOf"].as_array().unwrap().len(), 12);
        let combat =
            &schema["properties"]["commands"]["items"]["oneOf"][6]["properties"]["Combat"]["oneOf"];
        assert_eq!(combat.as_array().unwrap().len(), 6);
        assert_eq!(
            combat[1]["properties"]["Cast"]["required"],
            json!(["spell", "target"])
        );
        assert_eq!(
            combat[2]["properties"]["Use"]["properties"]["receiver"]["type"],
            json!(["integer", "null"])
        );
        let item = &schema["properties"]["commands"]["items"]["oneOf"][8]["properties"]["Item"];
        assert_eq!(
            item["oneOf"][2]["properties"]["Give"]["required"],
            json!(["giver", "receiver", "item", "count"])
        );
        assert_eq!(Draft::schema()["required"].as_array().unwrap().len(), 6);
        assert_eq!(
            Draft::schema()["properties"]["alignment"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            9
        );
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(object(&[])["required"], json!([]));
    }
}
