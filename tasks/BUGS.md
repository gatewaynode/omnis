# Bugs

Each bug found in play or review: the report, the cause, the test that reproduces it (written red before
the fix) and the fixing commit. Newest last.

## B1 — A fighter's turn waits for End every round (acceptance c, 2026-10-04)
- **Report** (owner, playing `tasks/acceptance/m7c.md`): "my front line fighter has to manually choose the
  'end' option after her first round of combat to let the combat proceed (doesn't seem quite right)".
- **Cause**: `combat/budget.rs::goes_on` kept a turn open while a free feature had a use or the bonus action
  could pay for a feature. Second Wind (level 1, once a short rest) and Action Surge held every fighter's turn
  until spent; Cunning Action (no use limit) held a level-2 rogue's every turn.
- **Decision** (owner, 2026-10-04): a turn ends when its action is spent, unless a spell that may take the
  bonus action can still be cast; features are used before the action.
- **Test**: `turn_budget.rs::a_turn_ends_when_its_action_is_spent_though_features_are_left` (red on the old
  rule: the fighter still held the turn).
- **Fixed in**: `8491fd9`.

## B2 — The tactics panel offers a reaction that can never fire (acceptance c, 2026-10-04)
- **Report** (owner): "I can access the tactics panel, but there are almost no options to choose from. And
  the trigger 'when enemies flee' is a poor condition, because enemies never flee."
- **Cause**: `omnis-sim/src/tactics.rs::answers` granted the weapon attack the trigger `EnemyFlees`, which
  nothing raises, and `combat/reaction.rs` resolves only spells. The fighter, rogue and cleric were offered
  only that dead row; Shield is the base pack's only reaction (close to the SRD at levels 1–2).
- **Decision** (owner, 2026-10-04): offer only what the game can fire; real martial reactions go to
  `tasks/knowledge/horizons.md`.
- **Test**: `reactions.rs::the_tactics_commands_check_everything_and_change_nothing_when_refused` (the attack
  on `EnemyFlees` is refused; red before the fix), with `views.rs`, `bridge.rs` and
  `omnis-app/tests/tactics.rs::a_fighter_has_nothing_to_declare_yet`.
- **Fixed in**: `34f7eec`.

## B3 — Debug changes to gold, food or items seemed not to stay (acceptance c, 2026-10-04) — closed 2026-10-05
- **Report** (owner): "changes don't seem to stay when returning to the game world"; asked which, the owner
  named gold, food or items, and will retest with the new entry methods.
- **Checked**: headless with the canvas menu, gold went 3000 → 3200 and food 20 → 21 and both held after
  Escape; given items landed in the kit and the stores. Not reproduced.
- **Test**: `omnis-app/tests/debug.rs::typed_numbers_reach_the_world_once_and_every_field_holds_after_close`
  sets every number field, an item to the member and to the stores and a condition through the new Feathers
  panel, closes it, and checks the world still holds each value.
- **State**: closed 2026-10-05. The owner's retest with the Feathers panel passed ("Gold food and character
  edits stick and are easier to do now"); never reproduced with the canvas menu; the panel's test guards it.
- **Fixed in**: `f9940d6` (the Feathers debug panel replaced the canvas menu).


## B4 — The app read a save file without the loader's limits (review, M8 step 8c, 2026-10-07)
- **Report**: found in review while sharing the host ops' rules between the app and the headless host (ARCHITECTURE
  §4.9): `omnis-app/src/sim.rs::load` read a save with `std::fs::read_to_string`, so a symlink or a file of any
  size reached the RON parser. `Headless` already read saves through `omnis_data::ron_io::read_text` (no
  symlink, at most `MAX_FILE_BYTES`); a save is untrusted input (§6.2, §12).
- **Cause**: the host ops were written twice, once per host, and drifted.
- **Fix**: the app's `load` reads through `read_text` and parses through `ops::load_text`, the same path the
  headless host takes; the host ops' rules (`save_text`, `load_text`, `check_reload`, `rules_set`) live once in
  `omnis-sim/src/ops.rs`.
- **Test**: `omnis-app/tests/smoke.rs::a_save_is_read_with_the_loader_s_limits` (red before the fix: the
  oversized file reached the parser; a symlink is refused on Unix).
- **Fixed in**: M8 step 8c.

## B5 — `rules.set` answered an unknown slot as a bad request (review, M8 step 8f, 2026-10-07)
- **Report**: found while writing `docs/api.md`: `rules.get` answers an unknown slot with `UnknownSlot`, but
  `rules.set` answered it with `BadRequest`, so a client had to tell the two cases apart by message text.
- **Cause**: `ops::rules_set` passed the slot straight to `Rules::set_slot`, whose error is a plain message.
- **Fix**: `rules_set` looks the slot up first, as `rules.get` does.
- **Test**: `ops.rs::the_host_ops_rules_hold_for_every_host` (red before the fix: `BadRequest`). `omnis-cli/tests/headless.rs::rules_set_changes_the_pool_without_a_rebuild` had pinned the
  old answer and now expects `UnknownSlot`.
