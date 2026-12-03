//! What a member bears is asked (universal hooks, step 7.2): a worn item's hooks, a condition's
//! and a feature's are heard on their bearer's own topic, and asked before the bearer wears a
//! thing, takes one off, lets the last of a worn one leave their kit, or casts. A refusal is a
//! rejection: nothing changes.

use crate::casting::{start, until_turn_of};
use crate::common::{base_pack, draft, test_pack};
use crate::ground::{open_chest, refused};
use crate::hooks::{hooked, in_row};
use crate::ledger::{apply, enacted};
use crate::objects::yard;
use omnis_core::{CharacterId, Facing, ItemId};
use omnis_data::{Data, EquipSlot, Skill, load_packs};
use omnis_sim::bus::{Subscriber, Topic};
use omnis_sim::hooks::listening;
use omnis_sim::hooks::{FeatureAt, HookOwner, HookRef, Source};
use omnis_sim::{
    Act, Bearer, CombatCommand, Command, DevCommand, Event, ItemCommand, PartyCommand, Pay,
    Rejection, Target, World, cast_view,
};
use std::path::PathBuf;

const BLADE: &str = "hooked:item:grasping_blade";
const GAG: &str = "hooked:item:gag";
const SHIELD: &str = "hooked:item:proud_shield";
const SWORD: &str = "base:item:longsword";
const DAGGER: &str = "base:item:dagger";
const BOUND: &str = "hooked:condition:bound";
/// Ilvara's slot in the six drafts.
const WIZARD: usize = 2;

fn item(data: &Data, id: &str) -> ItemId {
    data.registry.items.get(id).expect(id)
}

/// Put `count` more of an item in the kit of the member in `slot`, worn by nobody.
fn carry(world: &mut World, data: &Data, slot: usize, id: &str, count: u16) {
    let kit = &mut world.party.members[slot].equipment;
    kit.push((item(data, id), count));
}

fn id(world: &World, slot: usize) -> CharacterId {
    world.party.members[slot].id
}

fn equip(world: &World, slot: usize, item: &str) -> Command {
    Command::Item(ItemCommand::Equip {
        member: id(world, slot),
        item: item.into(),
    })
}

fn unequip(world: &World, slot: usize, from: EquipSlot) -> Command {
    Command::Item(ItemCommand::Unequip {
        member: id(world, slot),
        slot: from,
    })
}

fn worn(world: &World, data: &Data, slot: usize, at: EquipSlot) -> Option<String> {
    let item = world.party.members[slot].equipped.get(&at)?;
    data.registry.items.name(*item).map(Into::into)
}

/// The refusal of a hook the member in `slot` bears: it names them and no thing.
fn hook(world: &World, slot: usize, hook: &str, key: &str) -> Rejection {
    Rejection::Hook {
        object: None,
        hook: hook.into(),
        key: key.into(),
        member: Some(id(world, slot)),
    }
}

/// Two members in the row, the first wielding the grasping blade.
fn cursed(data: &Data) -> World {
    let mut world = in_row(data, 2, 0, Facing::East);
    carry(&mut world, data, 0, BLADE, 1);
    let wield = equip(&world, 0, BLADE);
    apply(&mut world, data, wield).expect("nothing refuses its taking up");
    world
}

#[test]
fn a_cursed_blade_will_not_come_off() {
    let data = hooked();
    let mut world = cursed(&data);
    assert_eq!(
        worn(&world, &data, 0, EquipSlot::MainHand).as_deref(),
        Some(BLADE)
    );
    let off = unequip(&world, 0, EquipSlot::MainHand);
    assert_eq!(
        refused(&mut world, &data, off),
        hook(&world, 0, "grasp", "hooked:text:grasp")
    );
    // Another weapon does not push it out of the hand.
    let other = equip(&world, 0, SWORD);
    assert_eq!(
        refused(&mut world, &data, other),
        hook(&world, 0, "grasp", "hooked:text:grasp")
    );
    assert_eq!(
        worn(&world, &data, 0, EquipSlot::MainHand).as_deref(),
        Some(BLADE)
    );
    // It is the blade's own taking off that is refused: the armor comes off as ever.
    let armor = unequip(&world, 0, EquipSlot::Body);
    apply(&mut world, &data, armor).expect("the blade says nothing of the armor");
    assert_eq!(worn(&world, &data, 0, EquipSlot::Body), None);
    // Taken up again, it answers nothing: only its taking off is asked.
    let again = equip(&world, 0, BLADE);
    apply(&mut world, &data, again).expect("it is in the hand already");
}

