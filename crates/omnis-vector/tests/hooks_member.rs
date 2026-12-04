//! What a member bears, in play (universal hooks, step 7.5): a hook a member bears speaks in
//! the log after the member's name, its refusal is said the same way, and the dim button on
//! the inventory, the cast list and the fight's menu gives the hook's own words. On the
//! engine's hooks fixture, in the shrine's row.

use crate::common;
use common::ctx;

use bevy::prelude::*;
use common::app::hooked;
use omnis_sim::omnis_core::{CharacterId, Direction, Facing};
use omnis_sim::omnis_data::EquipSlot;
use omnis_sim::{CombatCommand, Command, EncounterChoice, Event, ItemCommand, Rejection};
use omnis_vector::combat_menu::CombatMenu;
use omnis_vector::labels;
use omnis_vector::rolllog::Names;
use omnis_vector::screen::inventory::ItemAct;
use omnis_vector::screen::{self, ControlId, Forms, Screen, ScreenId};
use omnis_vector::shell::session::Session;
use omnis_vector::shell::text;

const SHRINE: &str = "hooked:map:shrine";
const BLADE: &str = "hooked:item:grasping_blade";
const GAG: &str = "hooked:item:gag";

fn session(app: &App) -> &Session {
    app.world().resource::<Session>()
}

fn order(app: &mut App, command: Command) -> Result<Option<String>, String> {
    let out = app.world_mut().resource_mut::<Session>().ordered(command);
    app.update();
    out
}

/// The member called `name`.
fn member(app: &App, name: &str) -> CharacterId {
    let party = &session(app).views.party;
    let found = party.members.iter().find(|m| m.name == name);
    found.unwrap_or_else(|| panic!("{name}")).member
}

/// Take `item` out of the shrine's chest and put it on.
fn don(app: &mut App, who: CharacterId, item: &str) -> Result<Option<String>, String> {
    let take = ItemCommand::TakeOut {
        member: who,
        object: "chest".into(),
        item: item.into(),
        count: 1,
    };
    order(app, Command::Item(take)).expect("the chest stands open");
    let equip = ItemCommand::Equip {
        member: who,
        item: item.into(),
    };
    order(app, Command::Item(equip))
}

fn shown(app: &App, id: ScreenId, owner: CharacterId) -> Screen {
    let s = session(app);
    let mut forms = Forms::default();
    forms.owner = Some(owner);
    screen::content(id, &ctx(&s.data, &s.world, &s.views), &forms)
}

#[test]
fn a_member_s_hook_speaks_after_their_name_and_a_thing_s_as_it_is() {
    let data = common::hooked_data();
    let mut names = Names::default();
    let mut app = hooked(SHRINE, (6, 0, Facing::West));
    names.observe(&session(&app).views.party);
    let brenna = member(&app, "Brenna");
    let said = |member| Event::HookMessage {
        hook: "hum".into(),
        key: "hooked:text:hum".into(),
        member,
    };
    assert_eq!(
        text::describe(&said(Some(brenna)), &names, &data).as_deref(),
        Some("Brenna: The blade hums in the hand.")
    );
    assert_eq!(
        text::describe(&said(None), &names, &data).as_deref(),
        Some("The blade hums in the hand.")
    );
    // Through the session: taking the blade up is said once, with the name.
    assert_eq!(
        don(&mut app, brenna, BLADE),
        Ok(Some("Brenna: The blade hums in the hand.".to_owned()))
    );
    let s = session(&app);
    let hums = |l: &&String| l.as_str() == "Brenna: The blade hums in the hand.";
    assert_eq!(s.lines.iter().filter(hums).count(), 1, "{:?}", s.lines);
}

