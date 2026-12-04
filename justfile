# Start the game: the client (package omnis-vector, binary omnis), fullscreen, the base pack and the owner's world (packs/the_lower_kingdoms), at the
# title. Flags pass through: `just run --windowed`, `just run --seed 7` (straight into a game).
run *args:
    cargo run -p omnis-vector -- {{args}}

# Start a game on one of the test fixtures' maps, in a window: what the checks and captures of the
# 3D view are made on. `just qa` is the yard (objects, piles, a being); `just qa heights:map:hills`
# (relief), `just qa levels:map:tower` (levels and joins), `just qa test:map:town` (doors, portals).
# `just qa hooked:map:row` and `just qa hooked:map:pit` are the hooks fixture: a ward, a slide, a
# barred gate and a lever; a row of traps that ends in a fall nobody survives. `just qa hooked:map:shrine` is
# what a member bears: a cursed blade and a gag in a chest, a shrine, a fountain (`tasks/acceptance/character-hooks.md`). The yard has a hidden
# dart plate at (1, 4) before a chest with a needle in its lock at (0, 4) (`tasks/acceptance/hooks.md`).
# East of the yard, through the gate in the east edge of (6, 2), is a long hall with four slow shamblers
# 140 ft off: a fight at a distance, for Advance, long shots and watching a mob close.
# The shrine and the yard are joined by a passage (pack `qa`): the signpost behind the shrine's start
# and the one at the yard's (2, 0).
# More flags pass through: `just qa objects:map:yard --settings .omnis/test-saves/still-low.ron`.
qa map="objects:map:yard" *args:
    cargo run -p omnis-vector -- --windowed --pack packs/base --pack crates/omnis-sim/tests/packs/test --pack crates/omnis-sim/tests/packs/heights --pack crates/omnis-sim/tests/packs/levels --pack crates/omnis-sim/tests/packs/objects --pack crates/omnis-sim/tests/packs/hooked --pack crates/omnis-sim/tests/packs/qa --seed 1 --entry {{map}} {{args}}
