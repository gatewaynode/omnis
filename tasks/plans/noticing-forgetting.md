# Noticing, the owner's second correction: boxes that stay, and finds that are forgotten

Follows `tasks/plans/noticing.md` (step 6 of the universal hooks) and the first correction
(`39e9cd17`). On approval this is copied to `tasks/plans/noticing-forgetting.md` and its steps go
into `tasks/TODO.md` under step 6.

## Context

The owner tried the first correction's design in words (2026-12-01): "the message box shouldn't
fade automatically, especially when it is detected offscreen. Can we make it so it fades on
click, or if the party moves 10 squares or more away (resetting the detection check)? Leave the
timed fade as a configurable game option."

Answers since (asked):
- A **click on the box** dismisses it.
- Ten squares away **the thing is hidden again** (an engine rule), and **leaving its map forgets
  it too**. **A thing the party has used stays known.** The number is a **pack rule with a
  built-in default** of 10.
- **Each find keeps its own box.**
- The timed fade is a **Settings** choice: Never (default), 5, 10, 20, 30 seconds.

Today (`39e9cd17`): one box, the newest find's; it fades after 4 to 8 seconds and within half a
cell of walking; it takes no click. The engine never forgets a find
(`objects/knowledge.rs::Knowledge` has no removal; nothing journals a notice).

## Engine (omnis-sim): forgetting

- `Knowledge::forget(map, id)`; `objects/notice.rs::forget(world, data, events)`, the one place
  that forgets, called from `apply.rs::look` after every accepted command, before the noticing
  look. For each found hidden placement:
  - on **another map than the party's**: forgotten;
  - on the party's map, **`forget_tiles` or more squares away** (the king-move distance
    `notice::distance` already uses; levels are not counted): forgotten;
  - **never** when the party has used it: it has an `ObjectState` in `MapState.objects` (its
    state, use count, contents, damage or a spent hook changed);
  - **never** while a reveal in force would show it at once (its aura within the spell's range),
    so a detect spell does not find and lose a thing on alternate steps.
- `forget_tiles`: read as `notice_tiles` is (`rule(data, "forget_tiles").map_or(FORGET_TILES, ..)`),
  code default 10, **0 means nothing is ever forgotten**. Not written into the base pack: no
  reseal, and the pinned rule counts stay (36, 30, 5).
- Told and proven as every change is: `Act::Forgot { thing }` (topic `Thing`, an arm in
  `bus::topic_of`) and `Event::Forgotten { object, map }` (**94 events**). `tests/ledger.rs`'s
  books take a find out on `Forgot`, so a forgetting with no deed fails every test.
- What is kept: the thing's state, and the lore already told of it (`known.told`, `known.lore`).
  A forgotten thing is not drawn, not usable and not a target, exactly as before it was found;
  its hooks answer as they always did (found or not).
- Found again as the first time: a sharp enough eye spots it once near and in sight (so for those
  it is a reminder); one found by a search must be searched for again.
- No save change: the set only shrinks. `SAVE_SCHEMA` 9, protocol 2, golden replays unchanged
  (their fixture has no hidden thing; checked when built).
- Tests (`tests/notice.rs`, red first): forgotten at ten and not at nine; the rule value moves the
  distance and 0 turns it off; leaving the map forgets; a used thing is kept in both cases; a
  reveal in force keeps it; state and told lore survive; found again by eye and by search; the
  deed and the event; a save holding finds on other maps loads and forgets them at the first
  command.

## Client (omnis-vector)

- **Every find has its box.** `Attending.said` becomes a list (`attend::Saying` each, with its
  sight and alpha); the boxes are spawned and despawned with their sayings, each centred on its
  own find (`attend::centred`), pulsing as now. The reticle still visits one find at a time.
- **A box does not fade by itself.** The half-cell walking fade and the 4 to 8 second fade of
  `39e9cd17` are removed. A box goes when:
  - it is **clicked**: the box is a live control (`controls::pressable()`, as the notice's close
    button), and a left click on it fades it out quickly and drops it;
  - the engine says **`Forgotten`** for its thing (also redraws the view, `session::reshapes`, and
    a log line: "Lost track of: Lever");
  - its thing is removed or broken;
  - the **setting's time** has passed, when one is set.
- **A find made in a fight or with a screen up is no longer lost**: its box stands when the view
  is bare again (boxes are hidden, not dropped, meanwhile). The reticle visits only finds made
  while the view is bare.
- **The party column**: every member with a box pulses; the arrow by a member's row is their
  newest find's that is out of the view (`roster::content` takes the list).
  **Superseded 2026-12-03 (owner: the arrow by the row "doesn't seem to be very useful"): the
  arrow stands on the box at the view's edge, on the side the find lies to; the row only
  pulses and `roster::content` takes no list.**
- **The setting**: `Prefs.find_fade` (seconds, 0 never), `settings::FIND_FADES = [0, 5, 10, 20,
  30]`, `Field::FindFade`, a row "Find messages fade" under GAMEPLAY ("never", "5 s", ...), kept
  in the settings file (an older file reads as never). The pattern is `run_speed`'s
  (`settings.rs`, `screen/settings.rs`, `tests/settings.rs`).
- Tests (`tests/attend.rs`, `tests/settings.rs`, units in `attend.rs`): a box stays past any time
  with the setting at never and goes after the setting's seconds; walking does not fade it; two
  finds, two boxes, each on its thing; a click on a box through the real picking drops that box
  alone and is not the view's click; `Forgotten` drops the box; a find during a screen has its
  box afterwards; two members pulse; the settings row steps and saves.

## Steps (a commit each; red tests first, mutants on a green baseline, the whole suite before
calling a step green, gate, Sentrux)

