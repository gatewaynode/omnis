//! The deeds of items (actions on the bus, step B2): a move names both holders, a gain only
//! where the items are, a loss only where they were; wearing, taking off and using are deeds
//! of the member. That every such deed matches what changed is checked for every command of
//! these tests by the books (`ledger.rs`); here the deeds themselves are pinned.

use crate::common::{self, data, party_of, world};
use crate::ground::{ARROWS, DAGGER, armed, item};
use crate::ledger::enacted;
use crate::objects::{objects, yard};
use omnis_core::{CharacterId, Facing, Level};
use omnis_data::{Data, EquipSlot};
use omnis_sim::event::ItemPlace;
use omnis_sim::items::item_id;
use omnis_sim::{Act, Actor, Command, Deed, DevCommand, Holder, ItemCommand, Settings, World};

/// The acts of an item command, each the deed of the member it names, or of the party when it
/// names none.
fn acts(world: &mut World, data: &Data, command: ItemCommand) -> Vec<Act> {
    let by = command.member().map_or(Actor::Party, Actor::Member);
    let told = enacted(world, data, Command::Item(command)).expect("done");
    assert!(
        told.deeds.iter().all(|d| d.actor == by),
        "the deeds of {by:?}: {:?}",
        told.deeds
    );
    told.deeds.into_iter().map(|d| d.act).collect()
}

#[test]
fn items_that_move_name_where_they_were_and_where_they_are() {
    let data = objects();
    // At (1, 2) facing the ten arrows that lie on (2, 2), with three daggers.
    let mut world = armed(&data, 1, 2, Facing::East, 3);
    let member = world.party.members[0].id;
    let (dagger, arrows) = (item(&data, DAGGER), item(&data, ARROWS));
    let ground = |x| Holder::ground(yard(&data), (Level(0), x, 2));
    let moved = |item, count, from, to| Act::ItemMoved {
        item,
        count,
        from,
        to,
    };
    let drop = |id: &str, count| ItemCommand::Drop {
        member,
        item: id.into(),
        count,
    };
    let pick_up = |id: &str, count| ItemCommand::PickUp {
        member,
        item: id.into(),
        count,
    };
    assert_eq!(
        acts(&mut world, &data, drop(DAGGER, 1)),
        [moved(dagger, 1, Holder::Kit(member), ground(1))]
    );
    assert_eq!(
        acts(&mut world, &data, pick_up(ARROWS, 4)),
        [moved(arrows, 4, ground(2), Holder::Kit(member))]
    );
    let stash = ItemCommand::Stash {
        from: ItemPlace::Ground,
        item: ARROWS.into(),
        count: 2,
    };
    assert_eq!(stash.member(), None, "the stores need no hands");
    assert_eq!(
        acts(&mut world, &data, stash),
        [moved(arrows, 2, ground(2), Holder::Stores)]
    );
    let destroy = ItemCommand::Destroy {
        from: ItemPlace::Ground,
        item: DAGGER.into(),
        count: 1,
    };
    assert_eq!(
        acts(&mut world, &data, destroy),
        [Act::ItemLost {
            item: dagger,
            count: 1,
            from: ground(1),
        }]
    );
    // Two arrows underfoot and four ahead: a taking of five has two holders, its own cell first.
    acts(&mut world, &data, drop(ARROWS, 2));
    assert_eq!(
        acts(&mut world, &data, pick_up(ARROWS, 5)),
        [
            moved(arrows, 2, ground(1), Holder::Kit(member)),
            moved(arrows, 3, ground(2), Holder::Kit(member)),
        ]
    );
}

#[test]
fn wearing_taking_off_and_using_are_deeds_and_what_is_used_up_is_lost() {
    let data = data();
    let mut world = world(&data);
    party_of(&mut world, &data, 2);
    let (brenna, durin) = (world.party.members[0].id, world.party.members[1].id);
    let id = |name| item_id(&data, name).unwrap();
    let (chain, leather, shield) = (id("chain_mail"), id("leather"), id("shield"));
    world.party.members[0].equipment.push((leather, 1));
    let equip = ItemCommand::Equip {
        member: brenna,
        item: "base:item:leather".into(),
    };
    let body = EquipSlot::Body;
    assert_eq!(
        acts(&mut world, &data, equip),
        [
            Act::Unequipped {
                member: brenna,
                slot: body,
                item: chain,
            },
            Act::Equipped {
                member: brenna,
                slot: body,
                item: leather,
            },
        ]
    );
    let unequip = ItemCommand::Unequip {
        member: brenna,
        slot: EquipSlot::OffHand,
    };
    assert_eq!(
        acts(&mut world, &data, unequip),
        [Act::Unequipped {
            member: brenna,
            slot: EquipSlot::OffHand,
            item: shield,
        }]
    );
    // The last of a worn thing leaves the kit: taken off, then moved.
    let stow = ItemCommand::Stow {
        member: brenna,
        item: "base:item:leather".into(),
        count: 1,
    };
    assert_eq!(
        acts(&mut world, &data, stow),
        [
            Act::Unequipped {
                member: brenna,
                slot: body,
                item: leather,
            },
            Act::ItemMoved {
                item: leather,
                count: 1,
                from: Holder::Kit(brenna),
                to: Holder::Stores,
            },
        ]
    );
    let potion = id("potion_of_healing");
    world.party.members[1].hp = 1;
    let quaff = ItemCommand::Use {
        member: brenna,
        item: "base:item:potion_of_healing".into(),
        receiver: Some(durin),
    };
    assert_eq!(
        acts(&mut world, &data, quaff),
        [
            Act::ItemUsed {
                member: brenna,
                item: potion,
                receiver: Some(durin),
            },
            Act::ItemLost {
                item: potion,
                count: 1,
                from: Holder::Kit(brenna),
            },
            Act::Healed {
                member: durin,
                amount: world.party.members[1].hp - 1,
                hp: world.party.members[1].hp,
            },
        ]
    );
    assert!(world.party.members[1].hp > 1);
}

#[test]
fn what_a_dev_grant_gives_is_gained_by_dev() {
    let data = data();
    let settings = Settings {
        devtools: true,
        ..Settings::default()
    };
    let mut world = common::new_world(&data, 7, settings);
    party_of(&mut world, &data, 1);
    let spyglass = item_id(&data, "spyglass").unwrap();
    let grant = |member| {
        Command::Dev(DevCommand::GiveItem {
            member,
            item: "base:item:spyglass".into(),
            count: 2,
        })
    };
    for (member, to) in [
        (Some(CharacterId(0)), Holder::Kit(CharacterId(0))),
        (None, Holder::Stores),
    ] {
        assert_eq!(
            enacted(&mut world, &data, grant(member))
                .expect("done")
                .deeds,
            [Deed {
                actor: Actor::Dev,
                act: Act::ItemGained {
                    item: spyglass,
                    count: 2,
                    to,
                },
            }]
        );
    }
}
