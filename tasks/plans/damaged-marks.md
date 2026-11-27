# A mark for damaged things (combat in feet, step 12)

## Context

Things take damage before they break, and today only the log says so ("12 HP left"); in the 3D view a
struck crate or door looks whole until it is a wreck. The owner (2026-11-26): the marks for damaged
objects, any loss of hit points, are what is needed to move on. The hired repair teams go to the backlog
until the world is built out more.

The owner's answers (2026-11-26):
- The mark is cracks drawn on the thing; its shape and colour stay.
- The cracks grow with damage.
- The Attack and Repair target rows show hit points. The minimap is not changed. (Both "Target rows" and
  "3D view only" were chosen; read as: the 3D view and the target rows, nothing else.)

The step's other parts are already built (the wreck, the Attack and Repair entries); the service row was
built and retired. So this closes step 12.

Two commits (engine views; client). Each: tests red first, suite green then mutation checks, fmt,
workspace clippy, the gate to a log, Sentrux.

## 1. Engine: the views say how damaged (additive; `crates/omnis-sim`, `omnis-mcp`, `docs/api.md`)

The scene's views carry only `broken`. Added, all additive with serde defaults, nothing a save holds:
- `objects_view.rs::SeenObject`: `damage: u16` (left out at 0) and `durability: Option<(u8, u16)>`, as
  `ObjectView` already has them, filled the same way (`breaking::make`, the saved state). The editor's
  preview (`placed_on_level`) gives 0.
- `query.rs`: `door_damage(world, map, level, x, y, facing) -> u16` beside `door_broken` and
  `door_collapsed` (from `MapState::door_wear`). The whole hit points of a map's doors are already
  `ViewportModel.door` and `door_make.numbers()`.
- `targets.rs::TargetView`: `hit_points: Option<(u16, u16)>` (left, whole) for an object or a door that
  can be damaged, `None` for everything else; filled where `durable` and `harmed` build their rows.
- MCP schemas for the three views, `docs/api.md` (the fields, the helper, a changelog entry), ARCHITECTURE
  section 4.9 if it lists them, code-map. No command, event, rejection, pack or save change; no reseal.

Tests (`tests/breaking.rs`, `tests/breaking_doors.rs`, `tests/repair.rs`): a struck crate's `SeenObject`
and target row carry its loss and whole; a struck door's `door_damage` and row; whole things say 0 and
full; a repaired thing is back to 0; a thing that cannot be damaged has `None`. Mutation checks: damage
always 0; left and whole swapped; the door's damage read from another edge.

## 2. Client: cracks, and hit points on the rows (`crates/omnis-vector`)

**Degrees** (one function, `cracks::stage(damage, whole) -> u8`, in a new small `cracks.rs`): 0 whole;
1 any loss; 2 at or below half its hit points; 3 at or below a quarter. A broken thing is not cracked:
it is the wreck, or the broken doorway, as now.

**Objects** (`shapes.rs::shapes`): after the whole look is drawn, `Out::cracks(&body, stage, seed)` adds
`stage` cracks. A crack is a short jagged line of three or four pieces running down a side face of the
thing's body from near its top, inside its footprint and height; which face and where come from a seed
made of the placement's id, so a thing is cracked the same way every frame and each stage keeps the
cracks of the one before and adds one. A thing too small to carry a readable crack (a Tiny body) gets a
single nick.

**Doors** (`doorway.rs`): `Place::draw` takes the stage; a shut door (`Leaf::Shut`) gets `stage` cracks
across its leaf, seeded by `Place.seed` as the broken picture's splinters are. An open door is drawn as
its frame only, so it shows no cracks until it is shut (said below). `scene::Occupancy` gains
`door_damage` (default 0), the session's implementation calls the new engine helper, and
`geometry.rs` passes the stage.

**How the lines look**: in the thing's own colour, solid and light, so they read against an object's
heavy dashed outline and a door's frame: a new `SegKind::Crack` in `strokes::channels` (Light, Solid),
its colour role the thing's (`Thing`, or the door's place role). If a new kind proves heavier than it is
worth at build, the cracks are drawn as `Object`/`Door` lines and said so in the commit.

**Redraw**: `session::reshapes` gains `ObjectDamaged` and `DoorDamaged` (the lesson of 2026-11-15: the
wreck lagged until the view changed).

**Target rows** (`targeting.rs::label` notes): a damaged thing's row gains "12/18 HP" among its notes
("Crate, west  12/18 HP", and before the repair's cost in the Repair list); a whole thing's row is as
now. ASCII only.

Tests (`tests/shapes.rs`, `tests/collapse.rs` or a new `tests/cracks.rs`, `tests/map_targets.rs`,
`tests/repair.rs`):
- `stage`: 18 of 18 is 0; 17 is 1; 9 is 2; 4 is 3; a whole of 1 never divides by zero;
- an object at each stage: the whole look's lines are all still there, plus that many cracks, every
  crack inside the body's bounds; the same seed draws the same lines; another id draws others; a wreck
  has none;
- a shut door at each stage (5 lines plus the cracks), an open damaged door (3 lines), broken and
  buried unchanged (10 and 28);
- the yard's crate struck once in the scene (`Scene::build`): cracks appear, and `reshapes` is true for
  the event; struck to the wreck: none; repaired: none;
- the rows: "Crate, west  12/18 HP" after a blow, plain when whole.
- Mutation checks: the thresholds; cracks drawn on a whole thing; on a wreck; the redraw dropped; the
  row's figures swapped.

## 3. Notes and backlog

`tasks/TODO.md`: step 12 ticked with what was built; "Hired repair teams" moved from the combat-in-feet
steps to the backlog beside the hireling items (owner, 2026-11-26: "should wait until we start to build
out the world more"), with the "made safe" answer kept. `presentation-ARCHITECTURE.md`, code-map,
`tasks/plans/combat-in-feet.md` "as built", `tasks/CONTINUITY.md`. This plan copied to
`tasks/plans/damaged-marks.md`. Step 13 (documents, the acceptance sheet) follows, planned first.

## Verification

- Gate green after each commit; Sentrux `check_rules`.
- Owner's try, `just qa` (the yard) or `just qa objects:map:forge`: strike a crate once and see a crack
  at once, without turning; keep striking and see more, then the wreck; repair it and see it clean.
  The same on a shut door. Open the Attack or Repair list and read "12/18 HP" on the damaged row.
- I will look at it over the game's MCP screenshot if the game can be driven; otherwise not seen on
  screen by me, and said so.

## Said plainly

- An open door shows no cracks: its leaf is not drawn. It shows them when shut.
- The minimap is unchanged: a damaged door has no mark there.
- A map whose doors cannot be damaged, and things with no durability, never crack.
- The cracks' exact shape is mine to draw; if it reads poorly on screen it is a matter of a few numbers.
- No save, pack, command or event changes: nothing here can break a save.

## Amended 2026-11-27

The owner tried it: the side of a crack must be the side struck. `tasks/plans/cracks-where-struck.md`
replaces the seeded choice of side and moves the degree into the engine.
