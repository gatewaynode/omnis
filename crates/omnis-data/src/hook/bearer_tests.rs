//! A bearer's hooks (character hooks, step 7.1): what an item, a condition or a feature may
//! declare, and what a thing or a cell may not borrow from them.

use super::*;
use crate::ron_io::{parse, to_compact};

fn hook(text: &str) -> Hook {
    parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn borne(text: &str) -> Vec<String> {
    hook(text).problems(Owner::Bearer)
}

const NONE: Vec<String> = Vec::new();

#[test]
fn a_bearer_s_hook_reads_as_written_and_writes_back_the_same() {
    let ward = hook(
        r#"(id: "ward", on: Healed, phase: After, then: [
            Message("t:text:ward"),
            Condition(id: "t:condition:warded", set: false, whom: Bearer),
            Heal(dice: (count: 1, sides: 4, modifier: 1), whom: Bearer),
        ], once: true)"#,
    );
    assert_eq!(ward.on, HookOn::Healed);
    assert_eq!(
        ward.then[1],
        HookEffect::Condition {
            id: "t:condition:warded".to_owned(),
            set: false,
            whom: Whom::Bearer,
        }
    );
    assert_eq!(
        ward.then[2],
        HookEffect::Heal {
            dice: Dice {
                count: 1,
                sides: 4,
                modifier: 1
            },
            whom: Whom::Bearer,
        }
    );
    assert_eq!(ward.then[2].whom(), Some(Whom::Bearer));
    assert_eq!(ward.then[0].whom(), None);
    assert_eq!(ward.then[1].as_object(), None);
    assert_eq!(ward.then[2].as_object(), None);
    assert_eq!(ward.problems(Owner::Bearer), NONE);
    let written = to_compact(&ward).expect("writes");
    assert_eq!(parse::<Hook>(&written).expect("reads back"), ward);

    let ends = hook(r#"(id: "e", on: Condition(set: false), phase: After, then: [Message("k")])"#);
    assert_eq!(ends.on, HookOn::Condition { set: false });
    assert_eq!(ends.problems(Owner::Bearer), NONE);
}

