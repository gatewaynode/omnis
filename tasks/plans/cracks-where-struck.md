# Cracks on the side that was struck (combat in feet, step 12 corrected)

## Context

Step 12 drew a damaged thing's cracks on sides picked by the thing's own number. The owner's QA
(2026-11-27): doors read well, but on objects each new degree shows "on a random side, instead of the
side I am facing ... the damage should always show up from the physical interaction direction", and
damage hidden from other angles is wanted (a bridge weakened from the monsters' side, a cell door that
looks whole to the guards). The engine records only how much damage a thing took, never from where, so
the client had nothing to draw from. This plan makes the side of a blow part of the world.

The owner's answers (2026-11-27):
- Each crack stays where it was struck: the thing has one, two or three cracks by its hit points, each
  on the side of the blow that brought it.
- The Attack and Repair rows always say hit points, from any side (unchanged from step 12).

Two commits (engine; client). Each: tests red first and seen to pass alone, suite green then mutation
checks, fmt, workspace clippy, the gate to a log, Sentrux.

## 1. Engine: a thing remembers where its cracks are (`crates/omnis-sim`, `omnis-mcp`, docs)

**The degree moves into the engine.** `breaking::degree(damage, whole) -> u8` (0 to 3; the thresholds of
the client's `cracks::stage`, exported in `api.rs`), because the engine must know when a blow brings a new
one. The client's `cracks::stage` is removed and its callers use the engine's.

**State** (both additive, `serde(default)`, left out when empty; old saves read as before):
- `objects/mod.rs::ObjectState.scars: Vec<Facing>`
- `world.rs::DoorWear.scars: Vec<Facing>`

One entry per degree reached, in order: the side of the thing the blow came through, in world terms
(a crate struck by a party standing west of it gains `West`; a door on a north-south edge gains `North`
or `South`).

**The blow** (`breaking.rs::strike`): after the damage is laid on, `scars` is filled up to the new degree
with the struck side. A blow that raises the degree by two adds two. A blow that changes no degree adds
none. The struck side is the way from the thing to the party (`Thing.spot`, `world.position`):
- the longer of the two distances decides; equal distances: the one along the party's facing;
- the same tile: by the object's place in the tile (`pos`), else the side toward the party's back
  (the party faces the thing);
- a door: which side of its edge the party's tile is on.
Only the party strikes things today; the function takes the striker's tile, so monsters or traps can
use it later.

**Repair and mending** clear the scars with the damage (`repair.rs`: the object's `damage = 0` line also
clears; the door's is reset whole already). A broken thing keeps nothing to draw.

**Views** (additive): `SeenObject.scars` and `ObjectView.scars` (`objects_view.rs`),
`query::door_scars(world, map, level, x, y, facing) -> Vec<Facing>` beside `door_damage`, exported.
MCP schemas, `docs/api.md` (fields, helper, `degree`, changelog), ARCHITECTURE section 4.9 where it
lists them, code-map. No command, event, rejection or pack change. `SAVE_SCHEMA` stays 9 if additive
fields have not raised it before (checked against how `DoorWear.collapsed` was added; said in the commit
either way).

Tests (`tests/breaking.rs`, `tests/breaking_doors.rs`, `tests/repair.rs`, `tests/save_and_replay.rs`):
- `degree`: the thresholds, a whole of 0 or 1;
- a crate struck from the west gains `[West]`; the party walks round and strikes from the north to the
  next degree: `[West, North]`; a blow that changes no degree adds nothing; a miss adds nothing;
- a blow that jumps two degrees adds two of its side;
- a door struck from each side of its edge; a ranged blow from a distance and a diagonal take the side
  by the rule above;
- repair and mending clear them; a broken thing's view has none;
- a save written before this (damage, no scars) reads, and its next degree fills the missing entries;
  the save round trip keeps the scars.
- Mutation checks: the side reversed; the side always the party's facing; scars not cleared by repair;
  one scar where two degrees came; a scar on a blow that changed no degree.

## 2. Client: cracks where the scars are (`crates/omnis-vector`)

**Objects** (`shapes.rs`): `Out::cracks(body, shape, scars, seed)` draws crack `k` on the side
`scars[k]`, turned into the body's own sides by the object's facing (`Body.across`/`along`). The run
of each crack is still `cracks::run(seed, k)`, so it is the same every frame. The seeded choice of side
is removed. `Skin` changes so every look carries a crack on all four sides: where a side is an opening
or an edge (an arch's front, a sign seen edge-on) the crack lies on the leg or post on that side.
The body's own fill hides the far sides, as it hid the "random" ones in the owner's try.

**Doors** (`doorway.rs`, `geometry.rs`): `Place.cracked: u8` becomes the door's scars as two counts, one
per side of the edge. Each side's cracks are drawn a hair off the leaf toward that side
(`Place::at(t, y, off)`), so the shut door's own fill (`fill.rs`) hides them from the other side.
`scene::Occupancy` gains `door_scars` (default empty) in place of the crack count's use of
`door_damage`. If at build the shut door's fill does not hide them (seen in a screenshot), the
fallback is to draw only the party's side and redraw when the party crosses a scarred door's edge;
said in the commit if used.

**Unchanged**: the rows ("12/18 HP" from any side), the redraw at each blow, `SegKind::Crack`, the
minimap, the wreck and the broken doorway.

Tests (`tests/cracks.rs`, `tests/shapes.rs`, unit tests in `doorway.rs`):
- an object facing each way with a scar on each world side: every crack point lies on that world side
  of the body (its outward coordinate at the body's edge), none elsewhere; two scars west and one north
  give two and one; no scars with damage (an old save) draws none;
- each look (box, post, slab, arch, sign, heap, figure) carries a crack on all four sides, inside its
  bounds;
- a door with a scar on one side: its crack lines sit on that side of the edge and none on the other;
- in the scene: the yard's crate struck from the west shows a crack on its west side; struck again
  from the north to the next degree, one on the north and the first still on the west.
- Mutation checks: the side mirrored; the object's facing ignored; the door's sides swapped; cracks
  drawn by degree instead of by scars.

## 3. Notes

`tasks/LESSONS.md` (the correction: a picture of a blow belongs where the blow landed; "which side"
was a question I answered with a seed instead of asking), `tasks/TODO.md` (step 12 corrected, with a
review line), `tasks/plans/damaged-marks.md` amended and this plan copied beside it,
`presentation-ARCHITECTURE.md`, code-map, `tasks/CONTINUITY.md`. Backlog entry: authored damage (a map
placing a thing already damaged on a side, for the weakened bridge) and blows by monsters on things.
Step 13 follows, planned first.

## Verification

- Gate green after each commit; Sentrux `check_rules`; `save check` on the owner's quick save, read
  only.
- Owner's try, `just qa` or `just qa objects:map:forge`: strike a crate from one side and see the crack
  on that side; walk round: the other sides are whole; strike from another side until the next crack
  and see it there, the first still in its place. Damage a door from one side, pass through, shut it,
  look back: whole from the far side.
- I will look over the game's MCP screenshot if the game can be driven; otherwise not seen by me, said.

## Said plainly

- A blow that does not bring a new degree leaves no new crack, so a side struck lightly can stay clean
  while the thing's other side carries its cracks. This follows from "each crack stays where struck".
- Things damaged in a save made before this have no remembered sides: they are drawn whole until their
  next degree, which then fills the missing cracks on the side struck. The rows still say their hit
  points.
- The rows give hidden damage away, by the owner's choice.
- An open door still shows no cracks.
- The save gains two fields; nothing is removed or renamed.
