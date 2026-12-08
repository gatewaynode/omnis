//! The forms' kinds (M5.6): the fields each placement, terrain, level or note needs, filled
//! from what is there when one is edited, and the request its Apply makes (`Change`: a place or
//! an edit is one undo step in the document, a note is written at once). A placement keyed by
//! its cell (a portal, a site, a pile) is placed where the form was opened; one keyed by an id
//! (an encounter, an object, a lore) may be moved. Bevy-free.

mod fields;
pub mod hook;
mod placing;
mod portal;
mod props;
mod request;
mod terrain;

use super::form::{self, At, Change, Form, FormKind, List, Value};
use super::hook_text::{self, HOOKS_MAX, hooks_text};
use fields::{
    COUNT_MAX, CREATURES_MAX, DC_MAX, HIDDEN_MAX, ID_MAX, ITEMS_MAX, LEVEL_SPAN, NOTE_LINES,
    PER_MILLE, RESTS, WEIGHT_MAX, among, coordinate, creatures_line, dispositions, facings,
    free_id, pair_list, pairs,
};
use hook::hook;
use omnis_sim::omnis_core::{Facing, Level};
use omnis_sim::omnis_data::edit::{Edit, Place, Target};
use omnis_sim::omnis_data::encounter::{Disposition, FixedEncounter, RandomEncounters};
use omnis_sim::omnis_data::levels::LevelDef;
use omnis_sim::omnis_data::limits::{MAX_HEIGHT, MAX_STACKS, MAX_STRING_BYTES};
use omnis_sim::omnis_data::lore::CellLore;
use omnis_sim::omnis_data::placement::{GroundDef, MAX_OFFSET, Placement};
use omnis_sim::omnis_data::rest_event::RestEventDef;
use omnis_sim::omnis_data::service::Site;
use omnis_sim::omnis_data::{Data, MapDef};
pub use placing::{Found, Placing, find, id_taken};
use portal::portal;
use terrain::terrain;

impl Form {
    /// A form to place a new `kind` at `at`, valid as it opens: `detail` is what the stamp holds
    /// (the map a portal leads to, an encounter's monster, a site's service, an object's kind, a
    /// pile's item, a lore's text key, the text a hook says), the first of the packs' when none.
    #[must_use]
    pub fn placing(kind: Placing, def: &MapDef, data: &Data, at: At, detail: Option<&str>) -> Form {
        match kind {
            Placing::Portal => portal(def, data, at, None, detail, true),
            Placing::Encounter => encounter(def, data, at, None, detail),
            Placing::Activity => site(data, at, None, detail),
            Placing::Object => object(def, data, at, None, detail),
            Placing::Ground => ground(data, at, None, detail),
            Placing::Lore => lore(def, data, at, None, detail),
            Placing::Hook => hook(def, data, at, None, detail),
        }
    }

    /// A form to edit what `key` names, filled from it; none when it is not there.
    #[must_use]
    pub fn existing(key: &Target, def: &MapDef, data: &Data, facing: Facing) -> Option<Form> {
        let at = |level: Level, x: u16, y: u16| At {
            level,
            x,
            y,
            facing,
        };
        let mut form = match find(def, key)? {
            Found::Portal(p) => portal(def, data, at(p.level, p.x, p.y), Some(p), None, false),
            Found::Encounter(e) => encounter(def, data, at(e.level, e.x, e.y), Some(e), None),
            Found::Site(s) => site(data, at(s.level, s.x, s.y), Some(s), None),
            Found::RestEvent(r) => rest_event(def, at(Level::GROUND, 0, 0), Some(r)),
            Found::Object(o) => object(def, data, at(o.level, o.x, o.y), Some(o), None),
            Found::Ground(g) => ground(data, at(g.level, g.x, g.y), Some(g), None),
            Found::Lore(l) => lore(def, data, at(l.level, l.x, l.y), Some(l), None),
            Found::Hook(h) => hook(def, data, at(h.level, h.x, h.y), Some(h), None),
        };
        form.remove = Some(Change::Place(Place::Remove(key.clone())));
        Some(form)
    }

    /// A form for a terrain of `def`: the one with `glyph`, or a new one.
    #[must_use]
    pub fn terrain(def: &MapDef, glyph: Option<char>, at: At) -> Form {
        let was = glyph.and_then(|g| def.terrains.iter().find(|t| t.glyph == g));
        terrain(was, at)
    }

