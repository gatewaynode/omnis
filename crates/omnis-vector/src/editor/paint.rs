//! The pointer's work on the plan with the brush, the eraser and the picker: what a click aims
//! at, the paint it makes (a stroke while the button is held) and what a pick takes as the
//! brush. Moved out of `editor/mod.rs` to keep that file under a thousand lines. Bevy-free.

use super::brush::{self, Entry, Target, Tool};
use super::{Editor, stamp};
use omnis_sim::omnis_data::Data;
use omnis_sim::omnis_data::edit::{Brush, EdgeKind, Place};

impl Editor {
    /// What a click at pane pixel `(px, py)` acts on: with the brush and an edge entry the cell
    /// under it and its nearest side, wherever in the cell the pixel lies (never the facing: the
    /// mouse shows what it will do); with the brush otherwise and the eraser the cell, or its
    /// edge when the pixel is within a quarter of the side of that border; with select, move,
    /// fill and a stamp the cell. None off the map, and with a run tool, which aims at a corner
    /// (`run::Editor::pointer`).
    #[must_use]
    pub fn aim(&self, px: f32, py: f32) -> Option<Target> {
        let size = self.size();
        match (self.tool, self.entry) {
            (Tool::Select | Tool::Move | Tool::Lasso | Tool::Fill, _)
            | (Tool::Brush, Entry::Stamp(_)) => self
                .view
                .hit(size, px, py)
                .map(|cell| Target { cell, edge: None }),
            (Tool::Brush, Entry::Edge(_)) => self.view.edge_target(size, px, py),
            (Tool::Brush | Tool::Eraser, _) => self.view.target(size, px, py),
            (Tool::Corners | Tool::Freehand, _) => None,
        }
    }

    /// Use the tool at `target` on the shown level and put the cursor on its cell: the brush
    /// paints the palette's entry, or places its stamp (`stamp`, one step of its own, once a
    /// click); the fill paints it over the cell's region (`fill`, one step of its own, once a
    /// click); the eraser opens the edge, removes the first placement on the cell (one step of
    /// its own) or clears its ground; select only moves the cursor. With `stroke` a paint joins
    /// the stroke the held button keeps open, so a drag undoes as one. A refusal is said and
    /// changes nothing. Whether the map changed.
    pub fn paint(&mut self, data: &Data, target: Target, stroke: bool) -> bool {
        let Some(def) = self.def() else {
            self.message = Some("open a map first".to_owned());
            return false;
        };
        let brush = match self.tool {
            Tool::Select => {
                self.point(target.cell);
                return false;
            }
            Tool::Fill => return self.fill(data, target.cell),
            Tool::Brush if self.entry.stamp().is_some() => return self.stamp(data, target.cell),
            Tool::Brush => self.entry.brush(&def, target, self.facing, self.eighths),
            Tool::Eraser => match target.edge {
                Some(side) => Some(Brush::Edge {
                    side,
                    kind: EdgeKind::Open,
                }),
                None => match self.here_at(target.cell).into_iter().next() {
                    Some(here) => {
                        self.point(target.cell);
                        return self.placed(data, Place::Remove(here.key));
                    }
                    None => Some(Brush::Clear),
                },
            },
            // Move's and the lasso's drags never come this way (`grab::Editor::grabbing`).
            Tool::Move | Tool::Lasso | Tool::Corners | Tool::Freehand => None,
        };
        let Some(brush) = brush else {
            return false;
        };
        let joined = stroke && self.stroke.is_some();
        // The same target is not painted again while the button is held, even one refused.
        self.stroke = Some(target);
        self.brushed(data, target.cell, &brush, joined)
    }

    /// Paint `brush` on `cell` of the shown level and put the cursor there, joined to the open
    /// stroke when `joined`. A refusal is said and changes nothing. Whether the map changed.
    pub(super) fn brushed(
        &mut self,
        data: &Data,
        cell: (u16, u16),
        brush: &Brush,
        joined: bool,
    ) -> bool {
        let (level, (x, y)) = (self.level, cell);
        let result = self
            .session
            .document_mut()
            .and_then(|d| d.paint(level, x, y, brush, joined));
        match result {
            Ok(()) => {
                self.message = None;
                self.cursor = cell;
                self.changed(data);
                true
            }
            Err(e) => {
                self.message = Some(e.to_string());
                false
            }
        }
    }

    /// The button is up: the next paint is a new stroke.
    pub fn end_stroke(&mut self) {
        self.stroke = None;
    }

    /// Take what is under `target` as the brush and its entry: the edge's kind, or the first
    /// placement the inspector lists on the cell as its stamp holding that placement whole
    /// (`stamp::of_here`), or the cell's terrain, and the cell's height; an open edge or no
    /// ground is the eraser. The cursor goes there. Never changes the map. A pending run is
    /// dropped with its tool.
    pub fn pick(&mut self, target: Target) {
        self.run = None;
        let (x, y) = target.cell;
        let stamped = match (target.edge, self.def()) {
            (None, Some(def)) => self
                .here_at((x, y))
                .iter()
                .find_map(|here| stamp::of_here(&def, here)),
            _ => None,
        };
        let Some(grid) = self.grid() else {
            return;
        };
        let (tool, entry) = match target.edge {
            Some(side) => match grid.edge(x, y, side).unwrap_or_default() {
                EdgeKind::Open => (Tool::Eraser, self.entry),
                kind => (Tool::Brush, Entry::Edge(kind)),
            },
            None => match (&stamped, grid.tile(x, y).flatten()) {
                (Some((kind, _)), _) => (Tool::Brush, Entry::Stamp(*kind)),
                (None, Some(t)) => (Tool::Brush, Entry::Terrain(t)),
                (None, None) => (Tool::Eraser, self.entry),
            },
        };
        let height = grid.height_at(x, y);
        if let Some(height) = height {
            self.eighths = brush::held(height);
        }
        if let Some((kind, places)) = stamped {
            self.stamps.set(kind, places);
        }
        self.tool = tool;
        self.entry = entry;
        self.message = None;
        self.point(target.cell);
        self.revision = self.revision.wrapping_add(1);
    }
}
