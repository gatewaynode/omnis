# Deeds

A deed is one entry in a short list, kept for each command, of **who changed what**. It is a second
record beside the events, and it is what the signal bus carries.

This document says what a deed is, where the line between a deed and an event runs, how deeds are
made, what they are for, and what is built. The plans it comes from are
`tasks/plans/universal-hooks.md` and `tasks/plans/actions-on-the-bus.md` (owner, 2026-11-28). The
architecture's account is `ARCHITECTURE.md` §4.2 (commands, events, deeds) and §4.8 (the bus). The
events themselves are listed in `docs/api.md` §9.

Status: under construction. The section "What is built" says exactly how far it has come.

## Two records

The engine has one way in: a command is applied to the world, and what happened comes back.

| | Events | Deeds |
|---|---|---|
| What they are | The telling of what happened | The list of who changed what |
| For whom | A client: the screen, the log, a test of the rules | A hook on a thing, a mediator, an audit |
| How many kinds | 94 | A few dozen when complete |
| How many a command | As many as the telling needs (a cone of tiles, each roll) | A small fixed number |
| What they carry | String ids, numbers, roll traces; never text | The engine's own ids, the actor, the change |
| Saved | In the party's log | Not saved today |

Events are right for a client and wrong for two other needs:

- **Hooks.** A thing in the world that answers an action (a trap on a chest, a plate in the floor, a
  ward on a door) needs something small and stable to listen for: "this chest was opened", "someone
  came to stand in this cell". It should not have to pick that out of narration.
- **Mediation and fraud control.** A second machine that checks what a player's machine did (a
  multiplayer host, an audit) needs the changes that have value, each with a name on it: this
  account's party spent this much, took this item, set this flag. It does not need 94 kinds of
  telling, and it must not have to trust that it read them all.

So the events stay exactly as they are, and the deeds are a second, much smaller record. A step
forward tells several events (the party moved, time passed, the tiles now in sight) and is one
deed: the party came to stand in cell (6, 4).

## What a deed is

```rust
pub struct Deed {
    pub actor: Actor,   // who did it
    pub act: Act,       // what was done, to what
}

pub enum Actor {
    Party,                  // the party as one: a step, a door, a purchase
    Member(CharacterId),    // the member the command names: a caster, the one who strikes or repairs
    Dev,                    // a dev command: an edit no rule made
    Foe(u8),                // a group of monsters on its turn in a fight, by its stack
}

pub enum Act {
    Enter { map, level, x, y },
    Door { edge, open },
    Flag { flag, from, to },
    Gold { by },                        // copper; gained when positive, paid when negative
    Use { thing, verb, index, success },
    ObjectState { thing, state },
    ItemMoved { item, count, from, to },    // from one Holder to another
    // ... the list in "What is built"
}
```

A deed names its **subject** by the engine's own ids, as the journal does:

- a door is an `Edge { map, level, x, y, facing }`, the tile and the edge of it;
- an object is a `Thing { map, id }`, its map and its placement's id;
- where items are is a `Holder`: `Kit(member)`, `Stores`, `Ground { map, level, x, y }` (a cell's
  pile) or `Thing(thing)` (a container);
- a cell, a flag, an item and a member are named by their ids in the act.

The subject is what a topic on the bus is made from: a deed about this chest is heard by whoever
listens to this chest.

A deed says what **changed**, not how it was decided. The rolls, the difficulty and the text are in
the events. Where a change has a size, the deed has it (`Gold { by: -3800 }`, `ObjectDamaged {
amount, left }`, `Flag { from, to }`), so a reader of deeds alone can keep a ledger.

## The boundary

Not every action is a deed. The owner's words: "We need to be careful about putting all interaction
through or the event listener service could become heavy. There needs to be a clear boundary."

A change is a deed, and goes on the bus, only when **all three** hold:

1. **It matters to someone else.** It changes saved state that has value or that another party would
   see (ownership, wealth, progression, the shared world), or it is an attempt that a thing or a
   person in the world could stop.
2. **It is bounded.** It happens a small fixed number of times a command, whatever the map's size or
   how far the party sees.
3. **Its actor and its subject can be named**, so that a mediator can check them.