    /// A form for a new level of `def`: the first free number above the ground offered.
    #[must_use]
    pub fn level_add(def: &MapDef, at: At) -> Form {
        let free = (1..=i8::try_from(LEVEL_SPAN).unwrap_or(i8::MAX))
            .find(|n| !def.levels.iter().any(|l| l.level == *n))
            .unwrap_or(1);
        Form::new(
            FormKind::LevelAdd,
            "New level".to_owned(),
            at,
            vec![
                form::number("level", i64::from(free), -LEVEL_SPAN, LEVEL_SPAN),
                form::text("name", "", ID_MAX),
                form::number("base", 0, -i64::from(MAX_HEIGHT), i64::from(MAX_HEIGHT)),
            ],
            Vec::new(),
        )
    }

    /// A form for level `level` of `def` (never the ground, which is the map itself); none when
    /// the map has no such level.
    #[must_use]
    pub fn level(def: &MapDef, level: i8, at: At) -> Option<Form> {
        let was: &LevelDef = def.levels.iter().find(|l| l.level == level)?;
        let mut form = Form::new(
            FormKind::Level(level),
            format!("Level {level}"),
            at,
            vec![
                form::text("name", &was.name, ID_MAX),
                form::number(
                    "base",
                    i64::from(was.base),
                    -i64::from(MAX_HEIGHT),
                    i64::from(MAX_HEIGHT),
                ),
            ],
            Vec::new(),
        );
        form.remove = Some(Change::Edit(Edit::LevelRemove { level }));
        Some(form)
    }

    /// A form for the author's note on `key`, headed `heading`, holding `text` when there is
    /// one.
    #[must_use]
    pub fn note(key: String, heading: String, text: Option<&str>, at: At) -> Form {
        let mut form = Form::new(
            FormKind::Note(key.clone()),
            heading,
            at,
            vec![form::lines(
                "note",
                text.unwrap_or(""),
                MAX_STRING_BYTES,
                NOTE_LINES,
            )],
            Vec::new(),
        );
        form.hint = Some("Written to the pack at once; not undone.");
        if text.is_some() {
            form.remove = Some(Change::Note { key, text: None });
        }
        form
    }

    /// The form of the map's random encounter table, filled from it when there is one.
    #[must_use]
    pub fn random(def: &MapDef, at: At) -> Form {
        random(def.random.as_ref(), at)
    }

    /// A form for a new rest event of the map.
    #[must_use]
    pub fn rest_event(def: &MapDef, at: At) -> Form {
        rest_event(def, at, None)
    }
}

/// An encounter's form. A new one starts valid (owner, 2026-10-24): an id nothing on the map
/// has, one stack of the first loaded monster, hostile; Apply at once gives a map the loader
/// takes.
fn encounter(
    def: &MapDef,
    data: &Data,
    at: At,
    was: Option<&FixedEncounter>,
    detail: Option<&str>,
) -> Form {
    let stand = was.and_then(|e| e.stand.as_ref());
    let offset = i64::from(MAX_OFFSET);
    let id = was.map_or_else(
        || {
            free_id("encounter", (at.x, at.y), |id| {
                id_taken(def, Placing::Encounter, id)
            })
        },
        |e| e.id.clone(),
    );
    let mut form = Form::new(
        FormKind::Encounter,
        was.map_or_else(
            || format!("Encounter at ({}, {})", at.x, at.y),
            |e| format!("Encounter {}", e.id),
        ),
        at,
        vec![
            form::text("id", &id, ID_MAX),
            coordinate("x", at.x, def.width),
            coordinate("y", at.y, def.height),
            dispositions(was.map_or(Disposition::default(), |e| e.disposition)),
            form::flag("once", was.is_some_and(|e| e.once)),
            form::flag("stands apart", stand.is_some()),
            form::number(
                "stand x",
                stand.map_or(0, |s| i64::from(s.pos.0)),
                -offset,
                offset,
            ),
            form::number(
                "stand y",
                stand.map_or(0, |s| i64::from(s.pos.1)),
                -offset,
                offset,
            ),
            facings(stand.map_or(at.facing, |s| s.facing)),
        ],
        vec![pair_list(
            "Stacks",
            "creature",
            COUNT_MAX,
            u8::try_from(MAX_STACKS).unwrap_or(u8::MAX),
        )],
    );
    match was {
        Some(e) => form.fill(0, pairs(&e.stacks)),
        None => {
            let first = detail
                .map(str::to_owned)
                .or_else(|| data.monsters.values().map(|m| m.id.clone()).min());
            if let Some(first) = first {
                form.fill(0, pairs(&[(first, 1_u8)]));
            }
        }
    }
    form
}

