# Standard mouse and keyboard controls, and a cursor of our own

## Context

The owner (2026-11-27): "we should move the 3D interface to something closer to a standard mouse and
keyboard configuration": a drawn cursor (a small circle with a central dot) that becomes an animated
two-ring indicator over something interactive; interact on a key of its own; Space a jump (view
only); Left Shift to run (faster movement, no mechanical change) with the amount a gameplay option
and CapsLock as an optional run lock; every keyboard control exposed in a gameplay section of the
settings, reachable from the Esc menu.

Today every key is a literal in the system that reads it (`shell/movement.rs`, `shell/loot.rs`,
`shell/screen.rs`), button hints are fixed strings (`shell/controls.rs`), no cursor is drawn (only the
OS pointer changes over a pile), only piles can be pointed at in the 3D view, and there is no run,
jump or key list.

The owner's answers (2026-11-27):
- Q and E stay quarter turns. **R is interact** (not E).
- R does the obvious thing at once, else opens the Actions list.
- Keys are **rebindable**.
- The indicator shows over things in reach (the party's square or the adjacent one) and a click acts.
  Far things are stubs and comments only: attack, spyglass and spells may be "action -> subject",
  where the indicator becomes a target selector.
- Camp moves to **C**.
- With mouse look on, the circle is a reticle at the centre and becomes the indicator over a thing in
  reach; R or a click acts on it.
- Right click still opens the Actions list (and frees the pointer).

Six commits. Each: tests red first and seen to pass alone, suite green then mutation checks (the filter
reaching the unit tests), fmt, workspace clippy, the gate to a log, Sentrux. Client only
(`crates/omnis-vector`): no engine, save, pack or protocol change.

## 1. One table of keys, and the new defaults

New Bevy-free `src/bindings.rs`:
- `enum Control`: Forward, Back, StrafeLeft, StrafeRight, TurnLeft, TurnRight, QuarterLeft,
  QuarterRight, LookUp, LookDown, Level, Interact, Actions, Jump, Run, RunLock, Camp, Log, Debug.
  Each has a label ("Walk forward") and a default.
- `enum Key`: our own names for the keys a control may have (letters, digits excluded, arrows, Space,
  Shift, CapsLock, Tab, PageUp and so on), written as words in the settings file; the shell maps it to
  Bevy's `KeyCode` in one place.
- `struct Bindings`: each control's keys, a first and an optional second (W and the up arrow).
  `key_of`, `control_of`, `rebind(control, slot, key) -> Result<(), Clash>`, `defaults()`.

Defaults: W/Up, S/Down, A, D, Left, Right, Q, E, PageUp, PageDown, Home as today; **R Interact; C
Camp; Space Jump; Left Shift Run; CapsLock RunLock;** L Log; backtick Debug; Actions has no key (right
click and its button). Shift+Space is gone.

Every read of a key while exploring goes through the table (`movement.rs::read_input`,
`loot.rs::action_keys`, `screen.rs::route`), and `controls.rs::Action::label` builds its hint from it
("Camp  C"), so a rebind changes the hint. Fixed and not in the table: Esc (the menu must always
open), the number keys in lists and the fight, Tab and arrows inside a form, and the editor's own keys.

Interact (R): what Shift+Space did (`actions::default_action`), and when nothing runs by default it
opens the Actions list. Space no longer opens the list or frees the pointer; Esc and right click still
free it.

Tests (`tests/actions.rs`, `tests/shell.rs`, `tests/overlay.rs`, unit tests in `bindings.rs`): R runs
the default (opens the yard's door) and opens the list when there are several; Space opens nothing; C
opens the camp and R does not; Shift+Space does nothing special; Q and E still turn; a hint follows the
table; a table with a changed key moves the control. The existing tests of the old keys are rewritten,
not deleted.

## 2. Run and jump

- **Run** (`movement.rs::advance`): the pose's speed is multiplied while Run is held or the run lock is
  on. Nothing else changes: each step still costs its terrain's minutes in the engine, so game time
  passes faster only because steps come faster. Turning and the settle onto a cell are not sped up.
- **Run lock**: CapsLock turns a latch on and off when the option is on. A "Run" button on the pad
  toggles the same latch (every action has a mouse entry).
- **Jump**: a view-only rise and fall of the eye (about a third of a second, a third of a cell high),
  a pure function of time since the press in `src/look.rs`, added to the camera's height in
  `render.rs::follow` and to the aim's `Eye` (`shell/aim.rs`) so pointing stays true. No command, no
  time, no effect on steps. Under reduced motion it does nothing. A "Jump" button on the pad.
- Settings (`src/settings.rs::Prefs`, lenient as the rest): `run_speed` (150, 200, 300 or 400 percent;
  default 200) and `caps_run_lock` (default on).

Tests (`tests/look.rs`, `tests/shell.rs`, `tests/settings.rs`): holding Shift with W covers the
expected multiple of the distance in the same frames and sends the same commands per cell; the latch
by CapsLock only when the option is on; the button toggles it; the jump's curve starts and ends at 0,
peaks once, and is 0 under reduced motion; the eye's height follows it and the pose does not; the file
round trip and bad values.

## 3. The cursor

The OS pointer is hidden over the game window at all times. `shell/cursor.rs` (new) draws ours as
interface nodes above everything, following the pointer, or at the centre while mouse look is on:
- **Plain**: a small circle with a central dot, in the interface colour.
- **Indicator**: an inner ring of two arcs in neon blue (the `Magic` role) turning clockwise and an
  outer ring of three arcs in neon yellow (`Caution`) turning counter-clockwise.
The three pictures are drawn once with the client's own raster (`src/raster.rs::stroke`,
`omnis-icon::path::arc`) at the interface scale and quality; the rings are turned each frame from
Bevy's real time. Under reduced motion they do not turn. Which one shows is a pure function
(`cursor::shape(over_control, aimed, fight_hover)`): the indicator wherever a left click would do
something (a button, a thing in reach, a figure in the fight), the plain one elsewhere, on every
screen including the title and the editor.

Tests (`tests/cursor.rs`, unit tests): the shape for each case; the node sits at the pointer when free
and at the centre when looking; the rings' angles move in opposite senses with time and stand still
under reduced motion; the OS pointer is hidden; the pictures have the stated number of arcs (the
raster's lit pixels round the ring fall into two and three runs).

## 4. Pointing at things in reach

`src/aim.rs` grows from piles to things: `enum Aim { Pile(cell), Object(id), Door(edge), Group(cell) }`
and `thing_under(point, size, eye, reach, ground) -> Option<Aim>`, the nearest hit among what the
engine says is in reach (`SimWorld::objects`: objects and beings of the party's square and the faced
one; `piles_in_reach`; the faced door). Objects and groups are hit by their drawn body's rectangle
(`shapes::Body`, as piles are), the door by its opening on the faced edge. `shell/aim.rs::Aimed`
carries the `Aim`; the existing outline (`render::aim_mark`) marks it.

What acting on it does (`screen/actions.rs::act_on(aim)`, used by a left click and by R when something
is aimed at): a pile or a container with contents opens the loot window; a door opens or shuts
(`Command::Door`); an object with one use does it (`Command::Act`), with several opens the verbs for
it; a group is approached. A left click on nothing still turns mouse look on, as today. R with nothing
aimed at is step 1's default.

Far things, at the owner's word, are stubs: `aim::Purpose::{Act, Select}` is passed to `thing_under`
with only `Act` built, and a comment records the direction (attack, spyglass and spells may be
action -> subject, with the indicator as the target selector over things in sight).

Tests (`tests/aim.rs`, `tests/pile_reach.rs`, `tests/actions.rs`): in the yard, the pointer on the
crate, the door, the rats beside the party and a pile each aims at that thing, and at nothing when it
is out of reach or behind the pointer; the nearer of two overlapping things wins; a click and R each do
the thing's action; with look on the centre is the pointer; a click on nothing toggles look.

## 5. The settings: Gameplay and Keys

`src/screen/settings.rs` gains headed sections: **Display** (the six rows there are), **Gameplay** (Run
speed, CapsLock locks run, Level view on step moved here), **Keys** (a row per control: its label and
its keys). Pressing a key's button waits ("Press a key...") and takes the next key; Esc cancels the
wait; a key already used is refused with the other control named; "Defaults" restores the table. As
the other settings, changes are a draft until Apply, then take effect at once and are written to
`.omnis/settings.ron` (`keys`, read leniently: an unknown name or a clash falls back to the default
for that control). Reached as today from the title and from the Esc menu.

Tests (`tests/settings.rs`): the sections and rows; a rebind by a key press changes the table, the
hint on the button and what the key does after Apply; a clash is refused and named; Esc cancels;
Defaults; the file round trip, an unknown key name, a clash in the file.

## 6. Documents

`presentation-PRD.md` (a decision row for the controls and the cursor; the "buttons before keys" rule
unchanged), `presentation-ARCHITECTURE.md`, README's keys paragraph, the HUD's look hint,
`tasks/acceptance/controls.md`, `tasks/TODO.md` (plan, ticks, review), code-map, continuity. This plan
copied to `tasks/plans/standard-controls.md`.

## Verification

- Gate green after each commit; Sentrux `check_rules`.
- Owner's try, `just qa`: the circle follows the pointer and sits at the centre when looking; it
  becomes the two rings over the crate, the door and a button; R or a click opens the door; R with
  nothing aimed opens the list or does the default; Space hops the view; Shift runs, CapsLock holds
  it; Esc, Settings: change the run speed and rebind a key, Apply, and both hold after a restart.
- I will try the game's screenshot for the cursor; if it cannot be driven, not seen by me, and said.

## Said plainly (things you might not expect)

- **Space no longer opens the Actions list or frees the pointer from mouse look.** Esc and right click
  free it. Shift+Space is gone.
- **Running makes game time pass faster in real time**, because every step still costs its minutes and
  steps come faster. Per step nothing differs: the same minutes, the same chance of an encounter.
- **The jump is only the camera.** It crosses nothing and cannot be used to see over a wall of normal
  height in a meaningful way, but the eye does rise for a moment.
- **A drawn cursor follows the real pointer a frame behind.** If that feels soft, the alternative is
  an OS cursor image, which cannot spin.
- **CapsLock** is reported differently by macOS than other keys; the latch follows what the system
  reports, and this is the part I can least prove by a test: please try it.
- **Not rebindable**: Esc, the number keys, the keys inside forms, and the editor's keys (the editor
  keeps Q, E, C and the rest for its own tools).
- **Mouse buttons are not in the key list**: left click acts or toggles look, right click opens the
  list.
- A click on a group in reach approaches it (the encounter begins), as its Actions row does.
