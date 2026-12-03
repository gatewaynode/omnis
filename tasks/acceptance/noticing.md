# Acceptance: what a member notices, shown and forgotten (universal hooks, step 6)

The script for your acceptance of step 6 as it stands after your two corrections of 2026-12-01
(`tasks/plans/noticing.md`, `tasks/plans/noticing-forgetting.md`) and your third of 2026-12-03
(the arrow stands on the box, not by the member's row).

When a member finds a hidden thing, the drawn pointer leaves the mouse, travels to the thing and
comes back; a box centred on the thing says who noticed and what, and stays until you click it
away; that member's row of the party column pulses. A find you leave untouched is hidden again
once the party is ten squares from it or leaves its map.

**Not seen on screen by me.** The tests drive the real window, layout, pointer and picking, and
read where things stand and what they say; the headless capture draws no pointer. The look of
it (the travel's speed, the pulse, the box over the thing) is yours to judge.

## Part 1: a member's eye, `just qa`
Walked by `omnis-vector/tests/attend.rs::from_the_yard_s_start_a_turn_left_has_a_member_spot_the_lever`.
1. Leave the mouse over the view. Turn left (Q), without touching the mouse.
   *You will see* the pointer leave the mouse as the two turning rings, travel to the lever in
   the far corner (two cells north) and rest on it; a box centred on the lever with a member's
   name over "I see a Lever.", its border pulsing between the interface's colour and neon
   yellow; the border of that member's row in the party column pulsing the same way; and the
   log line "(name) spots: Lever".
2. Do nothing. *You will see* the pointer travel back to the mouse after four seconds. The box
   stays on the lever, and stays as you walk about and turn.
3. Click the box. *You will see* it fade out at once, and the member's row stop pulsing. The
   click does not take the mouse look.
4. Start again. While the pointer rests on the lever, move the mouse a little.
   *You will see* the pointer come back at once; the box stays.
5. Start again, turn left, then turn right so the lever is behind you.
   *You will see* the box go to the edge of the view on the lever's side, with an arrow in the
   box on that side of its words (before them for the left, after them for the right), pulsing
   to neon yellow as the border does. The member's row pulses and carries no arrow.
6. Walk onto the lever's square (or stand where it is underfoot and out of the view).
   *You will see* the box at the bottom middle of the view with a down arrow under its words.
   The tests stand the party on the yard's crate for this; I have not walked it by hand.

## Part 2: forgetting, `just qa`
The rule is `omnis-sim/tests/notice.rs`; the box's going is
`omnis-vector/tests/attend.rs::a_box_goes_when_its_thing_is_forgotten_or_broken`. Those tests set
the party down ten squares off; I have not walked the yard's east gate by hand.
1. Turn left so the lever is spotted. Do not pull it. Walk east, through the gate in the east
   edge of (6, 2), into the hall, until you are ten squares from the lever (four cells past the
   gate).
   *You will see* "Lost track of: Lever" in the log and its box gone.
2. Walk back to the start and turn to face the corner.
   *You will see* the member spot the lever again, with the pointer's visit and a new box.
3. This time walk to the lever and pull it, then go east into the hall again.
   *You will see* nothing forgotten: a thing you have used stays known.
4. The same for leaving the map: a find you have not used is lost when you leave, and one you
   have used is kept.

## Part 3: a search, and the click on the thing, `just qa`
The way to the rune's cell is Part 3 of `tasks/acceptance/hooks.md`, steps 1 and 2. The click
through the pointer is tested on the crate, not on the plate.
1. On the rune's cell (2, 4), facing west, Search until the floor plate is found (difficulty 16;
   it can take several searches).
   *You will see* the pointer travel to the plate in the cell ahead, and its box: the searcher's
   name over "I found a Floor plate.".
2. While the pointer rests there, left click without moving the mouse.
   *You will see* the plate's own action done as if you had pointed at it yourself ("Wedge it"),
   and the pointer come back.

## Part 4: the setting, and reduced motion
1. Settings, GAMEPLAY, "Find messages fade": it says never. Set it to 5 s and Apply; then Part 1
   step 1. *You will see* the box stand for five seconds and fade out over two.
2. Settings, Reduced motion on; then Part 1 step 1.
   *You will see* the pointer on the lever at once, with no travel, and the borders steadily
   yellow instead of pulsing.

## Part 5: a spell (not walked: I did not check that the QA party has such a caster)
With a caster who knows Detect Magic, cast it within six cells of the yard's rune at (2, 4).
*You will see* the pointer go to the rune, or to the edge of the view toward it, and a box with
no name: "Sensed by magic: Rune.". No row pulses. While the spell lasts the rune is not forgotten.

## What to judge (things you might not expect)
- **Forgetting takes away the use of a thing, not only its message.** A lever found and not
  pulled cannot be pulled after the party has been ten squares off, until it is found again; one
  found by a lucky search must be searched for again.
- **Leaving a map forgets every untouched find on it.** A save made before this loses such finds
  on other maps at the first command.
- **"Used" is broad**: any change the party made to the thing (a pull, a wedge, a blow, taking
  from it) keeps it known for good.
- **The number is a pack's rule**, `forget_tiles`, 10 when no pack sets it and 0 for never. It
  is never less than the eye's own reach plus one, so a member does not spot and lose a thing on
  alternate steps. I added that guard while building.
- **The box covers the thing it is centred on.** With the mouse on the box a click dismisses the
  box; the thing under it is pointed at once the box is gone.
- **Boxes pile up** where many things are found and none dismissed.
- **A click goes where the mouse is**, except while the pointer rests on a found thing in reach:
  then it is that thing's.
- **A use can make a find of its own**: the engine looks after every command.
- **A find made in a fight or with a screen up** has its box when the view is bare again, with
  no visit of the pointer.
- **A broken thing loses its box.**
- **Insight finds nothing yet**: nothing in the engine uses it.
