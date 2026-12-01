# Universal hooks: before, during and after (Plan A)

Approved by the owner in plan mode, 2026-11-28. Built interleaved with Plan B
(`tasks/plans/actions-on-the-bus.md`), which holds the boundary of what the bus carries and steps 3
and 4 below.

## Context


The owner (2026-11-28): "Normally I like a system where we have before, during and after hooks on
actions, characters and objects." Then: "Before hooks may refuse or rewrite. Interactions with objects
should be bus events ... We need to be careful about putting all interaction though or the event
listener service could become heavy. There needs to be a clear boundary where we want
object/person/world actions on the bus, our considerations are for future multiplayer mediation and
fraud control."

What exists today (surveyed, with file references in the survey notes):
- `apply(world, data, command) -> Result<Vec<Event>, Rejection>` is the one way in
  (`omnis-sim/src/apply.rs:21`). Events are a log for clients; nothing in the engine listens to them.
- The bus (`omnis-bus`, 131 lines) delivers a `&Signal` to subscribers in order and returns nothing:
  no refusal, no rewrite. Two topics (`Region`, `Battle`), two subscribers (`Reconcile`, `Reactions`).
  No engine code raises a nested signal.
- One real before-hook: a member's reaction rewrites the attack roll through a `&mut AttackRoll`
  lent to the fight's host (`combat/reaction.rs`). The monsters' shield does the same by direct calls
  that bypass the bus (`combat/monster_cast.rs`).
- Objects answer only a party verb, by `requires` and `effects` (`omnis-data/src/object.rs`). No traps,
  no hooks on a cell, no link between objects except a flag.
- **The stated rule "validated in full before anything changes" is not true today.** A
  `Rejection::Rule` can come back after the party moved, a spell was paid for, a fight turn was
  half resolved or a rest stored its rolls, and nothing is restored.
- Several important changes have no single writer or no event: flags (no event at all), door
  open/shut (a repair hangs a door shut silently), movement (five writers), gold (five), items (six).

The owner's answers (2026-11-28):
- A **during** hook adds effects that land with the action, in the same all-or-nothing change.
  Replacing what an action does is a before-rewrite.
- **Entering a cell is on the bus**, by the destination cell's topic only.
- First users to build and prove against, all four: **traps, plates and linked objects; noticing (for
  the reticle); character hooks; combat on the same hooks.**

This reverses the 2026-10-06 note "veto and ordering phases: not designed now"
(`tasks/knowledge/horizons.md`, ARCHITECTURE §4.8 "Not in the design"). The owner's direction above is
the authority; the documents are changed in the last step and flagged in the commit.

### Phases
- **Before**: asked while the command is validated, before anything changes. Subscribers are called in
  order with the deed; each answers **pass**, **refuse** (a reason) or **rewrite** (a deed of the same
  kind, checked again once). The first refusal ends it and the command is rejected with nothing
  changed. Dice here roll on a copy of the stream, as validation does today.
- **During**: the engine's own resolution, then the during-hooks' effects, all in one change and one
  event batch. A during-hook cannot refuse.
- **After**: the bus as it is now. Subscribers react; what they raise is queued one level deeper, under
  the existing caps (depth 4, 64 signals a drain, the rest dropped and counted).

### Mechanism
- `omnis-bus` gains `enum Verdict<S> { Pass, Refuse(R), Rewrite(S) }`, `Host::judge(&mut self, to,
  &Signal) -> Verdict` (default: pass) and `pub fn ask(host, signal) -> Result<Signal, R>`. `drain` and
  `deliver` are unchanged, so today's subscribers and their tests stand.
- `Host::parent(topic)` (the hierarchy already designed in §4.8): this thing, then its kind, then its
  cell, its map, its region. Most specific first, at most 8 levels.
- `omnis-sim/src/bus.rs`: `Deed`, `Phase`, the new topics (`Thing(map, id)`, `Kind(id)`,
  `Cell(map, level, x, y)`, `Edge(door key)`, `Member(CharacterId)`, `Map`, plus `Region` and
  `Battle`), and `Subscriber::Hook(HookRef)`.
