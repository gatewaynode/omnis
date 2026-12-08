# Detect traps, Expertise and tool proficiency (step 8, from Try 1)

## Context

At Try 1 of traps as objects the owner reported: "No 'detect traps' option is present, there
should be one when passive tests fail so the rogue characters can use talents." Today the only
active look is "Search here" (Investigation), Expertise is a name on the rogue that changes no
roll, and thieves' tools are only an item that must be carried.

The owner's answers (2026-12-08):

- **Detect traps**: a separate action beside "Search here"; always offered; the engine picks
  the best member; reach is the party's cell and the faced cell; Search keeps finding traps too.
- **Expertise**: the SRD's, at rogue levels 1 and 6. Reliable Talent (level 11) is the next
  rogue piece, written down, not built.
- **Tool proficiency**: built now; the base traps' disarm becomes the SRD's Dexterity check
  using thieves' tools.
- **Where picks are made**: a row "Expertise (pick 2)" under Skills on Create Party; on the
  character sheet for old saves' rogues, the qa party and level 6.

The same try's other report (a disarm tried by default) is already fixed in the tree, gate
green at 1821, uncommitted. **Step 0 commits it** so every step below diffs cleanly.

## Defaults I chose (say at approval if any is wrong)

1. **Pip in `just qa` is left without picks**: he owes 2, so the sheet's picking is what you
   try. (`crates/omnis-vector/src/party.rs` unchanged.)
2. **Detect traps takes 10 minutes**, as Search does, under its own rule `detect_traps_minutes`.
3. **Sheet picks are permanent, so they are confirmed**: toggles, then a "Take expertise"
   button. A click on a toggle commits nothing.
4. **Fixture `hooked` gains one tool-form trap kind and one small new map** (version bump;
   existing maps do not move), so the tool form is tested on a fixture, not on the base pack
   alone. Fixtures keep the Sleight of Hand form elsewhere; both forms stay valid data.
5. **A draft may leave Expertise unpicked** (the member then owes it): old drafts, MCP
   `party_create` and every existing rogue test stay valid. The Create Party *screen* insists
   on the picks; the engine does not.
6. **Detect traps rolls Wisdom (Perception)** against the trap's find difficulty, as the SRD
   has an active look for a trap.

## Shapes

- `omnis-data/src/terms.rs`: `enum Proficiency { Skill(Skill), Tool(String) }` (tool by its
  item id).
- `Character.expertise: BTreeSet<Proficiency>`, serde default and left out when empty (as
  `hooked`): `SAVE_SCHEMA` stays 9, old saves' fingerprints do not move.
- Tools are **derived**, never stored: `Class.tools` and `Background.tools` (`Vec<String>`,
  left out when empty; loader requires each to be an item). `rogue.ron`: `tools:
  ["base:item:thieves_tools"]`.
- `ClassFeature.grants: Vec<Grant>`, `enum Grant { Expertise { picks: u8 } }` (open for later
  choices). `rogue.ron`: Expertise at level 1 and a new line at level 6, each
  `grants: [Expertise(picks: 2)]`.
- **Owed picks are derived**: grants up to the member's level, minus picks made that are still
  proficiencies. An old save's rogue owes 2 with no migration.
- Disarm, tool form, beside the skill form:
  `disarm: Some((ability: Some(Dexterity), dc: 15, tool: Some("base:item:thieves_tools"), ..))`.
  `Disarm.skill` becomes optional through a small serde adapter so `skill: SleightOfHand`
  still reads in the six fixture files; exactly one of `skill` and `ability`.
  New `Requirement::Tool { tool, ability, dc }`; `CheckKind::Tool { ability, tool }` (so
  `CheckKind` loses `Copy`; fallback `Tool(Ability)` if the ripple is wide).
- One place answers "how many times proficiency": new `omnis-rules/src/proficiency.rs`
  (`tools`, `proficiencies`, `times` 0/1/2, `check_bonus`, `expertise_owed`,
  `expertise_open`, `pick_expertise -> Result<(), PickFault>`). `stats::check`,
  `skill_bonus`, `passive` and `checks::best` all go through it; `CheckSpec { with:
  Option<Proficiency>, ability, mode }`.
- API, additive (protocol stays 2): `Command::DetectTraps` (word `detect-traps`),
  `Event::TrapsSought { member, roll }`, `Notice::Detect`, `PartyCommand::Pick { member,
  pick: Pick::Expertise(..) }`, `Rejection::Pick(PickFault)`. Counts become 20 commands, 95
  events, 85 rejections (api.md, ARCHITECTURE.md, code-map, `omnis-mcp/tests/api_doc.rs`).

## Steps (one commit each, red tests first, gate green after each)

