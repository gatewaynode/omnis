//! What a member bears is asked (universal hooks, step 7.2): a worn item's hooks, a condition's
//! and a feature's are heard on their bearer's own topic, and asked before the bearer wears a
//! thing, takes one off, lets the last of a worn one leave their kit, or casts. A refusal is a
//! rejection: nothing changes.

use crate::casting::{start, until_turn_of};
use crate::common::{base_pack, draft, test_pack};
use crate::ground::{open_chest, refused};
use crate::hooks::{hooked, in_row};
use crate::ledger::apply;
use crate::objects::yard;
use omnis_core::{CharacterId, Facing, ItemId};
use omnis_data::{Data, EquipSlot, Skill, load_packs};
use omnis_sim::bus::{Subscriber, Topic};
use omnis_sim::hooks::listening;
use omnis_sim::hooks::{FeatureAt, HookOwner, HookRef, Source};
use omnis_sim::{
    Act, CombatCommand, Command, ItemCommand, PartyCommand, Pay, Rejection, Target, World,
    cast_view,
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

/// The refusal of a member's hook: it names no thing.
fn hook(hook: &str, key: &str) -> Rejection {
    Rejection::Hook {
        object: None,
        hook: hook.into(),
        key: key.into(),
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
        hook("grasp", "hooked:text:grasp")
    );
    // Another weapon does not push it out of the hand.
    let other = equip(&world, 0, SWORD);
    assert_eq!(
        refused(&mut world, &data, other),
        hook("grasp", "hooked:text:grasp")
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
    let grasp = hook("grasp", "hooked:text:grasp");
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
        hook("grasp", "hooked:text:grasp")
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
        hook("proud", "hooked:text:proud")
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
        hook("held", "hooked:text:bound")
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
    let gagged = hook("gagged", "hooked:text:gagged");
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
        hook("mute", "hooked:text:voiceless")
    );
    carry(&mut world, &data, odd, DAGGER, 1);
    let take_up = equip(&world, odd, DAGGER);
    assert_eq!(
        refused(&mut world, &data, take_up),
        hook("oath", "hooked:text:sworn")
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
        hook("penance", "hooked:text:penance")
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
    let heard = |owner| {
        Subscriber::Hook(HookRef {
            map,
            owner,
            index: 0,
        })
    };
    let feature = |at| heard(HookOwner::Feature(member, at));
    let mut expected = vec![
        heard(HookOwner::Item(member, blade)),
        heard(HookOwner::Item(member, gag)),
        heard(HookOwner::Condition(member, bound)),
        feature(FeatureAt::Race(race, 1)),
        feature(FeatureAt::Background(background)),
    ];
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
    with_shield.insert(2, heard(HookOwner::Item(member, shield)));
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
        vec![heard(HookOwner::Condition(id(&world, 0), bound))]
    );
    // The class's second row is heard from the second level; another member hears none of it.
    world.party.members[odd].level = 2;
    expected.push(feature(FeatureAt::Class(class, 1)));
    assert_eq!(on(&world, member), expected);
    assert_eq!(on(&world, id(&world, 0)), vec![]);
}