| A deed, on the bus | An event only |
|---|---|
| Use of an object by a verb; an object's state changed, removed, damaged, broken, repaired | `Visible` (a cone of tiles every command) |
| A door opened or shut, damaged, broken, cleared, repaired | `TimeAdvanced`, `EncounterCheck` |
| A cell entered; a map changed; a region entered | `Check` and every roll trace |
| A flag set | `Blocked`; a turn on the spot |
| Gold gained or spent; an item moved, spent or destroyed | The arithmetic inside a fight (initiative, each line of damage) |
| An approach, an opening strike, an encounter begun and cleared | Tactics, the marching order, views and queries |
| A cast, an item used, a thing equipped or taken off | Messages and lore text |
| A member healed, a condition set or ended, down, death | |
| Experience and a level gained; a rest; a trade at a service | |
| A thing noticed, and by whom | |
| The fight's five moments (attack, missile, enemy cast, wound, cast) | |

Three consequences of the rule that are easy to miss:

- **Nothing changed, no deed.** A blow that takes no hit points is told (`ObjectDamaged` with
  `amount: 0`) and is no deed. A flag set to the value it has, a purse set to what it holds: no deed.
- **An attempt is a deed even when it fails.** A failed try at a chest spent the party's time and a
  roll, and a trap could answer it, so `Use { success: false }` is raised.
- **A dev edit is a deed.** It goes through the same writers and is marked by its actor, `Dev`, so an
  audit sees it for what it is.

## How deeds are made

Each important change has **one writer**: one function that makes the change and tells its event.
That was the first piece of work (plan B, step B1): a flag (`World::set_flag`), a door's open or shut
(`apply::toggle_door`), the party's place (`apply::go`), the purse (`Party::gain`, `Party::pay`), an
object's state (`objects::edit`), a member going down and getting up (`party::down`, `party::rise`),
and the counted lists of items (`items::add_to`, `items::take_from`).

Then **each writer raises its deed where it tells its event** (the owner's choice, 2026-11-28: "Each
writer raises"; offered and not taken were deeds worked out from the events afterwards, and deeds
worked out from a comparison of the world before and after). The two lists travel together in one
value:

```rust
pub struct Told {
    pub events: Vec<Event>,
    pub deeds: Vec<Deed>,
    // and the actor of the command, private
}
```

`Told` stands where the list of events stood in every function of the engine (it reads and writes
as that list), so a writer does both in one place:

```rust
events.push(Event::Door { map, level, x, y, facing, open });
events.did(Act::Door { edge, open });
```

The actor is set from the command (`apply::actor`): the member a `Cast`, an `Attack`, a `Repair` or
an item command names, the member whose turn it is for a command in a fight, `Dev` for a dev command,
the party otherwise. Within a fight it changes hands (`Told::acting`): a member's action is the
member's; once a turn has passed, what follows (the round's end, a death save) is the party's; a
stack's turn is `Foe(stack)`; the fight's end is the party's. A reaction and what it does (the cast,
the healing, the ally who gets up) are the reactor's, on whoever's turn it answers.

Two entry points return what a command came to:

- `apply(world, data, command) -> Result<Vec<Event>, Rejection>`: the events, as it always has.
- `enact(world, data, command) -> Result<Told, Rejection>`: the events and the deeds.

A command is **all or nothing** (universal hooks, step 1): the world is kept before the command and
put back if it is refused, whenever the refusal comes. A refused command has no events and no deeds.

## What deeds are for

**The three phases of a hook.** The owner's model is before, during and after hooks on actions,
characters and objects.

- **Before.** While a command is validated and before anything changes, the attempt (a use of an
  object, a door, entering a cell, a cast, an equip) is asked about on the bus. Each listener answers
  pass, refuse (with a reason) or rewrite (another deed of the same kind in its place). The first
  refusal ends it and the command is rejected with nothing changed. The engine asks at a use of an
  object, a door and a step into a cell (universal hooks, step 5); a cast and an equip follow with
  character hooks (step 7).
- **During.** The engine's own resolution, then the effects of the during-hooks, in the same
  all-or-nothing change and the same batch of events. A during-hook adds to the action; it cannot
  refuse. A trap that should cost the party is a during-hook.