- **Pack hooks are not saved subscriptions.** They are an index built from the pack at load
  (`Data.hooks`), asked after the saved, built-in subscribers. The save holds only what changes at run
  time (a hook's `once` mark). This keeps saves small, leaves `World.bus` and the golden fingerprints
  alone, and avoids the remap's habit of dropping region subscriptions (`save/remap.rs:556`).

### Hooks as data
One shape, reusing the object vocabulary (`Requirement`, `Effect`, `when_state`, `once`):

```ron
hooks: [(
    id: "spring",
    on: Use(Open),            // a deed kind; a verb where the kind has one
    phase: During,            // Before | During | After
    when_state: Some("closed"),
    requires: [],             // the object Requirement list, unchanged
    then: [Harm(dice: "2d6", kind: Piercing, save: Some((Dexterity, 13))), Message("trap.darts")],
    once: true,
)]
```

- Declared on an object kind, a placement, a cell of a map, and (step 7) an item, a condition and a
  feature, which hook their bearer.
- `then` is the object `Effect` list plus: `Refuse(text key)` and `Rewrite(..)` (before only), `Raise`
  (a deed on another named thing: set its state, open or shut a door, use it by a verb) and `Harm`
  (damage to the actor's party, with an optional save).
- No script. Hooks are data in a closed vocabulary, checked at load: a known target, an effect legal in
  its phase, limits (16 hooks a kind, 4 a cell). PRD R8 (no code in mods) is untouched. The Rhai
  `Script` profile stays designed and unbuilt.

### Steps (one or more commits each; red tests first, mutation checks, gate, Sentrux)

1. **A command is all or nothing.** `apply` restores the world when it returns an error, so the
   documented rule becomes true. Measured first (the cost of the snapshot on the largest fixture, with
   the log left out of the copy), then built. Tests: each path the survey found (a step into a broken
   encounter rule, a climb, a fight turn, a cast, a rest) leaves `world == before`.
2. **The bus can be asked.** `Verdict`, `judge`, `ask`, `parent` in `omnis-bus`, with unit tests:
   order, the first refusal stops, a rewrite is seen by later subscribers, one re-check, the chain's cap.
3. **One writer for each important change (Plan B, step B1).**
4. **Deeds raised, and the list proven complete (Plan B, steps B2 and B3).**
5. **Hooks on things: traps, plates, linked objects.** The data shape, the loader's checks, the
   `Hook` subscriber. Fixtures in `crates/omnis-sim/tests/packs/objects`: a pressure plate (after
   Enter on a cell), a trapped chest (during Open), a lever that opens the gate directly (after, by
   `Raise`), a warded door that refuses (before), a slide that sends the party on (before-rewrite of
   Enter), a plate that fires once. The client's collision mirror reads which cells and edges are
   hooked from a view, so it does not walk the party into a refusal. Acceptance sheet for the owner's
   try in the QA yard.
6. **Noticing.** `Event::Noticed` names the member who noticed; a `Noticed` deed is raised after. The
   client's part (the reticle leaves the mouse for the thing while that member's text shows) is the
   proof on screen and gets its own acceptance sheet.
7. **Character hooks.** Hooks carried by an equipped item, a condition and a feature, on the bearer's
   topic, outside a fight: equip and unequip, healed, condition set, struck. Fixtures: a cursed ring
   that refuses to come off, a ward that answers when its bearer is healed.
8. **Combat on the same hooks.** The five cues become deeds; a member's reaction and the monsters'
   shield both answer a before-ask that rewrites the roll, and the two mechanisms become one. The dice
   convention is made one (a probe rolls on a copy).
   **Added by the owner, 2026-11-30 (a backlog requirement of this step; "pretty comprehensive",
   "a big set of features, but likely necessary"; to be planned in plan mode before it is built):
   monsters meet the world as the party does.** The owner noticed that rats closing in a fight did
   not spring the traps they crossed. The owner's words: "interesting tricks like taunting monsters
   through trap fields or pushing them into their own traps with spells or shoves are exactly the
   kinds of interesting tactical choices we want to expose to players"; "Monsters, both individuals
   and mobs are going to need to be processed by the world in the same way as the party, with movement
   crossing squares having the same sorts of hooks."
   - **Monsters' movement crosses squares.** An individual or a mob that advances, is drawn on
     (a taunt), is pushed (a spell, a shove) or retreats raises the same entering deed for each square
     it crosses, heard by the same before, during and after hooks as the party's step. Today a fight
     has one distance per stack and no cells (the owner's earlier decision for combat in feet): the
     plan must say how a stack's distance maps onto the squares between it and the party, or what
     replaces it.
   - **A hook's harm can land on monsters.** `Harm` hits party members only today (`Whom::Everyone`,
     `Front`); it must hit whoever sprang it, a stack or one of its number, with their saves, their
     defenses and their lines in the fight log.
   - **Traps become full objects**, with a **builder and a faction**. A group that knows of a trap and
     is able to avoid it crosses without springing it (its own lair's traps, at the least).
   - **Forced movement negates that.** One pushed into a trap by a spell or a shove springs it,
     known or not.
   - **The party gets the same escape.** A party that has detected a trap may avoid it when crossing
     the square, as a third way beside disarming it and springing it.
   - Questions the plan must put to the owner (mine, not answered): whether a trap sprung by monsters
     is spent for the party; what "able to avoid" asks of a group (its kind, a check, its size); how
     the party chooses to avoid (asked at the step, or a standing choice); whether a taunt is a new
     action or an existing one; how this meets the hidden plate and trapped chest of 5.7, which are
     hooks on things and cells today and would become these trap objects.

   **Added by the owner, 2026-12-01 (a requirement; not planned, not started): a hook builder,
   prefabricated hooks, and a trap's disarming.** The owner's words: "We'll need some sort of hook
   builder and a set of prefabricated hooks like non-object traps. Traps will also need a DC for
   disarm and a field for special tools needed to disarm (thieves disarm kit, carpentry kit,
   certain spells, etc) but not all traps will need the special tools so it should be optional."
   - **A hook builder**: the editor builds a hook's `requires` and `then` from controls, where
     5.6 has them typed as text in the pack's form.
   - **Prefabricated hooks**: a set an author picks from.
   - **Decided by the owner, 2026-12-01, after the note that only a thing can be hidden, found
     and worked: "change that to all traps are objects and we can deal with that in step 8."**
     There is no trap that is not an object; a prefabricated trap is an object. This requirement
     is step 8's, with the trap objects above, and does not come before step 6.
   - **A trap has a disarm difficulty**, and **optionally** what is needed to disarm it: a tool
     (a thieves' kit, a carpenter's kit) or certain spells. A trap with none named needs none.
   - Questions the plan must put to the owner (mine, not answered): where prefabs live (the base
     pack's data, so a pack may add its own, or the editor's); whether a placed prefab is a copy
     or stays linked to its source; which skill the disarm rolls and what a failed try does
     (springs it, or nothing); whether "certain spells" disarm by being cast at the trap or stand
     in for the tool; how this joins the trap objects with a builder and a faction above.

9. **Documents and report**: ARCHITECTURE §4.2 and §4.8, `docs/api.md`, `horizons.md` (the veto note
   closed), the code map, the pack authoring notes for hooks, continuity.

## Verification
- The gate (`scripts/verify.sh`) green after every commit; Sentrux `check_rules`; the simulation lints
  (no floats, no hashing) hold for all of it.
- Golden replays (`crates/omnis-sim/tests/replays`) unchanged through steps 1 to 7.
- `crates/omnis-mcp/tests/api_doc.rs` pins the counts in the documents; they move together with the
  code.
- The owner's tries: step 5 (walk the QA yard: the plate, the trapped chest, the lever and gate, the
  warded door) and step 6 (the reticle), each with a sheet under `tasks/acceptance/`.

## Said plainly (things you might not expect)

- **Step 1 changes the engine's behaviour on a bad rule.** Today a pack's broken formula can leave the
  party moved and the command "rejected". After step 1 it leaves nothing changed. Every command pays
  for a snapshot; I will give you the measured cost before building it, and stop if it is not small.
- **Step 8 changes the golden fight replay.** Making the reactions' dice follow one convention shifts
  the combat stream, so that replay is re-baselined and fights from an old seed play out differently.
  Saves are not affected. If you would rather keep the stream as it is, the two conventions stay and
  step 8 only moves the calls.
- **A repaired door will now tell of being shut** (a `Door` event where there was none).
- **Counts move**: events 88 to 89 at least (`FlagChanged`), rejections 83 to 84 (refused by a hook).
  Added events do not bump the protocol; `Noticed` gains a field, which clients must already ignore.
- **Save schema**: I expect it to stay 9 (a hook's `once` mark is a new field that defaults to empty).
  If a step needs a held value that cannot default, the schema moves and I will say so in that step.
- **A hook cannot run code**, cannot refuse during or after, and a chain of hooks is cut at depth 4 and
  64 signals with `SignalsDropped`, as the bus does now. A pack can write a loop; it ends at the cap.
- **A refusal by a hook is a rejection, not a failed attempt**: no time passes and no roll is kept. A
  trap that should cost the party is a during-hook, not a before-hook.
- **A rewrite is checked once.** A hook that rewrites a deed into one that another hook rewrites again
  is not followed further; the second form stands or is refused.
- **Size.** This is nine steps and several sessions. Steps 1 to 4 show nothing on screen; the first
  thing you can try is step 5.
- **Not in these plans**: scripts, held (deferred) signals, a saved ledger, the ecosystem's and the
  story engine's use of the bus (M10, M11). They build on this and keep their own plans.
