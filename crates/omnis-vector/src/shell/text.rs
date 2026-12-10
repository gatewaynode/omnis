//! HUD text for simulation events. Town lines are the retired client's (`service_text.rs`), in
//! their long form, with prices in every coin.

use crate::labels;
use crate::rolllog::Names;
use crate::sim::Views;
use omnis_sim::omnis_core::CharacterId;
use omnis_sim::omnis_data::Data;
use omnis_sim::omnis_data::EquipSlot;
use omnis_sim::omnis_rules::Gains;
use omnis_sim::{
    BlockReason, CheckKind, CombatOutcome, DevCommand, EffectEnd, EffectTarget, Event, ItemPlace,
    Notice, Rejection,
};

/// A HUD line for the events worth showing; the per-step chatter is left out. Members are
/// named through `names`, so a line still reads after its member has left the party.
#[must_use]
pub fn describe(event: &Event, names: &Names, data: &Data) -> Option<String> {
    if let Some(line) = town(event, names, data)
        .or_else(|| kit_and_spells(event, names, data))
        .or_else(|| camp(event, names))
        .or_else(|| objects(event, names, data))
    {
        return Some(line);
    }
    if let Event::Dev { command } = event {
        return Some(dev(command, names, data));
    }
    Some(match event {
        Event::Moved { from, to } => {
            // A change of level is named (M8.5 step 1b): a stair, a hole, a ladder.
            let level = data
                .registry
                .maps
                .get(&to.map)
                .and_then(|id| data.maps.get(&id))
                .filter(|_| from.level != to.level)
                .and_then(|map| crate::labels::level(data, map, to.level))
                .map_or_else(String::new, |l| format!(" on {l}"));
            format!(
                "Moved to ({}, {}){level} facing {:?}",
                to.x, to.y, to.facing
            )
        }
        Event::Blocked { reason } => format!(
            "Blocked: {}",
            match reason {
                BlockReason::Wall => "a wall",
                BlockReason::ClosedDoor => "a closed door",
                BlockReason::Rubble => "rubble fills the doorway",
                BlockReason::Impassable => "impassable ground",
                BlockReason::MapEdge => "the map edge",
                BlockReason::Cliff => "too steep",
                BlockReason::NoGround => "no ground",
                BlockReason::Object => "something in the way",
            }
        ),
        Event::Door { open, .. } => if *open {
            "The door opens"
        } else {
            "The door closes"
        }
        .to_owned(),
        Event::EncounterStarted { .. } => "Monsters ahead!".to_owned(),
        Event::Bribed { cost } => format!("Paid {}; the monsters leave", labels::gold(*cost)),
        Event::CombatStarted { .. } => "The fight begins".to_owned(),
        Event::CombatEnded {
            outcome,
            xp,
            gold,
            loot,
            ..
        } => match outcome {
            CombatOutcome::Victory if !loot.is_empty() => format!(
                "Victory! {xp} XP each, {}; on the ground: {}",
                labels::gold(*gold),
                labels::loot(data, loot)
            ),
            CombatOutcome::Victory => format!("Victory! {xp} XP each, {}", labels::gold(*gold)),
            CombatOutcome::Fled => "The party got away".to_owned(),
            CombatOutcome::Defeat => "The party has fallen".to_owned(),
        },
        Event::Message { key } => labels::message(data, *key).to_owned(),
        // A hook's own words, with the member's name when it is one a member bears. That a
        // hook answered (`HookFired`) has no line: what it did has them.
        Event::HookMessage { key, member, .. } => hook_words(data, names, *member, key),
        // What a hook reached for was stopped: the reason, as the party's own hand would hear it.
        Event::HookRefused { why, .. } => refusal(data, names, why),
        Event::PartyFell => "The party has fallen".to_owned(),
        Event::Folded { .. } => "The world has moved on".to_owned(),
        _ => return None,
    })
}

/// A refused command's line: a hook's refusal in the hook's own words (its text is the pack's
/// reason for the player), anything else in the engine's.
#[must_use]
pub fn refusal(data: &Data, names: &Names, rejection: &Rejection) -> String {
    match rejection {
        Rejection::Hook { key, member, .. } => hook_words(data, names, *member, key),
        other => format!("Refused: {other}"),
    }
}