#[test]
fn a_curse_s_refusal_names_its_bearer_in_the_log_and_dims_the_buttons_in_its_words() {
    let mut app = hooked(SHRINE, (6, 0, Facing::West));
    let brenna = member(&app, "Brenna");
    don(&mut app, brenna, BLADE).expect("taken up");
    let off = ItemCommand::Unequip {
        member: brenna,
        slot: EquipSlot::MainHand,
    };
    assert_eq!(
        order(&mut app, Command::Item(off)),
        Err("Brenna: The blade will not leave the hand.".to_owned())
    );
    let s = session(&app);
    let notice = s.notice.as_ref().expect("a refusal is a notice");
    assert_eq!(notice.lines, ["Brenna: The blade will not leave the hand."]);
    // Her inventory: the blade's taking off and stowing are dim with the curse's words; the
    // screen is hers, so the name is not repeated.
    let kit = shown(&app, ScreenId::Inventory, brenna);
    let blade = labels::item(&s.data, BLADE);
    let button = |act: ItemAct| {
        let row = kit.panels[0].rows.iter();
        let row = row
            .clone()
            .find(|r| r.spans.first().is_some_and(|s| s.text == blade));
        let controls = &row.unwrap_or_else(|| panic!("{kit:?}")).controls;
        let found = controls.iter();
        let found = found
            .clone()
            .find(|c| matches!(c.id, ControlId::Item { act: a, .. } if a == act));
        found.unwrap_or_else(|| panic!("{act:?}")).why_not.clone()
    };
    let grasp = Some("The blade will not leave the hand.".to_owned());
    assert_eq!(button(ItemAct::Unequip), grasp);
    assert_eq!(button(ItemAct::Stow), grasp);
    // A refusal that carries no member is said as it was.
    let bare = Rejection::Hook {
        object: None,
        hook: "grasp".into(),
        key: "hooked:text:grasp".into(),
        member: None,
    };
    assert_eq!(
        text::refusal(&s.data, &s.names, &bare),
        "The blade will not leave the hand."
    );
}

#[test]
fn a_gag_greys_its_wearer_s_spells_on_the_road_and_in_a_fight() {
    let mut app = hooked(SHRINE, (6, 0, Facing::West));
    let (ilvara, durin) = (member(&app, "Ilvara"), member(&app, "Durin"));
    let casts = |app: &App, who: CharacterId| -> Vec<Option<String>> {
        let rows = shown(app, ScreenId::Cast, who).panels[0].rows.clone();
        let cast = rows.iter().filter_map(|r| r.controls.first());
        let cast = cast.filter(|c| c.label == "Cast");
        cast.map(|c| c.why_not.clone()).collect()
    };
    let before = casts(&app, ilvara);
    assert!(before.iter().any(Option::is_none), "{before:?}");
    don(&mut app, ilvara, GAG).expect("worn");
    let gagged = Some("No word passes the gag.".to_owned());
    let after = casts(&app, ilvara);
    assert_eq!(after, vec![gagged.clone(); before.len()]);
    assert!(
        casts(&app, durin).iter().any(Option::is_none),
        "the cleric is free"
    );
    // Sent anyway, the cast is refused with her name.
    let light = Command::Cast {
        caster: ilvara,
        spell: "base:spell:light".into(),
        target: omnis_sim::Target::Member(ilvara),
    };
    assert_eq!(
        order(&mut app, light),
        Err("Ilvara: No word passes the gag.".to_owned())
    );
    // Into the den: on her turn the fight's menu has Cast dim.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        for member in &mut session.world.party.members {
            (member.hp, member.hp_max) = (500, 500);
        }
        let map = common::map(&session.data, SHRINE);
        session.pose = common::place(&mut session.world, map, 1, 0, Facing::West);
        session.refresh();
    }
    order(&mut app, Command::Step(Direction::Forward)).expect("into the den");
    order(&mut app, Command::Encounter(EncounterChoice::Attack)).expect("a fight");
    for _ in 0..40 {
        if common::fight::acting(session(&app)).as_deref() == Some("Ilvara") {
            break;
        }
        order(&mut app, Command::Combat(CombatCommand::Dodge)).expect("dodged");
    }
    let s = session(&app);
    assert_eq!(common::fight::acting(s).as_deref(), Some("Ilvara"));
    let entries = CombatMenu::default().entries(&s.world, &s.data);
    let cast = entries.iter().find(|e| e.label.starts_with("Cast"));
    let cast = cast.expect("Cast is listed");
    assert!(cast.blocked.is_some(), "no spell of hers can be cast");
    // Opened all the same, the list gives the gag's words on each spell a fight would allow.
    let mut menu = CombatMenu::default();
    menu.choose(&cast.act);
    let spells = menu.entries(&s.world, &s.data);
    let bolt = spells.iter().find(|e| e.label.starts_with("Fire Bolt"));
    assert_eq!(bolt.expect("her cantrip").blocked, gagged);
    let said = spells.iter().filter(|e| e.blocked == gagged).count();
    assert!(said >= 2, "{spells:?}");
    // And each of the bolt's targets says the same.
    menu.choose(&bolt.expect("her cantrip").act);
    let targets = menu.entries(&s.world, &s.data);
    let foes: Vec<_> = targets.iter().filter(|e| e.blocked.is_some()).collect();
    assert!(!foes.is_empty(), "{targets:?}");
    assert!(foes.iter().all(|e| e.blocked == gagged), "{targets:?}");
}