fn random(was: Option<&RandomEncounters>, at: At) -> Form {
    let mut form = Form::new(
        FormKind::Random,
        "Random encounters".to_owned(),
        at,
        vec![form::number(
            "chance percent",
            was.map_or(0, |r| i64::from(r.chance_percent)),
            0,
            100,
        )],
        vec![List {
            label: "Entries",
            template: vec![
                form::number("weight", 1, 1, WEIGHT_MAX),
                dispositions(Disposition::default()),
                form::text("creatures", "", CREATURES_MAX),
            ],
            max: form::MAX_ROWS,
        }],
    );
    if let Some(r) = was {
        let rows = r
            .entries
            .iter()
            .map(|e| {
                vec![
                    Value::Number {
                        value: i64::from(e.weight),
                        min: 1,
                        max: WEIGHT_MAX,
                    },
                    dispositions(e.disposition).value,
                    Value::Text {
                        text: creatures_line(&e.stacks),
                        max: CREATURES_MAX,
                        lines: 1,
                    },
                ]
            })
            .collect();
        form.fill(0, rows);
        form.remove = Some(Change::Place(Place::Random(None)));
    }
    form
}

/// The kinds of activity the editor places: a service's site today; the list the owner's
/// category grows by (fountains, fixed NPCs, mechanisms, anomalies) as the engine gains rules.
const ACTIVITIES: [&str; 1] = ["Service site"];

/// An activity's form: its kind, then what the kind needs (a service's id for a site).
fn site(data: &Data, at: At, was: Option<&Site>, detail: Option<&str>) -> Form {
    let services = data.services.values().map(|s| s.id.clone()).collect();
    let (options, chosen) = among(services, was.map(|s| s.service.as_str()).or(detail));
    Form::new(
        FormKind::Site,
        format!("Activity at ({}, {})", at.x, at.y),
        at,
        vec![
            form::choice(
                "kind",
                ACTIVITIES.iter().map(|k| (*k).to_owned()).collect(),
                0,
            ),
            form::choice("service", options, chosen),
        ],
        Vec::new(),
    )
}

fn rest_event(def: &MapDef, at: At, was: Option<&RestEventDef>) -> Form {
    let terrains: Vec<String> = def.terrains.iter().map(|t| t.name.clone()).collect();
    let terrain_at = was
        .and_then(|r| terrains.iter().position(|t| *t == r.terrain))
        .unwrap_or(0);
    let rest_at = was
        .and_then(|r| RESTS.iter().position(|k| *k == r.rest))
        .unwrap_or(2);
    Form::new(
        FormKind::RestEvent,
        was.map_or_else(
            || "Rest event".to_owned(),
            |r| format!("Rest event: {} on {:?}", r.terrain, r.rest),
        ),
        at,
        vec![
            form::choice("terrain", terrains, terrain_at),
            form::choice(
                "rest",
                RESTS.iter().map(|k| format!("{k:?}")).collect(),
                rest_at,
            ),
            form::number(
                "chance per mille",
                was.map_or(0, |r| i64::from(r.chance)),
                0,
                PER_MILLE,
            ),
            form::text("text", was.map_or("", |r| r.text.as_str()), ID_MAX),
        ],
        Vec::new(),
    )
}

