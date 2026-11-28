# The important actions on the bus (Plan B)

Approved by the owner in plan mode, 2026-11-28. Built interleaved with Plan A
(`tasks/plans/universal-hooks.md`), which holds the context, the phases, the steps' order and the
"said plainly" list. Steps B1 to B3 here are steps 3 and 4 there.

## The boundary

Two records, kept apart:
- **Events** (88 today) stay what they are: the telling of what happened, for clients, with every roll.
- **Deeds** are new and few: what the bus carries. A deed is a closed, serializable value that names
  an **actor**, a **subject** and **what changes**.

An action is a deed, and on the bus, only when all three hold:
1. **It matters to someone else.** It changes saved state that has value or that another party would
   see (ownership, wealth, progression, the shared world), or it is an attempt that a thing or a person
   in the world could stop.
2. **It is bounded.** It happens a small fixed number of times a command, whatever the map's size or
   how far the party sees.
3. **It has a named actor and subject** that a mediator can check (a member, a placement, a door edge,
   a cell, a flag).

| On the bus (deeds) | Off the bus (events only) |
|---|---|
| Use of an object (verb), object state changed, removed, damaged, broken, repaired | `Visible` (a cone of tiles every command) |
| Door opened or shut, damaged, broken, cleared, repaired | `TimeAdvanced`, `EncounterCheck` |
| Enter a cell; change map; enter a region (there today) | `Check` and every roll trace |
| Flag set | `Blocked`, a turn on the spot |
| Gold gained or spent; item moved, spent, destroyed | The arithmetic inside a fight (initiative, each damage line) |
| Approach, opening strike, encounter begun and cleared | Tactics edits, party order, views and queries |
| Cast, item used, equip and unequip | Messages and lore text |
| Healed, condition set or ended, down, death | |
| Experience and level gained; rest taken; a trade at a service | |
| Noticed (who, what) | |
| The fight's five cues (attack, missile, enemy cast, wound, cast) | |

Dev commands go through the same writers, so they produce deeds marked with a `Dev` cause.

Why this serves mediation and fraud control: a mediator needs a short list per command of who changed
what of value, not 88 kinds of narration. The test in step 4 makes the list complete: every change the
journal's world diff sees must be explained by a deed.

Why it stays light: a raise with no subscriber is one ordered-map lookup per topic in its chain.
Topics are specific (this cell, this placement, this member), so only hooked things have subscribers.
Step 4 pins a ceiling of deeds per command on the golden replays and measures the cost.

## Steps

**B1. One writer for each change (step 3 above).** One family a commit. Each gets a single function
that makes the change, pushes its event and returns its deed; every other writer is moved onto it.
Proven the way M8 moved calls onto the bus: the event lists of the golden replays and the object tests
are compared before and after, and must be identical except where said.
- Flags (`objects/outcome.rs`, `dev.rs`): a new `FlagChanged` event, since there is none.
- Doors: `repair::restore` stops toggling a door directly.
- Object state: `objects::edit` stays the writer; the `once` mark and each meaning get their deed.
- Movement: the five writers of the party's place become one.
- Gold, then items (moved, spent, destroyed).
- Progression (experience, level) and down and death.

**B2. Raise (step 4).** Each writer raises its deed after; each attempt (a verb on an object, a door,
entering a cell, a cast, an equip) is asked before, inside validation. With no hooks in a pack the
events of every existing test are unchanged.

**B3. Complete and light (step 4).**
- *Complete*: over the golden walk and fight replays and the object tests, every change in the
  journal's world diff (`journal.rs::Change`) and every change of gold, items and experience is
  matched to a deed of that command. A change with no deed fails the test. This is the property a
  mediator relies on.
- *Light*: a pinned ceiling of deeds per command on those replays (expected under 8), and a measured
  cost per command with no hooks, reported as a number before and after.

**Not built now, and designed for:** a ledger kept in the save, an audit subscriber that enforces
limits per account, and anything on the wire. A deed is serializable and names its actor from the
start, so those are additions when multiplayer is planned (W4), not a redesign.