/// A hook's text: a thing's or a cell's as it is, one a member bears after the member's name
/// ("Mira: The blade will not leave the hand."), since the log is the whole party's.
fn hook_words(data: &Data, names: &Names, member: Option<CharacterId>, key: &str) -> String {
    let words = labels::text(data, key);
    match member {
        Some(member) => format!("{}: {words}", names.member(member)),
        None => words.to_owned(),
    }
}

/// A line for an item or a spell event (the retired client's `item_text.rs` and `spell_text.rs`,
/// the short form). An effect lapsing at a turn or with a fight is the fight log's alone.
fn kit_and_spells(event: &Event, names: &Names, data: &Data) -> Option<String> {
    let who = |m: &CharacterId| names.member(*m);
    let item = |id: &str| labels::item(data, id).to_owned();
    let spell = |id: &str| labels::spell(data, id).to_owned();
    Some(match event {
        Event::Equipped {
            member,
            slot,
            item: it,
        } => {
            let verb = if *slot == EquipSlot::Body {
                "wears"
            } else {
                "wields"
            };
            format!("{} {verb} {}", who(member), item(it))
        }
        Event::Unequipped {
            member, item: it, ..
        } => {
            format!("{} takes off {}", who(member), item(it))
        }
        Event::ItemMoved {
            item: it,
            count,
            from,
            to,
        } => {
            let what = if *count == 1 {
                item(it)
            } else {
                format!("{count} {}", item(it))
            };
            match (from, to) {
                (ItemPlace::Member(f), ItemPlace::Member(t)) => {
                    format!("{} gives {what} to {}", who(f), who(t))
                }
                (ItemPlace::Member(f), ItemPlace::Stores) => format!("{} stows {what}", who(f)),
                (ItemPlace::Stores, ItemPlace::Member(t)) => format!("{} takes {what}", who(t)),
                (ItemPlace::Member(f), ItemPlace::Ground) => format!("{} drops {what}", who(f)),
                (ItemPlace::Ground, ItemPlace::Member(t)) => format!("{} picks up {what}", who(t)),
                (ItemPlace::Member(f), ItemPlace::Object(_)) => {
                    format!("{} puts {what} in", who(f))
                }
                (ItemPlace::Object(_), ItemPlace::Member(t)) => {
                    format!("{} takes {what} out", who(t))
                }
                (ItemPlace::Ground | ItemPlace::Object(_), ItemPlace::Stores) => {
                    format!("{what} goes into the stores")
                }
                (ItemPlace::Stores, ItemPlace::Stores) => format!("{what} stays in the stores"),
                // What an object gave lies where it stood (owner, 2026-11-13).
                (ItemPlace::Object(_), ItemPlace::Ground) => format!("Found {what}; on the ground"),
                // The engine moves nothing else between these.
                _ => format!("{what} is moved"),
            }
        }
        Event::ItemDestroyed {
            item: it, count, ..
        } => {
            if *count == 1 {
                format!("{} is destroyed", item(it))
            } else {
                format!("{count} {} are destroyed", item(it))
            }
        }
        // An object's own words: what a verb did, or why it failed (M8.5 step 2b).
        Event::ObjectMessage { key, .. } => labels::text(data, key).to_owned(),
        // A look has no receiver; its `Sensed` line is the outcome.
        Event::ItemUsed { receiver: None, .. } => return None,
        Event::ItemUsed {
            member,
            item: it,
            receiver: Some(r),
            ..
        } => {
            if r == member {
                format!("{} uses {}", who(member), item(it))
            } else {
                format!("{} uses {} on {}", who(member), item(it), who(r))
            }
        }
        Event::SpellCast {
            caster,
            spell: s,
            points,
            components_consumed,
        } => {
            let cost = if *points == 0 {
                "free".to_owned()
            } else {
                format!("{points} pt")
            };
            let parts = match components_consumed.len() {
                0 => String::new(),
                n => format!(", {n} component(s)"),
            };
            format!("{} casts {} ({cost}{parts})", who(caster), spell(s))
        }
        Event::Healed {
            target, amount, hp, ..
        } => {
            format!("{} regains {amount} hp, now {hp}", who(target))
        }
        Event::EffectApplied {
            target, spell: s, ..
        } => match target {
            EffectTarget::Member(m) => format!("{} settles on {}", spell(s), who(m)),
            EffectTarget::Party => format!("{} lights the party's way", spell(s)),
        },
        Event::EffectEnded {
            target,
            spell: s,
            why,
        } => {
            let whom = match target {
                EffectTarget::Member(m) => who(m).to_owned(),
                EffectTarget::Party => "the party".to_owned(),
            };
            match why {
                EffectEnd::Expired => format!("{} fades from {whom}", spell(s)),
                EffectEnd::Consumed => format!("{} is spent on {whom}", spell(s)),
                EffectEnd::Concentration => format!("{} leaves {whom}", spell(s)),
                EffectEnd::TurnBegan | EffectEnd::FightOver => return None,
            }
        }
        Event::Concentration {
            caster, spell: s, ..
        } => {
            format!("{} lets {} go", who(caster), spell(s))
        }
        _ => return None,
    })
}

