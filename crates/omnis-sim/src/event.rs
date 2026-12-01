//! What the simulation says happened (ARCHITECTURE.md §4.2). Events carry keys, ids, numbers,
//! and roll traces, never text: a client renders them and a test asserts on them. A member is
//! its `CharacterId`, a definition its string id, a place a [`Place`] (protocol 2, §4.9).

use crate::dev::DevCommand;
use crate::encounter::EncounterSource;
use crate::names::Place;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{CharacterId, EraId, Facing, Level, RollTrace};
use omnis_data::{Ability, DamageType, Disposition, EquipSlot, Skill, Verb};
use omnis_rules::{ActionRef, Named, Trigger};
use omnis_rules::{DamageAdjust, DeathSaveResult, Gains, Roll};
use serde::{Deserialize, Serialize};

/// Why a step did not happen. Not an error and not a rejection: the turn was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BlockReason {
    /// A wall on the edge.
    Wall,
    /// A closed door on the edge.
    ClosedDoor,
    /// A doorway that fell in when its door was broken: rubble, until it is cleared.
    Rubble,
    /// The target terrain cannot be entered.
    Impassable,
    /// The target is off the map or the map is unknown.
    MapEdge,
    /// The height difference is more than the target terrain allows, up or down, and the
    /// edge is not a ramp.
    Cliff,
    /// There is no ground there on the party's level (M8.5 step 1b): air or rock.
    NoGround,
    /// An object's footprint stands in the step's path (M8.5 step 2).
    Object,
}

/// A message for the player, named so packs can localize it under `sim:message:<name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MessageKey {
    /// Interact found nothing.
    NothingHere,
}

impl MessageKey {
    /// The text key clients look up.
    #[must_use]
    pub const fn text_key(self) -> &'static str {
        match self {
            MessageKey::NothingHere => "sim:message:nothing_here",
        }
    }
}

/// A tile the party perceived this turn, in viewport coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SeenTile {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// Tiles ahead of the party.
    pub depth: u8,
    /// Tiles to the right of the facing line; negative is left.
    pub offset: i8,
}

/// Someone in a fight: a party member by identity (marching order can change mid-fight), a
/// whole stack (it rolls initiative once), or one individual in a stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActorRef {
    /// A party member.
    Member(CharacterId),
    /// A stack, by its index in the encounter.
    Stack(u8),
    /// One individual: the stack and its index among the living at that moment.
    Monster {
        /// The stack.
        stack: u8,
        /// The individual.
        index: u8,
    },
}

/// Who lost their first round to surprise.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Surprise {
    /// Nobody.
    #[default]
    None,
    /// The party did not notice the monsters.
    Party,
    /// The monsters did not notice the party (reserved; M4 never produces it).
    Monsters,
}

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CombatOutcome {
    /// Every stack is dead.
    Victory,
    /// The party got away.
    Fled,
    /// Every member is down.
    Defeat,
}

/// Which check an encounter or a fight asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CheckKind {
    /// The monsters' Stealth against the party's passive Perception at the trigger.
    Stealth,
    /// The party's Stealth against the monsters' passive Perception.
    Hide,
    /// The party's Dexterity against the run difficulty, before a fight.
    Run,
    /// The same, from inside a fight.
    Flee,
    /// A saving throw against a spell.
    Save(Ability),
    /// A skill check an object asks for (M8.5 step 2).
    Skill(Skill),
    /// An ability check an object asks for.
    Ability(Ability),
}

/// Whom an effect is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EffectTarget {
    /// A member.
    Member(CharacterId),
    /// The whole party (light).
    Party,
}

/// Why an effect ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EffectEnd {
    /// Its minutes ran out.
    Expired,
    /// The roll it was for used it up.
    Consumed,
    /// The caster stopped concentrating.
    Concentration,
    /// The bearer's next turn began.
    TurnBegan,
    /// The fight ended.
    FightOver,
}

/// One knowledge layer's check when sensing from afar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerCheck {
    /// The layer: 1 terrain, 2 structure.
    pub layer: u8,
    /// The skill check, none when the source needs no die.
    pub roll: Option<Roll>,
    /// How many tiles along the ray the layer reached.
    pub reach: u8,
}

