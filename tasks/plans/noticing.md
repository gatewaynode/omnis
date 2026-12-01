# Universal hooks, step 6: noticing names the member, and the reticle goes to what was noticed

Sub-plan of `tasks/plans/universal-hooks.md` (step 6) and of the TODO item "The pointer leaves the
mouse to show what a character notices". On approval it is copied to
`tasks/plans/noticing.md` and its steps go into `tasks/TODO.md`.

## Context

The owner (2026-11-28): when a member finds something, "the reticle detaches from the mouse and
travels to it while a text box from that member, highlighted, says what they noticed".

Today a found thing is one log line ("Spotted: Rune") and nothing on the view. The engine already
knows who found it: the deed `Act::Noticed { thing, by }` names the member (step 4), but the event
the client reads, `Event::Noticed { object, how }`, does not. The client's pointer has one driver,
the mouse (`shell/cursor.rs::track`); nothing else can place it.

The owner's answers (2026-12-01, asked):
- **All three finds** send the reticle: passive, search (both show the member's box), and a spell
  (a box that names no member).
- **It comes back** when the mouse moves a little, or after about four seconds.
- **A left click while it rests on the thing acts on the thing** if it is in reach; out of reach
  the click only gives the pointer back.
- **The words are the client's** ("Mira: I see a Pressure plate."); the member's row in the party
  column is highlighted meanwhile. No pack change.

## Engine (omnis-sim): one field

- `Event::Noticed` gains `by: Option<CharacterId>` with
  `#[serde(default, skip_serializing_if = "Option::is_none")]` (the precedent is `Lore.object`), so
  an older save's log still reads. `objects/notice.rs::mark` already has `by`; it goes into the
  event as it goes into the deed. Passive: the sharpest eye (first among equals); search: the
  searcher; spell: nobody.
- Nothing else: no new event, deed, rejection or command. Counts stay (93 events), protocol 2,
  `SAVE_SCHEMA` 9, golden replays untouched (events are not in the fingerprint).
- Tests (`omnis-sim/tests/notice.rs`, red first): each of the three ways names the right member or
  none; the event's member equals the deed's; a logged `Noticed` without the field reads.
- `docs/api.md` (the `Noticed` row and the changelog), `docs/deeds.md`.

## Client (omnis-vector)

New pure module `src/attend.rs` (no Bevy) and its shell half `src/shell/attend.rs`.

- **What is waiting.** `Session::take_in` queues one `Found { object, by, how, map }` per
  `Event::Noticed` (a few lines; `shell/session.rs` is 974 lines, so the queue type and its logic
  live in `attend.rs`, and if the lines do not fit, the log helpers are split out first).
  Several finds in one command are shown one after another.
- **Where it is on screen.** Each frame the thing's place is projected afresh, so the reticle
  follows it while the party walks or the view turns: `session.world.objects_on` gives the
  `SeenObject`, `shapes::Body::of` its body, `aim::rect` / `aim::project` its screen place. The eye
  is built once for both this and the aim: the block in `shell/aim.rs::Seen::on_thing` becomes a
  shared function.
  - A thing with no rectangle (underfoot, or behind the eye) or outside the window: the reticle
    goes to the nearest point on the view's edge in its direction (bottom middle for underfoot).
- **The travel.** `attend::Attention { found, from, age }` with three phases: out (about 0.35 s,
  eased, from where the pointer was), resting (on the thing), and back (to the mouse). It ends at
  four seconds, or when the mouse has moved more than a small threshold since it began (under
  mouse look: when the view has been turned by the mouse past the same measure), or when a screen
  opens, a fight begins or the map changes. On `Time<Real>`, as the rings are. With
  **Reduced motion** on, the reticle is there at once and back at once.
- **The pointer.** `cursor::place` takes the attention's point before the mouse's;
  `shell/cursor.rs::track` reads the new resource `Attending`. The shape is the turning rings
  (`Shape::Indicator`) for as long as it is away.
- **The click.** While resting, `Aimed` is the noticed thing when `actions::pointable` holds it
  (in reach and offering something), so the existing press path (`actions::act_on`) opens its
  actions unchanged; otherwise `Aimed` is none and the click ends the attention. The cell's outline
  (`render::aim_mark`) follows `Aimed` as it does now.
- **The box.** A small panel beside the reticle (kept inside the window): heading the member's
  name in the highlight role, body the words. ASCII. Words in `attend.rs`:
  passive "I see a {thing}.", search "I found a {thing}.", spell (no heading) "Sensed by magic:
  {thing}." It is `Pickable::IGNORE`: it never takes a click.
- **The party column.** `screen/roster.rs::content` tints the speaking member's row in the
  highlight role while their box shows.
- **The log line names the member too**: "Mira spots: Rune", "Mira finds: Rune"; the spell's line
  is unchanged (`shell/text.rs::objects`, `tests/object_lines.rs`).
- Input is never blocked. Nothing is shown in a fight, on a screen or in the editor; a find told
  then stays a log line.

## Steps (a commit each; red tests first, mutants on a green baseline, gate, Sentrux)

1. **Engine**: the field, its tests, `docs/api.md`, `docs/deeds.md`; the client compiles with the
   new field and the log line names the member.
2. **Client, the travel**: `attend.rs`, `shell/attend.rs`, the shared eye, `cursor::place`, the
   queue in `take_in`. Tests in new `tests/attend.rs` on the yard under the real window and
   picking (`ui_game_app`'s pattern, `tests/cursor.rs` and `tests/aim.rs` helpers): the pointer
   node leaves the mouse and arrives on the lever's rectangle; follows it as the party turns;
   returns on mouse movement and at four seconds; at once under reduced motion; the edge for a
   thing underfoot; two finds in turn; nothing in a fight or on a screen.
3. **Client, the box, the row and the click**: the panel, the roster tint, `Aimed` while resting.
   Tests: the box's heading and words for each way; the row's tint; a click on a thing in reach
   opens its actions; out of reach it only returns the pointer.
4. **Documents and the try**: presentation-PRD X24 and presentation-ARCHITECTURE 10.7 (asked here:
   these are the presentation's vision documents, and this adds a second driver of the pointer),
   the code map, `tasks/acceptance/noticing.md`, TODO review, continuity. The try path is walked
   by commands and looked at before it is named.

Critical files: `omnis-sim/src/{event.rs, objects/notice.rs}`, `omnis-sim/tests/notice.rs`;
`omnis-vector/src/{attend.rs (new), cursor.rs, aim.rs, shell/attend.rs (new), shell/cursor.rs,
shell/aim.rs, shell/session.rs, shell/text.rs, screen/roster.rs, screen/actions.rs}`,
`omnis-vector/tests/{attend.rs (new), object_lines.rs, full_log.rs}`; `docs/api.md`.

## Verification

- The gate after every commit; workspace clippy first; Sentrux `check_rules`; the simulation lints.
- `omnis-mcp/tests/api_doc.rs` holds the counts (unchanged).
- Mutants on the travel's phases, the ending conditions, the projection's fallbacks and `by`.
- The owner's try, `just qa`: in the yard, walk to where a member spots the hidden lever (0, 0)
  and search by the plate (1, 4): the reticle leaves the mouse, rests on the thing, the box names
  the member, their row lights, a click opens the thing's actions, a nudge of the mouse takes the
  reticle back. The exact cells are fixed by walking it first.

## Said plainly (things you might not expect)

- **Insight is not in this step.** Nothing in the engine is found by Insight; your note's "or
  insight" waits for something that uses it.
- **The click's meaning changes for up to four seconds.** While the reticle rests on a thing in
  reach, a left click acts on that thing, wherever the real mouse is.
- **Under mouse look** the reticle leaves the middle of the view, and turning the view with the
  mouse gives it back.
- **The reticle can rest on a wall.** A spell finds things through walls and behind the party; the
  reticle then points at where the thing is, or at the view's edge toward it.
- **A find made while a screen is up or in a fight is only a log line.**
- **The log's words change**: "Spotted: Rune" becomes "Mira spots: Rune".
- **The yard may need its party's eyes checked**: if no member of the QA party can spot the lever
  (difficulty 12) unasked, the try uses Search, and I will say so on the sheet rather than change
  the frozen fixtures.
- **I may not be able to see it**: the headless capture draws no pointer. I will try the running
  game's screenshot through the MCP; if that shows no pointer either, the report says "not seen on
  screen".
- **Size**: four commits, one session.