- **Fixed in**: M8 step 8f.

## B6 — The party view printed `?` for a number no pack names (review, protocol 2 P2d, 2026-10-10)
- **Report**: found in review while naming definitions by string id (protocol 2): every event and view printed a
  registry number no pack names as `#n` (`names::id_of`), but `party_view` printed `?` for an unnamed race,
  class, background, condition, spell or item, so one id read two ways depending on where it appeared.
- **Cause**: `party_view` kept its own `name_of` helper from before `names::id_of` existed.
- **Fix**: `party_view` names every definition through `names::id_of`; `name_of` is gone.
- **Test**: `omnis-sim/tests/api_views.rs::a_number_no_pack_names_reads_the_same_in_the_party_view_as_everywhere`
  (a spell id 999 in the known list reads `#999`; with the spell line put back to `?` it fails: `Some("?")`).
- **Fixed in**: `4ecb1d6` (P2d WIP).

## B7 — Running from a group off the ground put the party on level 0 (review, M8.5 step 2 planning, 2026-10-14)
- **Report**: found reading `encounter::trigger` while planning step 2; not seen in play (no shipped map has
  an encounter off level 0).
- **Cause**: the retreat position was built with `level: Level::GROUND` instead of the level the party came
  from, a leftover from before levels (step 1b).
- **Fix**: the retreat keeps `from.level`.
- **Test**: `omnis-sim/tests/levels.rs::running_from_a_group_off_the_ground_keeps_the_party_on_its_level`
  (a friendly rat on the tower's bridge, level 1; red before the fix: the retreat read `Level(0)`; the
  mutation back to `GROUND` is caught).
- **Fixed in**: the commit that adds this entry.

## B8 — The view turned over and the walk ran backwards (M5.3 acceptance, 2026-10-22)
- **Report** (owner, on `heights:map:hills`): "I ended upside down and the forward and back keys seem to be
  inverted."
- **Cause**: not a defect in the code as specified. The pitch was unlimited by the owner's choice of 2026-10-12
  (`tasks/plans/m8.5-camera-pitch.md`: "Limits: none. Full 360° by 360°"; "the view is a free head"): past
  straight up `look::wrap_pitch` carried the view over the top, looking back upside down, while W kept walking
  the body forward, so the picture moved away from what it showed. Found by accident while mouse look was
  locked, when steps do not level the view.
- **Decision** (owner, 2026-10-22): clamp the pitch a degree short of straight up and down, the first-person
  convention. `PITCH_LIMIT`, `clamp_pitch`; `upside_down` and `yaw_sign` removed with the state they served.
- **Test**: `omnis-vector/tests/look.rs::the_pitch_stops_just_short_of_straight_up_and_down` (red on the old
  code: fourteen frames of mouse up wrapped round to 0.44 rad).
- **Fixed in**: the commit after `fef5fe1` that names B8.

## B9 — Things struck through walls, and sight through a shut gate (owner's try, 2026-11-16)
- **Report**: crates could be struck through a hedge, and a shut gate did not stop sight.
- **Cause**: an object counted as seen when a line reached a corner of its cell, not the object; and the
  fixture's gate did not block sight while shut.
- **Fixed in**: `bc352796` (an object is seen when a line reaches the object) and `fbc36155` (the fixture).

## B10 — A fresh portal on a map's edge faced off the map (owner's try, 2026-11-25)
- **Report**: a link to a portal stamped on the top row "never finalized"; Save dimmed with "1 error".
- **Cause**: a new portal took the author's facing, north on row 0, which the loader refuses.
- **Fixed in**: `63e2e858` (a fresh portal faces onto the map; a bad landing names its remedy).

## B11 — "We broke the save" (owner, 2026-11-26)
- **Report**: the quick save would not load: "Unexpected variant named `Repair` in enum `ServiceCommand`".
- **Cause**: `ServiceCommand::Repair` and `Event::RepairBought` were removed a day after they were added;
  a character save holds its journal's commands and its log's events.
- **Fixed in**: `e39a0216` (both retired, not removed). Test:
  `omnis-sim/tests/repair.rs::the_retired_smith_s_repair_still_reads_from_a_save_and_is_never_done`.
- **Rule**: `tasks/knowledge/agreements.md`, "What reached a save is retired".

## B12 — Cracks on a side the party did not strike (owner's try, 2026-11-27)
- **Report**: "it seems to show each new degree of damage on a random side, instead of the side I am facing."
- **Cause**: as specified, wrongly: the engine kept no side, so the client chose one by a seed.
- **Fixed in**: `58ad0586` and `7d3264ef` (`scars`; `tasks/plans/cracks-where-struck.md`). Tests:
  `omnis-sim/tests/scars.rs`, `omnis-vector/tests/cracks.rs`. Confirmed by the owner 2026-11-27.