/// A tile revealed from afar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SensedTile {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// The `layer::*` bits that reached it.
    pub layers: u8,
}

/// How a hidden object was found (M8.5 step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    /// A sharp eye: the party's best passive Perception, in sight and near.
    Passive,
    /// `Command::Search`.
    Search,
    /// A reveal in force, sensing the object's aura.
    Spell,
}

/// Items of one kind a monster dropped (M8.5 step 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loot {
    /// The item's id.
    pub item: String,
    /// How many.
    pub count: u16,
}

impl Loot {
    /// A counted list of items as loot, by string id.
    #[must_use]
    pub fn of(data: &omnis_data::Data, items: &[(omnis_core::ItemId, u16)]) -> Vec<Loot> {
        items
            .iter()
            .map(|&(item, count)| Loot {
                item: crate::names::id_of(&data.registry.items, item),
                count,
            })
            .collect()
    }
}

/// Where an item was or went.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ItemPlace {
    /// A member's kit.
    Member(CharacterId),
    /// The party's stores.
    Stores,
    /// The ground of the party's cell (M8.5 step 2).
    Ground,
    /// A container, by its placement id in the party's map.
    Object(String),
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// The party moved, possibly to another map through a portal.
    Moved {
        /// Where it was.
        from: Place,
        /// Where it is.
        to: Place,
    },
    /// A step did not happen.
    Blocked {
        /// Why.
        reason: BlockReason,
    },
    /// Two holders met and their clocks reconciled (§4.4): `b` caught up by `delta_b` for the
    /// `delta_a` that `a` lived since they last met.
    Reconciled {
        /// The holder that came (the party, or the region the party entered for a coupling):
        /// `party:0`, or the region's string id.
        a: String,
        /// The holder that caught up, named the same way.
        b: String,
        /// What `a` lived since the last contact, in minutes.
        delta_a: i64,
        /// How far `b` caught up, in minutes.
        delta_b: i64,
        /// `b`'s era after.
        era_b: EraId,
    },
    /// The signal bus dropped signals past its depth or its budget (§4.8).
    SignalsDropped {
        /// How many.
        count: u32,
    },
    /// A holder's clock advanced.
    TimeAdvanced {
        /// Whose clock: `party:0`, or the region's string id.
        holder: String,
        /// By how much.
        minutes: u32,
        /// Whether a day boundary was crossed.
        day_rolled: bool,
    },
    /// What the party perceives after the command.
    Visible {
        /// Every visible tile, nearest first.
        tiles: Vec<SeenTile>,
    },
    /// A door was opened or shut: by the party, by mage hand, or hung shut by a repair.
    Door {
        /// The map's string id.
        map: String,
        /// The level (M8.5 step 1b); unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// The tile whose edge it is: the party's own, or the one a spell or a repair named.
        x: u16,
        /// That tile.
        y: u16,
        /// The edge the door is on.
        facing: Facing,
        /// Its new state.
        open: bool,
    },
    /// A message for the player.
    Message {
        /// Which message.
        key: MessageKey,
    },
    /// The party's members or their order changed.
    PartyChanged,
    /// The world moved on (PRD D28, M8.5 7e): what it holds became its new bases, and the
    /// journal's interactions went to the archive.
    Folded {
        /// How many interactions were folded.
        interactions: u32,
    },
    /// A step onto a tile of a map with a random table rolled for an encounter.
    EncounterCheck {
        /// The d100.
        roll: RollTrace,
        /// The map's chance.
        chance: u8,
        /// Whether one starts.
        fired: bool,
    },
    /// Monsters stand before the party.
    EncounterStarted {
        /// Where they came from.
        source: EncounterSource,
        /// Monster (string id) and count per stack.
        stacks: Vec<(String, u8)>,
        /// How they feel about the party.
        disposition: Disposition,
        /// The count dice of a random encounter, one per stack.
        counts: Vec<RollTrace>,
        /// The monsters' Stealth roll, none when they are friendly.
        stealth: Option<Roll>,
        /// The party's best passive Perception.
        perception: i64,
        /// Whether the party noticed them; if not, the fight starts with the party surprised.
        noticed: bool,
    },
    /// A check against a difficulty.
    Check {
        /// Who rolled.
        actor: ActorRef,
        /// Which check.
        kind: CheckKind,
        /// The roll, none when the outcome needed no die.
        roll: Option<Roll>,
        /// What it had to reach.
        dc: i64,
        /// Whether it did.
        success: bool,
    },
    /// The monsters took the party's gold and left.
    Bribed {
        /// Copper paid.
        cost: u32,
    },
    /// The fight is on.
    CombatStarted {
        /// Who lost their first round.
        surprised: Surprise,
    },
    /// The order of the fight, highest first.
    Initiative {
        /// Each actor and its total.
        order: Vec<(ActorRef, i64)>,
        /// The dice, in the order they were rolled: members in marching order, then stacks.
        rolls: Vec<RollTrace>,
    },
    /// A round began.
    RoundStarted {
        /// Its number, from one.
        round: u32,
    },
    /// An actor's turn began; for a member, the simulation now waits for a command.
    Turn {
        /// Whose.
        actor: ActorRef,
    },
    /// A stack could do nothing from where it stands.
    Waited {
        /// Which.
        actor: ActorRef,
    },
    /// The party's line advanced: every stack is `feet` nearer, none nearer than engaged.
    PartyAdvanced {
        /// Feet advanced.
        feet: u16,
    },
    /// The party's line was driven back by a spell that pushes: every stack that stands is
    /// `feet` further off.
    PartyDrivenBack {
        /// Feet driven back.
        feet: u16,
    },
    /// One who failed the save of a spell that pushes was thrown `feet` back and dies of the
    /// damage told next (owner, 2026-11-24: "corpses get flung"). A fight keeps no bodies, so
    /// nothing moves: the kill is counted in the stack it stood in.
    Thrown {
        /// Who, as it was numbered before it died.
        target: ActorRef,
        /// Feet thrown.
        feet: u16,
    },
    /// Some of a stack were thrown back by a spell that pushes and are a stack of their own from
    /// now on, the last of the fight's stacks, with a turn straight after the one they left.
    StackSplit {
        /// The stack they left.
        stack: u8,
        /// The new stack's index.
        into: u8,
        /// Who left: their indices in `stack` among its living as the split was made, ascending.
        moved: Vec<u8>,
        /// Feet from the party's front line the stack stands at.
        from: u16,
        /// And the new stack.
        to: u16,
    },
    /// A stack moved: its distance in feet before and after. Nearer when it closed on the
    /// party, further when a spell that pushes threw the whole of it back.
    StackMoved {
        /// Which.
        stack: u8,
        /// Feet from the party's front line before.
        from: u16,
        /// And after.
        to: u16,
        /// Whether the move was its Dash: its action spent on its speed again.
        dash: bool,
    },
    /// A member dodges until the round ends.
    Dodging {
        /// Who.
        actor: ActorRef,
    },
    /// A class feature was used; its effect follows (`Healed`, a `Check`, `Exchanged`).
    FeatureUsed {
        /// Who.
        member: CharacterId,
        /// The feature's name key.
        feature: String,
    },
    /// A front stack's lead individual swings at a member leaving the engagement; the attack
    /// events follow.
    OpportunityAttack {
        /// The stack.
        stack: u8,
        /// The member.
        member: CharacterId,
    },
    /// Two members swapped marching-order slots.
    Exchanged {
        /// The acting member.
        member: CharacterId,
        /// The member they swapped with.
        with: CharacterId,
    },
    /// An attack roll against an armor class.
    AttackResolved {
        /// Who attacked.
        attacker: ActorRef,
        /// Whom.
        target: ActorRef,
        /// The d20 and its parts.
        roll: Roll,
        /// The armor class.
        ac: i64,
        /// Whether it hit.
        hit: bool,
        /// Whether it was a critical hit.
        crit: bool,
    },
    /// Damage dealt.
    Damage {
        /// Who took it.
        target: ActorRef,
        /// The damage type.
        kind: DamageType,
        /// The dice.
        rolls: Vec<RollTrace>,
        /// Before defenses.
        raw: i64,
        /// After defenses.
        amount: i64,
        /// Which defense applied.
        adjust: DamageAdjust,
    },
    /// A monster cast a spell (M7c): on its turn, or Shield as its stack's reaction. What it did
    /// follows.
    MonsterCast {
        /// The individual.
        caster: ActorRef,
        /// The spell.
        spell: String,
    },
    /// Shield stopped a Magic Missile: the target takes nothing (SRD).
    ShieldStops {
        /// Who the missile was cast at.
        target: ActorRef,
    },
    /// A spell was cast: the points and components it took. What it did follows.
    SpellCast {
        /// Who cast it.
        caster: CharacterId,
        /// Which spell.
        spell: String,
        /// Points paid.
        points: u32,
        /// Components taken from the stores.
        components_consumed: Vec<(String, u16)>,
    },
    /// A spell's effect settled on a member or the party.
    EffectApplied {
        /// On whom.
        target: EffectTarget,
        /// Which spell.
        spell: String,
        /// Who cast it.
        caster: CharacterId,
    },
    /// An effect ended.
    EffectEnded {
        /// On whom it was.
        target: EffectTarget,
        /// Which spell.
        spell: String,
        /// Why.
        why: EffectEnd,
    },
    /// A caster's concentration ended (a new concentration spell, or damage).
    Concentration {
        /// Who.
        caster: CharacterId,
        /// The spell let go.
        spell: String,
        /// Always true; the field is for readers.
        ended: bool,
    },
    /// A member's reactions were switched on or off.
    ReactionsSwitched {
        /// Who.
        member: CharacterId,
        /// On or off.
        on: bool,
    },
    /// A member's declared reactions changed.
    TacticsChanged {
        /// Who.
        member: CharacterId,
    },
    /// A declared reaction fired; its own events follow.
    Reaction {
        /// Who reacted.
        actor: CharacterId,
        /// The moment.
        trigger: Trigger,
        /// What they did.
        action: ActionRef<Named>,
    },
    /// A member wore or wielded an item.
    Equipped {
        /// Who.
        member: CharacterId,
        /// Where.
        slot: EquipSlot,
        /// Which item.
        item: String,
    },
    /// A member took an item off, or it left the kit.
    Unequipped {
        /// Who.
        member: CharacterId,
        /// Where it was.
        slot: EquipSlot,
        /// Which item.
        item: String,
    },
    /// Items moved between kits and the stores.
    ItemMoved {
        /// Which item.
        item: String,
        /// How many.
        count: u16,
        /// Where from.
        from: ItemPlace,
        /// Where to.
        to: ItemPlace,
    },
    /// A blow was aimed at an object from the road: the roll to hit when one was made, and
    /// what it did. `amount` is 0 for a miss, for poison or psychic damage, and for damage
    /// under the thing's threshold.
    ObjectDamaged {
        /// The placement's id.
        object: String,
        /// Who struck.
        by: CharacterId,
        /// The roll to hit; none for a spell that needs none.
        attack: Option<omnis_rules::AttackRoll>,
        /// The kind of damage.
        kind: DamageType,
        /// The damage dice; none on a miss.
        rolls: Vec<RollTrace>,
        /// Dice plus bonus.
        raw: i64,
        /// Hit points it lost.
        amount: u16,
        /// Hit points it has left.
        left: u16,
    },
    /// An object broke: it offers nothing more, and what it held follows as moved or
    /// destroyed items.
    ObjectBroken {
        /// The placement's id.
        object: String,
    },
    /// A member struck a door of the map with a spell or a weapon (combat in feet step 9), as
    /// `ObjectDamaged` tells a blow at an object.
    DoorDamaged {
        /// The map's string id.
        map: String,
        /// The level; unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// A tile the door is an edge of.
        x: u16,
        /// A tile the door is an edge of.
        y: u16,
        /// The edge of that tile the door is on.
        facing: Facing,
        /// Who struck.
        by: CharacterId,
        /// The roll to hit; none for a spell that needs none.
        attack: Option<omnis_rules::AttackRoll>,
        /// The kind of damage.
        kind: DamageType,
        /// The damage dice; none on a miss.
        rolls: Vec<RollTrace>,
        /// Dice plus bonus.
        raw: i64,
        /// Hit points it lost.
        amount: u16,
        /// Hit points it has left.
        left: u16,
    },
    /// A door broke: it stands open and can be neither opened nor shut.
    DoorBroken {
        /// The map's string id.
        map: String,
        /// The level; unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// A tile the door is an edge of.
        x: u16,
        /// A tile the door is an edge of.
        y: u16,
        /// The edge of that tile the door is on.
        facing: Facing,
    },
    /// A door broke and its frame was tried (owner, 2026-11-24): the d100 against the map's
    /// `collapse_percent`. Collapsed, the doorway is rubble: nothing passes or sees through
    /// until it is cleared. Not told for a map whose doorways never fall in.
    DoorFrame {
        /// The map's string id.
        map: String,
        /// The level; unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// A tile the door is an edge of.
        x: u16,
        /// A tile the door is an edge of.
        y: u16,
        /// The edge of that tile the door is on.
        facing: Facing,
        /// The d100.
        roll: RollTrace,
        /// Whether the doorway fell in: the roll was the map's percent or under.
        collapsed: bool,
    },
    /// A fallen doorway was cleared (`Command::Clear`): it stands open for good.
    DoorCleared {
        /// The map's string id.
        map: String,
        /// The level; unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// A tile the door is an edge of.
        x: u16,
        /// A tile the door is an edge of.
        y: u16,
        /// The edge of that tile the door is on.
        facing: Facing,
    },
    /// An object was made whole (PRD §8.3): no damage, not broken, and out of its kind's broken
    /// state. What it spilled stays where it fell.
    ObjectRepaired {
        /// The map's string id.
        map: String,
        /// The placement's id.
        object: String,
        /// Who did it. `None` is kept for work no member does (a hired team, not yet built).
        by: Option<CharacterId>,
        /// By the mending spell, not by tools.
        mended: bool,
    },
    /// A door was made whole: no damage, and hung shut when it had broken.
    DoorRepaired {
        /// The map's string id.
        map: String,
        /// The level; unwritten when it is the ground.
        #[serde(default, skip_serializing_if = "Level::is_ground")]
        level: Level,
        /// A tile the door is an edge of.
        x: u16,
        /// A tile the door is an edge of.
        y: u16,
        /// The edge of that tile the door is on.
        facing: Facing,
        /// Who did it. `None` is kept for work no member does (a hired team, not yet built).
        by: Option<CharacterId>,
        /// By the mending spell, not by tools.
        mended: bool,
    },
    /// Items were destroyed where they lay: gone for good (`ItemCommand::Destroy`, or fragile
    /// items in a thing that broke).
    ItemDestroyed {
        /// Which item.
        item: String,
        /// How many.
        count: u16,
        /// Where they were.
        from: ItemPlace,
    },
    /// A member used an item; what it did follows.
    ItemUsed {
        /// Who.
        member: CharacterId,
        /// Which item.
        item: String,
        /// Whom it went to, when it went to someone.
        receiver: Option<CharacterId>,
        /// Whether a count was spent.
        consumed: bool,
    },
    /// A member looked from afar: one check per knowledge layer, and what the automap now
    /// carries as remotely seen.
    Sensed {
        /// Whose eyes.
        actor: CharacterId,
        /// What they looked through.
        item: String,
        /// The checks, terrain first.
        checks: Vec<LayerCheck>,
        /// The tiles revealed, nearest first.
        tiles: Vec<SensedTile>,
    },
    /// Hit points regained, by a potion or a spell.
    Healed {
        /// Who.
        target: CharacterId,
        /// The dice.
        rolls: Vec<RollTrace>,
        /// Points regained before the cap.
        amount: i64,
        /// Hit points after.
        hp: i32,
    },
    /// A member fell to zero hit points.
    Down {
        /// Who.
        target: CharacterId,
    },
    /// Damage to a member already at zero: a failed death save, two for a critical hit.
    Wounded {
        /// Who.
        member: CharacterId,
        /// Failures after it.
        failures: u8,
    },
    /// A death saving throw at the end of a round.
    DeathSave {
        /// Who.
        member: CharacterId,
        /// The d20.
        roll: RollTrace,
        /// What it led to.
        result: DeathSaveResult,
        /// Successes after it.
        successes: u8,
        /// Failures after it.
        failures: u8,
    },
    /// A condition came or went.
    Condition {
        /// Who.
        target: ActorRef,
        /// Which.
        condition: String,
        /// Applied or removed.
        applied: bool,
    },
    /// A combatant died.
    Death {
        /// Who.
        target: ActorRef,
        /// The whole gold pieces a monster dropped, as rolled; looted as copper.
        gold: Option<RollTrace>,
        /// The items a monster dropped, drawn from its loot table; left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        loot: Vec<Loot>,
    },
    /// The party found a hidden object (M8.5 step 2).
    Noticed {
        /// The placement's id in the party's map.
        object: String,
        /// How.
        how: Notice,
        /// Whose eye or search found it; nobody's when a spell showed it (universal hooks,
        /// step 6). Left out when nobody's, so an older log reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<CharacterId>,
    },
    /// The party lost a find it had left untouched: the object is hidden again and must be
    /// found afresh (owner, 2026-12-01). Told when the party is `forget_tiles` squares from it
    /// or has left its map.
    Forgotten {
        /// The placement's id.
        object: String,
        /// The id of the map it is on: the party's, or the one it left.
        map: String,
    },
    /// A member searched the party's cell and the one it faces; each object found follows as
    /// `Noticed`, then the lore it turned up as `Lore`.
    Searched {
        /// Who searched: the member best at Investigation who can act.
        member: CharacterId,
        /// The Investigation roll.
        roll: Roll,
    },
    /// Lore a search turned up (owner, 2026-10-16): written on a cell in reach, or carried by an
    /// object in reach, after the search's finds.
    Lore {
        /// The text key.
        key: String,
        /// The placement whose lore it is; left out for a cell's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        object: Option<String>,
    },
    /// The party did something to an object; on success its effects follow (M8.5 step 2).
    ObjectUsed {
        /// The placement's id in the party's map.
        object: String,
        /// What it did.
        verb: Verb,
        /// Whether every requirement held.
        success: bool,
    },
    /// An object moved to another state.
    ObjectState {
        /// The placement's id in the party's map.
        object: String,
        /// The state it is in now.
        state: String,
    },
    /// An object was taken away for good.
    ObjectRemoved {
        /// The placement's id in the party's map.
        object: String,
    },
    /// A flag took another value (actions on the bus, 2026-11-28): by an object's effect or a
    /// dev command. Not raised when the value set is the one it had (a flag never set reads 0).
    FlagChanged {
        /// The flag's id, `pack:flag:name`.
        flag: String,
        /// What it was.
        from: i64,
        /// What it is.
        to: i64,
    },
    /// An object's text for the player.
    ObjectMessage {
        /// The placement's id in the party's map.
        object: String,
        /// The text key.
        key: String,
    },
    /// A hook of a thing or of a bare cell answered what was done (`hooks.rs`); what it did
    /// is told after this.
    HookFired {
        /// The placement's id in the party's map; none for a cell's hook.
        object: Option<String>,
        /// The hook's id in its owner.
        hook: String,
    },
    /// A cell's hook's text for the player. A thing's hook says `ObjectMessage`.
    HookMessage {
        /// The hook's id among its map's cell hooks.
        hook: String,
        /// The text key.
        key: String,
    },
    /// What a hook reached for was refused, and nothing came of that reach: another thing's
    /// use or a door, stopped as the party's own hand would have been.
    HookRefused {
        /// The placement's id in the party's map; none for a cell's hook.
        object: Option<String>,
        /// The hook's id in its owner.
        hook: String,
        /// Why.
        why: Box<crate::command::Rejection>,
    },
    /// Nobody in the party can act after a hook's harm (a trap): the party has fallen, as it
    /// falls in a fight lost. A fight or a meeting it was in is over.
    PartyFell,
    /// The party found coin.
    GoldFound {
        /// Copper.
        amount: u32,
    },
    /// Items went into the stores from the world.
    ItemFound {
        /// Which item.
        item: String,
        /// How many.
        count: u16,
    },
    /// Items were used up.
    ItemSpent {
        /// Which item.
        item: String,
        /// How many.
        count: u16,
        /// Whose they were.
        from: ItemPlace,
    },
    /// The fight is over.
    CombatEnded {
        /// How.
        outcome: CombatOutcome,
        /// Experience each surviving member gained.
        xp: u32,
        /// Copper the party gained.
        gold: u32,
        /// Members removed by permadeath.
        fallen: Vec<CharacterId>,
        /// The items laid on the fight's cell on victory; left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        loot: Vec<Loot>,
    },
    /// The party went into the service on its tile.
    ServiceEntered {
        /// Which.
        service: String,
    },
    /// The party came out of a service, onto its tile or on the way off it.
    ServiceLeft {
        /// Which.
        service: String,
    },
    /// **Retired** (2026-11-26): a smith was paid to repair a thing at a distance. Told for one
    /// day; saves made then hold it in their logs, so it still reads. Nothing tells it.
    RepairBought {
        /// The service's string id.
        service: String,
        /// Copper paid.
        cost: u32,
    },
    /// A night at the inn: a long rest; the restoration follows as `Healed` events.
    RoomTaken {
        /// Copper paid.
        cost: u32,
    },
    /// Food bought at a tavern into the party's larder.
    FoodBought {
        /// Units.
        count: u16,
        /// Copper paid.
        cost: u32,
    },
    /// A rumor heard at a tavern.
    Rumor {
        /// The tavern.
        service: String,
        /// The rumor: its row in the tavern's rumors, in file order.
        rumor: u16,
        /// How long ago it happened, in minutes on the region's clock (M8).
        ago: i64,
    },
    /// A temple healed a member or cured their conditions; `Healed` and `Condition` follow.
    Treated {
        /// Who.
        member: CharacterId,
        /// Copper paid.
        cost: u32,
    },
    /// A temple raised a dead member at one hit point.
    Raised {
        /// Who.
        member: CharacterId,
        /// Copper paid.
        cost: u32,
    },
    /// Items bought into the party's stores.
    Bought {
        /// The item.
        item: String,
        /// How many.
        count: u16,
        /// Copper paid.
        cost: u32,
    },
    /// Items sold out of the party's stores.
    Sold {
        /// The item.
        item: String,
        /// How many.
        count: u16,
        /// Copper received.
        price: u32,
    },
    /// Copper moved between the purse and the bank.
    Banked {
        /// How much.
        amount: u32,
        /// Into the bank, or out of it.
        deposit: bool,
    },
    /// A trainer granted a member their next level.
    LevelUp {
        /// Who.
        member: CharacterId,
        /// The new level.
        level: u8,
        /// Copper paid.
        cost: u32,
        /// What the level brought.
        gains: Gains,
    },
    /// A spell went onto a member's list: a pick at a trainer (`cost` 0) or bought at a guild
    /// or temple.
    SpellLearned {
        /// Who.
        member: CharacterId,
        /// The spell.
        spell: String,
        /// Copper paid.
        cost: u32,
    },
    /// A rest ran its course; the restoration follows (`Healed`, `Condition`).
    Rested {
        /// The night's rest, or the hour's.
        long: bool,
        /// Party-clock minutes it took.
        minutes: u32,
        /// Food eaten.
        food: u32,
    },
    /// A member spent hit dice on a short rest; the `Healed` that follows carries the dice.
    HitDiceSpent {
        /// Who.
        member: CharacterId,
        /// How many.
        dice: u8,
    },
    /// Monsters came upon the resting party; the encounter follows. Nothing was restored and
    /// no food eaten.
    RestInterrupted {
        /// Party-clock minutes that passed first.
        minutes: u32,
    },
    /// Something happened while the party rested: entry `entry` of the map's rest events. It
    /// changes nothing yet (owner, 2026-09-27: stubs for later ideas).
    RestEvent {
        /// The map's string id.
        map: String,
        /// The entry: its row in the map's rest events, in file order.
        entry: u16,
    },
    /// A debugging edit was applied; what it caused follows.
    Dev {
        /// The edit.
        command: DevCommand,
    },
}
