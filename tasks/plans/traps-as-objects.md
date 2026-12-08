# Traps as objects (universal hooks, step 8, first piece)

## Context

Step 7 (character hooks) is accepted. Step 8 holds three pieces; the owner chose this one first
(2026-12-07) because it is what an author uses while building the real setting. The other two
(the fight on the same hooks; monsters meet the world) keep their place under step 8 and get
their own plans.

Today a "trap" is any hook that harms: on a bare cell, on a chest's own hook, or on the one
plate kind. Only the plate can be found, and it is made safe with no roll. There is no tool, no
risk, no prefab, and hooks are typed as RON text in the editor.

The owner's answers (2026-12-07), not to be re-asked:
- **Disarm**: the trap names its skill and DC; the party's best member rolls. A miss by less
  than 5 costs the time only; a miss by 5 or more springs the trap on the member who tried.
- **Spells**: a trap lists spells; one cast at the trap makes it safe with no roll and no tool
  (the slot is spent). Mage Hand works the ordinary disarm at a distance, roll and tool as by hand.
- **Prefabs**: object kinds in the base pack, a placed one stays linked to its kind, and the
  editor has "make my own copy" into the author's pack.
- **Nesting**: an object may be attached to one parent thing (one level deep) or stand in a
  cell as today. Nested, it draws nothing, hears what is done to its parent, and is found
  against its own difficulty; once found, its disarm shows among the parent's actions.
- **Harm only in a trap object**: the loader refuses `Harm` in a cell's hook, a placement's
  hook and a non-trap kind's hook. What a member bears (a cursed item) is unaffected.

## Design

### Data (`omnis-data`)
- `object.rs`: `ObjectKind.trap: Option<Trap>` (defaulted, left out when none).
  ```ron
  trap: Some((
      find: Some(14),                  // hidden by default at this difficulty; None = in plain sight
      safe: "safe",                    // the state a disarm leaves; its harm is silent in it
      disarm: Some((                   // None = cannot be disarmed (a lava floor)
          skill: SleightOfHand, dc: 13,
          tool: Some("base:item:thieves_tools"),   // optional
          spells: [],                  // spell ids that disarm when cast at it
          minutes: 5,
      )),
  )),
  ```
  New `Verb::Disarm` (the 14th verb). Shape checks beside `check_interaction`; cross-file
  checks in `object/check.rs::check_objects` (tool item and spells exist; it gains the spells).
- `placement.rs`: `Placement.inside: Option<String>` (a thing of the same map, itself not
  nested, in the same cell; the nested kind may not block and has no container) and
  `Placement.tune: Option<Tune { disarm_dc, dice }>` for a trap (`hidden` already overrides
  `find`). `ResolvedPlacement` carries the resolved find DC, disarm and parent.
- `hook.rs::Hook::problems`: `Harm` allowed only for `Owner::Kind` of a trap kind and
  `Owner::Bearer`. The stale message at `hook.rs:366` ("only Equip, Unequip and Cast are
  asked") is corrected in passing.
- Bad pack `packs-bad/bad-traps` pins each new message (`tests/bad_packs.rs`).

### Engine (`omnis-sim`)
- New `objects/trap.rs` (disarm and its outcome), reusing `outcome::gate` (the tool, as
  `Refusal::Lacks`), `checks::best` and `checks::roll`, `outcome::advance`.
  - Offered: a found trap that is not in its safe state offers `Disarm` in `act::choices` and
    the view; `act::admit` gives the why-not as for any use (so the dim reason is free).
  - Pass: state set to `safe`, `ObjectUsed { verb: Disarm, success: true }`, the deed.
  - Miss by under 5: time spent, the kind's failure text.
  - Miss by 5 or more: the trap's harming hooks fire now, with the member who tried as the
    one hit where the hook says `Front` (`harm::aimed` already takes a named member for
    `Bearer`; the same parameter). `once` is marked as for any firing.
- Safe is silent: `hooks.rs::placed` skips a trap's hooks while it is in its safe state (this
  replaces `when_state: Some("armed")`, whose timing trips authors).
- Nesting: `hooks::listening` on a thing's topic also lists the `Use` hooks of the things
  nested in it; `objects_view` puts a found nested thing's actions under its parent, each with
  the child's id (the command is the same `Act { object, verb }`). `notice.rs` needs no
  change: the nested thing is a hidden thing in its parent's cell. A parent removed or broken
  takes its nested things' hooks with it.
- Spells: `targets.rs` lists a found, armed trap as a target of a spell it names;
  `casting.rs` (road) and `combat/cast.rs` make it safe in place of the spell's usual effect.
  `utility.rs::HAND` gains `Disarm`.
- Counts stay: 94 events, 84 rejections, 19 commands, SAVE_SCHEMA 9, protocol 2 (a verb is
  added; `docs/api.md` changelog). If the build shows an event is needed, I say so then.

### Content
- `packs/base/data/objects/` (new): the prefabs `dart_plate`, `needle_lock` (made to nest),
  `pit`, `gas_vent`, `blade` (five to start), their texts; base resealed. Nothing places them,
  so golden replays do not move.
