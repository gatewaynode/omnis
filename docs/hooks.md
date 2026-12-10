# Hooks: a pack author's reference

A hook is a piece of data on a thing or a cell that answers something the party does there: a ward
that refuses a step, a plate that opens a gate, a needle in a chest's lock. No script runs. The
design is in `ARCHITECTURE.md` section 4.8 and `docs/deeds.md`; this page is what an author writes
and what the loader will refuse. It covers what is built (universal hooks, steps 5 and 7): hooks
on object kinds, on placements and on bare cells, and hooks on what a member bears: a worn item,
a condition and a feature. Monsters meeting hooks as the party does is planned and not built.

## Where a hook is written

| Where | In the file | What it may touch |
|---|---|---|
| An object kind | `hooks: [...]` in `data/objects/<kind>.ron` | Only its own thing. At most 16. |
| A placement | `hooks: [...]` on an entry of a map's `objects` | Its own thing, and by name the other things, doors and cells of its map. At most 4. Answered before its kind's. |
| A bare cell | `hooks: [(level, x, y, hook: (...))]` on the map | The doors and cells of its map, and things by name. It has no thing of its own. At most 4 a cell. |

| A worn item, a condition, a feature | `hooks: [...]` in the item's, the condition's, the race's, the background's or the class's file | Its bearer and the party. At most 4. See "What a member bears". |

The editor places and edits a cell's hook (the Hook stamp) and an object's hooks (the object's
form); a kind's hooks and a bearer's are edited in their files.

## The shape

```ron
(
    // A trap kind's hook: only a trap may harm (see `Harm` below).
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
| `Heal(dice: (count: 1, sides: 4, modifier: 1), whom: Everyone)` | Gives hit points back | Rolled once for all it reaches; one who was down gets up; never the dead |
| `Condition(id: "pack:condition:name", set: true, whom: Front)` | Sets a condition, or ends it with `set: false` | Never on the dead; setting one already there does nothing |

`whom` is `Everyone`, `Front` (whoever leads and can act) or, in a hook a member bears, `Bearer`.

**`Harm`.** `dice: (count: 2, sides: 6, modifier: 0)`, rolled once for all who are hit; `kind` a
damage type; `save: Some((Dexterity, 13))` or `None`; `whom: Front` (whoever leads and can act) or
`Everyone`; `on_save: Half` or `Nothing`. Resistances count as in a fight. A member taken to no
hit points rolls death saves at once, and under permadeath the dead leave the party. When nobody
can act the party has fallen and the game shows defeat. **A trap can end the game.** A trap with
no `Message` before its `Harm` shows damage with no cause: say what happened first.

**Only a trap may harm** (owner, 2026-12-07). `Harm` is allowed in the hooks of an object kind
that is a trap (`trap: Some((...))` in its file) and in a hook a member bears. The loader refuses
it in a placement's hook, a bare cell's hook and the hook of a kind that is no trap, so every harm
in the world is a thing that can be found and, if its kind says how, made safe. A needle in a
chest's lock is a trap kind placed with `inside: Some("<the chest's id>")`: nested, it draws
nothing, hears the uses of the thing it is in (a nested thing's hooks are all `Use`), and is gone
when that thing is broken or taken away.

## Traps

A trap is an object kind with a `trap` block (owner, 2026-12-07). It is placed, found, used and
saved as any object is; the block adds how it is found and how it is made safe.

```ron
// data/objects/needle_lock.ron (the base pack's)
(
    schema: 1, id: "base:object:needle_lock", name: "base:text:object.needle_lock.name",
    look: (shape: Slab, width: 1, depth: 1, height: 1),
    initial_state: "armed", states: {"armed": (), "safe": ()},
    trap: Some((
        find: Some(20),          // hidden wherever placed, at this difficulty; None: in plain sight
        safe: "safe",            // a state of the kind, not the one it starts in
        disarm: Some((           // None: it cannot be made safe (a lava floor)
            ability: Some(Dexterity), dc: 15,        // rolled by the party's best member, 1..=30
            tool: Some("base:item:thieves_tools"),   // carried by the party to try; None: no tool
            spells: [],                              // up to 8 spell ids that make it safe
            minutes: Some(5),                        // a try's time; the interact cost when None
            done: Some("base:text:object.needle_lock.safe"),     // shown when made safe
            failure: Some("base:text:object.needle_lock.slip"),  // shown when a try fails
        )),
    )),
    hooks: [ /* the harm, as in "The shape" above */ ],
)
```

- **Found.** `find` hides every placement of the kind; a placement's own `hidden: Some(dc)`
  replaces the number. It is noticed and searched for as any hidden thing is, and a look for
  traps (`DetectTraps`, by Perception, in the party's cell and the one it faces) finds it and
  nothing else.
- **Two forms of the roll.** Exactly one of `ability` and `skill` is given. `ability:
  Some(Dexterity)` with a `tool` is the SRD's check using the tool: a member proficient with it
  (a class's or a background's `tools`, by item id) adds their proficiency, twice if expert, and
  nobody's skill counts. With no tool it is a bare ability check. `skill: SleightOfHand`,
  written bare, is the skill form: the skill's proficiency counts and the tool, if any, need
  only be carried.
- **Disarmed.** A found trap not in its safe state offers the verb `Disarm`, refused with the
  reason when the tool is not carried. The roll meets the difficulty: the trap goes to its safe
  state. It misses by less than 5: the time is spent and nothing else. It misses by 5 or more:
  the trap's harming hooks fire at once, and `whom: Front` means the member who tried.
- **Safe is silent.** None of a trap's hooks answer while it is in its safe state, so a trap
  needs no `when_state` to stop harming once disarmed.
- **Spells.** A spell in `spells` cast at the found trap makes it safe with no roll and no tool;
  the slot is spent and the spell does nothing else. This is on the road only. A spell with no
  effect of its own (a pure "knock") can be cast only at a trap that lists it. Mage Hand, not
  listed, works the ordinary `Disarm` from a distance, tool and roll as by hand: a miss by 5 or
  more springs the trap with nobody in front of it, so `Front` hits nobody and `Everyone` still
  hits everyone. Listed, it makes the trap safe with no roll as any listed spell does.

**On a placement** two more fields apply:

```ron
(id: "needle_1", kind: "base:object:needle_lock", level: 0, x: 4, y: 2,
 inside: Some("chest_2"),                                   // nested in that thing
 tune: Some((disarm_dc: Some(18), dice: Some((count: 3, sides: 6, modifier: 0)))))
