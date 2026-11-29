# Universal hooks, step 5: hooks on things and cells

Sub-plan of `tasks/plans/universal-hooks.md` (step 5). On approval it is copied to
`tasks/plans/hooks-on-things.md` and its steps go into `tasks/TODO.md`.

## Context

Steps 1 to 4 are built: a command is all or nothing, the bus can be asked, every important change has
one writer, and each writer raises a deed that is heard on its topic and outward (`raise.rs`). Nothing
can answer a deed yet. Step 5 adds the answerers: hooks a pack declares as data. It is the first step
the owner can try on screen.

Carried in from step 4 (said in its commits): the **before-asks** at the attempts were not built,
because nothing could refuse; and the **delivery** of a deed is unproven (two mutants on
`raise::after` survive). Both are built and proven here.

The owner's answers (2026-11-28, asked):
- Hooks are declared on **things and bare cells** (object kinds, placements, and cells of a map).
- A trap's harm: **the author chooses** whom it hits and what a passed save does.
- A member felled by a trap **rolls death saves at once**; everyone down or dead is defeat.

## The shape (omnis-data, new `hook.rs`)

```ron
hooks: [(
    id: "spring",                 // [a-z0-9_]{1,32}, unique in its owner; the save's key for `once`
    on: Use(Open),                // Use(verb) | Enter | Door
    phase: During,                // Before | During | After
    when_state: Some("closed"),   // thing hooks only
    requires: [],                 // the object Requirement list; no rolled check in Before
    then: [Harm(dice: "2d6", kind: Piercing, save: Some((Dexterity, 13)), whom: Everyone, on_save: Half),
           Message("trap.darts")],
    once: true,                   // not in Before
)]
```

