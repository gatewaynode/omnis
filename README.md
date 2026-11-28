# Omnis

Omnis is a turn-based, first-person, grid-crawling open-world RPG inspired by the classic 1980s
Might and Magic I and II. The intent is to build on that open-world style with modern
conveniences, an ecosystem and environment engine, a story-building engine, and wider player and
non-player character building and advancement. From the ground up the game is designed to carry
the environment-editing and content-management systems that extremely complex world features and
stories need. The world will also support fully procedural generation, so vast areas can be
created and then left as they are or customized by hand.

`PRD.md` says what the game is; `ARCHITECTURE.md` says how it is shaped. Both are the source of
truth for every decision below. `tasks/TODO.md` is the execution plan; what each milestone delivered
is recorded in `tasks/archive/`.

## Status

The MVP is built and played: Phase 1 of `PRD.md` §13 is complete, the editor included (M5, 2026-10-25). Each milestone was
played by the owner before the next one started; the record of each is in
`tasks/archive/TODO-2026-10-20.md`.

| Milestone | Delivered |
|---|---|
| M0 | Workspace, lints, CI |
| M1 | Walkable dungeon, the automap, golden replays |
| M2 | Live instrumentation: the CLI, the dev socket, the MCP bridge |
| M3 | Party and characters on the SRD 5.1 structure |
| M4 | Turn-based combat with a dice log |
| M5 | Editor v1 (W1 of `tasks/TODO.md`): the ops and MCP tools, the plan view and brushes, forms for every placement, the author's notes, a 3D preview, Playtest, the RON text editor; `packs/test` re-authored through it (M5.10) |
| M6 | Spells, items and equipment, remote sensing through a spyglass, a debug menu |
| M7 | Town and services, rest, progression, the turn budget and declared reactions |
| M8 | Subjective time with reconciliation, the signal bus, the engine's API (`docs/api.md`) |
| Protocol 2 | Definitions named by string id on the wire; members by identity |
| Vector adoption | The 3D vector client `omnis-vector` replaces the 2D client at parity (P0 to P9) |
| M8.5 | Elevation, levels and stairs, objects in data, occluding fills, the camera's pitch, the save model and saves by name across changed packs |
| Targeting | One flow for choosing a target on the road and in a fight; the engine lists every possible target and why one is refused |
| Combat in feet | Fights counted in feet (distance, reach, normal and long range, the Advance action), an opening strike from the road, objects and doors that take damage, break, and are repaired by tools, supplies or the mending cantrip, doorways that fall in and are cleared, a Push spell, the marching order |

Next is the plan in `tasks/TODO.md`: the look in data, the world's structure (M9), the living world
(M10, M11) and release (M12), toward the owner building the first locality.

## Layout

The workspace is a set of small crates. The simulation crates are `no_std`, use integers only,
and never touch Bevy, the clock, threads, or the network, so a replay produces the same
fingerprint on every platform. A CI job fails the build if any of them breaks that rule.

| Crate | Role |
|---|---|
| `omnis-core` | Ids, fixed-point numbers, dice, seeded random streams, map primitives |
| `omnis-expr` | The Rhai wrapper: `no_float`, `only_i64`, checked |
| `omnis-data` | The pack loader: RON data files, text, rules, tilesets; the only crate that reads files |
| `omnis-rules` | Characters, checks, saves, spells, effects, equipment slots |
| `omnis-sim` | The world, commands, events, movement, visibility, combat, casting, items, sensing, saves |
| `omnis-vector` | The game client (binary `omnis`): Bevy 0.20.0, a walkable 3D view in glowing lines, a 2D fight screen, buttons for every action (`presentation-PRD.md`) |
| `omnis-cli` | Headless subcommands: validate, replay (and `--time`), wander, play, map text, world tidy, pack seal, schema dump, tileset bake |
| `omnis-mcp` | The MCP bridge that lets an agent drive the game or a headless world |
| `omnis-icon` | The Lucide icon set (ISC, `assets/svg-icons/`) compiled in and read as strokes: a dependency-free SVG subset reader, path flattening with arcs, every icon by name |

Game content lives in `packs/`. `packs/base` is the shipped content (SRD 5.1 material under
CC-BY-4.0, see `ATTRIBUTION.md`); `packs/the_lower_kingdoms` is the owner's world under construction, the game's
default beside the base pack. The tests and the golden replays run against `crates/omnis-sim/tests/packs/test`,
a frozen fixture (id `test`, sealed once, never saved onto), so building the world moves no test. Every number a rule needs is a value or a Rhai slot in the pack's `rules/` files: Rust rolls
the dice, Rhai adds and compares.

## Building and running

The toolchain is pinned by `rust-toolchain.toml`. Dev builds carry the `devtools` feature (the
dev socket, `Dev` commands, the debug panel); a release build turns it off.

```sh
just run                                     # the game, the same as the next line; flags pass through
cargo run -p omnis-vector                    # the binary omnis: fullscreen, at the title; --windowed, --monitor N, --pack DIR
cargo run -p omnis-vector -- --windowed --editor test:map:dungeon   # the editor (M5.4), that map open; --editor alone opens none
cargo run -p omnis-vector -- --seed 7        # straight into a game with a fixed party of four; --save FILE names the quick save
just qa                                      # a game on the test fixtures' yard, in a window; `just qa heights:map:hills`, `levels:map:tower`, `test:map:town`, `objects:map:forge` (a smith, a door and a crate to break and repair)
cargo run -p omnis-vector -- --seed 7 --entry test:map:meadow   # start on that map, not the packs' entry
cargo run -p omnis-vector -- --frame-stats   # log the frame times, vsync off
cargo build -p omnis-vector --release --no-default-features   # the shipped build: no dev socket, no debug panel
cargo run -p omnis-vector -- --screenshot shot.png --size 1600x900   # an offscreen capture, then exit
cargo run -p omnis-vector -- --screenshot t.png --screen title       # any screen: title, new-game, create-party, pause, actions, verbs, inventory
```

