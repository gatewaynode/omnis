# Acceptance: standard mouse and keyboard controls, and a pointer of our own

The script for your acceptance of the plan you approved on 2026-11-27 (`tasks/plans/standard-controls.md`).
Client only: no engine, save, pack or protocol change. Built and tested headless. **Not seen in a window by
me**: the headless capture has no pointer, and I did not drive the settings screen on screen.

Start: `just qa` (the yard).

## Part 1: the keys (steps 1 and 2, which you have tried)
1. Walk with W, A, S, D and the arrows; Q and E turn a quarter.
2. R facing the door on the north side of the torch's room ((6, 4), facing north) opens it; R again shuts it.
   R where nothing is the obvious thing opens the Actions list. A right click opens the list anywhere.
3. C opens the camp. Space hops the view and opens nothing. Shift+Space does nothing special.
4. Hold Left Shift while walking: faster. Caps Lock keeps the run on until pressed again; the pad's Run
   button does the same; the HUD says so.
   Covered by `tests/actions.rs`, `tests/shell.rs`, `tests/look.rs`.

## Part 2: the pointer (step 3)
1. Move the mouse over the view.
   *You will see* a small circle with a dot where the system's arrow was, and no system arrow.
2. Move it over any button (the pad, Menu, a party member).
   *You will see* two broken rings, the inner of two arcs in blue turning clockwise, the outer of three in
   yellow turning the other way.
3. Open the pause (Esc), then the title, then the editor.
   *You will see* the same pointer everywhere, the rings still turning while the game is held.
4. Settings, Reduced motion on, Apply.
   *You will see* the rings standing still.
5. Start a fight (walk into the rats) and move over a figure you can pick.
   *You will see* the rings on it.
6. (Your report, 2026-11-28.) Rest the pointer over the log's lines or a button, turn the mouse look on
   with a click elsewhere or have the log grow under it, face a crate or a door and click.
   *You will see* the thing acted on; the log or the button under the hidden pointer does nothing and
   shows no highlight or tip until the look ends.
   Covered by `tests/cursor.rs`, `tests/combat.rs`, `tests/overlay.rs`, the units of `cursor.rs`.

## Part 3: pointing at things in reach (step 4)
1. Stand beside the crate at (1, 1), facing it, and put the pointer on it.
   *You will see* the rings. Click: it is examined, at once, and the mouse look is not taken.
2. Step back one cell and point at it again.
   *You will see* the plain circle: it is out of reach. A click now takes the mouse look.
3. Face the door at (6, 4) north and point at the opening. Click: it opens. Click again: it shuts. R does
   the same while the pointer is on it. The wall beside the opening is nothing.
4. Face the chest ((5, 3), from the south). Click it.
   *You will see* its two ways of opening as a list. Once it is open with the dagger inside, a click opens
   the loot window on it.
5. Stand beside the rats ((5, 1)) and click them.
   *You will see* the encounter begin, as from their row in the Actions list.
6. Turn the mouse look on (a click on nothing) and look at the crate from beside it.
   *You will see* the pointer at the middle of the view become the rings; R or a click acts on the crate
   and the look stays on.
   Covered by `tests/aim.rs`, `tests/pile_reach.rs`, `tests/loot.rs`.

## Part 4: the settings (step 5)
1. Esc, Settings.
   *You will see* two panels: DISPLAY and GAMEPLAY on the left with Apply and Close; KEYS on the right, a
   row for every control with its two keys ("none" where it has none) and Defaults at the foot. The keys'
   panel scrolls with the wheel if the window is short.
2. Run speed: step it to 400%, Apply, and run.
3. Press the first key of Camp ("C").
   *You will see* "Press a key". Press T.
   *You will see* "T" on the button and Apply live. Apply, close, back to the game.
   *You will see* the Camp button say "Camp  T"; T opens the camp and C does nothing.
4. Settings again. Press Camp's key and then R.
   *You will see* "R is the key of Interact: not changed" and the key as it was.
5. Press a key's button and then Esc.
   *You will see* the wait end and the settings still open. Esc again closes them.
6. Press a key's button, and the same button again.
   *You will see* "none": the control has no key in that place.
7. Defaults, Apply.
   *You will see* every key as it started.
8. Quit and start again after a rebind.
   *You will see* the rebind kept (`.omnis/settings.ron`, `keys`).
   Covered by `tests/settings.rs` (`keys`), the units of `bindings.rs`.

## What to judge
- **The pointer's feel.** Ours follows the real one a frame behind. If it feels soft, the alternative is a
  system cursor image, which cannot spin.
- **The rings' size and colours** (28 interface units across; blue and yellow constants of their own in
  `style.rs`, because the palette's Magic ink clamps to white and Caution is amber).
- **Caps Lock on macOS.** The latch follows what the system reports for the key, and this is the part I can
  least prove by a test.
- **A click on a thing in reach acts**, so it no longer takes the mouse look there; a click on a group
  begins the encounter. A locked or refused use shows its refusal as the notice.
- **Only things that offer something show the rings.** A thing with no use and nothing in it does not.
- **A thing underfoot or pressed against the eye cannot be pointed at** (its body has no rectangle on the
  screen); R and the Actions list still reach it.
- **Not rebindable**: Esc, the number keys, the keys inside forms, the editor's keys, and the mouse's
  buttons.
- **An unbind was added to the plan** (the waiting button pressed again), since the plan had no way to leave
  a control without a key.
- **Far things are not pointed at.** `aim::Purpose::Select` is a stub: attack, spyglass and spells are to
  be action then subject.
