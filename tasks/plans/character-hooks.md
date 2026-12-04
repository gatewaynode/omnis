# Character hooks (universal hooks, step 7)

## Context

Steps 1 to 6 of `tasks/plans/universal-hooks.md` gave hooks to object kinds, placements and
bare cells. Step 7 gives them to what a character carries: **a worn item, a condition and a
feature**, heard on the bearer's own topic (`Topic::Member`, which exists and has no hooks
today). First users: a cursed item that refuses to come off, a ward that answers when its
bearer is healed.

The owner's answers (2026-12-03), not to be re-asked:
- The cursed fixture is worn on a **slot that exists**; ring, amulet and head slots come with
  magic items as their own piece (backlog line added).
- A curse is asked at **every voluntary way** a worn item leaves its slot: unequip,
  displacement by another item, give, drop, stow, put in a container, sale. A death's burial is
  never asked.
- Character hooks **fire in a fight now** (the member deeds a fight already raises: healed,
  down, up, condition, cast). Wounds in a fight are not deeds until step 8.
- A hook may **act on its bearer**: heal, harm, set or end a condition.
- **The cast is included**: a before-hook may refuse its bearer's spell, on the road and in a
  fight.

## Design

### Data (`omnis-data`)
- `hook.rs`: one vocabulary, the loader says which owner may use what (`Owner::Bearer` added
  beside `Kind`, `Placement`, `Cell`).
  - `HookOn` gains `Equip`, `Unequip`, `Cast`, `Healed`, `Hurt`, `Condition { set: bool }`,
    `Down`, `Up`. Refused on a thing or a cell; `Use`, `Enter`, `Door` refused on a bearer.
  - `Whom::Bearer` (a bearer's hook only).
  - `HookEffect::Heal { dice, whom }` and `HookEffect::Condition { id, set, whom }`, for every
    owner (a fountain, a cursing plate), so the kinds stay one.
  - A bearer's hook: no `when_state`, no `SetState`, `Remove`, `Raise`, `Rewrite`; `Before`
    only on `Equip`, `Unequip`, `Cast`, with one `Refuse`; `once` on after.
    As built (7.1): before or after only, not during (for a member's deed the two would not
    differ; it can be opened later); no `GiveItem` (as a cell's, it has no thing to give
    from); an item with hooks must have a slot.
- `hooks: Vec<Hook>` (defaulted, left out when empty) on `Item`, `Condition`, `Feature`,
  `ClassFeature`; `MAX_HOOKS_PER_BEARER` 4.
- Cross-file checks beside `check_objects` in `content.rs`: items, conditions, text keys, and
  flags (declared, or named by an object kind as today).
- A new bad pack `packs-bad/bad-bearer-hooks` pins each new message
  (`tests/bad_packs.rs`, as `every_hook_error_is_reported`).

### Engine (`omnis-sim`)
- `hooks.rs`: `HookOwner` gains `Item(CharacterId, ItemId)`, `Condition(CharacterId,
  ConditionId)`, `Feature(CharacterId, FeatureAt)` (race, background or class, and its row).
  `HookRef.map` stays and is the party's map for these (the member is there).
- `listening(world, data, topic, of)` takes the world (three callers) and on
  `Topic::Member(id)` lists the member's worn items' hooks, their conditions', their features'
  (`omnis_rules::feature`). The item or condition a deed is about is listed even when that deed
  took it away (an after-hook on its own `Unequip`, a condition's on its own ending).
- `find` returns the hook and a carrier (thing, cell, or member with source); `answers` for a
  member's hook: the deed is its bearer's, an item's `Equip`/`Unequip` is of that item, a
  condition's `Condition` is of that condition, requirements through `objects::gate` unchanged
  (party-wide).
- The asks, `ask(world, data, actor, act)` with the member as actor:
  - `items::unequip` and `items::equip` (the displaced item's `Unequip`, then the new `Equip`);
  - one check where the last of a worn item would leave a kit, before anything is taken:
    `transfer` (give, stow), the ground's drop, a container's put-in, the sale;
  - the road's cast (`casting.rs`) and the fight's (`combat/cast.rs`).
  `combat::resolve::bury` is not asked.
  As built (7.2): `listening(world, data, topic, source)`, where `Source` is what a hearing
  began at (the thing, or the item or condition a member's deed is about); `FeatureAt` carries
  the race's, background's or class's id so `find` needs no world; `hooks/member.rs` holds the
  listing and the asks. One check, `items::from_kit`, covers give, stow, drop and put-in. The
  cast is asked in `combat/cast.rs::check`, which the road, the fight and the cast list's grey
  reason all share. A sale is not asked: only the stores sell, and stowing is asked. A
  reaction's spell (`reaction_cost`) is not asked. The fixture got its items, condition, race,
  background and class in this step (their before-hooks); 7.4 adds the rest and the map.
  As built (7.3): the mark's key names the race's or class's row as well
  (`race:<id>#<row>/<hook>`); `Heal` and `Condition` are `hooks/boon.rs`, rolled once for all
  they reach on the `object` stream; `Bearer::Member` is raised on the member's topic, so a
  hook's answering is heard there. A hook's after-answer in a fight is tested with a ward
  and a cleric's cure.
  As built (7.4): no engine change. The map is a row of seven: chest (6), shrine (5), darts
  (4), fountain (3), cords that bind whoever leads once (2), a spring that frees and mends
  everyone (1), rats (0). Fixture conditions `brimming` (answers its own healing, for the
  cap) and `doomed` (kills, then offers a healing to nobody). Tests `tests/hooks_shrine.rs`.
  As built (7.5): the name is in the log's lines and the refusal's line; a dim button on the
  member's own screen gives the hook's words alone. In a fight the gag's words are on each
  spell row and target row; the top Cast entry keeps the general reason.
- `fire.rs`: a member's carrier. `once` marks in a new `Character.hooked: BTreeSet<String>`
  (omnis-rules; key `item:<id>/<hook>`, `condition:..`, `feature:..`; left out when empty, so
  SAVE_SCHEMA stays 9). Effects: `Message`, `SetFlag`, `GiveGold`, `GiveItem` as a cell's;
  `Heal` through `party::heal`; `Condition` through `party::set_condition_id`; `Harm` through
  `harm::spring`, which learns `Whom::Bearer`. What these raise is heard one deeper, under the
  caps (depth 4, 64 signals).
- Named additively, counts unchanged (94 events, 84 rejections, 19 commands):
  `Rejection::Hook`, `Event::HookFired`, `HookMessage`, `HookRefused` gain
  `member: Option<CharacterId>` (defaulted); `deed::Bearer::Member { member }`, mapped to
  `Topic::Member` in `bus::topic_of`. The ledger (`tests/ledger.rs`) explains a member's mark.
- `event.rs` is 1070 lines: split first, in its own commit, no behaviour changed.

### Fixture and try (`crates/omnis-sim/tests/packs/hooked`, resealed by `pack seal`)
- `hooked:item:grasping_blade` (main hand): before `Unequip` refuses; after `Equip`, once, a
  line.
- `hooked:item:gag` (body): before `Cast` refuses.
- `hooked:condition:warded`: after `Healed`: a line, the ward ended, then 2 more healed (ended
  first, so it does not answer its own healing).
- `hooked:background:marked`: its feature's hook, after `Hurt`, a line.
- Map `hooked:map:shrine`: the blade and gag in a chest, a shrine (`Use`: `Condition warded`
  on everyone), a fountain (`Use`: `Heal`), a dart cell (`Harm`), a rat group for the fight.
  Captured and walked by commands as a player before it is offered.

### Client (`omnis-vector`)
- `shell/text.rs`: the hook lines name the member ("Mira: ..."); the refusal's text shows on
  the inventory and on a cast, on the road and in the fight (`labels::refused`, the dim
  entry's reason through the engine's trial).
- Nothing new on the screen: lines in the log and the fight log, reasons where refusals
  already show.

### Editing and MCP
- Items, conditions and features stay RON text (Files mode, `editor_read`/`editor_write`);
  the hook builder is step 8's.
- `omnis-mcp/src/editor_schema.rs`: `Hook::schema` offers the two new effects for a map's
  hooks, not the member kinds; `forms/hook.rs::ONS` unchanged; `schema_proof.rs` pins move.

## Steps (a commit each; red tests first, mutants on a green baseline, gate, Sentrux)
- 7.0 Split `omnis-sim/src/event.rs`.
- 7.1 Data shape, loader checks, the bad pack.
- 7.2 Owners, `listening` with the world, the asks at unequip, equip, leaving a kit, cast.
- 7.3 Firing for a member: marks, the events' member, bearer effects, in a fight; the ledger.
- 7.4 The fixture and its map; `tests/hooks_member.rs` (each ask site, each effect, the fight,
  the chain's cap on a heal that answers a heal).
- 7.5 The client's lines and reasons; `omnis-vector/tests/hooks_member.rs`.
- 7.6 MCP schema, `docs/hooks.md`, `docs/deeds.md`, `docs/api.md`, ARCHITECTURE 4.2 and 4.8,
  the code map, `tasks/acceptance/character-hooks.md`, the try path walked; the owner's try.

The plan is saved as `tasks/plans/character-hooks.md` and the sub-steps written into
`tasks/TODO.md` before 7.0.

## Said plainly (things you might not expect)
- **A `once` mark is the member's for good**: taking the item off and on does not re-arm it
  (otherwise a once-only reward is farmed). Items have no instance identity, so it is per
  member and item kind.
- **A worn item's hooks hear only while it is worn**, not while carried.
- **"Struck" works outside a fight only** until step 8 (a trap's harm); healed, down, up,
  condition and cast work in both.
- **A hook's harm in a fight** leaves a felled member's death saves to the fight's rounds.
- **A member's hooks hear only their own bearer**; requirements stay the party's.
- **A dead member's hooks are silent**, and burial takes a cursed item with the rest.
- **A cursed item can still be lost with its bearer leaving the party** (not a voluntary
  unequip; no ask there).
- Golden replays do not change (base gains no hooks).

## Verification
- `scripts/verify.sh` green and Sentrux `check_rules` (scan `crates`) after every commit; the
  simulation lints hold (no floats, no hashed maps in the sim crates).
- Sim tests on the `hooked` fixture for every ask site and effect; the two delivery mutants on
  `raise::after` still die; mutation runs per step on a green baseline.
- Client tests through the real session for the lines and reasons.
- `just qa hooked:map:shrine` captured (`--screenshot`) and walked by MCP commands before the
  sheet is handed over; the sheet says what I have not seen.
