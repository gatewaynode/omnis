# Acceptance: hooks on things and cells (universal hooks, step 5)

The script for your acceptance of step 5 (`tasks/plans/hooks-on-things.md`). A pack can now put a
hook on an object kind, a placement or a bare cell; the author's reference is `docs/hooks.md`.
Parts 1 and 2 are the hooks fixture you tried on 2026-11-30 (5.5 and its corrections); Part 3 is
new with 5.7; Part 4 is the editor of 5.6.

**What you will see.** Text in the log for every refusal and every trap, hit points falling in
the party panel, and the defeat screen when nobody is left standing. Nothing here touches your
world: hooks reach it only when you author them.

## Part 1: before-hooks, `just qa hooked:map:row` (tried 2026-11-30)
1. Walk west along the row.
   *You will see* the slide carry you on past the cell it sits on, and the plate click once.
2. The ward and the barred gate need the plate's flag raised past what the plate sets; they are
   reached with a dev command only. Covered by `omnis-sim/tests/hooks.rs` and
   `omnis-vector/tests/hooks.rs`.
3. Pull the lever. *You will see* the door open from afar and the two posts stand up; a post in
   your way is solid.

## Part 2: harm, `just qa hooked:map:pit` (tried 2026-11-30)
1. Pull the post. *You will see* the needle's text, then the leader's damage.
2. Walk west. *You will see* each trap say what it is before it hurts: darts at the leader, gas
   and fire at everyone with saves, and at the last cell the fall and the defeat screen.
   Covered by `omnis-sim/tests/hooks_harm.rs`.

## Part 3: the yard's chest and plate, `just qa` (new)
The whole way is walked by `omnis-sim/tests/hooks_yard.rs::the_way_from_the_start_to_the_needle_can_be_walked`.
1. From the start turn left and walk north two cells into the corner. Search until the lever
   shows; pull it.
2. Come back south two cells, walk east three to the gap in the hedge, face south and push the
   gate. Walk south two cells, turn west and step once: you stand on the rune's cell, (2, 4).
3. **Without searching**, step west.
   *You will see* "The plate sinks. Darts fly from the hedge." and the leader make a Dexterity
   save and lose 2d4 hit points, or half.
4. Start again (or step back east) and this time Search at (2, 4) until "Floor plate" is spotted
   (difficulty 16; it can take several searches). Use it: **Wedge it**.
   *You will see* "The plate is wedged and will not sink." Step west: nothing flies.
5. Facing west at (1, 4), force the chest until the lid comes up.
   *You will see* "A needle springs from the lock." and the leader's Constitution save and 1d4
   poison, or half, with the lid's own text. A try that fails springs nothing. Close it and force
   it again: no needle, it was spent.
6. The first chest, east of the gate at (5, 3), has no needle: the hook is the second chest's own.

## Part 4: the editor (5.6)
1. `just run`, **Editor** on the title, and open a map of your choosing.
2. Choose **Hook**, the last stamp of the palette. **Select...** picks the text it says. Click a
   cell. *You will see* a small cross in the cell's north-east corner.
3. Pick the cell and press **Edit** beside "Hook ..." in its list.
   *You will see* the form: id, x, y, on, phase, once, and `requires` and `then` as text in the
   pack's own form. Change `then` to something the loader refuses (a before-hook with a
   `Message`). *You will see* the form refuse it with the loader's words.
4. Move it with the move tool; copy it with a right click. Resize the map: the hook stays on its
   cell.
5. Open an object's form. *You will see* its hooks as text, kept through an edit.

## Not in this step
- Hooks on items, conditions and features (step 7); the fight's moments and monsters meeting
  hooks (step 8); traps as full objects with a builder and a faction (step 8's backlog).
- Open with you: death saves when a trap starts a fight by surprise; an "unless" requirement.