/// What a search turned up, after its own lines (owner, 2026-10-16): what is within reach (the
/// faced door, `door` open or not, each standing group by its front monster's name and count,
/// then each object by name and state), the items on the ground
/// within reach (the party's cell and the one it faces), and "Nothing hidden here" when nothing hidden was noticed and no lore was told. Empty for
/// events with no search; `views` are read after the events. A look for traps (`TrapsSought`)
/// says "Known traps here: ..." for those in reach known before it, and when it found none,
/// "No traps found here" or, beside known ones, "No other traps found".
#[must_use]
pub fn searched(events: &[Event], views: &Views, data: &Data, door: Option<bool>) -> Vec<String> {
    // A look for traps names the traps already known in reach, then says when it found no
    // more; nothing else of what is within reach.
    let look = events.iter().find_map(|e| match e {
        Event::TrapsSought { known, .. } => Some(known),
        _ => None,
    });
    if let Some(known) = look {
        let named: Vec<String> = known
            .iter()
            .filter_map(|id| views.objects.objects.iter().find(|o| o.object == *id))
            .map(|o| thing(data, &o.name, &o.state))
            .collect();
        let mut lines = Vec::new();
        if !named.is_empty() {
            lines.push(format!("Known traps here: {}", named.join(", ")));
        }
        let found = |e: &Event| matches!(e, Event::Noticed { how, .. } if *how == Notice::Detect);
        if !events.iter().any(found) {
            let none = if named.is_empty() {
                "No traps found here"
            } else {
                "No other traps found"
            };
            lines.push(none.to_owned());
        }
        return lines;
    }
    if !events.iter().any(|e| matches!(e, Event::Searched { .. })) {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let door = door.map(|open| format!("Door ({})", if open { "open" } else { "shut" }));
    let beings = views
        .objects
        .beings
        .iter()
        .map(|b| labels::count_label(labels::monster(data, &b.monster), b.count));
    let reach: Vec<String> = door
        .into_iter()
        .chain(beings)
        .chain((views.objects.objects.iter()).map(|o| thing(data, &o.name, &o.state)))
        .collect();
    if !reach.is_empty() {
        lines.push(format!("Within reach: {}", reach.join(", ")));
    }
    let ground = &views.objects.ground;
    if !ground.is_empty() {
        let items: Vec<String> = ground
            .iter()
            .map(|i| labels::count_label(labels::item(data, &i.item), i.count))
            .collect();
        lines.push(format!("On the ground: {}", items.join(", ")));
    }
    if !events
        .iter()
        .any(|e| matches!(e, Event::Noticed { .. } | Event::Lore { .. }))
    {
        lines.push("Nothing hidden here".to_owned());
    }
    lines
}

/// A thing in reach by its name and, when it has one, its state: "Snare (armed)".
fn thing(data: &Data, name: &str, state: &str) -> String {
    let name = labels::text(data, name);
    if state.is_empty() {
        name.to_owned()
    } else {
        format!("{name} ({state})")
    }
}

/// A blow at a thing from the road, landed or not: "Bryn hits the door (17 against AC 15): 6
/// slashing, 12 HP left". `attack` is the roll to hit when one was made: hit, total, armor class.
fn blow(
    who: &str,
    thing: &str,
    attack: Option<(bool, i64, i64)>,
    (kind, amount, left): (omnis_sim::omnis_data::DamageType, u16, u16),
) -> String {
    let kind = format!("{kind:?}").to_lowercase();
    let dealt = if amount == 0 {
        "no damage".to_owned()
    } else {
        format!("{amount} {kind}, {left} HP left")
    };
    match attack {
        Some((false, roll, ac)) => format!("{who} misses {thing} ({roll} against AC {ac})"),
        Some((true, roll, ac)) => format!("{who} hits {thing} ({roll} against AC {ac}): {dealt}"),
        None => format!("{who} strikes {thing}: {dealt}"),
    }
}

/// A line for what the party does with objects and finds in the world (M8.5 step 2b), each
/// object by its name in the pack. A use that worked says nothing of its own: its effects do.
fn objects(event: &Event, names: &Names, data: &Data) -> Option<String> {
    let object = |id: &str| names.object(data, id);
    let counted = |item: &str, count: u16| {
        let name = labels::item(data, item);
        if count == 1 {
            name.to_owned()
        } else {
            format!("{count} {name}")
        }
    };
    Some(match event {
        // An object's checks: the only skill, ability and tool checks the engine rolls.
        Event::Check {
            kind: CheckKind::Skill(_) | CheckKind::Ability(_) | CheckKind::Tool { .. },
            ..
        } => return crate::rolllog::describe(event, names, data),
        Event::ObjectUsed {
            object: id,
            verb,
            success: false,
        } => format!("{}: {} failed", object(id), labels::verb(*verb)),
        Event::ObjectState { object: id, state } => format!("{} is now {state}", object(id)),
        Event::ObjectRemoved { object: id } => format!("{} is gone", object(id)),
        // A blow at a thing from the road, landed or not (combat in feet, step 8).
        Event::ObjectDamaged {
            object: id,
            by,
            attack,
            kind,
            amount,
            left,
            ..
        } => blow(
            &names.member(*by),
            &object(id),
            attack.as_ref().map(|r| (r.hit, r.roll.total, r.ac)),
            (*kind, *amount, *left),
        ),
        Event::ObjectBroken { object: id } => format!("{} breaks", object(id)),
        // And at a door (step 9).
        Event::DoorDamaged {
            by,
            attack,
            kind,
            amount,
            left,
            ..
        } => blow(
            &names.member(*by),
            "the door",
            attack.as_ref().map(|r| (r.hit, r.roll.total, r.ac)),
            (*kind, *amount, *left),
        ),
        Event::DoorBroken { .. } => "The door breaks".to_owned(),
        Event::DoorFrame {
            collapsed: true, ..
        } => "The frame gives way: the doorway is buried".to_owned(),
        Event::DoorFrame { .. } => "The frame holds".to_owned(),
        Event::DoorCleared { .. } => "The rubble is cleared".to_owned(),
        // A thing made whole (step 10): by the spell or by tools.
        // Work no member did (a hired team, when there is one) may be on another map: the thing
        // is named by its kind.
        Event::ObjectRepaired {
            map,
            object: id,
            by: None,
            ..
        } => format!("{} is repaired", labels::placed(data, map, id)),
        Event::DoorRepaired { by: None, .. } => "The door is repaired".to_owned(),
        Event::ObjectRepaired {
            object: id,
            by: Some(by),
            mended,
            ..
        } => format!("{} {} {}", names.member(*by), mending(*mended), object(id)),
        Event::DoorRepaired {
            by: Some(by),
            mended,
            ..
        } => {
            format!("{} {} the door", names.member(*by), mending(*mended))
        }
        // A search's lore: its text, as the pack writes it.
        Event::Lore { key, .. } => labels::text(data, key).to_owned(),
        Event::Searched { member, roll } => {
            format!(
                "{} searches: Investigation {}",
                names.member(*member),
                roll.total
            )
        }
        Event::TrapsSought { member, roll, .. } => {
            format!(
                "{} looks for traps: Perception {}",
                names.member(*member),
                roll.total
            )
        }
        // Whose find it was, when the engine says (an older save's log names nobody).
        Event::Noticed {
            object: id,
            how,
            by,
        } => {
            let who = by.map(|by| names.member(by));
            match (how, who) {
                (Notice::Passive, Some(who)) => format!("{who} spots: {}", object(id)),
                (Notice::Search, Some(who)) => format!("{who} finds: {}", object(id)),
                (Notice::Passive, None) => format!("Spotted: {}", object(id)),
                (Notice::Search, None) => format!("Found: {}", object(id)),
                (Notice::Detect, Some(who)) => format!("{who} finds a trap: {}", object(id)),
                (Notice::Detect, None) => format!("Trap found: {}", object(id)),
                (Notice::Spell, _) => format!("Sensed by magic: {}", object(id)),
            }
        }
        // A find on a map the party has left is named by the map it was on, not this one.
        Event::Forgotten { object: id, .. } => format!("Lost track of: {}", object(id)),
        Event::GoldFound { amount } => format!("Found {}", labels::coins(*amount)),
        Event::ItemFound { item, count } => {
            format!("Found {}; into the stores", counted(item, *count))
        }
        Event::ItemSpent { item, count, from } => match from {
            ItemPlace::Member(m) => {
                format!("{} uses up {}", names.member(*m), counted(item, *count))
            }
            _ => format!("{} from the stores is used up", counted(item, *count)),
        },
        _ => return None,
    })
}

/// A line for a town event: going in and out of a service and what the party did inside.
fn town(event: &Event, names: &Names, data: &Data) -> Option<String> {
    let coins = |cp: &u32| labels::coins(*cp);
    Some(match event {
        Event::ServiceEntered { service } => {
            format!("The party enters the {}", labels::service(data, service))
        }
        Event::ServiceLeft { service } => {
            format!("The party leaves the {}", labels::service(data, service))
        }
        Event::RoomTaken { cost } => format!("A night's rest for {}", coins(cost)),
        // Retired; an older save's log still holds it.
        Event::RepairBought { cost, .. } => format!("A repair for {}", coins(cost)),
        Event::FoodBought { count, cost } => format!("Bought {count} food for {}", coins(cost)),
        Event::Rumor {
            service,
            rumor,
            ago,
        } => format!("\"{}\"", labels::rumor(data, service, *rumor, *ago)),
        Event::Treated { member, cost } => {
            format!("{} is treated for {}", names.member(*member), coins(cost))
        }
        Event::Raised { member, cost } => {
            format!("{} is raised for {}", names.member(*member), coins(cost))
        }
        Event::Bought { item, count, cost } => format!(
            "Bought {count} {} for {}",
            labels::item(data, item),
            coins(cost)
        ),
        Event::Sold { item, count, price } => format!(
            "Sold {count} {} for {}",
            labels::item(data, item),
            coins(price)
        ),
        Event::Banked {
            amount,
            deposit: true,
        } => format!("Deposited {}", coins(amount)),
        Event::Banked {
            amount,
            deposit: false,
        } => format!("Withdrew {}", coins(amount)),
        Event::LevelUp {
            member,
            level,
            gains,
            ..
        } => level_line(names, data, *member, *level, gains),
        Event::SpellLearned {
            member,
            spell,
            cost: 0,
        } => format!(
            "{} chooses {}",
            names.member(*member),
            labels::spell(data, spell)
        ),
        Event::SpellLearned {
            member,
            spell,
            cost,
        } => format!(
            "{} learns {} for {}",
            names.member(*member),
            labels::spell(data, spell),
            coins(cost)
        ),
        _ => return None,
    })
}

/// A line for a rest or a change of tactics (the retired client's `service_text.rs` and
/// `spell_text.rs`).
fn camp(event: &Event, names: &Names) -> Option<String> {
    Some(match event {
        Event::Rested {
            long: true, food, ..
        } => format!("The party rests for the night and eats {food} food"),
        Event::Rested { minutes, .. } => format!("The party rests for {}", span(*minutes)),
        Event::HitDiceSpent { member, dice } => format!(
            "{} spends {dice} hit {}",
            names.member(*member),
            if *dice == 1 { "die" } else { "dice" }
        ),
        Event::RestInterrupted { minutes } => format!("Ambushed after {}!", span(*minutes)),
        Event::ReactionsSwitched { member, on } => format!(
            "{}'s reactions are {}",
            names.member(*member),
            if *on { "on" } else { "off" }
        ),
        Event::TacticsChanged { member } => format!("{}'s tactics are set", names.member(*member)),
        _ => return None,
    })
}

/// A debugging edit, as the retired client's debug panel logged it, with names for numbers.
fn dev(command: &DevCommand, names: &Names, data: &Data) -> String {
    let who = |m: &CharacterId| names.member(*m);
    match command {
        DevCommand::GiveItem {
            member,
            item,
            count,
        } => {
            let what = labels::count_label(labels::item(data, item), *count);
            match member {
                Some(m) => format!("dev: {what} to {}", who(m)),
                None => format!("dev: {what} to the stores"),
            }
        }
        DevCommand::SetHp { member, hp } => format!("dev: {} hp {hp}", who(member)),
        DevCommand::Link { member, linked, .. } => {
            let done = if *linked { "forged" } else { "unforged" };
            format!("dev: {} link {done}", who(member))
        }
        DevCommand::SetSpellPoints { member, points } => {
            format!("dev: {} sp {points}", who(member))
        }
        DevCommand::SetXp { member, xp } => format!("dev: {} xp {xp}", who(member)),
        DevCommand::SetScore {
            member,
            ability,
            score,
        } => format!("dev: {} {} {score}", who(member), ability.short()),
        DevCommand::SetCondition {
            member,
            condition,
            applied,
        } => format!(
            "dev: {} {} {}",
            who(member),
            labels::condition(data, condition),
            if *applied { "on" } else { "off" }
        ),
        DevCommand::SetGold { gold } => format!("dev: gold {}", labels::coins(*gold)),
        DevCommand::SetFood { food } => format!("dev: food {food}"),
        DevCommand::SetFlag { flag, value } => format!("dev: {flag} = {value}"),
        DevCommand::Teleport {
            map,
            level,
            x,
            y,
            facing,
        } => format!(
            "dev: teleport to {}{} ({x}, {y}) facing {facing}",
            labels::map(data, map),
            if level.is_ground() {
                String::new()
            } else {
                format!(" level {level}")
            }
        ),
        DevCommand::SetMonsterHp { stack, index, hp } => format!(
            "dev: stack {} #{} hp {hp}",
            u16::from(*stack) + 1,
            u16::from(*index) + 1
        ),
        DevCommand::KillStack { stack } => format!("dev: stack {} slain", u16::from(*stack) + 1),
        DevCommand::Reconcile { region } => format!("dev: reconcile with {region}"),
        DevCommand::Fold => "dev: fold".to_owned(),
        DevCommand::Pass { minutes } => format!("dev: {minutes} minutes pass"),
    }
}

/// A stretch of party-clock time: "an hour", "3 hours", "40 minutes".
fn span(minutes: u32) -> String {
    match minutes {
        60 => "an hour".to_owned(),
        m if m % 60 == 0 => format!("{} hours", m / 60),
        m => format!("{m} minutes"),
    }
}

/// A level gained and what it brought: "Brenna reaches level 2: +8 HP, Action Surge". The
/// price shows on the money line.
fn level_line(names: &Names, data: &Data, member: CharacterId, level: u8, gains: &Gains) -> String {
    let mut brought = vec![format!("+{} HP", gains.hp)];
    if gains.spell_points > 0 {
        brought.push(format!("+{} SP", gains.spell_points));
    }
    match gains.picks {
        0 => {}
        1 => brought.push("1 pick".to_owned()),
        n => brought.push(format!("{n} picks")),
    }
    brought.extend(
        gains
            .features
            .iter()
            .map(|f| labels::text(data, f).to_owned()),
    );
    format!(
        "{} reaches level {level}: {}",
        names.member(member),
        brought.join(", ")
    )
}

/// The verb of a thing made whole: by the spell, or by tools.
const fn mending(mended: bool) -> &'static str {
    if mended { "mends" } else { "repairs" }
}
