# Combat in feet, part II: things that break, and are repaired

Built 2026-11-15 to 2026-11-27 (`tasks/plans/combat-in-feet.md`, steps 8 to 12, with
`order-look-push-collapse.md`, `repair.md`, `smith-corrected.md`, `damaged-marks.md` and
`cracks-where-struck.md`). Part I (`combat-in-feet-part-1.md`) is the fight in feet. This sheet is
written at the plan's close: most of it you have already tried, and each item says so. Not seen on
screen by me: every "you will see" has a test behind it, none has a picture.

## How to start

`just qa` (the fixtures' yard: a crate at (1, 1), a chest at (5, 3), a door before the torch at
(6, 4)), or `just qa objects:map:forge` (a smith, a door and a crate side by side). In your own
world: an object whose kind has a `durability`, and any door of a map whose `door_make` has one
(the default).

## What to try

1. **Strike a thing.** Select a member in the party column and press Attack: the list names the
   groups, objects and doors in sight. Choose a crate. The log tells the roll and the damage; a
   thing immune to the damage, or struck under its threshold, takes none.
   *Tried by you 2026-11-16 and after; confirmed.*
2. **It breaks.** Keep striking: at no hit points it is a wreck (a low heap, crossed), it offers
   nothing, and a container spills what it held on the ground, less the fragile things a
   destructive kind of damage destroyed. *Confirmed 2026-11-16.*
3. **A door breaks.** The same on a shut door: broken, it stands open as wreckage and cannot be
   shut. *Confirmed 2026-11-24.*
4. **A doorway falls in.** One broken door in four (a map may set its own odds) brings its frame
   down: rubble that blocks step and sight. Clear, on the Actions screen, takes an hour and leaves
   the doorway open. *Confirmed 2026-11-25.*
5. **Push.** The Push spell, and thunderwave, throw back those who fail the save; a stack splits
   when only some fail. *Push tried 2026-11-24; the correction after it (a damage floor, the thrown
   told before the kill) was confirmed 2026-11-27.*
6. **The marching order.** Order... in the party column, on the road. *Tried 2026-11-24.*
7. **The look comes back.** After any screen or a fight, mouse look is as you left it.
   *Tried 2026-11-24.*
8. **Repair by tools.** With the tool of the thing's material in any pack, Repair... on the Actions
   screen lists what is damaged or broken in touch, with its cost. A damaged thing takes time and a
   Dexterity check; a broken one also takes supplies by its size, its material's own before a
   repair kit. A failed check loses the time and the supplies. A repaired door is hung shut; a
   repaired object stands as first placed. *Confirmed 2026-11-25 (the crate), 2026-11-26.*
9. **Mending.** A wizard who knows mending casts it on a small damaged or broken thing in touch:
   whole again, no check. *Confirmed 2026-11-27.*
10. **The smith.** It sells the tools, the supplies and the repair kit, and repairs nothing out in
    the world. Its "Repairs" column is always there and says "The party carries no broken items".
    The line that says what a purchase did sits under the title. *Confirmed 2026-11-26.*
11. **Cracks where it was struck.** A damaged thing shows one crack at any loss, two at half its hit
    points, three at a quarter, each on the side of the blow that brought it; its other sides look
    whole. A door's cracks show only from the side it was struck from. Repair clears them.
    *Confirmed 2026-11-27.*
12. **Hit points on the rows.** In the Attack and Repair lists a damaged thing reads like
    "Crate, west  1 tile  12/18 HP", from any side. *Confirmed 2026-11-27.*
13. **An old save.** A save made before any of this loads; a save made with the smith's retired
    repair in its journal loads. *Confirmed 2026-11-26.*

## What changed that you did not ask for by name

- A blow that brings no new degree of damage leaves no crack, so a side struck lightly can stay
  clean while another carries the cracks.
- A thing damaged in a save from before 2026-11-27 shows no cracks until its next degree.
- An open door shows no cracks: its leaf is not drawn.
- A missed blow at a thing is told by the same event as a hit, with nothing lost.
- A repaired object stands as it was first placed, not as it stood before it broke.
- The smith's repair at a distance was built on 2026-11-25 and retired on 2026-11-26; the command
  and its event remain in the save format and are never done or told.

## Decisions for you

1. Mending and the Push correction: confirmed 2026-11-27. Nothing in the plan is untried.
2. The six decisions at the end of Part I: answered 2026-11-27 (1 to 3 as built, 4 and 6 backlogged, 5
   waits for the balance pass).
3. Backlogged at your word or mine, in `tasks/TODO.md` and `tasks/knowledge/horizons.md`: hired
   repair teams; carried items that wear (and the smith's repair of them); damage placed by a map
   and blows by monsters and traps; per-door make and odds; an editor field for `tile_feet` and
   `door_make`.