#[test]
fn an_unworn_cursed_blade_is_only_a_blade() {
    let data = hooked();
    let mut world = in_row(&data, 2, 0, Facing::East);
    carry(&mut world, &data, 0, BLADE, 1);
    let sword = equip(&world, 0, SWORD);
    apply(&mut world, &data, sword).expect("the blade is carried, not worn");
    let give = Command::Item(ItemCommand::Give {
        giver: id(&world, 0),
        receiver: id(&world, 1),
        item: BLADE.into(),
        count: 1,
    });
    apply(&mut world, &data, give).expect("a carried blade hears nothing");
    // And the member who holds no blade is not held by the other's.
    let mut world = cursed(&data);
    let off = unequip(&world, 1, EquipSlot::MainHand);
    apply(&mut world, &data, off).expect("the curse is its bearer's own");
}

#[test]
fn the_last_of_a_worn_cursed_item_leaves_the_kit_no_way() {
    let data = hooked();
    let mut world = cursed(&data);
    let grasp = hook(&world, 0, "grasp", "hooked:text:grasp");
    let (giver, receiver) = (id(&world, 0), id(&world, 1));
    let give = |count| {
        Command::Item(ItemCommand::Give {
            giver,
            receiver,
            item: BLADE.into(),
            count,
        })
    };
    let stow = Command::Item(ItemCommand::Stow {
        member: giver,
        item: BLADE.into(),
        count: 1,
    });
    let drop = Command::Item(ItemCommand::Drop {
        member: giver,
        item: BLADE.into(),
        count: 1,
    });
    assert_eq!(refused(&mut world, &data, give(1)), grasp);
    assert_eq!(refused(&mut world, &data, stow.clone()), grasp);
    assert_eq!(refused(&mut world, &data, drop.clone()), grasp);
    // With a second in the kit one may go, the worn one staying; then the last may not.
    carry(&mut world, &data, 0, BLADE, 1);
    assert_eq!(refused(&mut world, &data, give(2)), grasp);
    apply(&mut world, &data, give(1)).expect("one stays in the hand");
    assert_eq!(
        worn(&world, &data, 0, EquipSlot::MainHand).as_deref(),
        Some(BLADE)
    );
    assert_eq!(refused(&mut world, &data, give(1)), grasp);
    assert_eq!(refused(&mut world, &data, stow), grasp);
    assert_eq!(refused(&mut world, &data, drop), grasp);
}

#[test]
fn a_worn_cursed_item_goes_into_no_chest() {
    let fixture = |name: &str| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/packs")
            .join(name)
    };
    let packs = [
        base_pack(),
        test_pack(),
        fixture("objects"),
        fixture("hooked"),
    ];
    let packs: Vec<&std::path::Path> = packs.iter().map(PathBuf::as_path).collect();
    let data = load_packs(&packs).unwrap_or_else(|r| panic!("{r}"));
    let mut world = crate::objects::in_yard(&data, 0, 5, 3, Facing::West);
    assert_eq!(world.position.map, yard(&data));
    open_chest(&mut world, &data);
    carry(&mut world, &data, 0, BLADE, 1);
    carry(&mut world, &data, 0, DAGGER, 1);
    let wield = equip(&world, 0, BLADE);
    apply(&mut world, &data, wield).expect("taken up");
    let put = |item: &str| {
        Command::Item(ItemCommand::PutIn {
            member: CharacterId(0),
            object: "chest_1".into(),
            item: item.into(),
            count: 1,
        })
    };
    assert_eq!(id(&world, 0), CharacterId(0));
    assert_eq!(
        refused(&mut world, &data, put(BLADE)),
        hook(&world, 0, "grasp", "hooked:text:grasp")
    );
    apply(&mut world, &data, put(DAGGER)).expect("the chest is open and the dagger is free");
}

