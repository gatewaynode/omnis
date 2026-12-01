//! The terrain's form (M5.6, 6c): the fields of one terrain of the map's list, and the terrain
//! they describe.

use super::fields::{CLIMB_MAX, ID_MAX, JOINS, STEP_MINUTES_MAX, optional, u8_of, u16_of};
use crate::editor::form::{self, At, Change, Form, FormKind};
use omnis_sim::omnis_data::edit::Edit;
use omnis_sim::omnis_data::limits::MAX_VISIBILITY_DEPTH;
use omnis_sim::omnis_data::map::Terrain;
use omnis_sim::omnis_data::{ColourRole, Face};

impl Form {
    /// The terrain the form's fields describe.
    pub(super) fn terrain_fields(&self) -> Result<Terrain, String> {
        let mut glyphs = self.text_of("glyph").trim().chars();
        let glyph = match (glyphs.next(), glyphs.next()) {
            (Some(g), None) => g,
            _ => return Err("a glyph is one character".to_owned()),
        };
        let colour = |c: &str| u8_of(self.number_of(c));
        Ok(Terrain {
            glyph,
            name: optional(self.text_of("name")).ok_or("a terrain needs a name")?,
            floor: optional(self.text_of("floor")).ok_or("a terrain needs its floor surface")?,
            ceiling: optional(self.text_of("ceiling")),
            block: optional(self.text_of("block")),
            passable: self.flag_of("passable"),
            opaque: self.flag_of("opaque"),
            color: (colour("red"), colour("green"), colour("blue")),
            visibility_depth: u8_of(self.number_of("visibility depth")),
            step_minutes: u32::try_from(self.number_of("step minutes")).unwrap_or(1),
            climb: u16_of(self.number_of("climb")),
            join: JOINS.get(self.chosen_of("join")).copied().flatten(),
            role: (self.chosen_of("role").checked_sub(1))
                .and_then(|i| ColourRole::ALL.get(i).copied()),
            face: Face::ALL
                .get(self.chosen_of("face"))
                .copied()
                .unwrap_or_default(),
        })
    }
}

/// A terrain's form, filled from `was` when one is edited.
pub(super) fn terrain(was: Option<&Terrain>, at: At) -> Form {
    let join_at = JOINS
        .iter()
        .position(|j| *j == was.and_then(|t| t.join))
        .unwrap_or(0);
    let colour = |pick: fn(&Terrain) -> u8| was.map_or(128, |t| i64::from(pick(t)));
    let mut form = Form::new(
        FormKind::Terrain(was.map(|t| t.glyph)),
        was.map_or_else(
            || "New terrain".to_owned(),
            |t| format!("Terrain {} {}", t.glyph, t.name),
        ),
        at,
        vec![
            form::text(
                "glyph",
                &was.map_or(String::new(), |t| t.glyph.to_string()),
                4,
            ),
            form::text("name", was.map_or("", |t| t.name.as_str()), ID_MAX),
            form::text("floor", was.map_or("", |t| t.floor.as_str()), ID_MAX),
            form::text(
                "ceiling",
                was.and_then(|t| t.ceiling.as_deref()).unwrap_or(""),
                ID_MAX,
            ),
            form::text(
                "block",
                was.and_then(|t| t.block.as_deref()).unwrap_or(""),
                ID_MAX,
            ),
            form::flag("passable", was.is_none_or(|t| t.passable)),
            form::flag("opaque", was.is_some_and(|t| t.opaque)),
            form::number(
                "visibility depth",
                was.map_or(6, |t| i64::from(t.visibility_depth)),
                1,
                i64::from(MAX_VISIBILITY_DEPTH),
            ),
            form::number(
                "step minutes",
                was.map_or(1, |t| i64::from(t.step_minutes)),
                0,
                STEP_MINUTES_MAX,
            ),
            form::number("climb", was.map_or(2, |t| i64::from(t.climb)), 0, CLIMB_MAX),
            form::choice(
                "join",
                JOINS
                    .iter()
                    .map(|j| j.map_or_else(|| "none".to_owned(), |j| format!("{j:?}")))
                    .collect(),
                join_at,
            ),
            // What its lines mean in the 3D view (owner, 2026-11-13): "default" is ground
            // underfoot and structure where it is solid.
            form::choice(
                "role",
                std::iter::once("default".to_owned())
                    .chain(
                        ColourRole::ALL
                            .iter()
                            .map(|r| format!("{r:?}").to_lowercase()),
                    )
                    .collect(),
                was.and_then(|t| t.role).map_or(0, |r| r.index() + 1),
            ),
            // How its block is drawn (owner, 2026-11-13): hatched tells trees or rock from a wall.
            form::choice(
                "face",
                Face::ALL
                    .iter()
                    .map(|f| format!("{f:?}").to_lowercase())
                    .collect(),
                was.map_or(0, |t| usize::from(t.face == Face::Hatched)),
            ),
            // Its colour on the automap and the editor's plan; the 3D view's is its role's.
            form::number("red", colour(|t| t.color.0), 0, 255),
            form::number("green", colour(|t| t.color.1), 0, 255),
            form::number("blue", colour(|t| t.color.2), 0, 255),
        ],
        Vec::new(),
    );
    if let Some(t) = was {
        form.remove = Some(Change::Edit(Edit::TerrainRemove { glyph: t.glyph }));
    }
    form
}