```

- `inside` nests the thing in another of the same map, one level deep, standing in the same
  cell. A nested thing may not block, holds nothing, and all its hooks are `Use`: it hears the
  uses of the thing it is in. It is never drawn; it can be found only once its parent is, and
  its `Disarm` is then offered beside its parent's actions. It is gone when its parent is broken
  or removed. Any object kind may be nested, not only a trap.
- `tune` is for a trap only: `disarm_dc` replaces the kind's difficulty, and `dice` replaces the
  dice of every `Harm` its hooks roll.

**Prefabs.** The base pack ships five trap kinds to place as they are: `base:object:dart_plate`,
`base:object:needle_lock` (made to be nested), `base:object:pit`, `base:object:gas_vent` and
`base:object:blade`. The dart plate, the needle and the pit follow SRD 5.1, re-expressed; the
gas vent and the blade are Omnis's own. None lists a spell: the base pack has no spell that fits.

## What a member bears

A worn item, a condition and a feature (a race's, a background's, a class's from its level) carry
hooks that hear what their bearer does and what is done to their bearer, on the road and in a
fight.

```ron
// data/items/grasping_blade.ron
hooks: [
    (id: "grasp", on: Unequip, phase: Before, then: [Refuse("hooked:text:grasp")]),
    (id: "hum", on: Equip, phase: After, then: [Message("hooked:text:hum")], once: true),
],
```

| `on` | Answers | Before? |
|---|---|---|
| `Equip` | The bearer puts a thing on. An item's own hook hears only its own putting on | Yes |
| `Unequip` | The bearer takes a thing off. An item's own hook hears only its own taking off | Yes |
| `Cast` | The bearer casts a spell | Yes |
| `Healed`, `Hurt` | The bearer gains or loses hit points | No |
| `Down`, `Up` | The bearer falls to no hit points, or gets up | No |
| `Condition(set: true)`, `Condition(set: false)` | A condition comes to the bearer or leaves. A condition's own hook hears only its own | No |

- A bearer's hook is `Before` or `After`, never `During`. A before-hook does one thing, `Refuse`.
- It may use `Message`, `SetFlag`, `GiveGold`, `Harm`, `Heal` and `Condition`, with `whom:
  Bearer`, `Front` or `Everyone`. It has no thing, so no `when_state`, `SetState`, `Remove`,
  `Raise`, `Rewrite` or `GiveItem`.
- An item with hooks must be wearable (it has a slot). Its hooks hear only while it is worn.
- **A curse** is a before-hook on `Unequip`. It is asked at every way the worn item would leave
  its slot by the party's choice: taking it off, another item put in its place, and the last one
  given away, stowed, dropped or put in a container. A second, unworn one of the same item moves
  freely. A death's burial is not asked.
- **A gag** is a before-hook on `Cast`. It stops the spells the bearer casts on their turn and on
  the road. A reaction declared in tactics is not asked.
- `once` on a bearer's hook marks the member for good, by item, condition or feature: taking a
  blade off and on does not arm it again, and another member's first time is their own.
- The dead hear nothing. Requirements (`requires`) are the party's, as everywhere.
- A hook that heals in answer to `Healed`, or harms in answer to `Hurt`, answers itself. End the
  condition first (as the fixture's ward does) or the chain runs to the bus's depth and stops.
- "Hurt" in a fight is not heard yet: a wound from a foe is not a deed until the fight's own
  hooks are built. Healing, falling, rising, conditions and casting are heard in both.

## What the loader refuses

Every hook error names the file and the hook's id. Among them: an id not of the form, or twice in
its owner (a placement's hook may not take the id of one of its kind's); no effect or more than
eight; a `once` or anything but one `Refuse` or `Rewrite` in a before-hook; `Refuse` or `Rewrite`
in another phase; a rolled requirement; a state, verb, flag, item, rule or text key that does not
exist; a thing, a door or a cell of the map that is not there; a kind's hook that names another
thing; a cell's hook with a state, a use or an effect that needs a thing; a hook on no ground or
outside the map; a `Door` hook in a cell with no door; more hooks than the owner may hold; a
member's `on` (`Equip`, `Healed`, ...) on a thing or a cell, and `Use`, `Enter` or `Door` on a
bearer; `whom: Bearer` anywhere but a bearer's hook; a during-hook, a state or a thing's effect on
a bearer; a before-hook on anything but `Equip`, `Unequip` or `Cast`; hooks on an item with no
slot; a condition that is not defined; `Harm` outside a trap kind's hook or a bearer's; a trap
whose safe state is missing or is the one it starts in, whose tool or spell does not exist or
whose difficulty is out of range; a nested thing whose parent is missing, nested itself or in
another cell, that blocks or holds things, or whose hook hears its cell; a `tune` on a thing that
is no trap.

## Worked examples (the test fixtures)

- `crates/omnis-sim/tests/packs/hooked/data/maps/row.ron`: a ward that refuses a step while a flag
  is set, a slide that carries the party on, a plate that sets a flag once, a barred gate, a lever
  that opens a door from afar and stands two posts up.
- `crates/omnis-sim/tests/packs/hooked/data/maps/pit.ron` and the trap kinds it places
  (`data/objects/darts.ron` and its neighbours): traps of each kind of harm, ending in a fall
  nobody survives, and a needle nested in a post.
- `crates/omnis-sim/tests/packs/hooked/data/maps/shrine.ron` and the fixture's `data/items`,
  `data/conditions`, `data/races`, `data/backgrounds`, `data/classes`: a cursed blade, a gag, a
  ward that answers healing, a shrine that wards everyone, a fountain and a spring that mend,
  cords that bind whoever leads.
- `crates/omnis-sim/tests/packs/objects/data/objects/plate.ron`, `needle.ron` and the yard's
  `chest_2` with `needle_1` nested in it: a hidden plate that can be found and wedged safe, and a
  needle in a lock that can be found and eased out.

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
