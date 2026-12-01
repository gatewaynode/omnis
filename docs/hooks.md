# Hooks: a pack author's reference

A hook is a piece of data on a thing or a cell that answers something the party does there: a ward
that refuses a step, a plate that opens a gate, a needle in a chest's lock. No script runs. The
design is in `ARCHITECTURE.md` section 4.8 and `docs/deeds.md`; this page is what an author writes
and what the loader will refuse. It covers what is built (universal hooks, step 5): hooks on
object kinds, on placements and on bare cells. Hooks on items, conditions and features, and
monsters meeting hooks as the party does, are planned and not built.

## Where a hook is written

| Where | In the file | What it may touch |
|---|---|---|
| An object kind | `hooks: [...]` in `data/objects/<kind>.ron` | Only its own thing. At most 16. |
| A placement | `hooks: [...]` on an entry of a map's `objects` | Its own thing, and by name the other things, doors and cells of its map. At most 4. Answered before its kind's. |
| A bare cell | `hooks: [(level, x, y, hook: (...))]` on the map | The doors and cells of its map, and things by name. It has no thing of its own. At most 4 a cell. |

The editor places and edits a cell's hook (the Hook stamp) and an object's hooks (the object's
form); a kind's hooks are edited in its file.

## The shape

```ron
(
    id: "needle",            // [a-z0-9_]{1,32}, unique in its owner; a spent `once` is saved by it
    on: Use(Open),           // Use(verb) | Enter | Door
    phase: During,           // Before | During | After
    when_state: None,        // a thing's hook only: answer only in this state
    requires: [],            // all must hold; up to 8
    then: [                  // 1 to 8 effects, in order
        Message("objects:text:chest.needle"),
        Harm(dice: (count: 1, sides: 4, modifier: 0), kind: Poison,
             save: Some((Constitution, 11)), whom: Front, on_save: Half),
    ],
    once: true,              // fires once, kept in the save; not for a before-hook
)
```