0. **Commit the disarm fix** already in the tree (8 files).
1. **Detect traps, engine.** `objects/notice.rs`: pull Search's roll-and-sweep into `sweep(..,
   skill, keep)`; `search` = sweep + lore, `detect` = sweep keeping `kind.trap.is_some()`.
   Command, event, notice, word, `apply.rs` arm, rule `detect_traps_minutes` in
   `packs/base/data/rules/objects.ron`, `wander.rs` (widen the range, take no command's slot),
   MCP schema and its test chains, docs and counts. Base hash moves: re-seal and re-baseline
   the goldens (pattern: `de7d09ee`).
   Tests `omnis-sim/tests/detect.rs`: finds a hidden trap ahead and a nested needle; not the
   yard's lever, no lore; Perception by the best member; spends its minutes finding nothing;
   word round-trips; refused outside exploring.
2. **Detect traps, client.** `screen/actions.rs`: "Detect traps (10 min)" right after "Search
   here", never the default. `shell/text.rs`: "Pip looks for traps: Perception N", then "Pip
   finds a trap: X" or "No traps found here"; `attend.rs` words. `shell/session.rs` (986
   lines) is not touched. Tests `omnis-vector/tests/detect.rs`, from the yard's start through
   the Actions screen; existing whole-list label assertions gain the entry.
3. **Proficiency value and the single multiplier.** No pack change. Tests
   `omnis-rules/tests/proficiency.rs` (doubled with expertise in `skill_bonus`, `passive` and
   a roll's `proficiency`; unchanged without; empty set unwritten and read back) and
   `omnis-sim/tests/expertise.rs` (`best` prefers the expert; a save round-trips the set).
4. **Tool proficiency and the tool-form disarm.** Data, loader checks, `outcome.rs` (`gate`,
   `check_of`), client label "Dexterity (Thieves' tools) DC 15, 5 min" (`labels::check`,
   `rolllog.rs`). Fixture `hooked`: the new kind and map. Base: rogue's tools, the four traps
   move to the tool form; re-seal, re-baseline. `docs/hooks.md` "Traps" shows both forms.
   Tests: both RON forms read and written back; both-or-neither refused; a class tool that is
   no item refused; rogue's roll carries proficiency and a fighter's none; no tool is `Lacks`;
   short by five still springs; the button's words from the Actions path.
5. **Expertise grants, owed picks, the command.** `Grant`, `Draft.expertise`, creation
   validation (`CreationError::Expertise`), `PartyCommand::Pick` (exploring and town; refused
   in a fight), views (`ClassOption.expertise_picks`, `tools`; `MemberView.tools`,
   `expertise`, `expertise_owed`, `expertise_open`), MCP Draft schema, docs. `rogue.ron`
   grants; re-seal, re-baseline.
   Tests: level 1 owes 2, level 6 owes 4, two picked owes 2, a fighter 0; each `PickFault`;
   `tests/saves/v9` loads with its rogue owing 2 and its fingerprint equal.
6. **Create Party row.** *Stands*: directly under the skills row, only for a class with a
   grant at level 1; lists the picked and granted skills and Thieves' tools as `[ ]`/`[x]`.
   *Goes*: on a class without it. *Draws the eye*: Add member dim with "Pick 2 for
   Expertise". Unpicking a skill drops its expertise. `ControlId::Expertise(u8)`.
   Tests `omnis-vector/tests/expertise.rs`, from the Create Party screen.
7. **Sheet section and roster mark.** *Stands*: sheet, Stats page, under Skills: a "Tools"
   group, then while owed a caution line "Expertise: pick N", the toggles, "Take expertise".
   *Goes*: when nothing is owed; expert skills then read "Stealth +7 (expert)". *Draws the
   eye*: a caution note "Expertise" on the member's row in the party column. Dim in a fight
   with its reason. If `sheet.rs` passes about 450 lines the section moves to
   `screen/sheet_expertise.rs`. Tests: same file, from the road: mark, sheet, two toggles,
   Take, section and mark gone, doubled bonus shown.
8. **Try sheet and continuity.** `tasks/acceptance/expertise-and-detect-traps.md`, every "you
   will see" line read by a test that starts where the player starts (LESSONS 2026-12-08);
   plan copied to `tasks/plans/`, TODO, CONTINUITY (rewritten, not appended), code map;
   Reliable Talent recorded as the next rogue piece.

## Risks

- `CheckKind` losing `Copy` may ripple past the three sites found (fallback named above).
- Expertise in Perception also raises the passive glance: intended by the SRD, said in the
  try sheet.
- The base pack's hash moves three times (steps 1, 4, 5); each re-baselines the goldens.
  Behaviour in the replays does not change: no replay makes picks or detects.
- A pack that renames a tool item hands that Expertise pick back as owed.
- The base traps' disarm changes under your current try: Pip's total rises by his proficiency
  being counted through the tools rather than Sleight of Hand.

## Verification

- `scripts/verify.sh` after every step (VERIFY-GREEN, test count rising), Sentrux rules on
  `crates/`.
- Each new test run red before its code, and by itself before any mutant is run against it.
- By hand, on the try sheet: `just qa hooked:map:traps` (Detect traps in Actions; Pip's
  sheet owes 2; pick, then see the doubled Perception and the disarm's new words), and
  Create Party with a rogue.
- Captures with `just qa <map> --screenshot` for the sheet; what I cannot see in a live
  window is named "unseen" in the sheet.