#[test]
fn a_putting_on_is_asked_while_its_requirement_holds() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    carry(&mut world, &data, 0, SHIELD, 1);
    let raise = equip(&world, 0, SHIELD);
    apply(&mut world, &data, raise.clone()).expect("the flag is not set");
    let lower = unequip(&world, 0, EquipSlot::OffHand);
    apply(&mut world, &data, lower).expect("its taking off is not its hook's");
    crate::hooks::press(&mut world, &data, 1);
    assert_eq!(
        refused(&mut world, &data, raise),
        hook(&world, 0, "proud", "hooked:text:proud")
    );
    assert_eq!(worn(&world, &data, 0, EquipSlot::OffHand), None);
    // The shield's hook is about the shield: another thing is put on.
    let sword = equip(&world, 0, SWORD);
    apply(&mut world, &data, sword).expect("the shield is not worn and hears nothing");
}

#[test]
fn a_condition_s_hook_binds_its_bearer_and_no_other() {
    let data = hooked();
    let mut world = in_row(&data, 2, 0, Facing::East);
    let bound = data.registry.conditions.get(BOUND).expect(BOUND);
    world.party.members[0].conditions.push(bound);
    let off = unequip(&world, 0, EquipSlot::Body);
    assert_eq!(
        refused(&mut world, &data, off.clone()),
        hook(&world, 0, "held", "hooked:text:bound")
    );
    let other = unequip(&world, 1, EquipSlot::Body);
    apply(&mut world, &data, other).expect("the other is not bound");
    // What is carried and not worn is handed over: nothing is taken off.
    carry(&mut world, &data, 0, DAGGER, 1);
    let give = Command::Item(ItemCommand::Give {
        giver: id(&world, 0),
        receiver: id(&world, 1),
        item: DAGGER.into(),
        count: 1,
    });
    apply(&mut world, &data, give).expect("an unworn dagger is no taking off");
    world.party.members[0].conditions.clear();
    apply(&mut world, &data, off).expect("bound no longer");
}

#[test]
fn a_gag_stops_its_wearer_s_spells_on_the_road_and_in_a_fight() {
    let data = hooked();
    let mut world = in_row(&data, 6, 0, Facing::East);
    let wizard = id(&world, WIZARD);
    let gagged = hook(&world, WIZARD, "gagged", "hooked:text:gagged");
    let rows = |world: &World, of: CharacterId, refusal: Option<&Rejection>| {
        let rows = cast_view(world, &data);
        let own: Vec<_> = rows.iter().filter(|r| r.caster == of).collect();
        assert!(!own.is_empty(), "a caster");
        own.iter().all(|r| r.refusal.as_ref() == refusal)
    };
    assert!(rows(&world, wizard, None), "nothing refuses the wizard yet");
    carry(&mut world, &data, WIZARD, GAG, 1);
    let don = equip(&world, WIZARD, GAG);
    apply(&mut world, &data, don).expect("worn");
    // Every row of the wizard's is grey with the gag's reason; the cleric's are not.
    assert!(rows(&world, wizard, Some(&gagged)));
    assert!(rows(&world, id(&world, 1), None));
    let points = world.party.members[WIZARD].spell_points;
    let light = Command::Cast {
        caster: wizard,
        spell: "base:spell:light".into(),
        target: Target::Member(wizard),
    };
    assert_eq!(refused(&mut world, &data, light.clone()), gagged);
    assert_eq!(world.party.members[WIZARD].spell_points, points);
    // In a fight the same hook is asked.
    // The goblins act first: nobody falls before the wizard's turn.
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (500, 500);
    }
    start(&mut world, &data, &[("goblin", 8)]);
    assert!(until_turn_of(&mut world, &data, WIZARD));
    let bolt = Command::Combat(CombatCommand::Cast {
        spell: "base:spell:fire_bolt".into(),
        target: Target::Stack(0),
        pay: Pay::Action,
    });
    assert_eq!(crate::common::act(&mut world, &data, bolt), Err(gagged));
}

/// A member of the fixture's own making, created by command after the row's.
fn create(world: &mut World, data: &Data, race: &str, class: &str, background: &str) -> usize {
    let skills = match class {
        "base:class:wizard" => [Skill::Arcana, Skill::History],
        _ => [Skill::Athletics, Skill::Perception],
    };
    let mut made = draft("Odd", "human", "fighter", [10, 10, 12, 15, 13, 8], &skills);
    made.race = race.into();
    made.class = class.into();
    made.background = background.into();
    apply(world, data, Command::Party(PartyCommand::Create(made))).expect("a valid draft");
    world.party.members.len() - 1
}