**`on`.** `Use(verb)` answers that verb used on the thing (a thing's hook only). `Enter` answers a
step into the cell: the cell's own hooks first, then those of each thing standing in it. `Door`
answers the opening or closing of a door on any edge of the cell, heard from both sides of the
door; the loader refuses a `Door` hook in a cell with no door.

**`requires`.** `Item(id: "...", consume: false)`, `Flag(name: "pack:flag:name", min: 1)`,
`School(Abjuration)`, `Rule(slot: "...")`. A hook asks what holds; it never rolls, so `Skill` and
`Ability` are refused. A trap's roll is the saving throw in its `Harm`.

## The three phases

| Phase | When | May | May not |
|---|---|---|---|
| `Before` | While the command is checked, with nothing changed | Do one thing: `Refuse("text key")` or `Rewrite(Enter(level, x, y))` | Be `once`; anything else |
| `During` | With the action, in the same command | Any effect but `Refuse` and `Rewrite` | Refuse |
| `After` | Once the action is done, through the bus | The same as `During` | Refuse |

- A refusal costs nothing: no time passes and no roll is kept. The player reads the text. A ward
  that should cost the party is a during-hook that harms.
- `Rewrite(Enter)` answers `Enter` only, and its cell must have ground. The party lands there
  instead, as through a portal.
- During and after hooks answer only a use that **succeeded**. A lid that will not move springs
  nothing.
- `when_state` is read when the hook is asked. For a during or an after hook that is **after** the
  action changed the thing: a needle `on: Use(Open)` with `when_state: Some("closed")` never
  fires, because the chest is open by then. Leave `when_state` out and use `once`, or name the
  state the action leaves.
- During and after differ in order and depth only. During lands at once. After follows through
  the bus, where what a hook raises is answered one level deeper, at most four deep and 64 signals
  a command; the rest is dropped and counted (`SignalsDropped`), never a crash. Two hooks that
  set each other off end there.

## The effects

| Effect | Does | Notes |
|---|---|---|
| `Message("key")` | Shows a text | A cell's hook tells `HookMessage`, a thing's `ObjectMessage` |
| `SetFlag(name: "...", value: 1)` | Sets a flag | The flag is declared in `data/flags` or named by a kind |
| `SetState("state")` | Puts its own thing in a state | A thing's hook only |
| `GiveGold(n)`, `GiveItem(id: "...", count: 1)` | Gives to the party | `GiveItem` is a thing's hook only |
| `Remove` | Takes its own thing out of the world | A thing's hook only |
| `Refuse("key")` | Rejects the command | Before only |
| `Rewrite(Enter(level: 0, x: 1, y: 2))` | Moves the landing | Before, on `Enter` only |
| `Raise(SetState(thing: "id", state: "s"))` | Puts another thing of the map in a state | Not a kind's hook |
| `Raise(Door(level: 0, x: 1, y: 2, facing: East, open: true))` | Opens or shuts a door of the map | The edge must have a door |
| `Raise(Use(thing: "id", verb: Pull))` | Works another thing as the party would | Asked about like the party's own use; a refusal is told and changes nothing else |
| `Harm(dice, kind, save, whom, on_save)` | Hurts the party | Below |

**`Harm`.** `dice: (count: 2, sides: 6, modifier: 0)`, rolled once for all who are hit; `kind` a
damage type; `save: Some((Dexterity, 13))` or `None`; `whom: Front` (whoever leads and can act) or
`Everyone`; `on_save: Half` or `Nothing`. Resistances count as in a fight. A member taken to no
hit points rolls death saves at once, and under permadeath the dead leave the party. When nobody
can act the party has fallen and the game shows defeat. **A trap can end the game.** A trap with
no `Message` before its `Harm` shows damage with no cause: say what happened first.

## What the loader refuses

Every hook error names the file and the hook's id. Among them: an id not of the form, or twice in
its owner (a placement's hook may not take the id of one of its kind's); no effect or more than
eight; a `once` or anything but one `Refuse` or `Rewrite` in a before-hook; `Refuse` or `Rewrite`
in another phase; a rolled requirement; a state, verb, flag, item, rule or text key that does not
exist; a thing, a door or a cell of the map that is not there; a kind's hook that names another
thing; a cell's hook with a state, a use or an effect that needs a thing; a hook on no ground or
outside the map; a `Door` hook in a cell with no door; more hooks than the owner may hold.

## Worked examples (the test fixtures)

- `crates/omnis-sim/tests/packs/hooked/data/maps/row.ron`: a ward that refuses a step while a flag
  is set, a slide that carries the party on, a plate that sets a flag once, a barred gate, a lever
  that opens a door from afar and stands two posts up.
- `crates/omnis-sim/tests/packs/hooked/data/maps/pit.ron`: traps of each kind of harm, ending in a
  fall nobody survives.
- `crates/omnis-sim/tests/packs/objects/data/objects/plate.ron` and the yard's `chest_2`: a hidden
  plate that can be found and wedged safe, and a needle in a lock.

## Things you might not expect

- A found thing the party leaves untouched is hidden again once the party is `forget_tiles` squares from it (a rules value; 10 when no pack sets it, 0 for never) or leaves its map, and must be found afresh. A thing the party has used is never forgotten. A hidden trap is forgotten like any other find.
- A hidden thing's hook fires whether or not the party has found it. Finding it only lets the
  party work it (wedge the plate).
- A step a before-hook refuses is solid to the party in the 3D view, as a wall is.
- In a fight nothing springs: a fight has distances, not cells, and hooks hear the party's deeds
  only. Monsters do not set off traps yet (planned with the fight's hooks).
- A trap sprung on the step that starts a fight by surprise leaves the death saves to the fight.
- When the map is resized in the editor, a cell a hook names moves with the map; cut away, it is
  held at the nearest cell inside and the check says what no longer fits.
- A pack that drops a hook leaves that hook's spent `once` mark in old saves; it is harmless.