- **After.** The deed is raised on the bus once the change is made. Listeners react, and what they
  raise is queued one level deeper, under the bus's caps (depth 4, 64 signals a drain; the rest is
  dropped and counted, never a panic).

**Hooks are data** (`docs/hooks.md` is the author's reference). A pack declares a hook on an object
kind, a placement, a cell, and later an item, a condition or a feature: the deed it answers, the phase, its requirements and its effects, from a
closed vocabulary checked at load. No script runs (PRD R8). A pack's hooks are worked out from the
pack when it is loaded and are not saved; the save holds only what changes in play (a hook's `once`
mark).

**Why it stays light.** A deed with no listener costs one lookup in an ordered map for each topic in
its chain (this thing, its kind, its cell, its map, its region; eight at most). Topics are specific,
so only hooked things have listeners. A ceiling on the deeds a command may raise is pinned by a test
on the golden replays, and the cost is measured.

**Why it serves a mediator.** The list is short, each entry has an actor and a subject, and it is
proven complete: a test compares every change the journal's diff of the world sees, and every change
of gold, items and experience, against the deeds of the command that made it. A change with no deed
fails the test. That is the property an audit relies on: nothing of value moves without a deed.

**Later, designed for and not built:** a ledger of deeds kept in the save, an audit listener that
holds each account to limits, and deeds on the wire. A deed serializes and names its actor from the
start so that these are additions, not a redesign.

## What is built

As of 2026-11-28 (`omnis-sim/src/deed.rs`; tests in `crates/omnis-sim/tests/deeds.rs`).

| Piece | State |
|---|---|
| One writer for each important change (B1) | Done |
| A command is all or nothing | Done |
| The bus can be asked, and topics lie within topics (`omnis-bus`) | Done; the engine asks nothing yet |
| `Deed`, `Actor`, `Act`, `Edge`, `Thing`, `Told`; `enact` | Done |
| Deeds raised by their writers (B2) | Done: the list below. The fight's five moments wait for step 8 |
| Deeds raised on the bus after a command | Done (`raise.rs`): a deed's topic (`bus::topic_of`), the topics it is heard on outward (`raise::within`, `chain`), who hears it (`hearers`). Nobody who hears a deed can answer it until a pack's hooks exist, so the delivery itself is proven with them |
| Attempts asked before | Not yet: built with the hooks that prove each (a ward that refuses, a slide that rewrites) |
| The completeness test (B3) | Done, on every command of the engine's integration tests (`tests/ledger.rs`): the books (items, worn slots, gold, food, the bank, conditions, experience, level, spells, things found), and every change the journal writes (a door, a door's wear, a group cleared, an object, a pile, a flag) explained by a deed about the same thing. The journal's clocks, contacts and dice are off the bus |
| The ceiling of deeds a command (B3) | Pinned on the golden replays (`tests/raise.rs`): the walk 2 at most (38 deeds in 46 commands), the fight 8 at most and 15 for a member made with their kit (130 in 52) |
| The measured cost (B3) | About half a microsecond a deed that is heard and not answered, on commands of 16 to 46 microseconds (`tests/measure/snapshot.rs::deeds_cost`, 2026-11-28, this machine) |
| Hooks declared by a pack | Not yet |

Deeds raised today:

| `Act` | Raised by | Notes |
|---|---|---|
| `Enter { map, level, x, y }` | `apply::go` | A step, a portal, a climb, a retreat, the dev teleport. A turn is no deed. |
| `Door { edge, open }` | `apply::toggle_door` | By the party, by mage hand, or hung shut by a repair. |
| `Flag { flag, from, to }` | `World::set_flag` | None when the value is the one it had. |
| `Gold { by }` | `Party::gain`, `Party::pay` | In copper. None when the purse holds what it held. |
| `Use { thing, verb, index, success }` | `objects::outcome` | The try; a `once` interaction that succeeded is spent. |
| `ObjectState { thing, state }` | an interaction's `SetState` | |
| `ObjectRemoved { thing }` | an interaction's `Remove` | |
| `ObjectDamaged { thing, amount, left }` | `breaking` | None when the blow took nothing. |
| `ObjectBroken { thing }` | `breaking::shatter` | The state a break sets is in this deed, not one of its own. |
| `ObjectRepaired { thing }` | `repair::restore` | A repair by tools or the mending spell. |
| `DoorDamaged { edge, amount, left }` | `breaking` | None when the blow took nothing. |
| `DoorBroken { edge, collapsed }` | `breaking` | `collapsed`: the doorway fell in with it. |
| `DoorCleared { edge }` | `breaking::clear` | |
| `DoorRepaired { edge }` | `repair::restore` | |
| `ItemMoved { item, count, from, to }` | give, stow, take, drop, pick up, take out, put in, stash; a broken container's spill; a dead member's kit under permadeath | A taking off the ground that draws on two cells is two deeds. |
| `ItemGained { item, count, to }` | a purchase, an object's gift, a fight's spoils laid down, a new member's kit, a dev grant | Items that came from outside every holder. |
| `ItemLost { item, count, from }` | a consumable used, destroy, a sale, supplies of a repair, an item an interaction uses up, a spell's components, fragile contents of a thing that broke | |
| `Equipped { member, slot, item }` | `items::equip`; a new member's worn kit | |
| `Unequipped { member, slot, item }` | `items::unequip`, `items::drop_worn` | Also when the last of a worn item leaves the kit, before its move. |
| `ItemUsed { member, item, receiver }` | `items::use_item` | On the road and in a fight. One used up is an `ItemLost` beside it. |

| `Encounter { map, source }` | `encounter::begin`, `encounter::struck` | A group met: come upon, struck from the road, an ambush at rest. A placed group is named by its id in `source`. |
| `GroupCleared { map, group }` | `encounter::clear_once` | A group placed once, beaten or paid off. None when it was cleared already. |
| `FightBegun`, `FightEnded { outcome }` | `combat::turn` | The end is the party's deed, whoever struck last. |
| `Cast { caster, spell, points }` | `combat::cast::pay` | On the road, in a fight, as a reaction. Components are `ItemLost` before it. |
| `Rest { long }` | `rest`, a room at an inn | A rest broken by an ambush is none; the `Encounter` is. |
| `Trade { service }` | `service::settle` | First of a deal's deeds; what it cost and gave follow (`Gold`, `ItemGained`, `Food`, `Bank`, `Rest`). |
| `Food { by }` | `Party::larder` | Bought, eaten at a long rest, a new member's share, a dev edit. |
| `Bank { by }` | `Party::banked` | A deposit or a withdrawal, beside its `Gold`. |
| `Joined { member }` | `party::create_member` | The kit and what is worn follow as `ItemGained` and `Equipped`. |
| `Left { member }` | `combat::resolve::bury` | The dead under permadeath, after their kit moved to the stores. |
| `Down { member }`, `Up { member }` | `party::down`, `party::rise` | Down is the deed of the foe whose turn it was. |
| `Death { member }` | `combat::resolve::die` | |
| `Hurt { member, amount, hp }` | `hooks::harm::spring` | Hit points lost to a hook's harm (a trap): the damage taken and what is left. None when the damage came to nothing. A fight's wounds are not deeds yet (step 8). |
| `Healed { member, amount, hp }` | `party::heal` | What was really gained; none when nothing was. |
| `Condition { member, condition, applied }` | `party::set_condition_id` | None when it was already so. |
| `Experience { member, by }` | a fight's spoils, the dev edit | |
| `Level { member, level }` | training at a service, the dev edit | |
| `SpellLearned { member, spell }` | a service | |
| `Noticed { thing, by }` | `objects::notice::mark` | A hidden object found. `by` is the member with the sharpest eye (the first among equals) or the one who searched; nobody when a spell showed it, and then the deed is the caster's. The event `Noticed` carries the same `by` (step 6). |
| `Forgot { thing }` | `objects::notice::forget` | A find left untouched is hidden again: the party is `forget_tiles` squares from it or has left its map (owner, 2026-12-01). The party's deed. |
| `Hooked { bearer, hook }` | `hooks::fire` | A pack's during-hook or after-hook answered a deed. `bearer` is the `Thing` that carries it (its own hook or its kind's), the `Cell`, or the `Member` who bears it (a worn item's, a condition's or a feature's; universal hooks, step 7), in which case a `once` is spent in the member's own marks (`Character.hooked`). The deeds of what it did follow it. A `once` hook is spent with it: the journal's change to the thing, or `CellHook`, is explained by this deed. |

The item deeds are raised where each change is made, not inside the list helpers `add_to` and
`take_from`, which also serve scratch lists. What holds them to the truth is the books: the
integration tests take their `apply` from `tests/ledger.rs`, which compares what every kit, the
stores, every pile and container of the party's map, every worn slot and the purse held before a
command, with the command's deeds applied, against what they hold after it. The books hold the food, the bank balance and each member's conditions, experience,
level and known spells as well, and the hidden objects found.

Not yet deeds, and on the list: the fight's five moments (step 8 of the hooks plan moves them). Also not yet deeds: the dev commands other than gold,
food, flag, items, experience and teleport (a dev edit of hit points, a score or a monster is no deed
yet), hit points lost (a wound is told, not raised), and spell points restored by a rest.

**Where a deed is heard.** After a command's rules have run and before the party looks, each deed
that anyone hears is raised as `Signal::Deed { deed, map }`, `map` being where the party stood when
the command began. Its topic is what it was done to, and it is heard there first and then outward:

| Deed | Raised on | Then |
|---|---|---|
| `Use`, `ObjectState`, `ObjectRemoved`, `ObjectDamaged`, `ObjectBroken`, `ObjectRepaired`, `Noticed`, `Forgot`, a thing's `Hooked` | `Thing` | its `Kind`, its `Cell`, its `Map`, its `Region` |
| `Door`, `DoorDamaged`, `DoorBroken`, `DoorCleared`, `DoorRepaired` | `Edge` | its tile's `Cell`, `Map`, `Region` |
| `Enter`, a cell's `Hooked` | `Cell` | `Map`, `Region` |
| A member's (a member's `Hooked`, `Equipped`, `Unequipped`, `ItemUsed`, `Cast`, `Joined`, `Left`, `Down`, `Up`, `Death`, `Hurt`, `Healed`, `Condition`, `Experience`, `Level`, `SpellLearned`) | `Member` | the `Map` the party stands in, its `Region` |
| The party's own (`ItemMoved`, `ItemGained`, `ItemLost`, `Encounter`, `GroupCleared`, `FightBegun`, `FightEnded`, `Rest`, `Trade`, `Food`, `Bank`, `Flag`, `Gold`) | the `Map` the party stands in | its `Region` |