#[test]
fn a_feature_s_hook_is_its_bearer_s() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "hooked:race:voiceless",
        "base:class:wizard",
        "hooked:background:sworn",
    );
    let caster = id(&world, odd);
    let light = Command::Cast {
        caster,
        spell: "base:spell:light".into(),
        target: Target::Member(caster),
    };
    assert_eq!(
        refused(&mut world, &data, light),
        hook(&world, odd, "mute", "hooked:text:voiceless")
    );
    carry(&mut world, &data, odd, DAGGER, 1);
    let take_up = equip(&world, odd, DAGGER);
    assert_eq!(
        refused(&mut world, &data, take_up),
        hook(&world, odd, "oath", "hooked:text:sworn")
    );
    // The first member has neither the race nor the background.
    carry(&mut world, &data, 0, DAGGER, 1);
    let take_up = equip(&world, 0, DAGGER);
    apply(&mut world, &data, take_up).expect("no oath");
}

#[test]
fn a_class_feature_s_hook_is_heard_from_its_level() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "base:race:human",
        "hooked:class:penitent",
        "base:background:acolyte",
    );
    carry(&mut world, &data, odd, DAGGER, 1);
    let (on, off) = (
        equip(&world, odd, DAGGER),
        unequip(&world, odd, EquipSlot::MainHand),
    );
    apply(&mut world, &data, on.clone()).expect("taken up");
    apply(&mut world, &data, off.clone()).expect("penance is the second level's");
    apply(&mut world, &data, on).expect("taken up again");
    world.party.members[odd].level = 2;
    assert_eq!(
        refused(&mut world, &data, off),
        hook(&world, odd, "penance", "hooked:text:penance")
    );
}

#[test]
fn a_member_s_hooks_are_heard_in_order_on_their_own_topic() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "hooked:race:voiceless",
        "hooked:class:penitent",
        "hooked:background:sworn",
    );
    let member = id(&world, odd);
    let m = &mut world.party.members[odd];
    let (blade, gag, shield) = (item(&data, BLADE), item(&data, GAG), item(&data, SHIELD));
    m.equipment = vec![(gag, 1), (blade, 1), (shield, 1)];
    m.equipped = [(EquipSlot::Body, gag), (EquipSlot::MainHand, blade)].into();
    let bound = data.registry.conditions.get(BOUND).expect(BOUND);
    m.conditions.push(bound);
    let (race, class, background) = (m.race, m.class, m.background);
    let map = world.position.map;
    // Every hook of an owner, in its own order.
    let heard = |owner, count: u8| {
        (0..count).map(move |index| Subscriber::Hook(HookRef { map, owner, index }))
    };
    let feature = |at, count| heard(HookOwner::Feature(member, at), count);
    let mut expected: Vec<Subscriber> = heard(HookOwner::Item(member, blade), 2)
        .chain(heard(HookOwner::Item(member, gag), 2))
        .chain(heard(HookOwner::Condition(member, bound), 2))
        .chain(feature(FeatureAt::Race(race, 1), 2))
        .chain(feature(FeatureAt::Background(background), 1))
        .chain(feature(FeatureAt::Class(class, 0), 3))
        .collect();
    let topic = Topic::Member(member);
    let on = |world: &World, of: CharacterId| {
        let topic = Topic::Member(of);
        listening(world, &data, &topic, &Source::at(&topic))
    };
    assert_eq!(
        on(&world, member),
        expected,
        "what is worn by slot, the conditions, then race, background and class at its level"
    );
    // The shield is carried, not worn: it hears its own putting on, after what is worn.
    let raise = Act::Equipped {
        member,
        slot: EquipSlot::OffHand,
        item: shield,
    };
    let source = Source::of(&raise, &topic);
    let mut with_shield = expected.clone();
    with_shield.splice(4..4, heard(HookOwner::Item(member, shield), 1));
    assert_eq!(listening(&world, &data, &topic, &source), with_shield);
    // What is worn already, or upon the member already, is heard once.
    let off = Act::Unequipped {
        member,
        slot: EquipSlot::MainHand,
        item: blade,
    };
    let ending = Act::Condition {
        member,
        condition: bound,
        applied: false,
    };
    for act in [off, ending.clone()] {
        let source = Source::of(&act, &topic);
        assert_eq!(listening(&world, &data, &topic, &source), expected);
    }
    // A condition that has left a member hears its own leaving.
    let first = Topic::Member(id(&world, 0));
    assert_eq!(
        listening(&world, &data, &first, &Source::of(&ending, &first)),
        heard(HookOwner::Condition(id(&world, 0), bound), 2).collect::<Vec<_>>()
    );
    // The class's second row is heard from the second level; another member hears none of it.
    world.party.members[odd].level = 2;
    expected.extend(feature(FeatureAt::Class(class, 1), 1));
    assert_eq!(on(&world, member), expected);
    assert_eq!(on(&world, id(&world, 0)), vec![]);
}

