//! How many times proficiency counts (step 8, D3): once for a proficiency, twice with the SRD's
//! Expertise, in a skill's bonus, a passive score and a roll alike; and a sheet without
//! expertise reads and writes as it did.

use omnis_core::{CharacterId, Pcg32, StreamName};
use omnis_data::ron_io::{parse, to_string};
use omnis_data::{Ability, Alignment, Data, Proficiency, Skill, load_packs};
use omnis_rules::{
    Character, Draft, RollMode, check, check_bonus, create, modifier, passive, proficiency_bonus,
    skill_bonus, times,
};
use std::path::PathBuf;

fn data() -> Data {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/base");
    load_packs(&[&base]).unwrap_or_else(|r| panic!("{r}"))
}

fn stream() -> StreamName {
    StreamName::new("party")
}

/// A lightfoot rogue: Dexterity 17 (+3), Wisdom 13 (+1), proficient in four skills.
fn rogue(data: &Data) -> Character {
    let draft = Draft {
        name: "Pip".to_owned(),
        race: "base:race:halfling".to_owned(),
        class: "base:class:rogue".to_owned(),
        background: "base:background:acolyte".to_owned(),
        alignment: Alignment::NeutralGood,
        scores: [8, 15, 12, 10, 13, 14],
        skills: vec![
            Skill::Stealth,
            Skill::Acrobatics,
            Skill::SleightOfHand,
            Skill::Perception,
        ],
    };
    let mut rng = Pcg32::for_stream(1, &stream());
    create(&draft, data, CharacterId(0), 0, &mut rng).unwrap()
}

fn rolled(c: &Character, data: &Data, skill: Skill) -> i64 {
    let mut rng = Pcg32::for_stream(3, &stream());
    let roll = check(
        c,
        data,
        Some(&Proficiency::Skill(skill)),
        skill.ability(),
        RollMode::Normal,
        &mut rng,
        &stream(),
    )
    .unwrap();
    assert_eq!(
        roll.total,
        i64::from(roll.face) + roll.modifier + roll.proficiency,
        "the total is the parts"
    );
    roll.proficiency
}

#[test]
fn expertise_doubles_proficiency_wherever_the_skill_is_reckoned() {
    let data = data();
    let mut pip = rogue(&data);
    let pb = proficiency_bonus(pip.level, &data).unwrap();
    let dex = modifier(pip.scores[Ability::Dexterity.index()]);
    let stealth = Proficiency::Skill(Skill::Stealth);

    assert_eq!(times(&pip, &data, &stealth), 1);
    assert_eq!(skill_bonus(&pip, &data, Skill::Stealth).unwrap(), dex + pb);
    assert_eq!(rolled(&pip, &data, Skill::Stealth), pb);

    pip.expertise.insert(stealth.clone());
    assert_eq!(times(&pip, &data, &stealth), 2);
    assert_eq!(
        skill_bonus(&pip, &data, Skill::Stealth).unwrap(),
        dex + 2 * pb
    );
    assert_eq!(
        passive(&pip, &data, Skill::Stealth).unwrap(),
        10 + dex + 2 * pb
    );
    assert_eq!(rolled(&pip, &data, Skill::Stealth), 2 * pb);
    assert_eq!(
        check_bonus(&pip, &data, Ability::Dexterity, Some(&stealth)).unwrap(),
        dex + 2 * pb,
        "the one reckoning the others stand on"
    );

    // Another skill of the same member is as it was.
    assert_eq!(
        skill_bonus(&pip, &data, Skill::Acrobatics).unwrap(),
        dex + pb
    );
    assert_eq!(rolled(&pip, &data, Skill::Acrobatics), pb);
}

/// Expertise doubles a proficiency; it is not one. Named for a skill the member lacks (a pack
/// changed, a hand edited a save) it adds nothing.
#[test]
fn expertise_in_what_the_member_is_not_proficient_in_adds_nothing() {
    let data = data();
    let mut pip = rogue(&data);
    let int = modifier(pip.scores[Ability::Intelligence.index()]);
    let arcana = Proficiency::Skill(Skill::Arcana);
    pip.expertise.insert(arcana.clone());
    assert_eq!(times(&pip, &data, &arcana), 0);
    assert_eq!(skill_bonus(&pip, &data, Skill::Arcana).unwrap(), int);
    assert_eq!(rolled(&pip, &data, Skill::Arcana), 0);
    assert_eq!(
        check_bonus(&pip, &data, Ability::Intelligence, None).unwrap(),
        int,
        "a bare ability check has no proficiency"
    );
}

#[test]
fn a_sheet_without_expertise_is_written_as_before_and_one_with_it_reads_back() {
    let data = data();
    let mut pip = rogue(&data);
    let plain = to_string(&pip).unwrap();
    assert!(!plain.contains("expertise"), "{plain}");
    assert_eq!(parse::<Character>(&plain).unwrap(), pip);

    pip.expertise.insert(Proficiency::Skill(Skill::Stealth));
    pip.expertise
        .insert(Proficiency::Tool("base:item:thieves_tools".to_owned()));
    let text = to_string(&pip).unwrap();
    assert!(text.contains("expertise"), "{text}");
    assert_eq!(parse::<Character>(&text).unwrap(), pip);
}
