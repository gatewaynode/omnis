# Acceptance: hooks on what a member bears (universal hooks, step 7)

The script for your try of step 7 (`tasks/plans/character-hooks.md`). A worn item, a condition
and a feature can now carry hooks that hear their bearer; the author's reference is
`docs/hooks.md`, section "What a member bears". Nothing here touches your world: these hooks
exist only in the test fixture until you author one.

**What you will see.** Lines in the log, named for the member ("Brenna: The blade hums in the
hand."), dim buttons with the hook's reason, and hit points and conditions changing in the
party panel. Nothing new is drawn.

**What I have and have not seen.** I captured the start of the row with `just qa
hooked:map:shrine --screenshot` (the chest on the left, the shrine on the right, the fountain
further on the left). The whole path below is walked by commands in
`omnis-sim/tests/hooks_shrine.rs::the_shrine_s_row_is_walked_from_the_chest_to_the_rats` and the
lines and dim buttons are read through the real session in `omnis-vector/tests/hooks_member.rs`.
I did **not** walk it in the live window: the window would not answer its dev socket in my
session. So the screens' layout around these lines is unseen by me.

## The row, `just qa hooked:map:shrine`

Seven cells, walked west. You start at the east end facing west.

1. **The chest** (ahead on the left). Open the loot or inventory screen and take out the
   Grasping Blade for Brenna and the Gag for Ilvara.
2. **The cursed blade.** Equip the blade on Brenna.
   *You will see* "Brenna: The blade hums in the hand." once. Now try to unequip it, stow it,
   give it away, drop it, put it back in the chest, or equip her longsword over it.
   *You will see* each refused with "Brenna: The blade will not leave the hand.", and the
   Unequip and Stow buttons on her inventory dim with the same words. Her armor still comes off.
3. **The gag.** Equip the gag on Ilvara (it takes the body slot; there is no head slot yet).
   *You will see* every spell on her cast list dim with "No word passes the gag."; Durin's are
   not. Take the gag off again: "Ilvara: A long breath, at last." Put it back on for step 8, or
   leave it off.
4. **The shrine** (the tall stone, one step west). Use it.
   *You will see* "The stone is warm." and everyone gains Warded.
5. **The darts** (next cell west). *You will see* "Darts fly from the wall." and Brenna lose 3.
6. **The fountain** (in reach ahead once you stand on the darts). Drink.
   *You will see* Brenna healed 3, then "Brenna: The ward flares and is gone." and 2 more; her
   Warded is gone, the others keep theirs.
7. **The cords** (two cells on). *You will see* "Cords whip up from the grass." and "Brenna:
   Cords draw tight."; she is Bound and can take nothing off ("Brenna: Bound hands take nothing off.").
   They spring once only.
8. **The spring** (next cell). *You will see* "Warm water wells up underfoot.", Bound ended,
   and everyone healed 2; each member still warded answers with their own ward's line.
9. **The rats** (last cell). Fight. If Ilvara wears the gag, on her turn Cast is dim; opened,
   each spell a fight allows says "No word passes the gag." If a member is still warded and
   Durin cures them, the ward answers in the fight log.

## The way to the yard (added 2026-12-04, at your word)
Behind the shrine's start (turn around, one step east) stands a signpost: step onto it and you
are in a three-cell passage; walk on east and you come out in the yard at (2, 1) facing south.
The yard's signpost at (2, 0) leads back. Walked by commands in
`omnis-sim/tests/hooks_shrine.rs::the_passage_joins_the_shrine_and_the_yard_and_only_when_its_pack_is_loaded`;
not seen by me in the window.

## Things you might not expect
- A once-only line (the hum, the cords) is the member's for good: off and on again says nothing.
- The curse lets a second, unworn blade move freely; only the last worn one is held.
- A sale is not asked (only the stores sell, and stowing is asked). A reaction's spell is not
  stopped by the gag.
- Under the gag the fight's top Cast entry says "no spell can be cast now"; the gag's words are
  on the spells inside it.
- Burial under permadeath takes a cursed item with the rest.
- A member's hook is before or after, never during; it gives no item; an item with hooks must
  be wearable.
- "Hurt" is heard on the road only (a trap); a foe's wound in a fight is not a deed until the
  fight's own hooks (step 8).