// What a member bears answers what is done (step 7.3).

const SHIRT: &str = "hooked:item:hair_shirt";
const WARDED: &str = "hooked:condition:warded";
const POTION: &str = "base:item:potion_of_healing";

/// The hooks of a command that fired and what they said, in order, each with its member.
fn story(events: &[Event]) -> Vec<String> {
    let of = |member: &Option<CharacterId>| member.map_or(-1, |m| i64::from(m.0));
    events
        .iter()
        .filter_map(|e| match e {
            Event::HookFired {
                object: None,
                hook,
                member,
            } => Some(format!("{} fired {hook}", of(member))),
            Event::HookMessage { hook, key, member } => {
                Some(format!("{} {hook} says {key}", of(member)))
            }
            _ => None,
        })
        .collect()
}

fn condition(data: &Data, id: &str) -> omnis_core::ConditionId {
    data.registry.conditions.get(id).expect(id)
}

#[test]
fn a_blade_hums_once_for_each_member_who_takes_it_up() {
    let data = hooked();
    let mut world = in_row(&data, 2, 0, Facing::East);
    carry(&mut world, &data, 0, BLADE, 1);
    assert!(
        !omnis_data::ron_io::to_compact(&world.party.members[0])
            .expect("writes")
            .contains("hooked"),
        "a member no hook has marked saves no word of marks"
    );
    let wield = equip(&world, 0, BLADE);
    let told = enacted(&mut world, &data, wield.clone()).expect("taken up");
    assert_eq!(
        story(&told.events),
        ["0 fired hum", "0 hum says hooked:text:hum"]
    );
    let member = id(&world, 0);
    let hooked = told.deeds.iter().filter(|d| {
        d.act
            == Act::Hooked {
                bearer: Bearer::Member { member },
                hook: "hum".into(),
            }
    });
    assert_eq!(hooked.count(), 1);
    let marks: Vec<&String> = world.party.members[0].hooked.iter().collect();
    assert_eq!(marks, ["item:hooked:item:grasping_blade/hum"]);
    crate::ground::round_trip(&world, &data);
    // Taken up again it says nothing: the mark is the member's for good.
    let told = enacted(&mut world, &data, wield).expect("in the hand already");
    assert_eq!(story(&told.events), Vec::<String>::new());
    // Another member's first time is their own.
    carry(&mut world, &data, 1, BLADE, 1);
    let other = equip(&world, 1, BLADE);
    let events = apply(&mut world, &data, other).expect("taken up");
    assert_eq!(
        story(&events),
        ["1 fired hum", "1 hum says hooked:text:hum"]
    );
    assert!(world.party.members[1].hooked.len() == 1);
}

#[test]
fn an_item_hears_its_own_taking_off() {
    let data = hooked();
    let mut world = in_row(&data, 2, 0, Facing::East);
    carry(&mut world, &data, 0, GAG, 1);
    let don = equip(&world, 0, GAG);
    assert_eq!(
        story(&apply(&mut world, &data, don).expect("worn")),
        Vec::<String>::new()
    );
    let doff = unequip(&world, 0, EquipSlot::Body);
    let events = apply(&mut world, &data, doff).expect("the gag is no curse");
    assert_eq!(
        story(&events),
        ["0 fired breath", "0 breath says hooked:text:breath"]
    );
    // The other member's armor comes off in silence.
    let doff = unequip(&world, 1, EquipSlot::Body);
    assert_eq!(
        story(&apply(&mut world, &data, doff).expect("off")),
        Vec::<String>::new()
    );
}