The client is described in `presentation-PRD.md` and `presentation-ARCHITECTURE.md`. It starts at a
title (New game, Load quick save, Settings, Quit), makes a new game's party, walks a 3D view drawn
in lines, opens doors, visits town services, fights on a 2D screen, rests, and saves and loads. From
the road a member can strike a group, an object or a door in sight (a struck group begins the fight),
repair what is damaged or broken, and clear the rubble of a doorway that fell in. A damaged thing is
drawn cracked on the side it was struck from, and a broken one as a wreck.

Every action has a button; the keys are shortcuts, and every one of them can be changed in the
settings (Esc, Settings, Keys). As they start: W and S or the up and down arrows walk, A and D
sidestep, the left and right arrows turn, Q and E turn a quarter, Left Shift runs while held and
Caps Lock keeps the run on, and Space hops the view. Running only makes the steps come faster: each
still costs its minutes. The game draws its own pointer, a small circle with a dot, which becomes
two turning rings wherever a left click does something: a button, or a pile, a crate, a door or a
group in the party's square or the one it faces. A click there, or R, does that thing; R with
nothing pointed at does the obvious thing on the square or lists what can be done, and a right
click opens that list. A left click on nothing turns mouse look on or off (it comes back by itself
after a screen or a fight); with it on the pointer stands at the middle of the view. C opens the
camp, and Esc the pause: Resume, Save, Load, Save log,
Settings, Debug (in a game with developer tools; also the backtick key), Quit to title and Quit.
A member's sheet, inventory, spells and Attack open from the party column, and the marching order
from its Order... button. In a fight, the buttons pick
the action and a click on a figure the target; the number keys pick from a list. Saves are RON
files; the quick save defaults to `.omnis/quick.ron`, the player's settings to
`.omnis/settings.ron`; a start that fails leaves its reason in `.omnis/last-error.txt` as well as on stderr
(Windows shows the game no console). A save holds the party and what it changed; the world it plays in is kept
beside it under `.omnis/worlds/`, and `omnis-cli world tidy` (or the debug page's Tidy) lists the
world files no save names and deletes them only when asked.

## Verification

`scripts/verify.sh` is the gate every commit passes before it lands. It runs formatting, clippy
on every target and on the client's library with and without developer tools, every test, the simulation-crate
lint, the dependency-duplicate check, and pack validation, and it exits non-zero on any failure.
CI runs the same steps plus the golden replays
through the CLI, on macOS as the required check and on Linux and Windows as advisory jobs that report and
never block (PRD D31).

```sh
scripts/verify.sh
cargo run -p omnis-cli -- validate packs/base packs/the_lower_kingdoms
cargo run -p omnis-cli -- validate packs/base crates/omnis-sim/tests/packs/test
cargo run -p omnis-cli -- replay crates/omnis-sim/tests/replays/walk.ron --pack packs/base --pack crates/omnis-sim/tests/packs/test
```

On macOS, `cc` finds clang through `xcodebuild -find clang`, which reads Xcode's license file. A
sandboxed shell (an agent session) cannot read that file, so every fresh link fails there even
with the license accepted. Point the build at the Command Line Tools for that process instead:

```sh
DEVELOPER_DIR=/Library/Developer/CommandLineTools scripts/verify.sh
DEVELOPER_DIR=/Library/Developer/CommandLineTools cargo test -p omnis-sim
```

The variable affects only the command it prefixes. A gate with nothing new to link proves nothing
about the linker; check a toolchain change with a fresh target directory.

## Driving the game from an agent

`omnis-mcp` speaks the Model Context Protocol on stdio. `.mcp.json` launches it against a running
dev build through the address the game writes to `.omnis/dev.addr`; with `--headless` it hosts a
world of its own. The bridge exposes 49 tools: `game_status`, `world_query`, `sim_command`,
`sim_script`, `events_tail`, `viewport_get`, `map_text`, `automap_get`, `save_write`, `save_read`,
`save_check`, `pack_reload`, `screenshot`, `screen_text`, `party_get`, `party_create`, `combat_get`,
`service_get`, `rest_get`, `cast_get`, `targets_get`, `objects_get`, `creation_get`, `rules_list`, `rules_get`, `rules_set`, `time_clocks`,
`time_reconcile`, and the editor's (M5.3) `editor_status`, `editor_maps`, `editor_open`, `editor_new`, `editor_paint`,
`editor_place`, `editor_edit`, `editor_undo`, `editor_redo`, `editor_save`, `editor_files`, `editor_read`, `editor_check`,
`editor_write`, `editor_note`, `editor_note_set` and `editor_notes`, and for what the loaded packs define
`data_kinds`, `data_list`, `data_get` and `data_text`. Each tool is an op of the simulation's JSON protocol, the engine's API for
clients other than the Rust library (`ARCHITECTURE.md` §4.9). What a command changes of value is
also listed as its deeds, for hooks and for a later mediator (`docs/deeds.md`; being built).

```sh
cargo build -p omnis-mcp
target/debug/omnis-mcp --headless --pack packs/base --seed 1
```

## Licensing

The code is licensed under MIT or Apache-2.0, at your option (`LICENSE-MIT`, `LICENSE-APACHE`).
Original game content is CC-BY-4.0. Third-party material, its terms and where it is kept are
listed in `ATTRIBUTION.md`. Might and Magic is a trademark of its rights holder; Omnis reproduces
none of its text, art, maps or names.
