# Acceptance: traps as objects, the engine (step 8, first piece, Try 1)

The script for your try of part A (`tasks/plans/traps-as-objects.md`). A trap is now an object
kind: it is found, disarmed by a roll with a tool, sprung by a bad slip, and may be nested in
another thing. The author's reference is `docs/hooks.md`, section "Traps". Nothing here touches
your world: `packs/the_lower_kingdoms` has no harm hook and places no trap. The editor's side
(placing, the palette, the hook builder) is parts B and C, with their own tries.

**What you will see.** At a trap alone in reach, Actions (bottom right) offers **"Disarm..."**
(corrected after Try 1, 2026-12-08: it was a plain "Use" that tried the disarm at once). It
opens "Within reach", where the trap's **Disarm** button stands with its roll and minutes, dim
with its reason when the tool is not carried. Interact (R) and a click on the trap open the
same screen; neither tries the disarm. Beside another thing (the chest) the entry is "Use..."
and the Disarm button is among that screen's; lines in the log for a disarm, a slip and a
sprung trap; hit points falling in the party panel. A nested trap draws nothing: its button
sits under the thing it is in, as "Disarm: Lock needle".

**What I have and have not seen.** I captured the first frame of the row and of the yard with
`just qa <map> --screenshot` (`.omnis/shots/traps.png`, `.omnis/shots/yard.png`): the row shows
the three snares and the gun as slabs on the floor down the corridor, and no vent. Every step
below is walked by commands in `omnis-sim/tests/traps.rs` (15 tests), and the buttons' labels
and the dim reason are read through the real session in `omnis-vector/tests/traps.rs`. At
Try 1 that test read the "Within reach" screen only, never the Actions entry that leads to
it, which is how the plain "Use" passed me; it now reads the entry, Interact and the click. I did
**not** walk it in a live window: a window started from my shell never runs its frame loop
(LESSONS 2026-10-22), and no game of yours was running to ask. So the cast screen's list of
targets with a trap in it, and how the log lines sit, are unseen by me.

The party: Brenna leads; Pip carries the thieves' tools and is the best hand; Ilvara knows Mage
Hand. Hit points are low (Ilvara has 7): a careless walk down the row can end the game.

## Part 1: the row, `just qa hooked:map:traps`

Six cells, walked west. You start at the east end facing west, the first snare in front of you.

1. **A snare in plain sight.** Open Actions and choose **Disarm...**: the snare's **Disarm**
   shows Sleight of Hand DC 12, 7 min. Try it until it ends one of three ways:
   - the roll makes 12: *you will see* "The snare's jaws are pinned." and the button is gone;
   - it misses by 4 or less: "The pick slips.", time passes, nothing else;
   - it misses by 5 or more: "The snare snaps shut." and **the member who tried** (Pip, not
     Brenna) loses 4.
2. **Safe is silent.** With the snare pinned, step onto it: nothing happens. (Armed, a step
   onto it gives "The snare snaps shut." and Brenna, who leads, loses 4.)
3. **Tuned easy.** The next snare is the same kind, placed with difficulty 1 and heavier teeth:
   its Disarm shows 1 and cannot fail. (Stepped on armed, it takes 7, not 4.)
4. **Tuned past anyone.** The third snare shows difficulty 30. Every try springs it on the one
   who tried. Leave it, or lose 4 a try; stepping over it armed costs Brenna 4.
5. **The spring gun.** No tool named, difficulty 30. A sprung disarm fires its harm on the one
   who tried: 5 once (its one shot), 2 each time, and 1 to everyone from the smoke. "Something
   clicks." is said only when it is stepped on: a sprung disarm fires what harms, nothing else.
6. **Two vents that cannot be disarmed.** The last cell has two hidden vents (found at 14 and at
   5). Search from the gun's cell: *you will see* a Vent spotted, with no Disarm offered. Step
   in: "Gas hisses up from the floor." twice and everyone loses 3 twice. **This can kill
   Ilvara**; skip the step if you want the party alive.
7. **Mage Hand.** Start the row again. From the start cell cast Ilvara's Mage Hand and pick the
   first snare as its target. *You will see* the same roll and the same three outcomes as step
   1, but when it springs, nobody is hurt: nobody stands at the snare.
8. **No tool.** (Optional.) Stow or drop Pip's thieves' tools and open Actions at a snare.
   *You will see* Disarm dim, with the tool it lacks as the reason.

## Part 2: a needle in a post, `just qa hooked:map:pit`

You start beside a post with a needle nested in it. The needle is in plain sight (its kind
names no difficulty to find), so it is listed at once.

1. Open Actions. *You will see* the post's own buttons, and under them **"Disarm: Needle"**
   (Sleight of Hand 12, no tool).