#[test]
fn a_hook_s_harm_lands_on_its_bearer_and_the_hurt_is_heard() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "base:race:human",
        "base:class:fighter",
        "hooked:background:marked",
    );
    carry(&mut world, &data, odd, SHIRT, 1);
    let (hp, other, gold) = (
        world.party.members[odd].hp,
        world.party.members[0].hp,
        world.party.gold,
    );
    let don = equip(&world, odd, SHIRT);
    let told = enacted(&mut world, &data, don).expect("worn");
    // The shirt pricks its wearer alone, and the wearer's mark answers the hurt, one deeper.
    assert_eq!(
        story(&told.events),
        [
            "1 fired prick",
            "1 prick says hooked:text:prick",
            "1 fired mark",
            "1 mark says hooked:text:marked"
        ]
    );
    assert_eq!(world.party.members[odd].hp, hp - 2);
    assert_eq!(world.party.members[0].hp, other);
    assert_ne!(world.party.gold, gold, "the mark's coin");
    let marks: Vec<&String> = world.party.members[odd].hooked.iter().collect();
    assert_eq!(marks, ["background:hooked:background:marked/mark"]);
    let member = id(&world, odd);
    assert!(told.deeds.iter().any(|d| d.act
        == Act::Hurt {
            member,
            amount: 2,
            hp: hp - 2
        }));
    // The first member has no mark: the same shirt only pricks.
    carry(&mut world, &data, 0, SHIRT, 1);
    let don = equip(&world, 0, SHIRT);
    let events = apply(&mut world, &data, don).expect("worn");
    assert_eq!(
        story(&events),
        ["0 fired prick", "0 prick says hooked:text:prick"]
    );
}