- `then` is `HookEffect`: the object effects (`SetState`, `SetFlag`, `Message`, `GiveGold`, `GiveItem`,
  `Remove`; a thing's hook only for those that need a thing) plus `Refuse(text key)` and
  `Rewrite(Enter(level, x, y))` (Before only), `Raise(SetState(thing, state))`,
  `Raise(Door(level, x, y, facing, open))`, `Raise(Use(thing, verb))`, and `Harm`.
- `Harm { dice, kind, save: Option<(Ability, dc)>, whom: Everyone | Front, on_save: Half | None }`.
- Declared in three places:
  - `ObjectKind.hooks` (kind files are edited as RON text; they round-trip today). A kind's hook may
    touch only its own thing.
  - `Placement.hooks`. May name other things of its map (`Raise`), checked when the map resolves.
  - `MapDef.hooks: Vec<CellHook>` (`level, x, y` + the hook), resolved to
    `MapData.hooks: BTreeMap<(Level, u16, u16), Vec<Hook>>`, mirroring per-cell lore (`lore.rs`).
- Load checks (`check_*`, all errors with file and id): known states, verbs, flags, items, text keys
  and targets; an effect legal in its phase; no `once` and no rolled requirement in Before; limits
  (16 hooks a kind, 4 a placement, 4 a cell, 8 effects a hook); `Rewrite` lands on ground in the map.
- No script; PRD R8 untouched.

## Who hears what (omnis-sim, new `hooks.rs`; `raise.rs` grows)

`Subscriber::Hook(HookRef)` (a `Copy` reference: map, owner, index), never saved: `Host::subscribers`
adds them after the saved ones, worked out from the data.

| Topic | Hooks asked, in order |
|---|---|
| `Thing` | the placement's own, then (at `Kind`) its kind's |
| `Cell` | the cell's own, then those of each thing standing in it (`on: Enter`) |
| `Edge` | hooks `on: Door` of the cells on both sides of the door, then of the things in them |

A hook applies when its `on` matches the deed, its `when_state` matches, its `requires` hold (the
gates of `objects/outcome.rs::gate`, reused), and it is not a spent `once`.

- **Before** (`omnis_bus::ask`, `Host::judge`, `type Refusal = Rejection`): asked inside validation,
  with nothing changed. `Refuse` gives the new `Rejection::Hook { object, key }`; `Rewrite(Enter)`
  moves the destination (checked once, as the bus does). Sites: `objects/act.rs::admit` (so the verb
  menu's "why not" and the command agree), `apply.rs::r#move` between `landing()` and `go`,
  `apply.rs::door` after the broken check. Cast and equip are step 7's (character hooks).
- **During**: run in `raise::after` for each deed before its drain, directly (not through the bus's
  depth): effects land right after the action, in the same command.
- **After**: `Host::deliver` on the drain; what a hook raises is queued one deeper under the bus's
  caps (depth 4, 64 signals, `SignalsDropped`).
- During and After fire for a `Use` that succeeded; a failed attempt fires nothing.
- A fired hook raises `Act::Hooked { thing or cell, hook }` and tells `Event::HookFired`; a `once` is
  marked in `ObjectState.hooked` (a thing) or `MapState.hooked` (a cell), both left out when empty,
  so `SAVE_SCHEMA` stays 9. The journal gains `Change::CellHook`; the ledger explains it by `Hooked`.
- `Raise(Use)` goes through the same ask, so a ward can refuse a lever's reach; a refused raise is
  told (`Event::HookRefused`) and changes nothing else.

## Harm outside a fight (new ground)

`hooks/harm.rs`: for each member hit, a saving throw (`checks`, on the `object` stream), damage
through the member's resistances as a fight does, `Event::Damage` and the existing `party::down`.
A member taken to 0 rolls death saves at once until three passes (stable, down at 0) or three fails
(`resolve::die`, then `bury` under permadeath); damage left over at 0 that reaches their maximum
kills outright (SRD). New deed `Act::Hurt { member, amount, hp }` (hit points lost had no deed).
When nobody can act afterwards the command ends in `Event::PartyFell` and the client shows the
defeat screen it shows after a lost fight.

## Client (omnis-vector)

- `collide.rs::blocks` asks the engine whether a hook refuses the step (new `World::step_refused`,
  beside `object_blocks`); `tests/agreement.rs` covers the hooked cells of the yard.
- A refused step shows its text (today `bind.rs:159` holds the pose and shows nothing); a rewrite
  arrives as a second `Moved`, as a portal does.
- `HookFired`, `HookRefused`, trap damage and `PartyFell` in the log and notices; ASCII strings.
- Editor: a **Hook** entry in the palette for a cell's hook (form: id, on, phase, once; `requires`
  and `then` as a RON text field checked by the loader), with every lore touch point mirrored
  (`edit/kinds.rs` `Place::Hook`/`Target::Hook`, `document.rs`, `extend.rs`, `words.rs`,
  `forms.rs`, `grab.rs`, `select.rs`, `plan.rs` mark, `stamp.rs`). The placement form gains a
  hooks text field, so editing an object no longer could drop them. MCP `editor_schema.rs` gains both.

## Steps (a commit or more each; red tests first, mutants on a green baseline, gate, Sentrux)

1. **Data**: `hook.rs`, the three declarations, resolve and load checks, text-key and string walks,
   the catalog. No behaviour. Tests in `omnis-data/tests`.
2. **Before**: `Subscriber::Hook`, the listeners table, `judge`, `Rejection::Hook` (84), the three
   ask sites, `Rewrite(Enter)`, `World::step_refused`. Fixtures in `tests/packs/objects`: a warded
   door, a ward on a chest by state, a slide.
3. **During and After**: effects, `once`, `Hooked`, `HookFired`, `Raise`; this proves the delivery
   (the two surviving mutants must die). Fixtures: a plate that opens the gate, a plate that fires
   once, a lever that opens the gate by `Raise`, a chest that gives a message during Open.
4. **Harm**: saves, damage, death saves at once, `Hurt`, `PartyFell`. Fixture: the trapped chest,
   a hidden dart plate that can be found and disarmed by an interaction.
5. **Client, play**: collision, refusal text, log lines, the defeat screen after `PartyFell`.
6. **Client, editor and MCP**: the cell hook's form and tools, the placement's hooks field, schemas.
7. **Documents and the try**: ARCHITECTURE 4.2 and 4.8, `docs/api.md` (counts: events 89 to 92,
   rejections 83 to 84), `docs/deeds.md`, pack authoring notes for hooks, code map, the QA yard's
   new things, `tasks/acceptance/hooks.md`, continuity.

Critical files: `omnis-data/src/{hook.rs (new), object.rs, object/check.rs, placement.rs, map.rs,
map_data.rs, limits.rs, edit/*}`; `omnis-sim/src/{hooks.rs (new), hooks/harm.rs (new), raise.rs,
bus.rs, apply.rs, objects/act.rs, objects/mod.rs, world.rs, journal.rs, command.rs, event.rs,
deed.rs}`; `omnis-vector/src/{collide.rs, bind.rs, editor/forms.rs, ...}`; `omnis-mcp/src/editor_schema.rs`;
`crates/omnis-sim/tests/{hooks*.rs (new), ledger.rs, packs/objects/...}`.

## Verification

- The gate after every commit; Sentrux `check_rules`; the simulation lints.
- The golden replays unchanged (no fixture pack they load declares a hook).
- The ledger audits every hook test: a hook's effects must be explained by deeds like any other.
- `omnis-mcp/tests/api_doc.rs` pins the counts with the documents.
- The owner's try, `just qa`: the warded door refuses with its text; the plate opens the gate; the
  lever opens it from afar; the trapped chest hurts and can fell; the hidden plate can be found and
  disarmed; the slide carries the party on; a cell hook is placed and edited in the editor.

## Said plainly (things you might not expect)

- **Bare-cell hooks cost an editor form and about 30 touch points**; they are steps 1 and 6.
- **The yard fixture grows** (new kinds and placements). It is a test pack, not your world; your pack
  is not touched. Hooks reach your world only when you author them.
- **A trap can end the game.** Death saves at once means a member can die at a chest, and under
  permadeath leaves the party; all down is defeat. No time passes between the saves.
- **Hit points lost become a deed** (`Hurt`), for traps now; a fight's wounds join it in step 8.
- **A refusal by a hook costs nothing**: no time, no roll. A ward that should cost is a During hook.
- **A Before hook cannot roll and cannot be `once`**; the loader refuses both.
- **A hook does not fire on a failed attempt**, and a kind's hook cannot name another thing.
- **During and After differ only in order and depth**, since a whole command is already all or
  nothing: During lands with the action, After follows through the bus under its caps.
- **A pack can write a loop** (a plate that opens a door whose hook moves the plate's state); it ends
  at the bus's caps with `SignalsDropped`.
- **Counts move**: events to 92 (`HookFired`, `HookRefused`, `PartyFell`), rejections to 84,
  `Act` gains `Hooked` and `Hurt`, `Change` gains `CellHook`. Protocol stays 2; save schema stays 9.
- **Size**: seven steps, likely two or three sessions. Steps 1 to 4 show nothing on screen.