/// An object's form; a new one takes a free id (objects and encounters share one id space, the
/// loader's rule) and the kind `detail` names.
fn object(
    def: &MapDef,
    data: &Data,
    at: At,
    was: Option<&Placement>,
    detail: Option<&str>,
) -> Form {
    let kinds = data.objects.values().map(|k| k.id.clone()).collect();
    let (options, chosen) = among(kinds, was.map(|o| o.kind.as_str()).or(detail));
    let lore = was.and_then(|o| o.lore.as_ref());
    let offset = i64::from(MAX_OFFSET);
    let id = was.map_or_else(
        || {
            free_id("object", (at.x, at.y), |id| {
                id_taken(def, Placing::Object, id)
            })
        },
        |o| o.id.clone(),
    );
    let mut form = Form::new(
        FormKind::Object,
        was.map_or_else(
            || format!("Object at ({}, {})", at.x, at.y),
            |o| format!("Object {}", o.id),
        ),
        at,
        vec![
            form::text("id", &id, ID_MAX),
            form::choice("kind", options, chosen),
            coordinate("x", at.x, def.width),
            coordinate("y", at.y, def.height),
            form::number(
                "pos x",
                was.map_or(0, |o| i64::from(o.pos.0)),
                -offset,
                offset,
            ),
            form::number(
                "pos y",
                was.map_or(0, |o| i64::from(o.pos.1)),
                -offset,
                offset,
            ),
            facings(was.map_or(at.facing, |o| o.facing)),
            form::text(
                "state",
                was.and_then(|o| o.state.as_deref()).unwrap_or(""),
                ID_MAX,
            ),
            form::number(
                "hidden",
                was.and_then(|o| o.hidden).map_or(0, i64::from),
                0,
                HIDDEN_MAX,
            ),
            form::text(
                "name",
                was.and_then(|o| o.name.as_deref()).unwrap_or(""),
                ID_MAX,
            ),
            form::text("lore", lore.map_or("", |l| l.text.as_str()), ID_MAX),
            form::number(
                "lore DC",
                lore.and_then(|l| l.dc).map_or(0, i64::from),
                0,
                DC_MAX,
            ),
            form::flag("lore once", lore.is_some_and(|l| l.once)),
            form::text(
                "hooks",
                &was.map_or_else(String::new, |o| hooks_text(&o.hooks)),
                HOOKS_MAX,
            ),
            form::text(
                "inside",
                was.and_then(|o| o.inside.as_deref()).unwrap_or(""),
                ID_MAX,
            ),
            form::text(
                "tune",
                &was.and_then(|o| o.tune)
                    .map_or_else(String::new, hook_text::tune_text),
                ID_MAX,
            ),
        ],
        vec![pair_list("Contents", "item", ITEMS_MAX, form::MAX_ROWS)],
    );
    if let Some(o) = was {
        form.fill(0, pairs(&o.contents));
    }
    form
}

/// A pile's form; a new one holds one of the item `detail` names (the packs' first when none).
fn ground(data: &Data, at: At, was: Option<&GroundDef>, detail: Option<&str>) -> Form {
    let offset = i64::from(MAX_OFFSET);
    let mut form = Form::new(
        FormKind::Ground,
        format!("Ground pile at ({}, {})", at.x, at.y),
        at,
        vec![
            form::number(
                "pos x",
                was.map_or(0, |g| i64::from(g.pos.0)),
                -offset,
                offset,
            ),
            form::number(
                "pos y",
                was.map_or(0, |g| i64::from(g.pos.1)),
                -offset,
                offset,
            ),
        ],
        vec![pair_list("Items", "item", ITEMS_MAX, form::MAX_ROWS)],
    );
    match was {
        Some(g) => form.fill(0, pairs(&g.items)),
        None => {
            let first = detail
                .map(str::to_owned)
                .or_else(|| data.items.values().map(|i| i.id.clone()).min());
            if let Some(first) = first {
                form.fill(0, pairs(&[(first, 1_u16)]));
            }
        }
    }
    form
}

/// A lore's form; a new one takes a free id and the text key `detail` names, chosen among the
/// packs' defined keys.
fn lore(def: &MapDef, data: &Data, at: At, was: Option<&CellLore>, detail: Option<&str>) -> Form {
    let id = was.map_or_else(
        || free_id("lore", (at.x, at.y), |id| id_taken(def, Placing::Lore, id)),
        |l| l.id.clone(),
    );
    let keys: Vec<String> = data.registry.text.names().map(str::to_owned).collect();
    let (keys, key) = among(keys, was.map(|l| l.text.as_str()).or(detail));
    Form::new(
        FormKind::Lore,
        was.map_or_else(
            || format!("Lore at ({}, {})", at.x, at.y),
            |l| format!("Lore {}", l.id),
        ),
        at,
        vec![
            form::text("id", &id, ID_MAX),
            coordinate("x", at.x, def.width),
            coordinate("y", at.y, def.height),
            form::choice("text", keys, key),
            form::number("DC", was.and_then(|l| l.dc).map_or(0, i64::from), 0, DC_MAX),
            form::flag("once", was.is_some_and(|l| l.once)),
        ],
        Vec::new(),
    )
}
