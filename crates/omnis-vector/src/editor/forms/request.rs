//! The request a form's Apply makes (`Change`): the loader's keys checked against the map
//! before the document's upsert would replace something silently, then the fields read into a
//! place, an edit or a note. Moved out of `editor/forms.rs` to keep that file well under a
//! thousand lines. Bevy-free.

use super::fields::{
    DISPOSITIONS, RESTS, facing_of, i8_of, optional, read_creatures, read_pairs, u8_of, u16_of,
};
use super::portal::portal_id;
use crate::editor::form::{self, Change, Form, FormKind};
use crate::editor::hook_text::{self, hooks_of};
use omnis_sim::omnis_core::Level;
use omnis_sim::omnis_data::edit::{Edit, Place, Target};
use omnis_sim::omnis_data::encounter::{FixedEncounter, RandomEncounters, RandomEntry, Stand};
use omnis_sim::omnis_data::hook::CellHook;
use omnis_sim::omnis_data::limits::MAX_HOOKS_PER_CELL;
use omnis_sim::omnis_data::lore::{CellLore, Lore};
use omnis_sim::omnis_data::placement::{GroundDef, Placement};
use omnis_sim::omnis_data::rest_event::{RestEventDef, RestKind};
use omnis_sim::omnis_data::service::Site;
use omnis_sim::omnis_data::{MapDef, Portal};

impl Form {
    /// The id of what the form edits, when it edits something named (from what Remove sends).
    fn original_id(&self) -> Option<&str> {
        match &self.remove {
            Some(Change::Place(Place::Remove(
                Target::Encounter { id }
                | Target::Object { id }
                | Target::Lore { id }
                | Target::Hook { id },
            ))) => Some(id),
            _ => None,
        }
    }

