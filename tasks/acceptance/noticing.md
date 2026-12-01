# Acceptance: the pointer goes to what a member noticed (universal hooks, step 6)

The script for your acceptance of step 6 (`tasks/plans/noticing.md`). When a member finds a
hidden thing, the drawn pointer leaves the mouse, travels to the thing and rests on it, a box
beside it says who noticed and what, and that member's row of the party column is marked.

**Not seen on screen by me.** The tests drive the real window, pointer and picking, and read
where the pointer's node stands and what the box says; the headless capture draws no pointer,
so the look of it (the travel's speed, the box's place and colours) is yours to judge.

Your answers that it is built to (2026-12-01): all three ways of finding send the pointer; it
comes back when the mouse moves or after about four seconds; a click while it rests on a thing
in reach acts on the thing; the words are the client's.

## Part 1: a member's eye, `just qa`
Walked by `omnis-vector/tests/attend.rs::from_the_yard_s_start_a_turn_left_has_a_member_spot_the_lever`.
1. Leave the mouse anywhere over the view. Turn left (Q), without touching the mouse.
   *You will see* the pointer leave the mouse as the two turning rings, travel to the lever in
   the far corner (two cells north) and rest on it; a box beside it with a member's name and
   "I see a Lever."; that member's row in the party column marked "> "; and the log line
   "(name) spots: Lever".
2. Do nothing for four seconds. *You will see* the pointer travel back to the mouse, the box go
   and the mark leave the row.
3. Start again (the lever is found once a game). This time, while the pointer rests on the
   lever, move the mouse a little (more than about 24 pixels).
   *You will see* the pointer come back at once.
4. Start again, and while it rests on the lever, left click without moving the mouse. The
   lever is out of reach from there.
   *You will see* the pointer come back and nothing else: the click does not take the mouse
   look.
5. Start again with the mouse look on (a left click on the view first), then turn left.
   *You will see* the pointer leave the middle of the view for the lever, and stay on the lever
   as you turn the view a little with the keys. Turning the view with the mouse gives it back.

## Part 2: a search, and the click on the thing, `just qa`
The way to the rune's cell is Part 3 of `tasks/acceptance/hooks.md`, steps 1 and 2.
1. On the rune's cell (2, 4), facing west, Search until the floor plate is found (difficulty
   16; it can take several searches).
   *You will see* the pointer travel to the plate in the cell ahead, and the box: the
   searcher's name and "I found a Floor plate.".
2. While it rests there, left click without moving the mouse.
   *You will see* the plate's own action done as if you had pointed at it yourself ("Wedge it":
   "The plate is wedged and will not sink."), and the pointer come back.

## Part 3: a spell
The yard's rune at (2, 4) has an aura. With a caster who knows Detect Magic, cast it within six
cells of the rune.
*You will see* the pointer go to the rune (or to the edge of the view toward it, if it is
behind you or off the screen) and a box with no name: "Sensed by magic: Rune.". No row is marked.

## Part 4: reduced motion
Settings, Reduced motion on; then Part 1 step 1.
*You will see* the pointer on the lever at once, with no travel, and back at once.

## What to judge (things you might not expect)
- **A find takes your next click.** Until the pointer is back, a left click is the found
  thing's if it is in reach, and otherwise only brings the pointer back. So: use the crate, a
  member spots something else, and your next click within four seconds does not reach the
  crate unless you move the mouse first. This also holds for the third of a second the pointer
  travels. **Asked of you, open:** I would let a click go where the mouse really is whenever
  the pointer is not resting on a thing in reach.
- **The row is marked "> ", not coloured.** The interface has no highlight colour, and a row's
  colour already says the member's health. The mark is the one the fight uses for the member
  acting. A highlight colour would be a new role in the theme.
- **The box is the client's words**, with "a" or "an" by the thing's first letter.
- **A use can make a find of its own**: the engine looks after every command, so examining one
  thing can send the pointer to another.
- **The pointer can rest on a wall**: a spell finds things through walls, and the pointer points
  at where the thing is.
- **Nothing is shown with a screen up or in a fight**: a find made then is a log line only.
- **Insight finds nothing yet**: nothing in the engine uses it.
- **The log's words changed**: "Spotted: Rune" is now "(name) spots: Rune".