On each topic the saved subscribers hear first, then the hooks the pack declares there
(`hooks::listening`; they are worked out from the data and never saved). A deed's during-hooks
answer first, in that order, then the deed is delivered on the bus and its after-hooks answer. A
hook that answers raises `Hooked` and then the deeds of what it does, into the same list; those are
heard in their turn, one deeper than the deed the hook answered. The command's own deeds are always
heard. A hook's deed deeper than the bus's depth (4), or past the bus's count (64) of hooks' deeds
heard in one command, is done and not heard, and the command tells how many (`SignalsDropped`): two
hooks that set each other off end there. A deed nobody hears costs the look along its chain and
nothing else.

## Open points

- **An item deed is the map's, not the holder's.** Items moved, gained and lost are raised on the
  map the party stands in, whatever kit or container held them. A hook on a container or a bearer
  hearing them is step 7's question.

- **A foe is named by its stack.** `Actor::Foe(stack)` is the stack's place in the fight, which means
  nothing once the fight is over. A mediator that keeps deeds needs the fight they belong to.
- **An approach and an opening strike have no deed of their own.** `Encounter` is raised for both; how
  the group was met is in the events.
- **The ids are the engine's own.** They are cheap and make good topics, and they are not stable when
  a pack changes. A deed on the wire or in a saved ledger needs string ids, as the events have.
- **`Party` is a coarse actor.** With one party it is enough. For more than one, the actor must say
  which party, or which account.
- **Tier 2 does not carry deeds.** A JSON client gets the events only; `enact` is Rust (Tier 1) for
  now.
- **A rewrite is checked once.** A hook that rewrites a deed into one that another hook would rewrite
  again is not followed further; the second form stands or is refused.