2. Cast Ilvara's Mage Hand and pick the needle. This kind lists Mage Hand among its spells, so
   there is **no roll**: *you will see* "The needle is eased out." and the Disarm is gone.
3. Pull the post: nothing springs and nothing more is said. A safe trap is silent, its own
   "The spring twangs." included.
4. Start the map again and pull the post without disarming. *You will see* "A needle springs
   from the post.", Brenna lose 2, then "The spring twangs."
5. Do not walk on west unless you want to see the other five traps: the last is a fall nobody
   survives.

## Part 3: the yard's plate and chest, `just qa`

The way there is as in `tasks/acceptance/hooks.md`, part 3: the lever in the north corner, the
gate in the hedge, then south two and west one to (2, 4).

1. At (2, 4) facing west, Search until "Floor plate" is spotted (difficulty 16; several
   searches). Its action is now **Disarm** (Sleight of Hand 12, thieves' tools, 5 minutes),
   where it was a wedge with no roll. Made safe: "The plate is wedged and will not sink." A slip:
   "The wedge slips; the plate is still live." A miss by 5 or more: "The plate sinks. Darts fly
   from the hedge." on the one who tried.
2. Step west onto the plate's cell, (1, 4), facing the chest. Search until "Lock needle" is
   spotted (difficulty 14). *You will see* no new shape: the needle is in the chest. In Actions
   the chest's own buttons are followed by **"Disarm: Lock needle"** (13, thieves' tools).
3. Ease it out: "The needle is eased out of the lock." Then force the chest: no needle springs.
4. Or leave it and force the chest: "A needle springs from the lock." once, as before. A
   disarm that misses by 5 or more springs the same needle on the one who tried, and it is then
   spent.

## Part 4: Detect traps, `just qa` (added 2026-12-08, after your Try 1)

Every line here is read by `omnis-vector/tests/detect.rs` from the Actions screen, or by
`omnis-sim/tests/detect.rs`. Unseen by me in a live window, as the rest.

1. Anywhere on the road, open Actions. *You will see* **"Detect traps (10 min)"** directly
   after "Search here". Interact (R) never does it.
2. At (2, 4) facing west (the way there is in part 3), choose it. *You will see* "<name> looks
   for traps: Perception N", the member being the party's best at Perception, then either
   "<name> finds a trap: Floor plate" (N of 16 or more) or "No traps found here". Ten minutes
   pass each time.
3. On the plate's cell, (1, 4), facing the chest, choose it again: a roll of 14 or more finds
   the needle in the lock, "<name> finds a trap: Lock needle".
3a. **Corrected after your second try (2026-12-08).** A look now names every trap in reach the
   party already knows of, whatever it rolls: one in plain sight, and one found earlier by the
   eye, a search or a look. `just qa hooked:map:traps`, at the start, choose Detect traps:
   *you will see* "Known traps here: Snare (armed)" then "No other traps found". In the yard,
   a look after the plate is found says "Known traps here: Floor plate (armed)". "No traps
   found here" is said only when no trap is known in reach and the look found none.
4. At the lever's corner before the lever is found, Detect traps never finds the lever (it is
   hidden and no trap); "Search here" does.

5. **Weighing a try (added 2026-12-08, at your word).** Every check on the "Within reach"
   screen now names who would roll it and their bonus beside the difficulty. `just qa
   hooked:map:traps`, Actions, "Disarm...": *you will see* "[Disarm]  Sleight of Hand DC 12
   (best: Ilvara +3)  7 min". It is Ilvara and not Pip because Pip has no Sleight of Hand and
   their Dexterity bonuses are equal (+3); the tie goes to the marching order. Pip leads here
   once thieves' tools count (D4). The bonus leaves out a buff such as Guidance.

Not built yet, and next (`tasks/plans/detect-traps-and-expertise.md`, D3 to D8): Expertise
and proficiency with thieves' tools, so today the rogue is better at this only by Wisdom and
by having Perception.

## Things that may surprise you

- **A spell that only disarms cannot be tried by hand yet.** The fixture's "Unbind" is known to
  nobody in the qa party (a new member learns the first cantrips of the class's own list). The
  listed-spell rule is tried through Mage Hand on the post's needle (part 2, step 3); Unbind is
  proven in the tests only.
- A disarming spell works on the road only. In a fight there is no thing to aim at.
- A found trap you walk 10 squares from is forgotten and must be found again; a disarmed one is
  never forgotten.
- A nested thing is looked for like any hidden thing in the cell, by "Search here" or by
  "Detect traps" (part 4).
- The best hand need not hold the tool: the party carries it.
- The object stamp in the editor now offers the five base trap kinds in every pack. Placing one
  works; placing it *inside* a thing, and tuning it, wait for part B.

## What to tell me

Pass or fail for each numbered step, and anything that reads wrong: a label, a line in the log,
a button's place among the actions, a reason that does not say enough.