    /// The loader's keys, checked before the document's upsert would replace something
    /// silently: an id another encounter, object or lore has, a second encounter on a cell, a
    /// second portal, site or pile on a tile (a new one; editing keeps its own tile).
    fn keys(&self, def: &MapDef) -> Result<(), String> {
        let original = self.original_id();
        let other = |id: &str| original != Some(id);
        if self.remove.is_none() {
            let (level, x, y) = (self.at.level, self.at.x, self.at.y);
            let there = |l: Level, px: u16, py: u16| (l, px, py) == (level, x, y);
            let taken = match self.kind {
                FormKind::Portal => def
                    .portals
                    .iter()
                    .any(|p| there(p.level, p.x, p.y))
                    .then_some("a portal"),
                FormKind::Site => def
                    .sites
                    .iter()
                    .any(|s| there(s.level, s.x, s.y))
                    .then_some("a site"),
                FormKind::Ground => def
                    .ground
                    .iter()
                    .any(|g| there(g.level, g.x, g.y))
                    .then_some("a ground pile"),
                _ => None,
            };
            if let Some(what) = taken {
                return Err(format!("{what} is already at ({x}, {y})"));
            }
        }
        match self.kind {
            FormKind::Portal => {
                let id = portal_id(self.text_of("id"))?;
                let (level, x, y) = (self.at.level, self.at.x, self.at.y);
                let own =
                    |p: &Portal| self.remove.is_some() && (p.level, p.x, p.y) == (level, x, y);
                if def.portals.iter().any(|p| p.id == id && !own(p)) {
                    return Err(format!("a portal '{id}' is already on the map"));
                }
            }
            FormKind::Encounter => {
                let id = form::id(self.text_of("id"))?;
                if def.encounters.iter().any(|e| e.id == id && other(&e.id)) {
                    return Err(format!("an encounter {id} is already on the map"));
                }
                let (x, y) = (u16_of(self.number_of("x")), u16_of(self.number_of("y")));
                if def
                    .encounters
                    .iter()
                    .any(|e| other(&e.id) && e.level == self.at.level && e.x == x && e.y == y)
                {
                    return Err(format!("cell ({x}, {y}) already has an encounter"));
                }
            }
            FormKind::Object => {
                let id = form::id(self.text_of("id"))?;
                if def.objects.iter().any(|o| o.id == id && other(&o.id)) {
                    return Err(format!("an object {id} is already on the map"));
                }
            }
            FormKind::Lore => {
                let id = form::id(self.text_of("id"))?;
                if def.lore.iter().any(|l| l.id == id && other(&l.id)) {
                    return Err(format!("a lore {id} is already on the map"));
                }
            }
            FormKind::Hook => {
                let id = form::id(self.text_of("id"))?;
                if def
                    .hooks
                    .iter()
                    .any(|h| h.hook.id == id && other(&h.hook.id))
                {
                    return Err(format!("a hook {id} is already on the map"));
                }
                let (x, y) = (u16_of(self.number_of("x")), u16_of(self.number_of("y")));
                let there = |h: &&CellHook| {
                    other(&h.hook.id) && (h.level, h.x, h.y) == (self.at.level, x, y)
                };
                if def.hooks.iter().filter(there).count() >= MAX_HOOKS_PER_CELL {
                    return Err(format!(
                        "cell ({x}, {y}) already holds {MAX_HOOKS_PER_CELL} hooks"
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The request this form's Apply makes.
    ///
    /// # Errors
    /// A field that does not read, or a key the map has: said in one line, the form standing.
    pub fn request(&self, def: &MapDef) -> Result<Change, String> {
        self.keys(def)?;
        self.value()
    }

    /// The request this form's fields make, the map's keys unchecked: what a stamp holds
    /// (`props`), checked when it lands.
    ///
    /// # Errors
    /// A field that does not read, in one line.
    pub fn value(&self) -> Result<Change, String> {
        let at = self.at;
        match &self.kind {
            FormKind::Terrain(glyph) => {
                let terrain = self.terrain_fields()?;
                return Ok(Change::Edit(match glyph {
                    Some(glyph) => Edit::TerrainSet {
                        glyph: *glyph,
                        terrain,
                    },
                    None => Edit::TerrainAdd(terrain),
                }));
            }
            FormKind::LevelAdd => {
                return Ok(Change::Edit(Edit::LevelAdd {
                    level: i8_of(self.number_of("level")),
                    name: optional(self.text_of("name")).ok_or("a level needs its name key")?,
                    base: i16::try_from(self.number_of("base")).unwrap_or(0),
                }));
            }
            FormKind::Level(level) => {
                return Ok(Change::Edit(Edit::LevelSet {
                    level: *level,
                    name: Some(optional(self.text_of("name")).ok_or("a level needs its name key")?),
                    base: Some(i16::try_from(self.number_of("base")).unwrap_or(0)),
                }));
            }
            FormKind::Note(key) => {
                return Ok(Change::Note {
                    key: key.clone(),
                    text: optional(self.text_of("note")),
                });
            }
            _ => {}
        }
        Ok(Change::Place(match self.kind {
            FormKind::Portal => Place::Portal(Portal {
                level: at.level,
                x: at.x,
                y: at.y,
                id: portal_id(self.text_of("id"))?,
                link: optional(self.text_of("link")),
                facing: facing_of(self, "facing"),
                marker: Some(optional(self.choice_of("marker")).ok_or("a portal needs a marker")?),
            }),
            FormKind::Encounter => Place::Encounter(FixedEncounter {
                id: form::id(self.text_of("id"))?,
                level: at.level,
                x: u16_of(self.number_of("x")),
                y: u16_of(self.number_of("y")),
                stacks: read_pairs(self, 0)?,
                disposition: DISPOSITIONS
                    .get(self.chosen_of("disposition"))
                    .copied()
                    .unwrap_or_default(),
                once: self.flag_of("once"),
                stand: self.flag_of("stands apart").then(|| Stand {
                    pos: (
                        i8_of(self.number_of("stand x")),
                        i8_of(self.number_of("stand y")),
                    ),
                    facing: facing_of(self, "facing"),
                }),
            }),
            FormKind::Random => {
                let entries = self
                    .rows_of(0)
                    .iter()
                    .map(|row| {
                        let field = |i: usize| self.fields.get(row[i]);
                        Ok(RandomEntry {
                            weight: u16_of(field(0).map_or(1, form::Field::number)),
                            disposition: DISPOSITIONS
                                .get(field(1).map_or(0, form::Field::chosen))
                                .copied()
                                .unwrap_or_default(),
                            stacks: read_creatures(field(2).map_or("", form::Field::text))?,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Place::Random(Some(RandomEncounters {
                    chance_percent: u8_of(self.number_of("chance percent")),
                    entries,
                }))
            }
            FormKind::Site => Place::Site(Site {
                level: at.level,
                x: at.x,
                y: at.y,
                service: self.choice_of("service").to_owned(),
            }),
            FormKind::RestEvent => {
                // The choice's words are the map's terrain names, in the map's order.
                let terrain = optional(self.choice_of("terrain"))
                    .or_else(|| optional(self.text_of("terrain")))
                    .ok_or("the map has no terrains")?;
                Place::RestEvent(RestEventDef {
                    terrain,
                    rest: RESTS
                        .get(self.chosen_of("rest"))
                        .copied()
                        .unwrap_or(RestKind::Any),
                    chance: u16_of(self.number_of("chance per mille")),
                    text: optional(self.text_of("text")).ok_or("a rest event needs its text")?,
                })
            }
            FormKind::Object => {
                let dc = u8_of(self.number_of("lore DC"));
                Place::Object(Placement {
                    id: form::id(self.text_of("id"))?,
                    kind: self.choice_of("kind").to_owned(),
                    level: at.level,
                    x: u16_of(self.number_of("x")),
                    y: u16_of(self.number_of("y")),
                    pos: (
                        i8_of(self.number_of("pos x")),
                        i8_of(self.number_of("pos y")),
                    ),
                    facing: facing_of(self, "facing"),
                    state: optional(self.text_of("state")),
                    hidden: Some(u8_of(self.number_of("hidden"))).filter(|h| *h > 0),
                    name: optional(self.text_of("name")),
                    contents: read_pairs(self, 0)?,
                    lore: optional(self.text_of("lore")).map(|text| Lore {
                        text,
                        dc: (dc > 0).then_some(dc),
                        once: self.flag_of("lore once"),
                    }),
                    hooks: hooks_of(self.text_of("hooks"))?,
                    inside: optional(self.text_of("inside")),
                    tune: hook_text::tune_of(self.text_of("tune"))?,
                })
            }
            FormKind::Ground => Place::Ground(GroundDef {
                level: at.level,
                x: at.x,
                y: at.y,
                pos: (
                    i8_of(self.number_of("pos x")),
                    i8_of(self.number_of("pos y")),
                ),
                items: read_pairs(self, 0)?,
            }),
            FormKind::Lore => {
                let dc = u8_of(self.number_of("DC"));
                Place::Lore(CellLore {
                    id: form::id(self.text_of("id"))?,
                    level: at.level,
                    x: u16_of(self.number_of("x")),
                    y: u16_of(self.number_of("y")),
                    text: optional(self.choice_of("text")).ok_or("a lore needs its text")?,
                    dc: (dc > 0).then_some(dc),
                    once: self.flag_of("once"),
                })
            }
            FormKind::Hook => Place::Hook(self.hook_fields()?),
            FormKind::Terrain(_) | FormKind::LevelAdd | FormKind::Level(_) | FormKind::Note(_) => {
                unreachable!("answered above")
            }
        }))
    }
}