#[test]
fn every_member_kind_is_a_bearer_s_and_none_is_a_thing_s_or_a_cell_s() {
    let states = BTreeMap::new();
    for on in [
        "Equip",
        "Unequip",
        "Cast",
        "Healed",
        "Hurt",
        "Condition(set: true)",
        "Down",
        "Up",
    ] {
        let text = format!(r#"(id: "h", on: {on}, phase: After, then: [Message("k")])"#);
        let h = hook(&text);
        assert!(h.on.of_member(), "{on}");
        assert_eq!(h.problems(Owner::Bearer), NONE, "{on}");
        let refused = [
            "hook 'h' answers what a member does or meets, which only an item, a condition or a feature may",
        ];
        assert_eq!(h.problems(Owner::Cell), refused, "{on}");
        assert_eq!(h.problems(Owner::Kind(&states)), refused, "{on}");
        assert_eq!(h.problems(Owner::Placement(&states)), refused, "{on}");
    }
    for on in ["Use(Open)", "Enter", "Door"] {
        let text = format!(r#"(id: "h", on: {on}, phase: After, then: [Message("k")])"#);
        assert!(!hook(&text).on.of_member(), "{on}");
        assert_eq!(
            borne(&text),
            ["hook 'h' is a bearer's and answers only what its member does or meets"],
            "{on}"
        );
    }
}

#[test]
fn a_bearer_s_before_hook_refuses_and_only_what_is_asked() {
    for on in ["Equip", "Unequip", "Cast"] {
        let text = format!(r#"(id: "no", on: {on}, phase: Before, then: [Refuse("k")])"#);
        assert_eq!(borne(&text), NONE, "{on}");
    }
    for on in ["Healed", "Hurt", "Condition(set: true)", "Down", "Up"] {
        let text = format!(r#"(id: "no", on: {on}, phase: Before, then: [Refuse("k")])"#);
        assert_eq!(
            borne(&text),
            [
                "hook 'no' is before what has already happened: only Equip, Unequip and Cast are asked"
            ],
            "{on}"
        );
    }
    assert_eq!(
        borne(r#"(id: "no", on: Cast, phase: Before, then: [Message("k")])"#),
        ["hook 'no' is before: it does one thing, Refuse"]
    );
    assert_eq!(
        borne(r#"(id: "no", on: Cast, phase: Before, then: [Rewrite(Enter(x: 1, y: 1))])"#),
        [
            "hook 'no' is before: it does one thing, Refuse",
            "hook 'no' rewrites an entering it does not answer"
        ]
    );
    assert_eq!(
        borne(r#"(id: "with", on: Equip, phase: During, then: [Message("k")])"#),
        ["hook 'with' is a bearer's and answers before or after, not during"]
    );
}

#[test]
fn a_bearer_has_no_thing_no_state_and_no_map() {
    assert_eq!(
        borne(
            r#"(id: "h", on: Hurt, phase: After, when_state: Some("open"), then: [
                SetState("open"), Remove, GiveItem(id: "t:item:x", count: 1),
                Raise(SetState(thing: "gate", state: "open")),
            ])"#
        ),
        [
            "hook 'h' is a bearer's and has no state to be in",
            "hook 'h' is a bearer's and has no thing to set a state",
            "hook 'h' is a bearer's and has no thing to remove",
            "hook 'h' is a bearer's and has no thing to give an item from",
            "hook 'h' is a bearer's and cannot name another thing: it knows no map",
        ]
    );
    // What a cell's hook may do, a bearer's may.
    assert_eq!(
        borne(
            r#"(id: "h", on: Down, phase: After, requires: [Flag(name: "t:flag:f", min: 1)], then: [
                SetFlag(name: "t:flag:f", value: 2), GiveGold(5), Message("k"),
                Harm(dice: (count: 1, sides: 4, modifier: 0), kind: Fire, whom: Bearer, on_save: Nothing),
                Harm(dice: (count: 1, sides: 4, modifier: 0), kind: Fire, whom: Everyone, on_save: Nothing),
                Heal(dice: (count: 1, sides: 4, modifier: 0), whom: Front),
            ], once: true)"#
        ),
        NONE
    );
}

#[test]
fn healing_and_conditions_are_every_owner_s_but_only_a_bearer_s_hook_aims_at_its_bearer() {
    let states = BTreeMap::new();
    let fountain = hook(
        r#"(id: "f", on: Use(Drink), phase: During, then: [
            Heal(dice: (count: 2, sides: 4, modifier: 2), whom: Everyone),
            Condition(id: "t:condition:warded", set: true, whom: Front),
        ])"#,
    );
    assert_eq!(fountain.problems(Owner::Kind(&states)), NONE);
    assert_eq!(fountain.problems(Owner::Placement(&states)), NONE);
    let plate = hook(
        r#"(id: "p", on: Enter, phase: After, then: [
            Heal(dice: (count: 0, sides: 4, modifier: 0), whom: Bearer),
            Condition(id: "t:condition:warded", set: true, whom: Bearer),
            Harm(dice: (count: 1, sides: 4, modifier: 0), kind: Fire, whom: Bearer, on_save: Nothing),
        ])"#,
    );
    let expected = [
        "hook 'p' heals with no dice",
        "hook 'p' aims at its bearer, and only an item's, a condition's or a feature's has one",
        "hook 'p' aims at its bearer, and only an item's, a condition's or a feature's has one",
        "hook 'p' harms, which only a trap's own hook may: make it a trap object",
        "hook 'p' aims at its bearer, and only an item's, a condition's or a feature's has one",
    ];
    assert_eq!(plate.problems(Owner::Cell), expected);
    assert_eq!(plate.problems(Owner::Placement(&states)), expected);
    assert_eq!(
        plate.problems(Owner::Bearer),
        [
            "hook 'p' is a bearer's and answers only what its member does or meets",
            "hook 'p' heals with no dice"
        ]
    );
}

#[test]
fn what_carries_no_hooks_is_written_as_it_was_and_what_carries_them_reads_back() {
    use crate::character::Feature;
    use crate::condition::Condition;
    let plain = r#"(schema:1,id:"t:condition:c",name:"n",description:"d")"#;
    let condition: Condition = parse(plain).expect("reads");
    assert!(condition.hooks.is_empty());
    assert!(!to_compact(&condition).expect("writes").contains("hooks"));
    let feature: Feature = parse(r#"(name: "n")"#).expect("reads");
    assert!(!to_compact(&feature).expect("writes").contains("hooks"));
    let marked: Feature =
        parse(r#"(name: "n", hooks: [(id: "m", on: Hurt, phase: After, then: [Message("k")])])"#)
            .expect("reads");
    assert_eq!(marked.hooks[0].on, HookOn::Hurt);
    let written = to_compact(&marked).expect("writes");
    assert_eq!(parse::<Feature>(&written).expect("reads back"), marked);
}