- Fixtures: `objects` (the plate becomes a trap kind with a DC and a tool; `chest_2`'s needle
  a nested trap), `hooked` (`pit`'s five cell traps and its needle, `shrine`'s darts become
  trap objects; one trap that lists a fixture spell), resealed. The frozen `test` pack is
  checked for harm hooks first; it predates hooks, so I expect none. If it has one I stop and ask.

### Editor and MCP (`omnis-vector`, `omnis-mcp`)
- Splits first, no behaviour changed: `editor/mod.rs` (992), `editor/forms.rs` (915),
  `shell/editor.rs` (928), `screen/mod.rs` (912), `tests/editor_forms.rs` (1086).
- The object form gains `inside`, `hidden`, the disarm DC and the dice; moving or removing a
  parent takes its nested things along.
- A trap palette (the trap kinds, in a picker modal), "make my own copy" (copies the kind's
  file into the author's pack under a new id through `edit/files.rs`, reseals, re-points).
- The hook builder: `editor/form.rs` learns rows whose fields follow the row's kind;
  `forms/hook.rs` builds `requires` and `then` from rows; an object's hooks become a list
  that opens the same builder. A trap form for a trap kind in the author's own pack (find,
  disarm, its hooks through the builder), since only a trap kind may harm.
- `editor_schema.rs`: the placement's new fields, `Disarm`, the trap; `schema_proof.rs` pins.

## Steps (a commit each; red tests first, mutants on a green baseline, gate, Sentrux)

**Part A, the engine. Try 1.**
- A1 Data: `Trap`, `Verb::Disarm`, `inside`, `tune`, the harm rule, the checks, the bad pack;
  fixtures converted in the same commit (the loader would refuse them otherwise).
  As built (A1): the harm rule and the fixture conversions are not in A1. The step traps
  are converted in A2, the needles and the loader's refusal in A3 (a needle needs nesting).
- A2 Disarm: offer, admit, the three outcomes, safe is silent; `tests/traps.rs`.
- A3 Nesting: the parent's uses heard, the view, removal; the yard's needle.
  As built (A3): the loader's harm rule landed here with the fixture conversions. Added: a
  nested thing's hooks must all be `Use` (the loader says so), since one that hears its cell
  would never fire. A nested thing is out of reach until its parent is found.
- A4 Spells and Mage Hand.
  As built (A4): road only (a fight has no things to aim at, so `combat/cast.rs` only learns
  castability). A spell with no effect of its own is castable on the road when a trap lists
  it, and only at such a trap. A trap that lists Mage Hand itself needs no roll from it.
- A5 Base prefabs; client lines and the parent's action list (`omnis-vector/tests/traps.rs`);
  MCP schema; `docs/hooks.md`, `docs/api.md`, ARCHITECTURE 4.8; sheet
  `tasks/acceptance/traps.md` on the yard and the shrine (joined by the passage).

**Part B, placing. Try 2.** B0 the splits. B1 the object form's fields and nested things
moving with their parent. B2 the trap palette and "make my own copy".

**Part C, building. Try 3.** C1 the form model's kinded rows. C2 the hook builder on a cell's
hook and an object's hooks. C3 the trap form.

Before B2 and before C2 I ask where each new piece stands on the screen, when it goes and what
draws the eye (LESSONS 2026-12-01), then build.

The plan is saved as `tasks/plans/traps-as-objects.md` and the steps written into
`tasks/TODO.md` under step 8 before A1.

## Said plainly (things you might not expect)
- **Every map with harm on a cell or a chest's own hook stops loading** until it is rebuilt
  with trap objects. That is the rule you chose; I convert the fixtures. Your own pack
  `packs/the_lower_kingdoms` is checked and, if it has any, I tell you which and do not touch it.
- **Only `Harm` is held to trap objects.** A cell that binds (the shrine's cords), heals or
  refuses a step still loads as a bare hook and cannot be found or disarmed.
- **A trap with no tool named needs none; there is no tool proficiency** in the engine. The
  tool is carried by the party or not, and the best roller need not be the one holding it.
- **A sprung disarm hits the one who tried**, not whoever leads. Through Mage Hand nobody is
  "the one who tried": a hook aimed at `Front` hits nobody, one aimed at `Everyone` still does.
- **A listed spell cast at a trap only disarms**; its usual effect does not also happen.
- **The base pack has no spell that fits** (no Knock, no Dispel). The prefabs list none; the
  fixture has its own spell for the test. Adding base spells is yours to ask for.
- **A found trap left alone is forgotten** 10 squares on, as any find, and must be found again;
  a disarmed one is never forgotten.
- **A nested trap is found by the same noticing and searching as a thing in the cell.** There
  is no separate "examine the chest for traps" action.
- **The editor is three tries, not one**, and Part C changes how every form's repeated rows
  are held; it is the riskiest part.

## Verification
- `scripts/verify.sh` green and Sentrux `check_rules` (scan `crates`) after every commit; the
  simulation lints hold.
- Sim tests on the fixtures for each outcome (pass, near miss, sprung, no tool, safe is
  silent, nested open springs, nested found and disarmed from the parent, spell, Mage Hand,
  each loader refusal); mutation runs per step.
- Client tests through the real session; `just qa hooked:map:shrine` and the yard captured
  with `--screenshot` and walked by MCP commands before each sheet. If the dev socket fails
  again as on 2026-12-04, I find out why before handing the sheet over.