/// The healed events of a command, as `(member, amount)`.
fn healed(events: &[Event]) -> Vec<(u32, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Healed { target, amount, .. } => Some((target.0, *amount)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_ward_answers_its_bearer_s_healing_once_and_ends() {
    let data = hooked();
    let mut world = in_row(&data, 2, 0, Facing::East);
    let warded = condition(&data, WARDED);
    for member in &mut world.party.members {
        member.hp_max = 100;
        member.hp = 10;
    }
    world.party.members[0].conditions.push(warded);
    for slot in [0, 1] {
        carry(&mut world, &data, slot, POTION, 2);
    }
    let drink = |world: &World, slot: usize| {
        Command::Item(ItemCommand::Use {
            member: id(world, slot),
            item: POTION.into(),
            receiver: None,
        })
    };
    let first = drink(&world, 0);
    let object = omnis_core::StreamName::new("object");
    let dice = world.rngs.get(&object).copied();
    let events = apply(&mut world, &data, first).expect("drunk");
    assert_ne!(
        world.rngs.get(&object).copied(),
        dice,
        "the ward's dice are kept"
    );
    assert_eq!(
        story(&events),
        ["0 fired ward", "0 ward says hooked:text:ward"]
    );
    let got = healed(&events);
    assert_eq!(
        (got.len(), got[1]),
        (2, (0, 2)),
        "the potion's, then the ward's two"
    );
    assert_eq!(i64::from(world.party.members[0].hp), 10 + got[0].1 + 2);
    assert!(!world.party.members[0].conditions.contains(&warded));
    // The ward is gone: the next draught is only a draught. The other member never had one.
    for slot in [0, 1] {
        let next = drink(&world, slot);
        let events = apply(&mut world, &data, next).expect("drunk");
        assert_eq!((story(&events), healed(&events).len()), (vec![], 1));
    }
}

#[test]
fn a_ward_answers_in_a_fight() {
    let data = hooked();
    let mut world = in_row(&data, 6, 0, Facing::East);
    let warded = condition(&data, WARDED);
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (400, 500);
    }
    world.party.members[0].conditions.push(warded);
    start(&mut world, &data, &[("goblin", 2)]);
    assert!(until_turn_of(&mut world, &data, 1), "the cleric's turn");
    let cure = Command::Combat(CombatCommand::Cast {
        spell: "base:spell:cure_wounds".into(),
        target: Target::Member(id(&world, 0)),
        pay: Pay::Action,
    });
    let events = apply(&mut world, &data, cure).expect("cast");
    assert_eq!(
        story(&events),
        ["0 fired ward", "0 ward says hooked:text:ward"]
    );
    assert!(!world.party.members[0].conditions.contains(&warded));
}

fn dev(world: &mut World, data: &Data, command: DevCommand) -> Vec<String> {
    story(&apply(world, data, Command::Dev(command)).expect("a dev edit"))
}

#[test]
fn a_condition_hears_its_own_coming_and_a_feature_every_fall_and_rising() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "base:race:human",
        "hooked:class:penitent",
        "base:background:acolyte",
    );
    let member = id(&world, odd);
    let bind = |applied| DevCommand::SetCondition {
        member,
        condition: BOUND.into(),
        applied,
    };
    // Cords already on say nothing of another condition's coming: their hook is about them.
    let bound = condition(&data, BOUND);
    world.party.members[odd].conditions.push(bound);
    let poison = DevCommand::SetCondition {
        member,
        condition: "base:condition:poisoned".into(),
        applied: true,
    };
    assert_eq!(dev(&mut world, &data, poison), Vec::<String>::new());
    world.party.members[odd].conditions.clear();
    // The cords say so as they come, once for this member.
    assert_eq!(
        dev(&mut world, &data, bind(true)),
        ["1 fired binds", "1 binds says hooked:text:binds"]
    );
    // Down while bound: the fall is heard. `unconscious` coming is not the cords' coming, and
    // is no ending.
    let hp = |hp| DevCommand::SetHp { member, hp };
    assert_eq!(
        dev(&mut world, &data, hp(0)),
        ["1 fired fell", "1 fell says hooked:text:fell"]
    );
    // Up: the rising, and `unconscious` ending.
    let mut rose = dev(&mut world, &data, hp(3));
    rose.sort();
    assert_eq!(
        rose,
        [
            "1 fired freed",
            "1 fired rose",
            "1 freed says hooked:text:freed",
            "1 rose says hooked:text:rose"
        ]
    );
    // The cords' going is the penitent's to remark on; their second coming says nothing.
    assert_eq!(
        dev(&mut world, &data, bind(false)),
        ["1 fired freed", "1 freed says hooked:text:freed"]
    );
    assert_eq!(dev(&mut world, &data, bind(true)), Vec::<String>::new());
    let marks: Vec<&String> = world.party.members[odd].hooked.iter().collect();
    assert_eq!(
        marks,
        [
            "class:hooked:class:penitent#0/fell",
            "condition:hooked:condition:bound/binds"
        ]
    );
    // The first member is no penitent.
    let first = id(&world, 0);
    let fall = DevCommand::SetHp {
        member: first,
        hp: 0,
    };
    assert_eq!(dev(&mut world, &data, fall), Vec::<String>::new());
}

#[test]
fn the_dead_hear_nothing() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    carry(&mut world, &data, 0, GAG, 1);
    let don = equip(&world, 0, GAG);
    apply(&mut world, &data, don).expect("worn");
    let topic = Topic::Member(id(&world, 0));
    let heard = |world: &World| listening(world, &data, &topic, &Source::at(&topic)).len();
    assert_eq!(heard(&world), 2, "the gag's two hooks");
    let dead = condition(&data, "base:condition:dead");
    world.party.members[0].conditions.push(dead);
    assert_eq!(heard(&world), 0);
}

#[test]
fn a_race_s_feature_answers_once_by_its_row() {
    let data = hooked();
    let mut world = in_row(&data, 1, 0, Facing::East);
    let odd = create(
        &mut world,
        &data,
        "hooked:race:voiceless",
        "base:class:fighter",
        "base:background:acolyte",
    );
    world.party.members[odd].hp = 1;
    let drink = Command::Item(ItemCommand::Use {
        member: id(&world, odd),
        item: POTION.into(),
        receiver: None,
    });
    let events = apply(&mut world, &data, drink).expect("the acolyte's potion");
    assert_eq!(
        story(&events),
        ["1 fired sigh", "1 sigh says hooked:text:sigh"]
    );
    let marks: Vec<&String> = world.party.members[odd].hooked.iter().collect();
    assert_eq!(marks, ["race:hooked:race:voiceless#1/sigh"]);
}
