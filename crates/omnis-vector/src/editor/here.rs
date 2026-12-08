//! What stands on a cell, as the inspector lists it: the placements with the keys that name
//! them, and the author's notes on the cell, the level and the map. Moved out of
//! `editor/mod.rs` to keep that file under a thousand lines. Bevy-free.

use super::{Editor, NoteOf, stamp};
use omnis_sim::omnis_core::Level;
use omnis_sim::omnis_data::edit::{Place, Target as PlaceKey};

/// A placement at the cursor, as the inspector lists it: its words and the key that names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    /// What it is, in a line.
    pub label: String,
    /// The key `Place::Remove` and the forms find it by.
    pub key: PlaceKey,
}

impl Editor {
    /// The placements on the cursor's cell of the shown level, in the file's order: portals,
    /// encounters, sites, objects, piles, lore, hooks.
    #[must_use]
    pub fn here(&self) -> Vec<Here> {
        self.here_at(self.cursor)
    }

    /// The placements on `cell` of the shown level, as the inspector would list them.
    #[must_use]
    pub fn here_at(&self, cell: (u16, u16)) -> Vec<Here> {
        let Some(def) = self.def() else {
            return Vec::new();
        };
        let (level, (x, y)) = (self.level, cell);
        let is_here = |l: Level, px: u16, py: u16| l == level && px == x && py == y;
        let mut out = Vec::new();
        for p in def.portals.iter().filter(|p| is_here(p.level, p.x, p.y)) {
            out.push(Here {
                label: match &p.link {
                    Some(link) => format!("Portal '{}' to '{link}'", p.id),
                    None => format!("Portal '{}'", p.id),
                },
                key: PlaceKey::Portal { level, x, y },
            });
        }
        for e in def.encounters.iter().filter(|e| is_here(e.level, e.x, e.y)) {
            out.push(Here {
                label: format!("Encounter {}", e.id),
                key: PlaceKey::Encounter { id: e.id.clone() },
            });
        }
        for s in def.sites.iter().filter(|s| is_here(s.level, s.x, s.y)) {
            out.push(Here {
                label: format!("Service {}", s.service),
                key: PlaceKey::Site { level, x, y },
            });
        }
        for o in def.objects.iter().filter(|o| is_here(o.level, o.x, o.y)) {
            out.push(Here {
                label: format!("Object {} ({})", o.id, o.kind),
                key: PlaceKey::Object { id: o.id.clone() },
            });
        }
        for g in def.ground.iter().filter(|g| is_here(g.level, g.x, g.y)) {
            out.push(Here {
                label: format!(
                    "Ground pile ({})",
                    stamp::line(&stamp::details(&[Place::Ground(g.clone())]))
                ),
                key: PlaceKey::Ground { level, x, y },
            });
        }
        for l in def.lore.iter().filter(|l| is_here(l.level, l.x, l.y)) {
            out.push(Here {
                label: format!("Lore {}", l.id),
                key: PlaceKey::Lore { id: l.id.clone() },
            });
        }
        for h in def.hooks.iter().filter(|h| is_here(h.level, h.x, h.y)) {
            let id = h.hook.id.clone();
            out.push(Here {
                label: format!("Hook {id}"),
                key: PlaceKey::Hook { id },
            });
        }
        out
    }

    /// The key of the author's note on `of`; none with no map open.
    #[must_use]
    pub fn note_key(&self, of: NoteOf) -> Option<String> {
        let id = self.map_id()?;
        let (x, y) = self.cursor;
        let level = self.level.0;
        Some(match of {
            NoteOf::Cell => format!("{id}/{level}/{x},{y}"),
            NoteOf::Level => format!("{id}/level/{level}"),
            NoteOf::Map => id,
        })
    }

    /// The author's note on `of`, if one is written.
    #[must_use]
    pub fn note(&self, of: NoteOf) -> Option<&str> {
        let key = self.note_key(of)?;
        self.session.notes().get(&key)
    }
}
