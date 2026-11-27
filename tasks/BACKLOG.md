# Backlog: small findings and unused assets

Started 2026-10-11 (owner: "add all the small findings and extra assets to a BACKLOG.md file to review later for
addressing and removing"). Each entry says what the player or the reader sees, what is actually so, and where it was
found. An entry leaves this file when it is fixed (with a test, for a bug), moved into `tasks/TODO.md` as planned
work, or dropped by the owner.

Features and planned work stay in `tasks/TODO.md`: Look and Map, removing or editing a party member,
`DevCommand::Pass`, the `data.*` ops, `scripts/mcp-probe.py`, the rhai Socket re-audit.

## Interface
- **An initiative order widget on the fight screen** (owner's QA note on combat in feet, 2026-11-14: "Backlog a
  future order UI widget"). Who acts next and after, read from `CombatView.order` and `current`; today the order
  is one line of the log at the fight's start.
- **The HUD clock line has lost the date** (found at P9).
  - The player sees "Day 40 14:20", counted from the party's age.
  - The retired client showed the date and the age: "Year 1 day 40 14:20 night  age 2y 40d", with narrower forms for
    a narrow window. In a town the date snapped back while the age never went back (M8 Part 1, accepted).
  - `Here.date` already carries the date, so the fix needs no engine change. The old `panels::clock_text` and its
    tests: `git show 736558c:crates/omnis-app/src/panels.rs`.
- **At 200% the party column's entries wrap** (P8).
  - The column keeps a quarter of the window, so long entries break over two lines at the largest scale.
- **The picture window draws every monster as the rat** (P7).
  - Whatever the fight is against, the picture shows the rat.
- **Two of P6's calls are unconfirmed by the owner:**
  - down members show in red;
  - dead members stay dim, with "dead" in red.

## Tools and developer features
- **An offscreen `--screenshot` into a missing directory writes nothing and exits 0** (found at P9; older than P9).
  - `cargo run -p omnis-vector -- --screenshot .omnis/new/x.png` logs "Cannot save screenshot, IO error: No such
    file or directory" and the run succeeds.
  - Fix: create the parent directory, or exit non-zero.
- **A flag's Set on the debug panel cannot be tried** (P8).
  - The shipped packs declare no flags, so the World page shows "The packs declare no flags". The Set path is
    tested only through the model.
- **Pack text is not checked for non-ASCII.**
  - Screen words are kept ASCII by rule (presentation-ARCHITECTURE §7.4). Text that comes from a pack is not
    checked, so a pack could show glyphs the fonts lack.

## Docs and wording
- **The editor's toolkit is contradicted** (found at P9). **Resolved 2026-10-14: the owner chose `bevy_ui`; the docs agree.**
  - ARCHITECTURE A11 chose `bevy_ui` with Feathers for the editor; presentation-PRD §8 says the editor keeps
    `bevy_egui` until revisited. Feathers left the workspace with `omnis-app`.
  - ARCHITECTURE §8.2 marks it open. Decide it when the editor is planned (`tasks/plans/editor-v1.md`).
- **`assets/README.md` still says Inter and Alegreya Sans are compiled into the Feathers client only** (P8).
  - Since P8 every build of the game compiles them in (`omnis-vector/src/shell/fonts.rs`). This is the owner's file.
    `ATTRIBUTION.md` was corrected at P9.
- **`Op::Screenshot`'s doc still says "the canvas"** (`omnis-sim/src/ops.rs:123-129`, found at P9).
  - The protocol keeps both targets, `canvas` and `window`, and the game captures its window for both. A simulation
    crate, so it was left alone at P9.
- **Test names still say `other_client`** (found at P9).
  - For example `tests/inventory.rs::the_kit_s_events_read_as_the_other_client_s_lines`. The comments say "the
    retired client" since P9; the function names were left as they were.

Found 2026-10-20 in a read-only review of `ARCHITECTURE.md` (every item checked against the files it names). Fixed
the same day: the `ARCHITECTURE.md` items (§2, §3, §4.9, §9.3, §14, §15, A9), the lint's fail-open Bevy check, the
retired Feathers and canvas state in PRD D26, §11.1 and §14, the performance floor's wording in §11.1,
presentation-PRD §9's "3D features", and the headless-versus-offscreen sentence in presentation-ARCHITECTURE §10.3.
Left, waiting on a planned change:
- **The blank seed is clock-based, not OS entropy** (found 2026-10-21 by the accounts study): ARCHITECTURE §11
  says the client draws a blank seed from OS entropy; `omnis-vector/src/shell/screen.rs:280` draws it from
  `SystemTime` nanoseconds through `splitmix64`. Harmless for a seed; unusable for a key. `getrandom` 0.4.3 is
  already in the tree for the day a key needs it (`tasks/plans/study-accounts.md`). Fix the sentence or the call.
- **Ceiling height controls** (owner, 2026-11-12, from the hand test of Bevy 0.20): a ceiling's height is
  derived today, a wall above the floor and never below a wall above the level's own height
  (`omnis-vector/src/ground.rs` `Ground::roof`), so a dip gains headroom and a rise lifts its ceiling. Wanted
  later: a ceiling height an author sets, per cell or per room, in the map data and the editor (a vault, a
  crawlway, a cave roof), with the engine's sight rule read against it.
- **Hidden piles** (2026-11-12): a ground pile has no `hidden` field, so Search has nothing to find in one; it
  lists the piles in reach. A cache the party must search for is an object kind with a hide difficulty today.
  A `hidden` on a pile would be a small addition if the owner wants loose loot to be findable.

## Dependencies
- **The seed's clock entropy** (`crates/omnis-vector/src/shell/screen.rs:281`, `SystemTime`) against ARCHITECTURE §11's
  "OS entropy": harmless today; `getrandom` is already in the tree for the day a key needs it (D29). From the accounts
  study, question 9 (2026-10-21).
- **`smartstring` RUSTSEC-2026-0249** (through rhai): to add to ARCHITECTURE §13's dependency notes.
- **`ttf-parser` 0.25.1 RUSTSEC-2026-0192** (an "unmaintained" notice, no patched version): reached only on
  Linux, through winit's Wayland window decorations (`winit` → `sctk-adwaita` → `ab_glyph` → `owned_ttf_parser`;
  `cargo tree --target all -i ttf-parser`). It is not in the macOS build. Reviewed with the Bevy 0.20 move
  (2026-11-12): unchanged, 0.20 keeps winit 0.30 and the same path; Bevy's own text is parley and swash.
- **`webgl2` is enabled transitively** (found 2026-10-20). Bevy's `2d` and `ui` groups pull `default_platform`,
  which carries `webgl2` (`bevy_internal/webgl` → `bevy_render/webgl` → `wgpu/webgl`). Presumed inert on a native
  target; not verified. Checked with the Bevy 0.20 move (2026-11-12): still enabled the same way.
- **Bevy 0.20.1** (published 2026-10-28) is thirty days old on 2026-11-27 (**due now**, as of the documents pass of that day; not started): move the pin and release the `bevy_*`
  crates held at 0.20.0 in `Cargo.lock`. Its ten commits touch nothing the client uses (ruzstd, serde features, a
  buffer size, reflection, fog volumes, bsn). Six crates are held back for age with it and can move then:
  `toml` 1.1.8, `toml_writer` 1.1.3, `toml_datetime` 1.1.2, `serde_spanned` 1.1.2, `lalrpop-util` 0.23.1,
  `annotate-snippets` 0.12.16.
- **Copy, cut and paste in text fields** arrived with Bevy 0.20, on an in-app clipboard (the `system_clipboard`
  feature is off, so nothing reaches the OS clipboard). Whether the editor's RON view should use the system
  clipboard is the owner's choice; it adds the `arboard` crate.
- **The offscreen capture depends on frame time** (found 2026-11-12): the view eases for the first frames, so two
  builds differ by a fraction of a pixel in the floor lines and `--walk` varies run to run. Screens with no 3D
  view behind them (title, new game) are exact. A capture meant as a baseline needs a fixed time step.

## Rendering direction: GPU-first (recommendation, 2026-10-20)
The owner's concern (2026-10-20): an early miscommunication left the rendering built with old techniques. Found in
the read-only review: the look is the owner's (presentation-PRD X3, X13), the grid with quantized steps is the
rules, and neither is a rendering technique. The technique is Bevy's debug-drawing path: `shell/render.rs::draw`
walks every segment each frame, computes a fog fade on the CPU and submits a gizmo line, which Bevy re-uploads
every frame. The only retained geometry is the fills mesh (M8.5 step 3). There are no shaders, materials, compute
passes or render-graph nodes of the project's own anywhere in the repo. The whole GPU-facing surface is one file,
`shell/render.rs` (281 lines); the 1,866 lines of Bevy-free core (`geometry`, `fill`, `ground`, `scene`, `shapes`)
decide what exists and stay whatever is done below.

The measurement already made says where the time goes (presentation-ARCHITECTURE §8.6, offscreen, release, a
300-frame walk): 1.9 to 2.2 ms mean at 1920×1080 and the same at 5120×1440. No change over 3.5× the pixels means
the GPU is idle and the cost is CPU submission. At 2 ms a frame it is not a performance problem today; the case
for GPU-first is capability, not speed: pixel-constant anti-aliased lines, relief (X10), depth levels (X17),
density and glow (X13) are each planned, and on the current path each adds to the per-frame CPU loop.

Three sizes, each a candidate for `tasks/TODO.md` when the owner chooses:
1. **Retained geometry with an own shader** (the design already deferred in presentation-ARCHITECTURE §8.2 and
   VA4). Lines become `LineList` meshes built on change and drawn through a custom `Material` whose vertex and
   fragment shaders do fog, fade, pattern and weight; the per-frame CPU loop goes. New surface: one WGSL file
   (about 100 lines), a material module, a rewrite of `render.rs`. No new crate: `bevy_pbr`, already enabled, has
   the material trait. The core is untouched and the headless tests stand. This is also the measurement X20 asked
   for before the floor is set.
2. **The look computed on the GPU.** Lines expanded to screen-space quads in the vertex shader for pixel-constant
   width and anti-aliasing; relief as displacement over a per-map heightfield texture instead of the CPU noise
   planned for M8.5 step 5; depth levels and fog as material parameters; objects, piles and beings instanced. The
   CPU sends a scene once and a few uniforms a frame. Three to four shaders, an instancing path, a texture upload a
   map. This is where "GPU first" becomes true.
3. **A GPU-resident map.** Cells, heights and edges uploaded once as storage buffers; a compute pass or procedural
   vertex shader generates walls, floors and relief; a door opening is a one-cell update. The core shrinks to the
   collision mirror and the uploader. Needs render-graph and compute code, the most Bevy-version-sensitive kind;
   the agreement tests lose their CPU geometry reference. A horizon, not an exclusion.

What each size costs beyond code:
- **Docs.** Size 1 fits presentation-PRD X3 ("can grow into meshes"), X20 and VA4 as written. Sizes 2 and 3 are a
  presentation-PRD amendment (the owner's departure adds a direction) and change VA1, VA4 and §8.2.
- **Testing.** The gate has no GPU. Size 1 keeps the pattern (core tested headless, captures as acceptance on the
  owner's machine). Sizes 2 and 3 move the look into shaders that no headless test sees. Answered 2026-10-21
  (`tasks/plans/study-multi-platform.md` §2): GitHub's macOS runners do expose Metal; Bevy's own
  `example-run.yml` captures screenshots on `macos-14`, Linux under `xvfb` with Mesa's Vulkan, Windows with DX12.
  CI can check the picture when the owner wants it to.
- **Ordering.** Shader APIs churn between Bevy versions and the 0.20 move is planned. Shaders written on 0.19.1
  are written twice. Do 0.20 first.
- **Dependencies.** None at any size. Own WGSL in the repo matches the self-supporting rule; no line-rendering
  crate is needed.

**Chosen and built (2026-11-12):** the owner chose size 1 with size 2 designed in; size 1 is built
(`tasks/plans/rendering-size-1.md`, presentation-ARCHITECTURE §8.2), with one item of size 2 pulled forward at
the owner's choice (screen-space line width: a plain line list is one pixel wide). Size 2's design is
`tasks/plans/rendering-size-2.md`. The text below is the recommendation as it stood.

**Recommendation:** size 1 straight after the Bevy 0.20 migration, with size 2 designed in the same amendment so
the shader is written once with width, fog and relief in mind; size 3 stays a horizon. When the owner chooses, the
chosen size moves to `tasks/TODO.md` with a plan under `tasks/plans/` and the amendment text for
`presentation-PRD.md`.

## Assets no code uses (review for removal; the owner's files)
Found at P9, when `omnis-app` left. Nothing here is deleted without the owner.
- `assets/fonts/inter/Inter-Bold.ttf` and `assets/fonts/alegreya-sans/AlegreyaSans-Bold.ttf`.
  - Only the retired client compiled them in (`feathers_fonts.rs`). The game uses the Regular faces.
- The baked tileset sprites in `packs/test/assets/tilesets/`.
  - Only the retired client drew them (`plan.rs`). The tileset data under `packs/test/data/tiles` is still loaded
    and validated by `omnis-data` and `omnis-cli validate`, and maps name a tileset, so removing the sprites means
    deciding what the tileset data is for.
- `assets/openrtp-tiles/*.png`.
  - No client loads them. They are the source sheets for `omnis-cli tileset bake` (`packs/test/bake/*.ron`), so they
    stand or fall with the baked tilesets above.
- Not code-referenced yet, but the owner's work in progress (listed so the review is complete, not proposed for
  removal): `assets/basic-glb-components/`, `assets/basic-svg-components/`, `assets/private/time-fantasy-icons/`.