1. **Engine: forgetting**, with the client's log line and redraw, `docs/api.md` (the event, the
   changelog, 93 to 94), `docs/deeds.md`, and the count in ARCHITECTURE.md's event block (asked
   here: one number and the rule's sentence in 4.2, nothing else).
2. **Client: boxes that stay**, one per find, the click, the fight and screen case, the column.
3. **Client: the setting.**
4. **Documents and the try**: `tasks/acceptance/noticing.md` rewritten to the behaviour as it now
   is, presentation-PRD X24 and presentation-ARCHITECTURE 10.7, `docs/hooks.md` (a hidden trap is
   forgotten like any find), the code map, TODO review, continuity. The try path walked first.

Critical files: `omnis-sim/src/{objects/notice.rs, objects/knowledge.rs, apply.rs, deed.rs,
event.rs, bus.rs}`, `omnis-sim/tests/{notice.rs, ledger.rs}`, `omnis-mcp/tests/api_doc.rs`;
`omnis-vector/src/{attend.rs, shell/attend.rs, shell/session.rs, shell/text.rs,
screen/roster.rs, shell/roster.rs, settings.rs, screen/settings.rs}`,
`omnis-vector/tests/{attend.rs, settings.rs, roster.rs}`.

## Verification

- The gate after every commit; workspace clippy; Sentrux `check_rules`; the simulation lints.
- The ledger audits every integration test: a find lost without its deed fails them all.
- `api_doc.rs` holds the event count with the documents.
- The owner's try, `just qa`: turn left, the lever's box stands and stays; click it away; walk
  east ten squares into the hall and back: "Lost track of: Lever", and the member spots it again
  on return. Search out the plate, wedge it, walk away and back: it is still known.

## Said plainly (things you might not expect)

- **Forgetting takes away the use of a thing, not only its message.** A lever found and not
  pulled cannot be pulled after the party has been ten squares off, until it is found again. For
  one found by a lucky search that means searching again.
- **Leaving a map forgets every untouched find on it**, however near the door it was.
- **A save made before this**: untouched finds on maps other than the party's are forgotten at
  the first command after loading it.
- **"Used" is broad**: any change the party made to the thing keeps it known for good (a pull, a
  wedge, a blow, taking from it).
- **A trap is forgotten like any find**, and springs as before whether known or not. Step 8's
  "the party may avoid a detected trap" will rest on this rule.
- **The box covers the find it is centred on.** With the mouse on the box a click dismisses the
  box; the thing under it is pointed at once the box is gone. The click through the reticle
  (mouse elsewhere) still acts on the thing.
- **Boxes can pile up** where many things are found and none dismissed; each stays until
  clicked, forgotten or timed out by the setting.
- **`event.rs` is 1061 lines already** (before this work); the new event adds a few. Splitting it
  is its own change, which I will raise after this one rather than fold in.
- **The yard's tests**: tests that find the lever and then walk far (the hall) will now see it
  forgotten; where a listing changes for that reason I will say which.
- **Counts**: events 93 to 94; `Act` gains `Forgot`. Rule counts, the base pack's seal, the save
  schema and the protocol do not move.
- **Size**: four commits, most of a session.
