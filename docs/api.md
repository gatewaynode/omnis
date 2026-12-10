# The Omnis engine API

Reference for developers on other tracks (an alternate UI, external tools, test harnesses) who
code against the simulation while it is still being built. It describes the API **as built**,
protocol version 2. The rules behind it are in `ARCHITECTURE.md` §4.9; when this document and
the code disagree, the code wins and this document has a bug.

`crates/omnis-mcp/tests/api_doc.rs` fails when this document misses an op, a reply tag, an error
kind, a command, a dev command, an event or a rejection. `crates/omnis-mcp/tests/vocabulary.rs`
fails when a field name on the wire carries two meanings (§4).

## 1. Overview

Omnis's simulation (`omnis-sim`) is a deterministic, turn-based engine for an SRD 5.1 variant:
a party of up to six walks a grid, meets monsters, fights in rounds, casts, rests, trades and
levels. All state lives in one `World`; it changes only when a `Command` is applied, and every
change is reported as a list of `Event`s. Beside the events a command has its **deeds**, the short
list of who changed what of value (Tier 1 only for now; §9 and `docs/deeds.md`).

The API has two tiers that share one version:

| Tier | What | Use it when |
|---|---|---|
| 1 | The Rust library, `omnis_sim::api` | Your client is Rust and runs in the same process (the app, the CLI, a test, another Rust front end). |
| 2 | The JSON op protocol, `omnis_sim::ops` | Anything else: another language, another process, a script, an agent. |

**Version.** `ops::PROTOCOL` is `2`. A client calls `game.status` first and checks the
`protocol` field of the reply. See §12 and §13 for what moves it.

**Not API.** Anything not re-exported from `crates/omnis-sim/src/api.rs` is internal and may
change without notice. In particular:

- `World`'s fields are public for the simulation's own tests and tools, never for clients. Read
  state through the views (§7). The app is held to this by the compiler (its `SimWorld` keeps
  the world private).
- `world.query` reads the world's serialized shape by path. It is a debugging aid; its paths
  change whenever the world's layout does, with no version bump.

## 2. Quick start, Tier 1 (Rust)

```rust
use omnis_sim::api::*;
use std::path::Path;

let data = load_packs(&[Path::new("packs/base"), Path::new("crates/omnis-sim/tests/packs/test")])?; // Result<Data, LoadReport>
let mut world = World::new(&data, 1, Settings::default())?;                  // seed 1
match apply(&mut world, &data, Command::Step(Direction::Forward)) {
    Ok(events) => { /* Vec<Event>, in the order they happened */ }
    Err(rejection) => { /* a Rejection: the rules refused; the world is unchanged */ }
}
let place: Here = here(&world, &data);        // mode, position (a Place), date, may_save, ...
let party: PartyView = party_view(&world, &data);
```

- `apply(&mut World, &Data, Command) -> Result<Vec<Event>, Rejection>`. A command is validated
  in full before anything changes, so a `Rejection` leaves the world and its random streams
  untouched. A `Rejection` is a rule refusal (not your turn, cannot afford, a wall), not an error.
  Bad pack data found mid-command surfaces as `Rejection::Rule`, never a panic.
- `World::new(&Data, seed, Settings)` fails only with `NewGameError::NoEntryMap`.
- `World::to_ron`, `World::from_ron(text, &Data, force)` and `World::fingerprint` write, read
  (migrating older schemas) and hash a whole world, a snapshot. A save is not one since M8.5 7d:
  `save::save_files` and `save::load_save` write and read the character save and the world
  folder; `journal::apply_changes` lays a journal's changes over a world; `save::fold` folds it
  (7e), and `save::tidy_list` picks the world-folder files no save names. `Replay::record` and `Replay::check` re-run a
  command list and compare fingerprints.
- The new world's party is empty; create members with `Command::Party(PartyCommand::Create(..))`.
- `Dev` commands are refused (`DevOnly`) unless `Settings.devtools` is true.
- Tier 1 also has `dispatch(&mut World, &Data, &Op) -> Result<Reply, OpError>`, the Tier 2
  protocol in process without JSON; it refuses the host ops (`Op::is_host`) with `HostOnly`.

## 3. Quick start, Tier 2 (JSON)

### Transports

| Transport | Where | Notes |
|---|---|---|
| Dev socket | The game client, feature `devtools` (on in debug builds, compiled out of release): `omnis-vector` (`just run`, the binary `omnis`) | TCP on loopback (`127.0.0.1:0` by default, any free port). The bound address is written to `.omnis/dev.addr` in the working directory. Newline-delimited JSON: one request per line, one reply per line. A line longer than 1 MiB (`MAX_LINE`) drops the client. One client at a time; a second is told `another client is connected` and closed. No auth beyond loopback. |
| `omnis_cli::Headless` | In process, Rust | `Headless::new(packs, seed)` then `handle(&Op) -> Result<Reply, OpError>`. No window: `screenshot` and `screen.text` answer `Failed`. Its world has `devtools` on. |
| MCP bridge `omnis-mcp` | stdio, JSON-RPC 2.0 | One MCP tool per op; the tool name is the op name with `_` for `.` (`game.status` is `game_status`). `omnis-mcp` talks to the running game through `.omnis/dev.addr`; `omnis-mcp --headless [--pack <dir>]... [--seed <n>]` runs a `Headless` world in process. Tool descriptions and input schemas: `crates/omnis-mcp/src/tools.rs`, `schema.rs`. |

Socket envelope: request `{"id": <any JSON>, "op": "<name>", "args": {...}}`; reply
`{"id": <same>, "ok": true, "result": <Reply>}` or `{"id": <same>, "ok": false, "error": <OpError>}`.
`args` is omitted for ops that take none (`{}` or `null` is accepted too). A request that is not
JSON, not an object or not an op is answered with `BadRequest`; one sent before a game is
running is answered `BadRequest` too.

### A real exchange

Captured from a `Headless` world on `packs/base` and `packs/test`, seed 1 (long `Visible` tile
lists shortened with `...`).

```text
> {"id":1,"op":"game.status"}
< {"id":1,"ok":true,"result":{"clock":{"day":0,"elapsed":0,"era":0,"minute":0},"date":{"day":0,"era":0,"minute":0,"minutes":0,"night":true,"year":0},"fingerprint":"3412d45a770d0c6b","groups_cleared":[0,0],"may_save":true,"mode":"Explore","packs":[{"hash":10297398543596196832,"id":"base","version":"0.1.0"},{"hash":9493551322087149983,"id":"test","version":"0.1.0"}],"position":{"facing":"West","map":"test:map:town","x":10,"y":2},"protocol":2,"reply":"status","seed":1,"service":null,"settings":{"devtools":true,"permadeath":false,"save_rule":"Anywhere"},"turn":0}}

> {"id":3,"op":"party.create","args":{"character":{"name":"Wren","race":"base:race:human","class":"base:class:cleric","background":"base:background:acolyte","alignment":"LawfulGood","scores":[15,14,13,12,10,8],"skills":["History","Medicine"]}}}
< {"id":3,"ok":true,"result":{"events":["PartyChanged",{"Visible":{"tiles":[{"depth":0,"offset":0,"x":10,"y":2}, ...]}}],"reply":"events"}}

> {"id":4,"op":"sim.command","args":{"command":{"Turn":"Left"}}}
> {"id":5,"op":"sim.command","args":{"command":{"Step":"Forward"}}}
< {"id":5,"ok":true,"result":{"events":[{"Moved":{"from":{"facing":"South","map":"test:map:town","x":10,"y":2},"to":{"facing":"South","map":"test:map:town","x":10,"y":3}}},{"TimeAdvanced":{"day_rolled":false,"holder":"party:0","minutes":1}},{"Visible":{"tiles":[...]}}],"reply":"events"}}

> {"id":6,"op":"sim.command","args":{"command":{"Encounter":"Attack"}}}
< {"error":{"kind":"Rejected","rejection":"WrongMode"},"id":6,"ok":false}

> {"id":11,"op":"combat.get"}
< {"error":{"kind":"NoEncounter"},"id":11,"ok":false}
```

An attack in a fight, showing roll traces (the first hit in the golden fight replay,
`crates/omnis-sim/tests/replays/fight.ron`):

```json
{"AttackResolved":{"ac":12,"attacker":{"Member":0},"crit":false,"hit":true,
  "roll":{"bonus":null,"face":17,"mode":"Normal","modifier":3,"proficiency":2,"total":22,
          "trace":{"dice":{"count":1,"modifier":0,"sides":20},"rolls":[{"draw":7,"raw":3255901076,"value":17}],"stream":"combat","total":17}},
  "target":{"Monster":{"index":0,"stack":0}}}}
{"Damage":{"adjust":"None","amount":8,"kind":"Slashing","raw":8,
  "rolls":[{"dice":{"count":1,"modifier":0,"sides":8},"rolls":[{"draw":8,"raw":3380988940,"value":5}],"stream":"combat","total":5}],
  "target":{"Monster":{"index":0,"stack":0}}}}
```

## 4. Wire forms

All JSON is serde's derived form of the Rust types; field names are the Rust field names.

**Names (protocol 2).** One field name has one meaning, in commands, events, views and
rejections alike (ARCHITECTURE.md §4.9):

1. **A member is named by its `CharacterId`** wherever it appears: `member`, `caster`, `with`,
   `giver`, `receiver`; `{"Member": id}` in `Target`, `ActorRef`, `EffectTarget` and
   `ItemPlace`; `Reorder.order`. No command addresses a marching-order slot, so a command means
   the same member after a reorder. `MemberView.member` is the id to send.
2. **A definition is named by its string id** (`pack:kind:name`; a feature by its name key)
   wherever it appears: `spell`, `item` (an item kind; a kit and the stores count by kind),
   `monster`, `map`, `service`, `condition`, `class`, `feature`; `ActionRef::{Spell, Item}`; the
   criteria's monster and condition. No registry number crosses the protocol. A number no pack
   names shows as `#n`.
3. **A thing with no identity is named by its place in a named list**: `stack` (a stack in the
   fight), `stack` with `index` (one of a stack's living: `{"Monster": {"stack", "index"}}`,
   `SetMonsterHp`), `entry` (a runbook entry; a map's rest event), `rumor` (a tavern's rumor).
   There is no other `index` field, and `row` names only the front or back row (`Predicate::Row`).
   Lists in views are in marching or list order.
4. **A place on a map is a `Place`**, `{"map": "<string id>", "level", "x", "y", "facing"}`, in
   events, views and `Status`; `level` is left out on the map's own level (0).
5. **Left numeric by design:** `era` (a count, not a definition), `ActorRef::Stack` and
   `Monster` (positions), `ViewTile.terrain` and `Known.terrain` (rows of the map's terrains),
   `world.query` paths (the saved
   world), and Tier 1's `automap`, `map_text` and `door_open` (which take a `MapId`), `step_lands` (a
   `Position`) and `site_ahead` (a `ServiceId`). The `World`'s own fields keep
   registry numbers; they are not API.

The vocabulary test collects every key that every command, the golden replays' events and every
view put on the wire, and fails when a key carries two JSON types, a definition key is not a
string, a member key holds a number no member has had, or `caster_id`, `at`, a numeric `row` or
a stray `index` appears.

| Type | Form | Example |
|---|---|---|
| `Op` | adjacently tagged, `{"op", "args"}` | `{"op":"events.tail","args":{"count":8}}` |
| `Reply` | internally tagged: the payload's fields plus `"reply": "<snake_case variant>"` | `{"reply":"events","events":[...]}` |
| `OpError` | internally tagged on `kind` (the variant name as written) | `{"kind":"UnknownMap","map":"nope"}` |
| `Command`, `Event`, `Rejection` and their nested enums | externally tagged: `{"Variant": {...}}` for a struct variant, `{"Variant": value}` for a newtype, the bare string for a unit variant | `{"Combat":{"Attack":{"stack":0}}}`, `{"Step":"Forward"}`, `"Interact"`, `"WrongMode"` |
| tuples, `(A, B)` | arrays | `"order":[[{"Stack":0},12],[{"Member":0},8]]` |
| `Option<T>` | `null` or the value | `"service":null` |

Common value types:

| Type | Wire | Meaning |
|---|---|---|
| `Place` | `{"map": "<string id>", "level", "x", "y", "facing"}` | `facing` is `North` (−y), `East` (+x), `South` (+y), `West` (−x). `level` (an integer: 0 is the map's own layout, below the ground negative, above it positive) is left out when 0. |
| String id | `"pack:kind:name"`, e.g. `"base:spell:bless"` | A definition in the loaded packs; `#n` for a number no pack names. Tier 1 maps ids to registry numbers through `Data::registry`. |
| `CharacterId` | number | A member's stable identity, `MemberView.member`; kept through reorders, deaths and saves. |
| Holder | `"party:0"` or a region's string id | Who owns a clock, in events and `TimeView`. |
| `Direction` | `Forward`, `Back`, `Left`, `Right` | Relative to the facing; `Left`/`Right` sidestep. |
| `Rotation` | `Left`, `Right`, `Around` | |
| `RollTrace` | `{"stream", "dice": {"count","sides","modifier"}, "rolls": [{"draw","raw","value"}], "total"}` | One dice roll: the random stream, the draw count and raw value of each die, the face, the total. |
| `Roll` | `{"trace", "mode", "face", "modifier", "proficiency", "bonus", "total"}` | A d20 check or attack. `mode` is `Normal`, `Advantage` or `Disadvantage` (then `trace` holds both dice and `face` is the kept one); `bonus` is a buff die (bless, guidance). |
| `Edges` | number, bits `1` North, `2` East, `4` South, `8` West | Walls or doors on a tile's sides. |
| `Settings` | `{"save_rule", "permadeath", "devtools"}` | `save_rule` is `Anywhere`, `Relief` (inns and granted saves) or `InnOnly`. |
| `ModeKind` | `Explore`, `Encounter`, `Combat`, `Town` | What the party is doing; `Town` means inside a service. |

**Units.** Money is in copper pieces everywhere (100 cp = 1 gp) except `Death.gold`, which is
the whole gold pieces as rolled. Time is in minutes. `company` and `shared` time are per mille.

## 5. Ops

49 ops. "Host" ops touch files, packs or the window; `dispatch` refuses them (`HostOnly`) and
every host (the socket, `Headless`) implements them around I/O-free rules: the save's in `save` (`save_files`, `load_save`, `examine`) and the
rest in `ops.rs` (`reload`, `rules_set`); the editor's (M5.3) over an `omnis_data::edit::Session` the host owns, through
`Op::editor()` and `edit::answer` (`editor_ops.rs`). `BadRequest` can answer any op on the
socket and the bridge (malformed request).

| Op | Args | Reply | Errors | Host |
|---|---|---|---|---|
| `game.status` | none | `status` | `Failed` | |
| `world.query` | `path` (string) | `value` | `TooLong` | |
| `sim.command` | `command` (`Command`) | `events` | `Rejected` | |
| `sim.script` | `commands` (`[Command]`, at most `MAX_SCRIPT`) | `script` | `TooMany` | |
| `events.tail` | `count` (default 32, capped at 16384) | `events` | | |
| `viewport.get` | none | `viewport` | `UnknownMap` | |
| `map.text` | `map` (optional id; the party's map when absent), `level` (optional; the party's level on its own map, else 0) | `text` | `TooLong`, `UnknownMap` | |
| `automap.get` | `map` (optional id), `level` (optional, as `map.text`) | `automap` | `TooLong`, `UnknownMap` | |
| `party.get` | none | `party` | | |
| `party.create` | `character` (`Draft`) | `events` | `Rejected` | |
| `combat.get` | none | `combat` | `NoEncounter` | |
| `service.get` | none | `service` | `NoService` | |
| `rest.get` | none | `rest` | | |
| `cast.get` | none | `casts` | | |
| `targets.get` | `member` (`CharacterId`), `option` (`Chosen`) | `targets` | `Rejected` (`NoSuchMember`; in a fight `NotYourTurn` for anyone but the member acting) | |
| `objects.get` | none | `objects` | | |
| `creation.get` | none | `creation` | | |
| `time.clocks` | none | `time` | | |
| `time.reconcile` | `region` (`pack:region:name`) | `events` | `Rejected` | dev only |
| `rules.list` | none | `rules` | | Each slot, value and table with where it came from (`origins`, §7.13) |
| `rules.get` | `slot` (e.g. `spell_points.pool`) | `rule` | `TooLong`, `UnknownSlot` | With the slot's `origin` (§7.13) |
| `rules.set` | `slot`, `source` | `rule` | `TooLong`, `UnknownSlot`, `BadRequest` (a formula that does not compile) | host |
| `save.write` | `path` (relative `.ron`) | `written` | `TooLong`, `Failed` (bad path, the save rule forbids saving here, I/O) | host. Writes a character save at `path` and, under `.omnis/worlds/<id>/` beside the host's root, the world's manifest and the bases its journal starts from (`save::save_files`; each file whole, a base kept when already there). Also writes the archive segments folded since the last save (`archive/<hash>.ron`). The save holds the party as it stands, the interactions since the base, each with its changes to the world, and the party's log. `Failed` without writing anything when the save would be over 8 MiB (`MAX_SAVE_BYTES`) or a world file over 4 MiB (`MAX_FILE_BYTES`), sizes its reader would refuse |
| `save.read` | `path`, `force` (default false), `migrate` (default false) | `status` | `TooLong`, `Failed` (bad path, unreadable, unknown schema, a name the loaded packs lack (each listed with where the save holds it), other packs without `force` for a save with no name table, the packs' migrations change it and `migrate` is not given (each file named), inconsistent save, a base missing or altered, a rebuilt world other than the one the save recorded) | host. A character save's bases are joined with its party and its journal's changes laid over them; no rule runs (`save::load_save`). The archive segments come back by name (none is read) and the party's log with them. A schema 1 to 7 save, a whole world, is converted: it becomes the base of an empty journal |
| `save.check` | `path` (relative `.ron`) | `check` | `TooLong`, `Failed` (bad path, unreadable, unknown schema, inconsistent save, a base missing or altered, a rebuilt world other than the one the save recorded) | host. What the loaded packs make of a save, changing nothing (`save::examine`): a `SaveCheck` for every save that holds together, whether it would load or not (§7.11) |
| `pack.reload` | `migrate` (default false; `args` may be left out) | `done` | `Failed` (packs do not load; they lack a name the world holds, each listed; their migrations change the world and `migrate` is not given; they cannot hold the world; nothing changes) | host. The running world fitted to the packs on disk by name, through their migrations, as a save made on the packs it runs on would be on load (`ops::reload`, M8.5 7h5, 7h6): the `check` says how, and each place changed |
| `screenshot` | `path` (optional `.png`, default `.omnis/screenshot.png`), `target` (`canvas` default, or `window`; the game captures what its window shows for both, and the window does not update for the few frames the capture takes) | `written` | `TooLong`, `Failed` (headless, no window, bad path) | host, game only |
| `screen.text` | none | `text`: every text on screen, one per line with its rectangle and `[button]` when pressable | `Failed` (headless) | host, game only |
| `editor.status` | none | `editor` | | host. The editor's state (M5.3): the pack root (the last pack loaded is the one edited), the open map's id, file, size, levels and terrains, whether it differs from its file, the undo and redo depths, and the loader's words for anything that would stop it loading, through `MapData::resolve` against the loaded packs |
| `editor.maps` | none | `maps` | `Failed` | host. The edited pack's `data/maps/*.ron`, each with the id it declares or why it does not read |
| `editor.open` | `map` (`pack:map:name`) | `editor` | `TooLong`, `Invalid` (no file declares the id; its layout does not read) | host. Unsaved changes to the map open before are dropped |
| `editor.new` | `map` (`NewMap`: `id`, `name`, `kind`, `tileset`, `width`, `height`, `wall`, `door`, `door_open`, `terrain`) | `editor` | `TooLong`, `Invalid` (an id not `<pack>:map:<name>` of the edited pack; `data/maps/<name>.ron` exists) | host. Every tile the terrain, walls round it, the start at (0, 0) facing East; open and unsaved |
| `editor.paint` | `level` (default 0), `x`, `y`, `brush` (`Brush`: `Tile { glyph, rise }`, `Edge { side, kind }`, `Height { eighths }`, `Clear`), `stroke` (default false) | `editor` | `Invalid` (no such level; outside; no terrain has the glyph; a stair without its rise; a boundary edge that is not a wall; a height beyond ±4096) | host. A stair up or down keeps the `stairs` list consistent; with `stroke` the paint joins the step the last paint opened |
| `editor.place` | `place` (`Place`: `Start`, `Portal`, `Encounter`, `Random`, `Site`, `RestEvent`, `Object`, `Ground`, `Lore`, `Hook`, or `Remove(Target)`) | `editor` | `Invalid` (a start outside; a collection at its limit; a removal that matches nothing) | host. Upsert by key: a tile for portals, sites and piles, an id for encounters, objects, lore and cell hooks, terrain and rest kind for rest events. A `Hook` (universal hooks, step 5.6) is a cell's: `{level, x, y, hook}`, the hook `{id, on, phase, requires, then, once}` as a pack writes it; an `Object` carries its own in `hooks`. The schema offers no rolled requirement, as the loader refuses one on a hook. A portal (W1 step 2, 2026-11-01) is `{level, x, y, id, link, facing, marker}`: linked by id, its landing the cell ahead of its partner; the authored `to_map`, `to_level`, `to_x`, `to_y`, `to_facing` are gone. A start (W1 step 3, 2026-11-07) is `{level, x, y, facing}`, `level` the ground when left out: a new game and a save's fallback begin on it |
| `editor.edit` | `edit` (`Edit`: `Resize`, `Extend`, `Map`, `LevelAdd`, `LevelSet`, `LevelRemove`, `TerrainAdd`, `TerrainSet`, `TerrainRemove`, `Rise`) | `editor` | `Invalid` (the edit's rule, one line) | host. The map's structure; what falls outside a resize is dropped and the start clamped; a level removed takes everything on it and returns a start on it to the ground; a terrain in use cannot go or change its join |
| `editor.undo`, `editor.redo` | none | `editor` | `Invalid` (nothing to undo; no map open) | host. 100 steps, each named by what it did for the editor's history list (`Document::steps`); a step made over the socket takes the document's own words (`edit/words.rs`). No op reads the words yet |
| `editor.save` | none | `written` (`path`, `version`) | `Invalid` (the loader's words; nothing written), `Failed` (I/O, the seal) | host. The map written to its file atomically, then the pack resealed at its next patch version (owner, 2026-10-21), so the game loads it; the running world sees the pack after `pack.reload` |
| `editor.files` | none | `files` | `Failed` | host. `pack.ron` and the `.ron` files under `data/`, `text/`, `notes/`, `migrations/` |
| `editor.read` | `path` (root-relative `.ron`) | `file` | `TooLong`, `Failed` (bad path, unreadable) | host |
| `editor.check` | `path`, `text` (at most `MAX_FILE_BYTES`) | `checked` | `TooLong`, `Failed` (bad path), `Invalid` (a path under no directory the loader reads) | host. By directory, through the loader's own functions; a map is resolved against the loaded packs. Nothing is written |
| `editor.write` | `path`, `text` | `written` (`version` when the pack was resealed) | `TooLong`, `Invalid` (the loader's words; nothing written), `Failed` | host. As typed, once the check passes; then the pack resealed, unless the file is a note |
| `editor.note` | `key` (a content id, or one followed by `/` and a path inside it: `test:map:town/0/3,1`, `/level/-1`, `/chest.1`, `/terrain/r`) | `note` | `TooLong` | host. The author's note on the key, if any; the game never reads notes |
| `editor.note_set` | `key`, `text` (optional; absent takes the note away) | `note` | `TooLong`, `Invalid` (a key of another shape; a text over 4 KiB; a notes file full), `Failed` | host. Written at once to `notes/<map name>.ron` for a map's keys, `notes/<kind>.ron` otherwise; never sealed; a key whose target is not built is allowed |
| `editor.notes` | `prefix` (optional) | `notes` | `TooLong` | host. The keys with notes (those starting with `prefix`), and the orphans among all: keys whose target is nowhere in the loaded packs nor in the open map |
| `data.kinds` | none | `kinds` | | No game needed, as every `data.*` op (`Op::data`): on the game's socket they answer at the title and in the editor too, from the running game's packs when a game runs (a `pack.reload` or a `rules.set` replaces those), else from the packs loaded at start. The kinds of definition this engine reads, by word, each with how many are loaded, and the languages of the loaded text |
| `data.list` | `kind`, `prefix`, `matching`, `refers_to`, `lang`, `cursor`, `limit` (all optional) | `definitions` | `TooLong` | The definitions that pass every filter given, in kind then id order (§7.12). `matching` is a substring of the id or of the name's text, whatever the case; `refers_to` keeps what names that id anywhere in it; a `kind` this engine lacks lists nothing. `limit` is 100 when absent and never over 500; pass the reply's `cursor` back for the next page |
| `data.get` | `id` (`pack:kind:name`), `lang` (optional) | `definition` | `TooLong`, `UnknownId` | One definition as its pack wrote it, with the text of every key in it, the ids it names and the pack that supplied it (§7.12) |
| `data.text` | `keys` (`[string]`, at most 256), `lang` (optional) | `words` | `TooLong`, `TooMany` | The text of text keys as views carry them. Placeholders (`{ago}`) are left as written |

Notes:

- `sim.command` and `sim.script` are the only ops that change the world, with `party.create`
  (sugar for `Command::Party(PartyCommand::Create(..))`), `time.reconcile` (sugar for
  `Command::Dev(DevCommand::Reconcile { .. })`, so a replay holds it; refused with `DevOnly`
  unless the world's settings allow dev commands), `save.read`, `pack.reload` and `rules.set`.
- `sim.script` stops at the first rejection and still answers `script` with the events so far,
  `applied` and `rejected`; it is not an `OpError`.
- `events.tail` reads `World::log`, the party's log: the last 16384 events (`LOG_CAPACITY`). The
  character save carries the events of it that a full log tells (`told`: all but `Visible`,
  `EncounterCheck` and `TimeAdvanced`), so after `save.read` it holds those (M8.5 7f).
- `world.query` is outside the contract (§1). `value` is `null` when the path does not exist.
- The MCP tool descriptions (`crates/omnis-mcp/src/tools.rs`) say the same for an agent.

## 6. Replies

| Tag (`reply`) | Variant | Payload | Answers |
|---|---|---|---|
| `status` | `Reply::Status(Status)` | `Status`'s fields, flattened | `game.status`, `save.read` |
| `viewport` | `Reply::Viewport(ViewportModel)` | `ViewportModel`'s fields, flattened | `viewport.get` |
| `script` | `Reply::Script` | `applied` (count), `events` (`[Event]`), `rejected` (`Rejection` or null) | `sim.script` |
| `events` | `Reply::Events` | `events` (`[Event]`) | `sim.command`, `party.create`, `time.reconcile`, `events.tail` |
| `automap` | `Reply::Automap` | `map` (string id), `level`, `tiles` (`[KnownTile]`, in `(x, y)` order: column by column) | `automap.get` |
| `text` | `Reply::Text` | `text` (string) | `map.text`, `screen.text` |
| `written` | `Reply::Written` | `path` (string), `version` (string; only when the write resealed the pack, M5.3) | `save.write`, `screenshot`, `editor.save`, `editor.write` |
| `party` | `Reply::Party` | `party` (`PartyView`) | `party.get` |
| `rules` | `Reply::Rules` | `rules` (`RulesView`: `slots` `[SlotView]`, `values` map name → integer, `tables` map name → `[integer]`, `origins` `[RuleOrigin]`, §7.13) | `rules.list` |
| `rule` | `Reply::Rule` | `rule` (`SlotView`: `name`, `inputs` `[string]`, `source`), `origin` (`RuleOrigin`, §7.13, or null for a slot no file wrote) | `rules.get`, `rules.set` |
| `combat` | `Reply::Combat` | `combat` (`CombatView`) | `combat.get` |
| `service` | `Reply::Service` | `view` (`ServiceView`) | `service.get` |
| `time` | `Reply::Time` | `time` (`TimeView`) | `time.clocks` |
| `rest` | `Reply::Rest` | `rest` (`RestView`) | `rest.get` |
| `casts` | `Reply::Casts` | `casts` (`[CastView]`) | `cast.get` |
| `targets` | `Reply::Targets` | `targets` (`[TargetView]`) | `targets.get` |
| `objects` | `Reply::Objects` | `objects` (`[ObjectView]`), `ground` (`[ItemCount]`), `beings` (`[BeingView]`, left out when none) | `objects.get` |
| `creation` | `Reply::Creation` | `creation` (`CreationView`) | `creation.get` |
| `value` | `Reply::Value` | `value` (string or null) | `world.query` |
| `done` | `Reply::Done` | `check` (`SaveCheck`, §7.11; the same packs' report when absent) | `pack.reload` |
| `check` | `Reply::Check` | `check` (`SaveCheck`, §7.11) | `save.check` |
| `editor` | `Reply::Editor` | `editor` (`EditorStatus`: `root`, `map`, `file`, `width`, `height`, `levels` `[i8]`, `terrains` `[(glyph, name)]`, `dirty`, `undo`, `redo`, `errors` `[string]`) | `editor.status`, `editor.open`, `editor.new`, `editor.paint`, `editor.place`, `editor.edit`, `editor.undo`, `editor.redo` |
| `maps` | `Reply::Maps` | `maps` (`[MapEntry]`: `id`, `file`, `error`) | `editor.maps` |
| `files` | `Reply::Files` | `files` (`[string]`, root-relative) | `editor.files` |
| `file` | `Reply::File` | `path`, `text` | `editor.read` |
| `checked` | `Reply::Checked` | `errors` (`[string]`, the loader's words; empty when the text loads) | `editor.check` |
| `note` | `Reply::Note` | `key`, `text` (string or null) | `editor.note`, `editor.note_set` |
| `notes` | `Reply::Notes` | `keys` (`[string]`), `orphans` (`[string]`) | `editor.notes` |
| `kinds` | `Reply::Kinds` | `kinds` (`[KindCount]`: `kind`, `count`), `languages` (`[string]`) | `data.kinds` |
| `definitions` | `Reply::Definitions` | `definitions` (`[DefinitionRow]`, §7.12), `cursor` (string, or null on the last page) | `data.list` |
| `definition` | `Reply::Definition` | `definition` (`DefinitionView`, §7.12) | `data.get` |
| `words` | `Reply::Words` | `lang`, `words` (key to text, or null where `lang` has none), `unknown` (`[string]`: keys no language file has) | `data.text` |

`KnownTile` is `{"x", "y", "known": Known}` (see §7.10). `map.text` renders the map in the pack
map layout (`2h+1` lines of `2w+1` characters): walls `-` `|`, closed doors `=` `:`, open doors
`_` `'`, a doorway that fell in `x`, ramps `/`, a portal `*`, the party `^` `>` `v` `<`, and `_` for a tile with no ground on
that level. One level is drawn; the party is marked only on its own level.

## 7. Views

Every view is a pure read: **views never mutate the world and never consume a die**. A view
that quotes a price or a cost rolls on a copy of the stream. Tier 1 functions take
`(&World, &Data)` unless noted. Views name members by `CharacterId`, definitions by string id
and places by `Place` (§4); lists are in marching or list order.

| Function | Returns | Op |
|---|---|---|
| `here` | `Here` | (inside `game.status`) |
| `status` | `Result<Status, OpError>` | `game.status` |
| `party_view` | `PartyView` | `party.get` |
| `combat_view` | `Option<CombatView>` (none outside an encounter or fight) | `combat.get` |
| `service_view` | `Option<ServiceView>` (none outside a service) | `service.get` |
| `rest_view` | `RestView` | `rest.get` |
| `time_view` | `TimeView` | `time.clocks` |
| `cast_view` | `Vec<CastView>` | `cast.get` |
| `targets(&World, &Data, CharacterId, &Chosen)` | `Result<Vec<TargetView>, Rejection>` | `targets.get` |
| `objects_view` | `ObjectsView` (`objects`, `ground`, `beings`) | `objects.get` |
| `creation_view(&Data)` | `CreationView` | `creation.get` |
| `viewport` | `Option<ViewportModel>` (none when the party's map is not loaded) | `viewport.get` |
| `automap(&World, MapId, Level)` | `Option<&BTreeMap<(u16, u16), Known>>` | `automap.get` |
| `map_text(&World, &Data, MapId, Level)` | `Option<String>` | `map.text` |
| `flags` | `Vec<(String, i64)>`, every declared flag with its value (0 when never set) | none |
| `Data::biosphere_of(MapId)` | `Option<&BiosphereDef>`: the palette `map` is drawn in, the one the map names, else its region's, else none (the client draws in its default). `Data::biosphere_for(&MapDef)` answers the same for a definition being written. Presentation only | none |
| `flag_scope(&Data, &str)` | `Option<FlagScope>`: whose a flag is, `Party` or `World`, as its pack's `data/flags` file declares, `World` when no file does; `None` for a flag no pack names | none |
| `split_report` | `Result<SplitReport, DataError>`: the RON bytes of the world base, the checkpoint and each region's base (`RegionSize`: `id`, `bytes`, `maps`), and whether `join(split(w))` is `w` again (`round_trip`) | none |
| `archive_len(&World)` | `usize`: how many archive segments the folds have put away (M8.5 7e) | none |
| `history(&World)` | `&[Logged]`: the party's log, oldest first; each `Logged { minute, map, event }` is an event with the party's age and the `MapId` it stood on when it was said (M8.5 7f). A load gives back the events `told` keeps | `events.tail` (events only) |
| `told(&Event)` | `bool`: whether the character save keeps the event in the party's log: all but `Visible`, `EncounterCheck` and `TimeAdvanced`, the view and the dice of each step, which no full log tells | none |
| `journal_len(&World)` | `usize`: how many interactions (commands that changed what the world holds) the journal has since the world's base: what a load lays over the bases (PRD D28). Moving, turning and what changes only the party add none | none |
| `step_lands(&World, &Data, Direction)` | `Option<Position>`: where a step would leave the party (through a portal, a stair or a hole, at its far end); a Tier 1 `Position` with its `MapId` | none |
| `step_refused(&World, &Data, MapId, Level, (x, y), Facing)` | `Option<Rejection>`: why a hook would refuse a step from that cell toward that side (`Rejection::Hook`), if one would; the engine's own ask, for a client that moves the party's picture before it sends the step | none |
| `solid_near(&World, &Data, MapId, Level, (x, y))` | `Vec<Footprint>`: the boxes the party cannot pass through, as they stand now, of the things that reach into that cell or one of the eight around it, in sixteenths of a cell from the map's north-west corner; for a client that moves the party's picture freely within a cell | none |
| `site_ahead(&World, &Data, Direction)` | `Option<ServiceId>`: the service a step would enter (a registry number) | none |
| `door_open(&World, MapId, Level, x, y, Facing)` | `bool`: whether that door is open in the world (not the party's knowledge); `false` for an edge without a door or a map not loaded. For a client that draws a map or predicts a step | none |
| `objects_on_level(&World, &Data, MapId, Level)` | `(Vec<SeenObject>, Vec<PileView>)`: every object and pile on that level as the viewport would show them from anywhere (removed objects left out, hidden ones until found); objects in file order, piles north to south. For a client that draws a whole level | none |
| `piles_in_reach(&World, &Data)` | `Vec<PileView>`: the piles `PickUp` takes from, each where it lies: the one on the party's cell, then the one in the cell it faces across an open edge. What `objects.get`'s `ground` adds up. For a client that lets a drawn pile be picked | none (`objects.get` gives the items) |
| `beings_on_level(&World, &Data, MapId, Level)` | `Vec<BeingView>`: every group standing on that level as the viewport would show it from anywhere (not once beaten for good, nor while met), in file order. For a client that draws a whole level | none |

`automap`, `map_text`, `door_open`, `objects_on_level`, `beings_on_level`, `step_lands`, `step_refused`, `solid_near` and `site_ahead` are Tier 1 only and keep registry numbers;
the ops answer with string ids.

`split(&World, &Data) -> Split` and `join(Split, &Data, force) -> Result<World, JoinError>` (Tier 1, pure, registry
numbers until M8.5 7h) cut a world into the parts the save model keeps apart (PRD D28) and put it back:
- `Manifest` holds the seed and the packs.
- `WorldBase` holds what belongs to no region: the world's flags, holders that are neither party nor region,
  and the map states of maps no loaded pack has.
- `RegionBase` holds, for each region play has touched, its maps' states, its clock, its side of each contact,
  and the streams that name it.
- `Checkpoint` holds the party: members, time, the flags a pack declares the party's, its side of each contact, the other streams, the bus, position,
  automap, mode, settings, turn and `quiet` (the steps left with no random roll; left out at zero).

A region nothing has changed has no base, so a new world splits into its checkpoint alone. `join` refuses a key
held by two parts (`JoinError::Duplicate`) and checks the result as a load does (`JoinError::Load`). The log and
the journal are not in the parts.

The save itself (Tier 1, I/O-free; ARCHITECTURE.md §4.1.1) is what the host ops `save.write` and `save.read`
run:
- `save_files(&World, &Data, path) -> Result<Vec<FileOut>, OpError>`: every file a save writes, each
  `FileOut { path, text, keep }` (`keep`: a world-folder file, left alone when already on disk). Refuses a
  file over its reader's limit.
- `load_save(text, &Data, force, read) -> Result<(World, Restored), LoadError>`: `read` turns a relative
  path into its text; `Restored { applied, converted_from, fit }` says how many interactions were laid,
  whether an old save was converted, and how its packs fit the loaded ones (`PackFit`: `Same`;
  `Content`, other packs with the same names; `Renumbered`, loaded by name and folded; `Forced`, a save
  with no name table loaded on other packs with `force`; `Migrated`, the packs' migrations applied with
  consent, M8.5 7h6). A name the loaded packs lack refuses the load with
  `LoadError::Unresolved(Vec<Missing>)`, each `Missing { kind: NameKind, name, at }` (M8.5 7h3); migrations
  that change the save, unapplied, with `LoadError::NeedsMigration(Vec<(pack, file)>)`. It is `examine`
  then `restore`, never migrating; `load_save_with(text, &Data, force, migrate, read)` takes the consent.
- `examine(text, &Data, read) -> Result<Examined, LoadError>`: the save rebuilt and checked, nothing
  loaded; `Examined::report()` is its `SaveCheck` (§7.11). `restore(Examined, &Data, force, migrate)`
  loads it: refused for `Unresolved`, for `Unnamed` unless `force`, for `NeedsMigration` unless
  `migrate`, and on packs other than the ones it was examined against (`PackMismatch`). On other packs a
  place fixed folds the world, as a renumbering and a migration do (M8.5 7h4, 7h6). The world records
  the migration files it went through (`World.migrated`, `[Migrated { pack, file }]`; the character
  save carries them, outside the fingerprint).
- `examine_running(&World, old: &Data, fresh: &Data) -> Examined`: the running world, `old` the
  packs it runs on, fitted to fresh packs as a save made on `old` would be; `restore` takes it, a
  fold holding the journal for `old`'s folder. `ops::reload(&mut World, old, fresh, migrate) ->
  Result<SaveCheck, ReloadRefused>` is the two (`pack.reload`); `ReloadRefused { error, check }`
  gives the op's error and the report, and converts into `OpError` (M8.5 7h5, 7h6).
- `fold(&mut World, &Data) -> Event` (what `DevCommand::Fold` and a safe point run), `fold_at(&Data)` (the
  threshold, `fold_interactions` or `FOLD_INTERACTIONS`) and `due(&Journal, &Data)`.
- `tidy_list(all, read)` (every file under the host's `.omnis/`, each save among them read) and
  `unnamed(saves, files)`: the world-folder files no save names, for
  a host's tidy; `archive_path(id, name)`.

### 7.1 `Here` and `Status`

`Here`, the cheap read a client makes every frame:

| Field | Meaning |
|---|---|
| `mode` | `ModeKind`. |
| `turn` | Commands applied. |
| `position` | `Place`. |
| `service` | The service id the party is inside, or null. |
| `age` | The party's age in minutes; never reverses. |
| `date` | `DateView`, the date the party believes. |
| `may_save` | Whether the save rule allows a save here. |
| `seed` | The world seed. |
| `settings` | `Settings`, fixed when the game started. |

`Status` (`game.status`): `protocol` (`PROTOCOL`), `mode`, `turn`, `position` (`Place`), `clock`
(`ClockView`: `elapsed` minutes since the party's origin, `day`, `minute` of the day, `era`),
`date`, `packs` (`[PackFingerprint]`: `id`, `version`, `hash`), `fingerprint` (the world hash
as 16 hex digits; serializes the world, so not a per-frame read), `service`, `groups_cleared`
(`[cleared, total]` of the map's `once` encounter groups), `may_save`, `seed`, `settings`.

### 7.2 `PartyView`, `MemberView`, `ItemView`, `EffectView`

`PartyView`:

| Field | Meaning |
|---|---|
| `members` | `[MemberView]` in marching order. |
| `slots` | Party slots the rules allow. |
| `front_row` | How many members stand in the front row. |
| `gold` | Purse, copper. |
| `gems` | Gems; never written (components are items in the stores), kept for the shape. |
| `food` | Food units in the stores. |
| `inventory` | The stores, `[ItemView]`, in the order they were filled. |
| `effects` | `[EffectView]` on the whole party (light). |
| `bank` | Copper in the bank. |
| `last_long_rest` | Party clock `elapsed` when the last long rest ended, or null. |
| `long_rest_wait` | Minutes before a long rest may begin; 0 when it may. |

`MemberView`:

| Field | Meaning |
|---|---|
| `member` | `CharacterId`: what every command and event names the member by. |
| `name`, `race`, `class`, `background` | Display name; race, class and background ids. |
| `alignment` | e.g. `LawfulGood`. |
| `level`, `xp`, `next_xp` | Level, experience, experience the next level needs (null at the top). |
| `ready` | Experience has reached a level no trainer has granted yet. |
| `hp`, `hp_max` | Hit points. |
| `spell_points`, `spell_points_max` | Spell points (this variant's casting pool). |
| `ac` | Armor class. |
| `scores`, `modifiers` | The six ability scores and their modifiers, SRD order (Str, Dex, Con, Int, Wis, Cha). |
| `proficiency` | Proficiency bonus. |
| `saves` | `[[Ability, bonus]]`, the class's saving throws. |
| `skills` | `[[Skill, bonus]]`, proficient skills, SRD order. |
| `casting` | The casting ability, or null. |
| `in_front` | In the front row. |
| `conditions` | Condition ids in effect. |
| `down`, `dead` | At zero hit points; dead (carries the pack's `dead` condition). |
| `can_fight` | Can still take part in a fight: up, alive and not incapacitated (any condition with `incapacitated`). |
| `death_saves` | `{"successes", "failures", "stable"}`. |
| `spells` | Known spell ids, in the order the member learned them; the `spell` that `Cast` takes. |
| `equipment` | The kit, `[ItemView]`, in the order it was filled. |
| `worn` | `[[EquipSlot, item id]]`; slots `MainHand`, `OffHand`, `Ranged`, `Body`. |
| `effects` | `[EffectView]` on the member. |
| `hit_dice`, `hit_dice_left`, `hit_die` | Hit dice in all (one per level), left for short rests, faces of the class's die. |
| `spell_picks` | Spells owed by levels, chosen at a trainer. |
| `tactics` | `TacticsView`. |
| `age_years` | Age at creation plus the years the party has lived since. |
| `known_spells` | `[KnownSpellView]`, one per entry of `spells`, in the same order. |
| `tools` | `[item id]`: the tools the member is proficient with, their class's and their background's. |
| `expertise` | `[Proficiency]` the member is expert in: proficiency counts twice there. |
| `expertise_owed`, `expertise_open` | How many expertise picks the member owes, and the `[Proficiency]` a pick may be made in (`PartyCommand::Pick`); nothing owed, none open. |

`ItemView` (one item kind in a kit or the stores): `item` (the item id, the `item` the item and
service commands take), `name` (text key), `count`, `slot` (`EquipSlot` or null), `usable` (Use
does something), `consumable` (a use spends one), `equipped` (worn or wielded by the kit's
owner; always false in the stores).

`EffectView`: `spell` (id), `caster` (`CharacterId`), `minutes_left` (party-clock minutes, or
null when it ends at the bearer's next turn).

`KnownSpellView` (a known spell's price, in or out of a fight): `spell` (id), `name` (text key),
`level` (0 cantrip), `cost` (the points a cast charges: the spell's own `points`, else the
rules' `spell_points.cost` slot, as `CastView.cost`), `pay` (`Cost`: `Action`, `BonusAction`,
`Reaction` or `Free`, what a cast spends of the turn; the spell's definition, as
`FeatureView.pay`).

### 7.3 `TacticsView`, `ReactionView`, `AnswerView`

`TacticsView`: `reactions_on` (the in-fight switch), `auto` (the runbook takes the member's
turns; stored, not built), `reactions` (`[ReactionView]`, tried in order), `answers`
(`[AnswerView]`, what could be declared: the weapon and each known spell).

`ReactionView`: `entry` (its entry in the default runbook, the `entry` that `PutReaction` and
`RemoveReaction` take), `name` (the criteria set's name), `action` (`ActionRef`: `"Attack"`,
`{"Spell": "<spell id>"}`, `{"Item": "<item id>"}`, `{"Feature": "<name key>"}`), `action_name`
(the action's id; `attack` for the weapon), `trigger` (`Trigger`), `when` (`Criteria`:
`"Always"`, `{"All": [..]}`, `{"Any": [..]}`, `{"Is": Predicate}`).

`Predicate` (in `omnis-rules/src/tactics.rs`): `MonsterCount { monster, cmp, n }`,
`MonsterShare { monster, cmp, percent }` (`monster` a monster id), `Hp { who, cmp, percent }`,
`SpellPoints { who, cmp, percent }`, `HasCondition { who, condition }` (a condition id),
`Row { who, row }` (`Front` or `Back`), `Round { cmp, n }`, `WouldChangeOutcome`. `cmp` is
`Lt`, `Le`, `Eq`, `Ge`, `Gt`; `who` is `Me` or `Subject` (the member the trigger is about).

`AnswerView`: `action` (`ActionRef`), `name` (the action's id), `triggers` (`[Trigger]` it can
answer).

`Trigger` is one of `SpellCast`, `Attacked`, `MemberAttacked`, `MemberWounded`, `MemberDying`,
`EnemyFlees`, `EnemyCasts`, `OwnTurn` (see §14 for which are live).

### 7.4 `CombatView`, `StackView`, `SpellView`, `FightItemView`, `FeatureView`, `FighterView`, `ChoiceKind`

`CombatView` (the encounter before the choice, or the fight):

| Field | Meaning |
|---|---|
| `phase` | `Encounter` or `Combat`. |
| `source` | `EncounterSource`: `{"Fixed": "<id>"}` (the placement's id in the map, M8.5 7h2), `Random`, `Ambush` (at rest). |
| `disposition` | `Hostile`, `Wary`, `Neutral`, `Friendly`. |
| `stacks` | `[StackView]`, in encounter order. |
| `retreat` | `Place` that Run and Flee put the party on. |
| `round` | From 1; 0 before the fight. |
| `current` | `ActorRef` whose turn it is, or null. |
| `order` | `[[ActorRef, initiative total]]`, highest first. |
| `surprised` | `None`, `Party`, `Monsters`. |
| `dodging`, `hidden` | `[CharacterId]` dodging this round; hidden (advantage on the next attack). |
| `gold` | Copper looted so far. |
| `front_row` | Members in the front row. |
| `spells` | The acting member's `[SpellView]`; empty when no member acts. |
| `budget` | `{"actions", "bonus_actions"}` the acting member's turn has left. |
| `advance` | Feet the party's line may still advance this round without a dash (`Advance`); 0 when a stack is engaged or the round's pace is used up. |
| `reactions` | `[[ActorRef, left]]` reactions left this round. |
| `members` | `[FighterView]` in marching order; empty before the fight. |
| `bribe` | Copper a bribe would cost, before the fight, when the monsters take one. |
| `items` | The acting member's `[FightItemView]`, the kit rows that have a use; empty when no member acts. |

`ActorRef` is `{"Member": CharacterId}`, `{"Stack": n}` or `{"Monster": {"stack", "index"}}`
(`index` among the stack's living at that moment).

`StackView`: `stack` (the stack's position in the encounter, the `stack` that `Attack` and
`Target::Stack` take), `monster` (id), `name` (text key), `initial` (count at the start), `hps`
(`[hp]` of the living), `ac`, `in_front` (engaged: `distance` is 5), `distance` (feet from the party's front line), `alive`, `reachable` (the acting member can reach
it), `points_left` (spell points per living caster; empty for non-casters), `shielded` (the
living whose Shield is up, by their place among the living), `refusal` (`Rejection` the acting
member would get attacking it, or null).

`SpellView`: `spell` (the spell id, the `spell` that `Cast` takes), `name` (text key), `level`
(0 cantrip), `cost` (the points the cast charges, as `CastView.cost`), `reach` (`One`, `Stack`, `AllStacks`), `targets_members`,
`blocked` (`Rejection` for paying with the action, or null), `bonus` (`Rejection` for paying
with the bonus action, or null), `pay` (the definition's cost of the turn: `Action`,
`BonusAction`, `Reaction`, `Free`, as `FeatureView.pay`; a `Reaction` spell is cast from the
member's declared reactions, not by `Cast`).

`FightItemView`: `item` (the item id, the `item` that `Use` takes), `name` (text key), `count`
(how many the member carries), `blocked` (the `Rejection` that `Use` with no receiver would get
now, or null: `NotUsableHere` for a sense item, `NotUsable`, then `NoActionLeft`).

`FighterView`: `member` (`CharacterId`), `reactions_on`, `features` (`[FeatureView]`).

`FeatureView`: `feature` (the feature's name key, the `feature` that `Feature` takes),
`pay` (`Action`, `BonusAction`, `Reaction`, `Free`), `uses_left` (null at will), `blocked`
(`Rejection` or null; `NotYourTurn` off the member's turn), `choices` (`[ChoiceKind]`).

`ChoiceKind`: `Plain` (send `FeatureChoice::None`), `Exchange` (send
`FeatureChoice::Exchange { with }`, `with` a `CharacterId`), `Hide` (send
`FeatureChoice::Hide`).

### 7.5 `ServiceView`, `OfferView`

`ServiceView`: `service` (id), `name` (text key), `kind` (`Inn`, `Temple`, `Trainer`, `Smith`,
`Tavern`, `Bank`, `Guild`), `gold`, `bank` (copper), `food`, `offers` (`[OfferView]`, leaving
last).

`OfferView`: `command` (the exact `ServiceCommand` that asks for it, ready to send; counts are
1), `member` (`CharacterId` at the temple, the trainer and for spells, or null), `price`
(copper, 0 when free; null for a sale or when refused before a price), `pays` (copper a sale
brings), `refusal` (`Rejection` or null), `subject` (the item or spell id the command names, or
null). A smith offers each stocked item to buy and each item kind in the stores to sell; a
temple heals, cures and raises each member; a trainer trains each member and offers each spell
pick; a guild or temple offers its spells to each member. A bank lists only leaving; deposits
and withdrawals are sent with an amount.

### 7.6 `RestView`, `CampMember`

`RestView`: `refusal` (why no rest may begin here: inside a service, in a fight; or null),
`members` (`[CampMember]` in marching order), `long_food` (food a long rest eats), `food` (food
in the stores), `long_refusal` (why the long rest would be refused, or null).

`CampMember`: `hp`, `hp_max`, `hit_dice_left`, `hit_dice` (one per level), `die` (faces),
`spendable` (hit dice a short rest may spend now; 0 when dead or at full hit points). It has
no member field: the list is in the order of `PartyView.members`.

### 7.7 `TimeView`, `DateView`, `HolderClock`, `ContactView`

Time is subjective per holder (ARCHITECTURE.md §4.4): there is no global clock.

`TimeView`: `age` (the party's age, minutes), `shared` (its shared time: minutes lived ×
the region's company, over 1000), `date` (`DateView`), `clocks` (`[HolderClock]`, the party's
first), `contacts` (`[ContactView]`).

`DateView`: `minutes` (on the calendar), `year`, `day` (of the year, from 0), `minute` (of the
day), `night`, `era`.

`HolderClock`: `holder` (`party:0` or a region id), `elapsed` (minutes since its origin), `era`.

`ContactView`: `holder`, `other`, `self_elapsed` and `other_elapsed` (both clocks when they last
met).

### 7.8 `CastView`

One entry per spell a member may cast outside a fight (a heal, a buff, a light, a spell on
the world, and a harmful spell, which on the road is an opening strike), in marching order, then the order the
member learned them: `caster` (`CharacterId`, `Command::Cast`'s `caster`), `spell` (the spell
id, `Command::Cast`'s `spell`), `name` (text key), `cost` (the points the cast charges: the
spell's own `points`, else the rules' `spell_points.cost` slot, so a `rules.set` there moves it;
0 for a cantrip), `targets_members`, `refusal` (`Rejection` or null).

### 7.8b `TargetView`, `Chosen`, `Sight`

The flow for every spell, item and action is: choose the option, choose from its possible
targets, then send the command (PRD §7.3). `targets.get` is the second step. `Chosen` names
the option: `{"Spell": {"spell": id, "pay": "Action" | "BonusAction"}}` (`pay` may be left out
and matters only in a fight), `{"Item": {"item": id}}`, `{"Feature": {"feature": key,
"exchange": bool}}` (`exchange` for a feature that offers one, Cunning Action), `"Attack"`,
`"Exchange"`, `"Repair"` (on the road: the damaged and broken objects and doors in touch, each
refused as `Repair` by that member would be). One `TargetView` per possible target: `target` (`Target`, as the command takes
it), `distance` (tiles from the party as a king moves; 0 for a member and in a fight),
`sight` (`Clear` or `Obscured`), `refusal` (`Rejection` or null), `hit_points` (`[left, whole]` for an object
or a door that can be damaged, a broken one with 0 left; left out for everything else).

Which targets are listed follows the option's `targeting` in pack data (`Own`, `Touch`,
`Tiles(n)`, `Sight`, `Link`): a spell or item of the actor's own, or one that lands on the
whole party (light, detect magic), lists the actor alone; a heal or a buff lists every
member; a harmful spell and `Attack` list every standing stack in a fight; on the road `Attack`
lists every standing group in sight, one out of the weapon's reach with its refusal; `Exchange` lists
the other members. A listed target out of reach is still listed, with its refusal: in a
fight a touch reaches only the engaged stacks, those five feet off (`OutOfReach`). Each row is judged by the
validation of the very command a client would send, so a row with a null `refusal` is
accepted by that command and a row with one is rejected with it. Outside a fight and the
road nothing is listed. Options with no one to choose (dodge, run, end turn) are not asked.

On the road a spell that works on the world (mage hand) lists the things of the map its
`targeting` reaches on the party's level, nearest first, doors before objects at one
distance: `{"Door": ...}` and `{"Object": ...}` rows with their `distance` and `sight`.
`Touch` is what `Interact` reaches (the faced door; an object in the party's cell or the one
it faces); `Tiles(n)` is everything within `n` tiles as a king moves; `Sight` is everything
within the party's sight depth. Sight is asked in every direction from the party's tile, not
only the way it faces, and is `Clear` when the thing is within the sight depth by a clear
line (for a door, to either tile of its edge; for an object, to the object itself, the
middle of its footprint or just inside a corner of it, so an object behind a wall is not seen
because a corner of its tile is). A thing the line does not reach is listed
only if the party knows of it (its tile is on the automap; a door's edge is recorded there),
with `sight: "Obscured"`, and with the refusal `OutOfSight` when the `targeting` asks a
clear line. A thing the party neither sees nor knows of is not listed and is refused as if
it were not there (`NoDoor`, `NoSuchObject`): a hidden object not found, an object of
another level, a door behind a wall on an unexplored tile. A thing beyond the range is not
listed and is refused `BeyondRange`. An object that offers a hand nothing (none of `Open`,
`Close`, `Push`, `Pull`, `Use` in its state) is not listed and is refused `VerbRefused`
(`NotOffered`).

On the road a harmful spell (an attack, an auto-hit, a save) lists the standing groups of the
party's level that the party sees and the spell's `targeting` reaches, nearest first, as
`{"Being": ...}` rows (`Touch` is the group `Approach` reaches). A group is there only while
it is seen: out of sight it is not listed and is refused `NoSuchBeing`, known of or not;
beyond the range, `BeyondRange`. With no group in sight the list is empty.

An option whose range is `Link` reaches exactly what its user is linked to (`World.links`, a
set of `Target` per member, saved with the party) and nothing else: the list is the user's
links of the kind the option takes (a member for a heal or a buff; a door or an object for a
spell on the world; a group for a harmful spell on the road, a stack in a fight), wherever
they are, seen or not, found or not, with `distance` and `sight` as they stand. Anything not
linked is `BeyondRange`. A linked thing that is no longer there is not listed and is refused
as such (`NoDoor`, `NoSuchObject`, `NoSuchBeing`). A link to a thing of a map is by the
thing's name in the map the party is on. No spell forges a link yet; `DevCommand::Link` does.

### 7.8a `ObjectView`, `VerbView`, `CheckView`, `ItemCount`

What `objects.get` answers (M8.5 step 2): the objects the party reaches, in the order Use reaches
them (its own cell, then the one it faces across an open edge; an object spanning both once; a
hidden one only once found; a removed one never), and `ground`, the items on the ground within
the same reach (`[ItemCount]`, one entry an item, the pile on the party's cell first, then the one
in the cell it faces across an open edge; what `PickUp` takes from; empty when there is none), and `beings` (`[BeingView]`,
§7.10: the groups standing in the party's cell or the one it faces, on its level, which `Approach`
meets; left out when none, M8.5 step 2c).

`ObjectView`: `object` (the placement's id, `Act`'s `object`), `object_kind` (the kind's id),
`name` (text key: the placement's own, else the kind's), `state` (empty when the kind has none),
`capacity` (kinds of item it holds; 0 when not a container), `contents` (`[ItemCount]` when an
open container, else null), `verbs` (`[VerbView]`; none when broken), `durability` (`[armor class, hit points]`
when its kind can be damaged, else left out), `damage` (hit points lost; left out at 0), `scars` (as `SeenObject` has them), `broken` (left out
when false: a broken object offers nothing and its contents read null). `inside` (the `object` of the thing it
is nested in, left out when it stands alone: a client shows its verbs with that thing's).

`VerbView`, one per interaction the kind offers in that state, in the kind's order: `verb` and
`option` (which of the verb's offered interactions, from 0: `Act`'s `verb` and `option`), `label`
(text key or null), `checks` (`[CheckView]`: `kind`, a `CheckKind`, `dc`, and `best`, a `Best` of
`member` and `adds`: who would roll it now and what they add to the die before any buff, left
out when nobody can act; rolled in order by the member best at each), `minutes` (an attempt's time, success or not), `refusal` (`Rejection`
or null). The refusal is the one `Act` gives, from the same checks: `WrongMode` outside
exploring, then `VerbRefused` with `Spent` (a `once` done; still listed), `NoneCanAct`, `Lacks`,
`Flag`, `School` or `Rule`. A rules slot is evaluated on a copy of the `object` stream, so looking
draws nothing. `ItemCount`: `item` (item id), `count`.

### 7.9 `CreationView`, `RaceOption`, `ClassOption`, `BackgroundOption`

What a `Draft` may be, read through the functions `party.create` checks it with, so a draft
built from it is accepted. It depends on the loaded rules alone, not on the world.

| Field | Meaning |
|---|---|
| `slots` | Members the party holds (`PartyView.slots`). |
| `name_max` | The longest name in bytes, after trimming; a blank name is refused. |
| `score_min`, `score_max` | The range of each bought score. |
| `points` | What the six bought scores may cost together; spending less is allowed. |
| `costs` | Each score's cost, from `score_min` to `score_max`. |
| `races` | `[RaceOption]`: `id` (the draft's `race`), `name` (text key), `bonuses` (added to each bought score, SRD order), `grants` (`[Skill]` the race's traits give). |
| `classes` | `[ClassOption]`: `id`, `name`, `choose` (how many skills a draft picks, exactly), `skill_list` (`[Skill]`, the list it picks from), `tools` (`[item id]` it is proficient with), `expertise_picks` (how many expertise picks it grants at level 1). |
| `backgrounds` | `[BackgroundOption]`: `id`, `name`, `grants` (`[Skill]`). A draft may not pick a skill its race or background grants. |
| `alignments` | The nine `Alignment`s, in SRD order. |

Races, classes and backgrounds are in id order.

### 7.10 `ViewportModel`, `ViewTile`, `EdgeView`, `Known`, `layer`

`ViewportModel` (what the renderer draws, ARCHITECTURE.md §8.3): `map` (the map's string id),
`tileset` (its tileset's string id), `facing`, `detail_depth` (rows drawn with sprites),
`visibility_depth` (rows visible at all), `level` (the party's level of the map), `level_name`
(that level's name as a text key, empty on the map's own level), `tiles` (`[ViewTile]`, nearest first, all on
the party's level), `objects` (`[SeenObject]`, the objects on those tiles, nearest first; left out
when none), `piles` (`[PileView]`, the piles on them; left out when none), `beings`
(`[BeingView]`, the groups standing on them, nearest first; left out when none) and `door`
(`[armor class, hit points]` of the map's doors; left out when they cannot be damaged).

`BeingView` (M8.5 step 2c): `being` (the group's id in the map, which `Approach` names),
`monster` (its front stack's monster, the one drawn), `count` (how many stand there, every stack
together), `x`, `y` (its cell), `pos` (`[east, south]` offset in eighths, −4..=4), `facing`,
`look` (a `Figure`: the monster's own, or its size's). A fixed encounter stands only when its map
says so (`stand`); it is listed while its group stands: not once beaten for good, and not while the
party meets or fights it. One whose figure reaches a seen tile is listed.

`SeenObject` (M8.5 step 2): `object` (placement id), `object_kind`, `x`, `y` (its home cell),
`pos` (`[east, south]` offset from the cell's centre in eighths, −4..=4), `facing` (its look's
width runs across it), `state`, `look` (`shape`: `Box`, `Post`, `Slab`, `Arch`, `Sign`, `Heap`;
`Figure` for a being; `width`, `depth`, `height` in eighths, in the state it is in), `blocks` (whether it blocks a step in
that state, so a client can draw a shut gate shut), `broken` (left out when false), `durability`
(`[armor class, whole hit points]` when its kind can be damaged; left out otherwise) and `damage` (hit points lost,
left out at 0) and `scars` (`[Facing]`, left out when empty: the side of the thing, in the world's terms, that each
degree of its damage came through, in order; see `damage_degree`): a client draws a damaged thing so, one crack on
each side named, and a side not named looks whole. An object whose footprint spills
onto a seen tile is listed once; a hidden one only once found; a removed one never.
`PileView`: `x`, `y`, `pos`, `items` (`[ItemCount]`, in the order laid down).

`ViewTile`: `depth` (tiles ahead), `offset` (tiles right of the facing line; negative is left),
`x`, `y` (map cell), `terrain` (a number into the map's terrains; §4), `height` (the floor in
eighths of a cell; a wall is 8 tall), `front`, `left`, `right` (`EdgeView`: `"Open"`, `"Wall"`,
`{"Door": {"open": bool, "damage": n, "broken": bool, "collapsed": bool}}` (`damage`, `broken` and `collapsed` left out at 0 and false; a broken door is `open` unless its doorway is `collapsed`: rubble, shut to steps and sight until cleared), `"Ramp"` (open, and walkable across up to 16), as seen from the
party). `visibility_depth` counts the terrain, a light, and the party's height above the tiles
around it; a tile behind higher ground is not in `tiles`.

`Known` (one automap tile): `terrain`, `walls` and `doors` (`Edges` bits), `layers` (`layer`
bits), `seen_at` (party clock when last seen; the automap shows what was seen and when, not what
is). `layer::TERRAIN` = 1, `layer::STRUCTURE` = 2 (walls and doors), `layer::VISITED` = 4,
`layer::REMOTE` = 8 (the latest knowledge came from afar; a direct sighting clears it).

### 7.11 `SaveCheck`, `Verdict`, `PackChange`, `Missing`, `PlaceWarning`

What the loaded packs make of a save (`save.check`, `save::examine`; M8.5 7h4).

| Field | Meaning |
|---|---|
| `verdict` | `same` (the packs it was made with); `content` (other packs, every name the same: loads as it is); `renamed` (other packs whose names moved: loads by name, and the world moves on); `needs_migration` (the packs' migrations change it: loads when they are applied, `save.read` `migrate`; M8.5 7h6); `unresolved` (names what the packs lack, even through their migrations: does not load); `unnamed` (other packs and a save that keeps no names, made before 7h2: only a forced `save.read` loads it, numbers as written). |
| `packs` | `[PackChange]`, by id: `id`, `saved` and `loaded`, each `{version, hash}` or null when the pack is new or gone. |
| `moved` | How many of the save's names the loaded packs hold under another number. |
| `missing` | `[Missing]`: `kind` (`map`, `flag`, `region`, `item`, `spell`, `monster`, `condition`, `race`, `class`, `background`, `service`, `terrain`, `interaction`), `name` (its string id), `at` (where the world holds it, `party.members[2].known_spells`). |
| `places` | `[PlaceWarning]`, checked when the packs differ: `map` (string id) and `fix`, each cell a `Spot` (`level`, left out on the ground, `x`, `y`): `party_moved` `{from, to}` (the party could not stand at `from`: no ground, terrain it may not enter, or an object across the cell's centre; `to` is the nearest cell it can, ring by ring in row order, else the map's start, on its level); `door_forgotten` `{at, facing}` (an open door no longer a door); `pile_lost` `{at, items}` (the ground under a pile went away, and the pile with it); `object_forgotten` `{id, items}` (the map no longer places it; its state is forgotten and the `items` it held, changed from the map's, are lost). What lies in the world is the world's: only the party's inventory and stores are kept whatever the packs do (owner, 2026-10-19). A place never blocks a load. |
| `trimmed` | Automap tiles outside their map, or on a level it lost, dropped. |
| `applied`, `converted_from` | As `Restored`. |
| `migrations` | `[Offered]`, left out when none: the packs' migrations leading on from the versions the save was made with, in order, each `pack`, `file` (`0001.ron`), `to` (the version it leads to) and `steps`. Offered when the verdict is `needs_migration`; else applied as they are, since none finds anything of the save (owner, 2026-10-19). |

A migration file is `packs/<pack>/migrations/NNNN.ron`, sealed with the pack: `(schema: 1, to: "x.y.z",
steps: [..])`. A save made at version `v` is offered every file with `v < to <=` the pack's version, in
file order; versions between files need none. A pack keeps at most 1024 files (`MAX_MIGRATIONS`),
a file 1 to 4096 steps (`MAX_STEPS`). Each step, as JSON `{"<Step>": {..}}`, names only its own
pack's ids:
- `Rename { kind, from, to }` and `Replace { kind, from, to }`: what the save holds of `from` it holds of
  `to` (a rename, or another definition standing in). `kind`: `map`, `flag`, `region`, `item`, `spell`,
  `monster`, `condition`, `race`, `class`, `background`, `service`. A chain composes: `a` to `b` then `b`
  to `c` is `a` to `c`.
- `Remove { kind, id }`: it leaves every list that holds it (stores, kit, worn, known spells, giving the
  pick back, conditions, effects, flags, piles and containers, a map's state, a runbook's actions); where
  the world cannot do without it (the party's map, a fight's monster, the service it is in, tactics
  criteria) it stays `missing`. A race, class, background or region cannot be removed.
- `MovePlace { map, from, to }`, cells `(level, x, y)`: the party on it, a fight's retreat to it, its
  pile, its open doors and its automap tile move with it.
- `RenameEncounter { map, from, to }` and `RenameObject { map, from, to }`: a placement's id, in the
  cleared encounters, a fight met there, the object states and what the party noticed or was told.

### 7.12 `DefinitionRow`, `DefinitionView`, `KindCount`, `Definition` (the `data.*` ops)

What the loaded packs define, for a client that holds an id or a text key from any view, event
or definition and wants its words or the thing itself, and for an author or an agent looking
for what there is. Tier 1: `data_ops::{kinds, list, get, text}` over `&Data` alone, and
`omnis_data::catalog` beneath them (`KINDS`, the one table of kinds; `links`; `referrers`).
From a shell: `omnis-cli op data.get '(id: "base:item:mace")'` (any op by its name, its
arguments as RON, on a new headless game).

**The author's tier.** These answer from everything loaded, whatever the party has met: a
monster's numbers, a hidden object's kind, any text. A client that shows them to a player
decides what to show. A per-party gate is a requirement of the multiplayer step (PRD D30).

`KindCount`: `kind` (the word an id carries: `background`, `biosphere`, `class`, `condition`, `flag`, `item`,
`loot`, `map`, `monster`, `object`, `race`, `region`, `rules`, `service`, `spell`, `tileset`),
`count`. A kind the packs gain later appears here with no change to the ops. A `rules` definition
is one rules file as written, each entry with its priority; what the files come to once merged
is `rules.list` (§7.13).

`DefinitionRow` (a `data.list` row) and `DefinitionView` (`data.get`) share an envelope, which
is under this protocol:

| Field | Meaning |
|---|---|
| `id` | `pack:kind:name` |
| `kind` | The id's second segment |
| `name` | (text key) of the display name, or null for a kind that has none (`tileset`, `loot`, `flag`) |
| `words` | Text keys with their text in the language asked for, or null where that language has none; never the key standing in for its text. A row carries its name's; a `DefinitionView` every key in the definition (its name, a description, an attack's or a feature's name, an object's messages) |
| `pack` | The pack that supplied the definition: the last loaded that wrote this id. The id's first segment is a namespace and may differ |
| `replaces` | The packs whose definition under this id it replaced, in load order; empty for most |

A `DefinitionView` adds:

| Field | Meaning |
|---|---|
| `def` | The definition as its pack file wrote it, as JSON. **Outside this protocol's field rules**: its fields are the pack format's, versioned by `omnis_data::SCHEMA` (§12) and free to gain fields, and its ids are strings. A map's `def` is the whole `MapDef` (its `terrains` are the rows `ViewTile.terrain` counts) and can be megabytes; a region's is written again from the loaded one |
| `refers` | Every loaded definition and every flag the definition names, by id, sorted; never itself. Found by reading every string in `def`, so a tag or a field that names an id counts. `data.list` with `refers_to` asks it from the other side |

### 7.13 `RuleOrigin` (the `rules.*` ops)

Every slot, value and table in a rules file states a `priority` (an integer; `base` writes 0).
Where several loaded files define one name, the highest priority stands, whatever the files' ids
or their packs' place in the load order. The loader refuses packs in which two definitions of
one name share a priority, an overriding slot declares other inputs than the rule it replaces,
or any formula does not compile, standing or not. A slot, a value and a table are named apart:
one name may be each.

`rules.list` gives one `RuleOrigin` per slot, value and table in `origins` (slots, then values,
then tables, each by name); `rules.get` and `rules.set` give the slot's as `origin`.

| Field | Meaning |
|---|---|
| `kind` | `slot`, `value` or `table` |
| `name` | The rule's name |
| `file` | The rules file that wrote the definition that stands (`pack:rules:name`); `data.get` gives it as written |
| `pack` | The pack that supplied that file |
| `priority` | Its priority, the highest among the definitions of this rule |
| `overrides` | The definitions it beat, from the highest priority down, each `file`, `pack`, `priority`; empty for most |

A `rules.set` swaps a slot's formula in the running game and leaves its `origin` as loaded: the
origin says which file defined the slot, not that the formula is still that file's. From a shell,
`omnis-cli validate <packs>` prints one `override:` line per rule that beat another.

## 8. Commands

`Command` (20 variants). Commands name members by `CharacterId` (`MemberView.member`) and
definitions by string id (a feature by its name key); a stack is named by its position in the
encounter (`stack`). No command addresses a marching-order slot or a list row, so a command
means the same thing after a reorder or a change to a list.

| Variant | Fields | Meaning |
|---|---|---|
| `Step` | `Direction` | Move one tile relative to the facing, without turning. A stair up is taken only by a step onto it from its foot (moving the way the map's `stairs` list says it rises), a stair down only from its head (moving against it); a step from any other side lands on the stair as on a floor. The step's direction counts, not the facing, so backing or sidestepping onto a stair from its foot takes it. |
| `Turn` | `Rotation` | Turn in place. |
| `Interact` | | Use what is in reach: a site on the party's tile enters its service; else the choices are the door on the faced edge, every group standing in reach (as `Approach`) and every interaction the objects in reach (as `Act`) offer now, less a `once` already spent. One is done at once (as `Door`, `Approach` or `Act`), none is the message `NothingHere`, several are refused (`ChooseVerb`, listing them). A trap's `Disarm` is never done unasked: when it is the one choice it is refused the same way, listing it, and is tried by `Act`. |
| `Door` | | Open or close the door on the faced edge (else `NoDoor`), for when `Interact` has more than one choice. A broken door is refused (`Broken`) and is not among `Interact`'s choices. Costs 1 minute. Exploring only. |
| `Search` | | One Investigation roll on the `object` stream by the member best at it who can act (else `VerbRefused` with `NoneCanAct`) against each hidden object in the party's cell and the one it faces, as `Act` reaches them; each whose difficulty the roll meets is found. Takes `search_minutes` (10) whether or not anything is there. Exploring only. |
| `DetectTraps` | | A look for traps (owner, 2026-12-08): one Wisdom (Perception) roll on the `object` stream by the member best at it who can act (else `VerbRefused` with `NoneCanAct`) against each hidden trap (an object kind with `trap`) in the party's cell and the one it faces, nested ones too; each whose difficulty to find the roll meets is found (`Noticed` with `how` `Detect`). Nothing else hidden is found and no lore is told. Takes `detect_traps_minutes` (a rules value, 10 when unset) whether or not a trap is there. Exploring only. |
| `Clear` | | Clear the rubble of the doorway on the faced edge that fell in when its door was broken (`DoorFrame` with `collapsed`): `DoorCleared`, then the rules value `rubble_clear_minutes` passes (60 in base, and when unwritten) and the doorway stands open for good. Refused `NothingToClear`. `Interact` never does it: an hour is asked for by name. Exploring only. |
| `Repair` | `member`, `target` (`{"Object": {object}}` or `{"Door": {x, y, facing}}`) | Repair a damaged or broken thing in touch by tools. The party carries, in any member's pack or the stores, an item whose `craft` is `Tool` for the thing's material (else `NeedsTool`) and, when the thing is broken, supplies (`craft: Supply` for the material) by its size: Tiny 0, Small 1, Medium 2, Large 4, Huge 8, Gargantuan 16 (else `NeedsSupplies`); a thing only damaged takes none. The supplies are used (`ItemSpent`, packs in marching order, then the stores), the member's Dexterity is tried against the rules value `repair_dc` (10 in base, and when unwritten; `Check` with `Ability(Dexterity)`, on the `repair` stream), and on a pass the thing is whole (`ObjectRepaired` or `DoorRepaired`). The minutes by size pass either way: 10, 30, 60, 120, 240, 480. A failed check loses the supplies. Refused `NothingToRepair`, `Buried`, `CannotBeDamaged`, `BeyondRange`, `NoSuchObject`, `NoDoor`, `MemberDown`, `MemberDead`, and `WrongTarget` for a target that is no thing of the map or a thing with no material written. Exploring only. `query::repair_quote` (Tier 1) says the minutes, supplies and material before anything is spent. |
| `Climb` | `Vertical` (`Up`, `Down`) | Climb a ladder or shaft to the same tile of the next level that way; a ladder on either tile joins them, and the far one must be ground the party can enter (else `NoLadder`). Costs the far terrain's minutes. Exploring only. |
| `Party` | `PartyCommand` | Build, reorder or set tactics. |
| `Encounter` | `EncounterChoice` | Choose what to do about the monsters ahead. |
| `Combat` | `CombatCommand` | Act on the acting member's turn. |
| `Cast` | `caster` (`CharacterId`), `spell` (spell id; the caster must know it), `target` (`Target`) | Cast outside a fight: healing, a buff, light, mage hand (`cast.get` lists what may be cast; `targets.get` lists what a spell may be sent at). A heal or a buff takes a member. Mage hand takes a `Door` or an `Object` within its `targeting`: it opens or closes the door, or works the object by the first of the object's own `Open`, `Close`, `Push`, `Pull` or `Use` interactions that may be tried now (its requirements, checks, `once` and minutes hold as for `Act`), then the cast's minute passes; anything else is `WrongTarget`. Light and detect magic take a member or a stack and ignore which; a thing of the map is `WrongTarget`. A harmful spell (an attack, an auto-hit, a save) takes a `Being`, a standing group in sight and in range, and is the **opening strike**: the cast is paid; `EncounterStarted` follows with the group hostile whatever it was, `noticed` true and no stealth roll; then `CombatStarted` with `surprised: "Monsters"` (or `"None"` when the rules value `opening_strike_surprise` is written 0), `Initiative`, the spell's own events on the group's first stack in front by its `reach` as in a fight, and round one. The strike was the caster's action for round one (`CombatState.struck` until that turn begins). No pre-fight choice is offered, no minute passes (the fight keeps the time), and Run returns the party to where it stood. A harmful spell whose data says `objects: true` also takes an `Object` whose kind can be damaged, in its range: one blow (`ObjectDamaged`, `ObjectBroken`), the cast's minute, no fight; refused `CannotBeDamaged` (the kind, or a spell that strikes creatures only) and `Broken`. Such a spell also takes a `Door` of a map whose doors can be damaged (`ViewportModel.door`), in its range: `DoorDamaged`, `DoorBroken`, the same refusals. Mage hand at a broken door is `Broken`. Any other target for a harmful spell on the road is `WrongTarget`. |
| `Item` | `ItemCommand` | Equip, unequip, give, stow, take or use outside a fight; drop, pick up, take out of or put into a container while exploring. |
| `Service` | `ServiceCommand` | Act inside a service. |
| `Rest` | `RestCommand` | Rest outside a service. |
| `Dev` | `DevCommand` | A debugging edit; refused with `DevOnly` unless `Settings.devtools`. |
| `Act` | `object` (the placement's id in the map), `verb` (`Verb`), `option` (from 0, the default) | Do something to an object whose footprint reaches the party's cell, or the faced cell across an edge with no wall, closed door or cliff; hidden and taken-away objects are not there (`NoSuchObject`). Names the `option`th interaction of `verb` the kind offers in the object's state now (else `VerbRefused`). Requirements that need no die (item, flag, school, rule) refuse when they fail; then each check is rolled in order by the member best at it, on the `object` stream. A failed check spends the minutes and shows the kind's failure text but uses up nothing and spends no `once`; a success uses up consumed items (the stores first, then a spare in a kit, never a worn one), marks `once`, and does the effects in order. Costs the interaction's `minutes`, else 1. Exploring only. |
| `Approach` | `being` (the group's id in the map, `BeingView.being`) | Go up to a group standing in the party's cell, or the faced cell across an edge with no wall, closed door or cliff (else `NoSuchBeing`): the encounter begins as a step into its cell begins it (`EncounterStarted` with its `Fixed` source), but the party stays where it is, and Run puts it back there facing away. Takes no time. Exploring only. |
| `Attack` | `member` (`CharacterId`), `target` (`Target`: `{"Being": {being}}`, a standing group the party sees) | A weapon's opening strike from the road (`targets.get` with `Attack` lists the groups in sight). The member's melee weapon is used when its reach covers the distance (tiles to the group times the map's `tile_feet`, never under 5; the back row stands 5 ft further), else the ranged weapon in the `Ranged` slot within its long range, at disadvantage past its normal range. The group is met as hostile, the party's group Stealth check settles surprise as for a spell's strike, the blow lands on the nearest stack before round one and was the member's action for that round. Takes no time and pays nothing. Refused `NoSuchBeing` (not in sight), `NeedsRangedWeapon`, `BeyondRange`, `WrongTarget` (anything but a group or an object), `MemberDown`, `MemberDead`. At `{"Object": {object}}`, an object whose kind can be damaged: one blow (`ObjectDamaged`, then `ObjectBroken` at no hit points), a minute, no fight; an object in the party's reach is in a melee weapon's; refused `NoSuchObject`, `CannotBeDamaged`, `Broken`, `OutOfSight`. At `{"Door": {x, y, facing}}`, a door of a map whose doors can be damaged: the same (`DoorDamaged`, then `DoorBroken`); a door on an edge of the party's own cell is in a melee weapon's reach; refused `NoDoor`, `CannotBeDamaged`, `Broken`, `OutOfSight`. Exploring only. |

`PartyCommand`: `Create(Draft)` (a `Draft` is `name`, `race`, `class`, `background` ids,
`alignment`, `scores` (six point-buy scores, SRD order), `skills` (picked from the class list)),
`Reorder { order }` (`[CharacterId]`: every member once, front first),
`Tactics(TacticsCommand)`, `Pick { member, pick }` (a choice the member owes, made for good:
`pick` is `{"Expertise": Proficiency}`, a `Proficiency` being `{"Skill": skill}` or
`{"Tool": item id}`; one of the member's `expertise_open` while `expertise_owed` is above 0;
exploring or in town, `WrongMode` in a fight; refused `NoSuchMember`, `Pick`).

`TacticsCommand`: `SetReactions { member, on }` (the switch; any time),
`PutReaction { member, entry, set }` (declare a `CriteriaSet` `{name, action, trigger, when}`
naming spells, items, monsters and conditions by string id; replaces runbook entry `entry`, or
appends when null), `RemoveReaction { member, entry }` (the library keeps the set).

`EncounterChoice`: `Attack` (fight), `Bribe` (pay `CombatView.bribe`; free for a friendly
group), `Hide` (Stealth against their passive Perception), `Run` (back to `retreat` on
Dexterity).

`CombatCommand`: `Attack { stack }` (the best weapon that reaches it),
`Cast { spell, target, pay }` (`spell` a known spell's id; `pay` defaults to `Action`),
`Use { item, receiver }` (an item id in the acting member's kit, a potion; `receiver` a
`CharacterId`, or null for the user), `Dodge`, `Advance` (the party's line closes on the nearest
stack: free within the round's pace, `CombatView.advance`, then the action for one more pace), `Exchange { with }` (swap marching places with
member `with`), `Run` (the whole party tries to flee), `Feature { feature, choice }` (`feature`
the name key `FeatureView.feature` shows; `choice` defaults to `None`), `EndTurn`.

`Target`: `{"Stack": n}` or `{"Member": CharacterId}`; on the road also
`{"Door": {"x", "y", "facing"}}` (a door of the party's level by a tile and the edge of it the
door stands on; either tile of the edge names the same door, and the list gives the south or
east edge's tile), `{"Object": {"object"}}` (a placement's id in the party's map, as `Act`
takes it) and `{"Being": {"being"}}` (a standing group's id, as `Approach` takes it: the
target of a harmful spell, the opening strike). A fight's cast takes a stack or a member
only. `Pay`: `Action`, `BonusAction`.
`FeatureChoice`: `None`, `Exchange { with }` (Cunning Action's swap, `with` a `CharacterId`),
`Hide`.

`ItemCommand` (`member`, `giver`, `receiver` are `CharacterId`s; `item` an item id; a kit and
the stores count by kind): `Equip { member, item }`,
`Unequip { member, slot }` (`EquipSlot`), `Give { giver, receiver, item, count }` (kit to kit),
`Stow { member, item, count }` (kit to stores), `Take { member, item, count }` (stores to kit),
`Use { member, item, receiver }` (`receiver` null for the user). While exploring only, by a
member who can act, and taking no time: `Drop { member, item, count }` (kit to the ground of the
party's cell; a new pile lies 2 eighths ahead of the party, one already there takes it where it
lies; a pile holds 32 kinds, else `PileFull`), `PickUp { member, item, count }` (the ground within
reach to kit: the pile on the party's cell first, the one in the cell it faces across an open
edge making up the rest; else `NotOnGround`), `TakeOut { member, object, item, count }` and
`PutIn { member, object, item, count }` (an open container in reach, as `Act` reaches it, by its
placement id, to kit and back; a kind with a capacity is a container, open in a state marked
`open` or always when it has no states; its capacity counts kinds of item; refusals
`NoSuchObject`, `VerbRefused` with `NotOffered` (not a container), `Closed` or `Full`, and
`NotInObject`). `Stash { from, item, count }` and `Destroy { from, item, count }` take from a
place in reach that the party does not carry, with no member named and no time taken: `from` is an
`ItemPlace`, `"Ground"` (the piles within reach, as `PickUp`) or `{"Object": placement id}` (an
open container, as `TakeOut`); a kit or the stores is refused with `NotFromThere`. `Stash` puts
the items in the party's stores (`ItemMoved` to `"Stores"`); `Destroy` ends them for good
(`ItemDestroyed`). Their refusals are the place's own: `NotOnGround`, `NotInObject`,
`NoSuchObject`, `VerbRefused`, `NotEnough`, `ZeroCount`, `WrongMode`. The save keeps a pile or a
container's contents only once they differ from the map's.

`ServiceCommand` (`member` a `CharacterId`; `item` and `spell` string ids): `Leave` (any),
`Room` (inn: a long rest), `Rumor` (tavern), `BuyFood { count }` (tavern), `Heal { member }`,
`Cure { member }`, `Raise { member }` (temple), `Buy { item, count }` (smith: an item it
stocks), `Sell { item, count }` (smith: an item in the stores), `Deposit { amount }`,
`Withdraw { amount }` (bank, copper), `Train { member }` (trainer: the next level),
`Choose { member, spell }` (trainer: a pick from the member's class list, free),
`Learn { member, spell }` (guild or temple: a spell it teaches, bought).
`Repair { job }` is **retired**: no service does it and it is refused as `NotOffered`. It was a
smith's repair at a distance for one day (2026-11-25) and stays in the type because saves made
then hold it in their journals. A `Job` is `{"Object": {map, object}}` or
`{"Door": {map, level, x, y, facing}}` (`level` left out for the ground).

`RestCommand`: `Short { spend }` (an hour; `spend` is `[HitDiceSpend]`, each
`{"member": CharacterId, "count"}`; members not named spend none, a member named twice is
`MemberTwice`; the dice are rolled in marching order), `Long` (the night; eats food; once per
24 hours).

`DevCommand` (16 variants; every one is raised back as `Event::Dev`):

| Variant | Fields | Meaning |
|---|---|---|
| `GiveItem` | `member` (`CharacterId`, or null for the stores), `item` (id), `count` | Add items. |
| `SetHp` | `member`, `hp` | Hit points; 0 downs, above 0 clears down and dead. |
| `SetSpellPoints` | `member`, `points` | Spell points, may pass the maximum. |
| `SetGold` | `gold` | The purse, copper. |
| `SetFood` | `food` | Food units. |
| `SetXp` | `member`, `xp` | Experience; levels reached are granted at once, free. |
| `SetScore` | `member`, `ability`, `score` | One ability score, any `u8` (Con and mental scores recompute their pools). |
| `SetCondition` | `member`, `condition` (id), `applied` | A condition on or off, raw. |
| `SetFlag` | `flag` (id), `value` | A world flag. |
| `Link` | `member`, `target` (`Target`), `linked` | Forge (`true`) or unforge (`false`) the member's link to a target: what an option whose `targeting` range is `Link` reaches for them. A door is kept by its canonical edge. No spell forges a link yet. |
| `Teleport` | `map` (id), `level` (optional, 0 when absent), `x`, `y`, `facing` | Explore only; no time passes, no encounter triggers. |
| `SetMonsterHp` | `stack`, `index` (among the stack's living, as in `ActorRef::Monster`), `hp` | Fights only; 0 removes it without gold. |
| `KillStack` | `stack` | Fights only; the stack dies without gold. |
| `Reconcile` | `region` (id) | Outside a fight: meet a region as on entering it (`time.reconcile`). |
| `Fold` | | Outside a fight: fold the world now, as a safe point past the threshold does (`Folded`). On the wire the bare string `"Fold"`. |
| `Pass` | `minutes` (1 to 518,400, a year of 360 days) | Outside a fight and an encounter: the party lives the minutes where it stands (`TimeAdvanced`: its age, its shared time at the region's company, its date, timed effects). No food, no healing, no encounter. `OutOfRange` outside the bounds. |

**Script words.** A typing aid for the CLI's `play --script`, the app's dev script and tests
(`word.rs`). `parse_script(text) -> Result<Vec<Word>, ScriptError>` reads a text script: words
separated by whitespace or commas, `#` starts a comment; it checks each word's syntax only.
Words count as the player sees the screen: members by marching-order slot, spells, items and
features by their position in the list shown. `Word::command(&World, &Data) -> Option<Command>`
resolves a word against the world when it is applied, into a command that names identities and
string ids: a slot means whoever stands there at that moment, a position whatever that list
holds then; `None` when the slot or position is empty or the word does not fit the world's
state. The words: `forward` `back` `left` `right` `turn-left` `turn-right` `around` `use`;
before a fight `fight` `bribe` `hide` `run`; in one `attack` (the first stack) `attack-N`
(stack `N`) `cast-N-M` (the acting member's known spell `N` at stack `M`) `cast-N-mM` (at the
member in slot `M`), either with `-bonus`, `use-item-N` (kit item `N`, on the user)
`use-item-N-mM` `dodge` `swap-N` `flee` `feature-F` `feature-F-W` (Cunning Action's swap with
slot `W`) `feature-F-hide` `end`; any time `react-M-on` `react-M-off`; in a service `leave`
`room` `rumor` `food-N` `heal-M` `cure-M` `raise-M` `buy-R[-N]` (stock item `R`) `sell-R[-N]`
(stores item `R`) `deposit-N` `withdraw-N` (copper) `train-M` `choose-M-R` (class-list spell
`R`) `learn-M-R` (the service's spell `R`); outside one `rest` `short-rest`
`short-rest-A-B-…` (hit dice per member in marching order); exploring `door`, `search`, `detect-traps`, `act-O-V` and `act-O-V-N`
(verb `V`, lower case, on object `O`, its `N`th interaction). Party creation, items, `Cast`
outside a fight and `Dev` have no words. `Command::word` (`command.rs`) gives a command's bare
verb for logs (`party`, `item`, `cast`, `dev` for those without a word of their own).

## 9. Events

`Event` has 95 variants. Events carry ids, numbers and roll traces, never text: a member is its
`CharacterId`, a definition its string id, a place a `Place`. Most commands end with a
`Visible` event. Groups as in ARCHITECTURE.md §4.2.

**What events are, and are not.** Events are the telling of a command for a client: draw from
them, log them, show the dice from them. They are complete as a telling and are not a ledger: do
not work out what a party owns or has done by adding events up. A command refused returns none,
and the world is as it was.

**Deeds.** The record of who changed what is the command's deeds, a second and much shorter list
(`docs/deeds.md`). Tier 1 has `omnis_sim::api::enact(world, data, command) -> Result<Told,
Rejection>`: `Told.events` is what `apply` returns and `Told.deeds` is a `Vec<Deed>`, each a
`Deed { actor, act }`. The actor is the party, the member the command names, or `Dev`. The act
names its subject by the engine's own ids (a door is an `Edge`, an object a `Thing`) and says the
change with its size where it has one. Only a change that matters to someone else, happens a
bounded number of times a command and has a nameable actor and subject is a deed, so most events
have none: of the events below, `Visible`, `TimeAdvanced`, `Check`, `Blocked`, `Message` and the
arithmetic of a fight never will. A change that changed nothing (a blow that took no hit points)
is told and is no deed. Deeds are being added family by family; `docs/deeds.md` lists which are
raised. Deeds are what the engine's signal bus will carry to a pack's hooks (ARCHITECTURE.md §4.8).
Tier 2 does not carry them yet (§14).

### Exploration and time

| Event | Fields | Meaning |
|---|---|---|
| `Moved` | `from`, `to` (`Place`) | The party moved, possibly through a portal. A portal, a stair or a hole gives two: onto the tile, then to its far end. |
| `Blocked` | `reason` (`Wall`, `ClosedDoor`, `Rubble`, `Impassable`, `MapEdge`, `Cliff`, `NoGround`, `Object`) | A step did not happen; the turn was taken. `Cliff`: the height difference is more than the entered terrain's `climb`, up or down, and the edge is not a ramp. `NoGround`: the tile ahead has no ground on the party's level. `Object`: an object's footprint stands in the step's path (centre to centre, half a cell wide), in either cell. `Rubble`: a doorway that fell in. |
| `Visible` | `tiles` (`[{x, y, depth, offset}]`) | What the party perceives after the command, nearest first. |
| `Door` | `map` (id), `level` (left out when 0), `x`, `y`, `facing`, `open` | A door on edge `facing` of the tile was opened or shut: by `Door` (the party's tile), by mage hand, or hung shut by a repair of a door that was open when it broke (after `DoorRepaired`). |
| `Message` | `key` (`MessageKey`: `NothingHere`) | A message for the player; text under `sim:message:<name>`. |
| `PartyChanged` | | Members or their order changed. |
| `TimeAdvanced` | `holder` (`"party:0"` or a region id), `minutes`, `day_rolled` | A clock advanced. |
| `Reconciled` | `a`, `b` (holders, named as `holder`), `delta_a`, `delta_b` (minutes), `era_b` | Two holders met; `b` caught up by `delta_b` for the `delta_a` that `a` lived. |
| `SignalsDropped` | `count` | The signal bus dropped signals past its depth or budget. |
| `Folded` | `interactions` | The world moved on (PRD D28): what it holds became its new bases and the journal's `interactions` went to the archive. A safe point folds when the journal holds `fold_interactions` (a rules value, 5000 when no pack sets it): a long rest done, a room taken at the inn, or coming into a settlement region. The client says "The world has moved on". |

### Encounters

| Event | Fields | Meaning |
|---|---|---|
| `EncounterCheck` | `roll` (d100 `RollTrace`), `chance`, `fired` | A step rolled for a random encounter. None during the quiet after an encounter (rules value `encounter_quiet_steps`): those steps roll nothing and draw nothing. |
| `EncounterStarted` | `source`, `stacks` (`[[monster id, count]]`), `disposition`, `counts` (`[RollTrace]`), `stealth` (`Roll` or null), `perception`, `noticed` | Monsters stand before the party; unnoticed means the party is surprised. |
| `Check` | `actor` (`ActorRef`), `kind` (`Stealth`, `Hide`, `Run`, `Flee`, `{"Save": Ability}`, `{"Skill": Skill}`, `{"Ability": Ability}`, the last two from `Act`), `roll` (`Roll` or null), `dc`, `success` | A check against a difficulty. |
| `Bribed` | `cost` (copper) | The monsters took the money and left. |

### Fights

| Event | Fields | Meaning |
|---|---|---|
| `CombatStarted` | `surprised` | The fight is on. |
| `Initiative` | `order` (`[[ActorRef, total]]`), `rolls` (`[RollTrace]`: members in marching order, then stacks) | Initiative order, highest first. |
| `RoundStarted` | `round` | A round began (from 1). |
| `Turn` | `actor` | A turn began; on a member's turn the engine waits for a command. |
| `Waited` | `actor` | A stack could do nothing from where it stands. |
| `StackMoved` | `stack`, `from`, `to`, `dash` | A stack moved: its distance in feet before and after. Nearer when it closed on the party; further when a spell that pushes threw the whole of it back. `dash` is true when the move was its Dash: its action spent on its speed again, made instead of attacking. |
| `StackSplit` | `stack`, `into` (the new stack's index), `moved` (indices in `stack` among its living as the split was made, ascending), `from`, `to` (feet) | Some of a stack failed the save of a spell that pushes and are a stack of their own from now on: the last of the fight's stacks, at `to`, with their hit points, spent points and shields, a turn straight after the stack they left and its reactions left. A fight's stack list grows by this event only; `combat.get` shows the new stack. |
| `Thrown` | `target` (`ActorRef`, as numbered before it died), `feet` | One who failed the save of a spell that pushes was thrown `feet` back and dies of the `Damage` told next. A fight keeps no bodies: nothing moves and the kill is counted in the stack it stood in. |
| `PartyDrivenBack` | `feet` | A monster's spell that pushes was failed by at least half of the front row it caught: every stack that stands is `feet` further off. |
| `PartyAdvanced` | `feet` | The party's line advanced (`Advance`, or a melee attack or touch at a stack just out of reach): every stack is `feet` nearer, none nearer than 5. |
| `Dodging` | `actor` | A member dodges until the round ends. |
| `Exchanged` | `member`, `with` (`CharacterId`s) | The acting member and `with` swapped marching places. |
| `AttackResolved` | `attacker`, `target` (`ActorRef`), `roll` (`Roll`), `ac`, `hit`, `crit` | An attack roll. |
| `Damage` | `target` (`ActorRef`), `kind` (`DamageType`), `rolls`, `raw`, `amount`, `adjust` (`None`, `Resisted`, `Vulnerable`, `Immune`) | Damage dealt, before and after defenses. |
| `Down` | `target` (`CharacterId`) | A member fell to 0 hit points. |
| `Wounded` | `member`, `failures` | Damage at 0 hit points: a failed death save (two on a crit). |
| `DeathSave` | `member`, `roll` (`RollTrace`), `result` (`Success`, `Failure`, `Stable`, `Revived`, `Died`), `successes`, `failures` | A death saving throw at the end of a round. |
| `Condition` | `target` (`ActorRef`), `condition` (id), `applied` | A condition came or went. |
| `Death` | `target` (`ActorRef`), `gold` (`RollTrace` of whole gold pieces, or null), `loot` (`[Loot]`, each `{item, count}`; left out when empty) | A combatant died; the gold is looted as copper. A monster whose kind names a loot table drops items: the table is drawn `picks` times by weight on the `combat` stream, and each drawn entry rolls a d100 against its `chance_percent`, then its count. The fight holds them until it ends. |
| `CombatEnded` | `outcome` (`Victory`, `Fled`, `Defeat`), `xp` (each survivor), `gold` (copper), `fallen` (`[CharacterId]` removed by permadeath), `loot` (`[Loot]` laid on the ground; left out when empty) | The fight is over. On victory what the dead dropped lies on the ground of the party's cell (`PickUp`), joining a pile already there; a flight or a defeat leaves it behind for good. |
| `FeatureUsed` | `member`, `feature` (name key) | A class feature was used; its effect follows. |
| `OpportunityAttack` | `stack`, `member` | A front stack swings at a member leaving; attack events follow. |
| `MonsterCast` | `caster` (`ActorRef`), `spell` (id) | A monster cast; what it did follows. |
| `ShieldStops` | `target` (`ActorRef`) | Shield stopped a Magic Missile. |
| `ReactionsSwitched` | `member`, `on` | A member's reactions switch changed. |
| `TacticsChanged` | `member` | A member's declared reactions changed. |
| `Reaction` | `actor` (`CharacterId`), `trigger`, `action` (`ActionRef`, by string ids) | A declared reaction fired; its events follow. |

### Casting

| Event | Fields | Meaning |
|---|---|---|
| `SpellCast` | `caster` (`CharacterId`), `spell` (id), `points`, `components_consumed` (`[[item id, count]]`) | A member cast; what it did follows. |
| `Healed` | `target` (`CharacterId`), `rolls`, `amount` (before the cap), `hp` (after) | Hit points regained. |
| `EffectApplied` | `target` (`{"Member": CharacterId}` or `"Party"`), `spell` (id), `caster` | An effect settled. |
| `EffectEnded` | `target`, `spell`, `why` (`Expired`, `Consumed`, `Concentration`, `TurnBegan`, `FightOver`) | An effect ended. |
| `Concentration` | `caster`, `spell`, `ended` (always true) | Concentration ended. |

### Items and sensing

| Event | Fields | Meaning |
|---|---|---|
| `Equipped` | `member`, `slot`, `item` (id) | Worn or wielded. |
| `Unequipped` | `member`, `slot`, `item` | Taken off, or it left the kit. |
| `ItemMoved` | `item`, `count`, `from`, `to` (`ItemPlace`: `{"Member": CharacterId}`, `"Stores"`, `"Ground"` (the party's cell; for `PickUp` also the cell it faces; for what an object gave, the object's cell where the party reaches it, else the party's) or `{"Object": placement id}`) | Items moved. From an `Object` to `"Ground"`: an object gave the items (the effect `GiveItem`), and they lie as a pile to be taken. |
| `ItemDestroyed` | `item`, `count`, `from` (`ItemPlace`: `"Ground"` or `{"Object": placement id}`) | `Destroy`: the items are gone for good. Also a fragile item in an object that broke under acid, bludgeoning, cold, fire, force, lightning or thunder damage. |
| `ObjectDamaged` | `object` (placement id), `by` (`CharacterId`), `attack` (`AttackRoll` or null: `roll`, `ac`, `hit`, `crit`), `kind` (`DamageType`), `rolls` (`[RollTrace]`, empty on a miss), `raw`, `amount`, `left` | A blow at an object from the road (`Cast` or `Attack` at an `Object`), landed or not. `amount` is the hit points it lost: 0 on a miss, for poison or psychic damage, and for damage under its threshold. `left` is what it has left. |
| `ObjectBroken` | `object` | The object has no hit points left: it shows its kind's `broken_state` if it names one (else it lies as a heap that blocks nothing), offers nothing, and what it held follows as `ItemMoved` to the ground or `ItemDestroyed`. |
| `DoorDamaged` | `map`, `level` (left out on the ground), `x`, `y`, `facing`, then `by`, `attack`, `kind`, `rolls`, `raw`, `amount`, `left` as `ObjectDamaged` | A blow at a door from the road (`Cast` or `Attack` at a `Door`), landed or not. The door's armor class and hit points are its map's (`door_make`; `ViewportModel.door`). |
| `DoorBroken` | `map`, `level`, `x`, `y`, `facing` | The door has no hit points left: it counts as open for steps, sight and reach from then on, and can be neither opened nor shut. |
| `DoorFrame` | `map`, `level`, `x`, `y`, `facing`, `roll` (`RollTrace`, the d100), `collapsed` | Told after `DoorBroken` on a map whose `door_make.collapse_percent` is above 0 (25 unless the map says): the frame's roll, on the stream of the blow. `collapsed` (the roll was the percent or under): the doorway is rubble, shut to steps (`Blocked` with `Rubble`), sight and reach, and still `Broken` to `Door`, mage hand and blows, until `Clear`. |
| `DoorCleared` | `map`, `level`, `x`, `y`, `facing` | `Clear`: the rubble is gone and the doorway stands open for good. |
| `ObjectRepaired` | `map`, `object`, `by` (`CharacterId`; null is kept for work no member does, and nothing sends it yet), `mended` | The object is whole: no damage, not broken, and out of its kind's broken state into the one it was placed in. What it spilled stays where it fell. `mended`: by the mending spell, not by `Repair`. |
| `DoorRepaired` | `map`, `level`, `x`, `y`, `facing`, `by`, `mended` | The door is whole: no damage, and when it had broken it is hung shut. |
| `ItemUsed` | `member`, `item`, `receiver` (`CharacterId` or null), `consumed` | An item was used; what it did follows. |
| `Sensed` | `actor` (`CharacterId`), `item`, `checks` (`[{layer, roll, reach}]`), `tiles` (`[{x, y, layers}]`) | A member looked from afar (a spyglass); the automap now carries the tiles as remote. |

### Objects

| Event | Fields | Meaning |
|---|---|---|
| `Noticed` | `object` (placement id in the party's map), `how` (`Passive`, `Search`, `Detect`, `Spell`), `by` (the member whose eye or search found it; left out when a spell showed it and in logs written before 2026-12-01) | A hidden object was found and is in reach from now on. `Passive`: after a look while exploring, the party's best passive Perception (members who can act) met its difficulty, its cell in sight within `notice_tiles` (2) cells; `Spell`: a reveal in force (`Utility::Reveal`, a lasting effect like light) reached it within its range on the party's level, seen or not, and it has an aura; `Search`: after `Searched`. Comes before `Visible`. |
| `Forgotten` | `object` (placement id), `map` (the id of the map it is on: the party's, or the one it left) | A find the party left untouched is hidden again: not drawn, not in reach, not a target, until found afresh (a sharp eye spots it again when near and in sight; a search must be made again). After every accepted command: when the party is `forget_tiles` squares from it (a rules value, 10 when no pack sets it, 0 forgets nothing; never less than `notice_tiles` + 1, so the eye does not find and lose a thing in turn; as a king moves, levels not counted) or on another map. Never a thing the party has used (it has a saved state), nor one a reveal in force shows. Comes before the `Noticed` of the same command. |
| `Searched` | `member` (`CharacterId`), `roll` (`Roll`) | `Search`: who searched and the Investigation roll; each object found follows as `Noticed`, then the lore it turned up as `Lore`. |
| `TrapsSought` | `member` (`CharacterId`), `roll` (`Roll`), `known` (placement ids; left out when empty) | `DetectTraps`: who looked and the Perception roll; `known` names the traps in reach the party knew of before the look (in plain sight, or found earlier), whatever the roll; each trap newly found follows as `Noticed`. |
| `Lore` | `key` (a text key), `object` (placement id; left out for a cell's) | Lore a search turned up in reach (owner, 2026-10-16): each cell's (`MapDef.lore`), then each object's (a placement's own, else its kind's), when it asks no `dc` or the search's roll meets it; a `once` lore is told the first time only, which the save keeps (`MapState.lore_told`, `ObjectState.told`). |
| `ObjectUsed` | `object` (placement id in the party's map), `verb`, `success` | `Act` went through; its checks (`Check`) come before it, its effects after it on success, the kind's failure text on a failed check. |
| `ObjectState` | `object`, `state` | The object moved to a state. |
| `ObjectRemoved` | `object` | The object was taken away for good. |
| `ObjectMessage` | `object`, `key` (a text key) | Text for the player. |
| `FlagChanged` | `flag` (`pack:flag:name`), `from`, `to` | A flag took another value, by an object's `SetFlag` effect or the dev command (2026-11-28). Not raised when the value set is the one it had; a flag never set reads 0. Not text for the player. |
| `HookFired` | `object` (placement id in the party's map; left out for a cell's hook and a member's), `hook` (its id in its owner), `member` (the member who bears the hook; left out for a thing's and a cell's) | A pack's hook on a thing or a bare cell answered what was done (universal hooks, 2026-11-29): a during-hook or an after-hook, once the command's own rules have run. What it did is told after it, as the party's own doing is (`ObjectState`, `Door`, `FlagChanged`, `GoldFound`, ...). Not text for the player. |
| `HookMessage` | `hook`, `key` (a text key), `member` (left out unless a member bears the hook) | A cell's hook's text for the player, or that of a hook a member bears. A thing's hook says `ObjectMessage`. |
| `PartyFell` | none | After a hook's harm (a trap) nobody in the party can act: the party has fallen, as in a fight lost. Told once, after the harm's own events (`Check` for each save, `Damage`, `Down`, `DeathSave`, `Death`). A meeting the party was in is over (the mode is `Explore`); a fight it was in is lost, and `CombatEnded` with `Defeat` follows. |
| `HookRefused` | `object` and `member` (as `HookFired`), `hook`, `why` (a `Rejection`) | What the hook reached for (another thing's use, a door) was refused as the party's own hand would have been, and nothing came of that reach. The hook's other effects stand. |
| `GoldFound` | `amount` (copper) | Coin went to the party. |
| `ItemFound` | `item`, `count` | Items went into the stores from the world. Not produced since 2026-11-13 (see the changelog); kept so protocol 2 loses no name. |
| `ItemSpent` | `item`, `count`, `from` (`{"Member": CharacterId}` or `"Stores"`) | Items were used up. |

### Town, rest and progression

| Event | Fields | Meaning |
|---|---|---|
| `ServiceEntered` | `service` (id) | The party went into the service on its tile. |
| `ServiceLeft` | `service` | The party came out. |
| `RoomTaken` | `cost` | A night at the inn (a long rest); `Healed` follows. |
| `RepairBought` | `service` (id), `cost` | **Retired**: never told. A smith was paid to repair a thing at a distance (2026-11-25 only); older saves hold it in their logs. |
| `FoodBought` | `count`, `cost` | Food into the larder. |
| `Rumor` | `service`, `rumor` (the rumor's position in the tavern's rumors, file order), `ago` (minutes on the region's clock) | A rumor heard. |
| `Treated` | `member`, `cost` | A temple healed or cured; `Healed` and `Condition` follow. |
| `Raised` | `member`, `cost` | A temple raised the dead at 1 hit point. |
| `Bought` | `item` (id), `count`, `cost` | Into the stores. |
| `Sold` | `item`, `count`, `price` | Out of the stores. |
| `Banked` | `amount`, `deposit` | Copper between purse and bank. |
| `Rested` | `long`, `minutes`, `food` | A rest ran its course; restoration follows. |
| `HitDiceSpent` | `member`, `dice` | Hit dice spent on a short rest; `Healed` follows. |
| `RestInterrupted` | `minutes` | Monsters came upon the resting party; the encounter follows; nothing restored. |
| `RestEvent` | `map` (id), `entry` (its position in the map's rest events, file order) | A rest event happened; it changes nothing yet. |
| `LevelUp` | `member`, `level`, `cost`, `gains` (`{hp, spell_points, picks, proficiency, features}`) | A trainer (or `SetXp`, cost 0) granted a level. |
| `SpellLearned` | `member`, `spell` (id), `cost` | A spell went onto the member's list (a pick costs 0). |

### Dev

| Event | Fields | Meaning |
|---|---|---|
| `Dev` | `command` (`DevCommand`) | A debugging edit was applied; what it caused follows. |

## 10. Rejections and errors

`Rejection` (85 variants) is a rule refusal; the world is unchanged. Over Tier 2 it arrives as
`{"kind":"Rejected","rejection": ...}`, in `Reply::Script.rejected`, or inside a view
(`refusal`, `blocked`, `bonus`, `long_refusal`). A rejection names members by `CharacterId`
(`member`), definitions by string id (`spell`, `item`, `feature`, `id`) and a stack by
`stack`.

| Rejection | Fields | Meaning |
|---|---|---|
| `WrongMode` | | The command does not apply in the current mode. |
| `PartyFull` | | Every party slot is taken. |
| `Character` | `CreationError` | The draft does not make a character (`Name`, `UnknownRace`, `UnknownClass`, `UnknownBackground`, `ScoreRange`, `Points`, `Skills`, `Rule`). |
| `BadOrder` | | The order does not list every member once. |
| `NotYourTurn` | | The fight is not waiting on a (living) member. |
| `NoSuchStack` | `stack` | No stack has that number. |
| `StackDead` | `stack` | Nobody in that stack still stands. |
| `OutOfReach` | `stack` | Nothing the member has reaches the stack: no ranged weapon, and the line cannot advance far enough this round (its pace is used up, or a nearer stack stops it); or a touch from the back row. |
| `NeedsRangedWeapon` | | A back-row member needs a ranged weapon to attack. |
| `AlreadyEngaged` | | `Advance`: a stack is five feet off already, so the line has nowhere to advance to. |
| `NoSuchMember` | `member` | No member has that identity. |
| `SameMember` | | A member cannot exchange with themselves. |
| `MemberTwice` | `member` | A list names the same member twice (a short rest's hit dice). |
| `CannotAfford` | `cost`, `gold` | The party cannot pay (copper). |
| `UnknownSpell` | `spell` | The caster knows no spell by that id. |
| `NotCastable` | `spell` | The spell has no effect the engine can cast here yet. |
| `NotEnoughPoints` | `need`, `have` | The caster's pool is short. |
| `MissingComponents` | `spell` | The components are not in the stores. |
| `WrongTarget` | | A stack for a helping spell, or a member for a harmful one; a member or a stack for a spell that works on the world; a door, an object or a group for a spell that does not, or in a fight. |
| `MemberDead` | `member` | The member is dead. |
| `MemberDown` | `member` | The member is at 0 hit points and cannot act. |
| `NotEnough` | `item`, `have` | Fewer of an item than needed. |
| `UnknownItem` | `item` | The kit holds no item of that id. |
| `NotInStores` | `item` | The stores hold no item of that id. |
| `NotCarried` | | The member does not carry the item. |
| `NotEquippable` | | The item has no slot. |
| `HandsFull` | | A two-handed weapon and a shield cannot both be held. |
| `SlotEmpty` | `slot` | Nothing is in that slot. |
| `NotUsable` | | The item does nothing when used. |
| `NotUsableHere` | | The item is not used from a fight. |
| `BeyondRange` | | The target is further than the spell's, item's or feature's `targeting` reaches: anyone but the actor for `Own`. (`OutOfRange` is a number out of range, not this.) |
| `OutOfSight` | | The target is not in a clear line of sight, which the option's `targeting` needs: a door or an object the party knows of and does not see. |
| `TargetDead` | `member` | The member the item goes to is dead. |
| `ZeroCount` | | A count of zero moves nothing. |
| `DevOnly` | | A `Dev` command in a world whose settings do not allow them. |
| `UnknownId` | `id` | No loaded pack defines that id. |
| `OutOfRange` | | A number out of range: a `GiveItem` count of zero, a total that would overflow (food, purse, bank, stores), an individual past the end of its stack (`SetMonsterHp`). |
| `OffMap` | `x`, `y` | The tile is not on the map. |
| `NotOffered` | | This service does not do that, or does not stock that item. |
| `NothingToTreat` | `member` | Full hit points, or no condition to cure. |
| `NotDead` | `member` | Only the dead are raised. |
| `BankShort` | `amount`, `bank` | The bank holds less than the withdrawal (copper). |
| `RestTooSoon` | `minutes` | The last long rest ended too recently (`minutes` until allowed). |
| `NoFood` | `need`, `have` | Less food than a long rest eats. |
| `NoHitDice` | `member`, `left` | The member has fewer hit dice left than asked. |
| `NotReady` | `member`, `xp`, `needed` | Experience has not reached the next level. |
| `MaxLevel` | `member` | The member is at the highest level. |
| `NoPicks` | `member` | No spell picks left to choose. |
| `NoSuchSpell` | `spell` | The spell is not on the list the command names (the class list, the service's spells). |
| `NotOnList` | `member` | The spell is not on the member's class list. |
| `CantripNotLearned` | | Cantrips come with the class; none is picked or bought. |
| `SpellTooHigh` | `level`, `max` | Above the highest level the member may learn. |
| `AlreadyKnown` | `member` | The spell is already on the member's list. |
| `NoLadder` | | `Climb`: no ladder joins the party's tile to a level that way, or nothing there to stand on. |
| `NoSuchObject` | `object` | `Act`: no object of that id is in reach (none in the map, hidden, taken away, or not in the party's cell or the one it faces). `Cast` at an `Object`: none of that id on the party's level that it sees or knows of (none in the map, hidden, taken away, or out of sight on a tile not on the automap). |
| `VerbRefused` | `reason` (`Refusal`: `NotOffered`, `Spent`, `{"Lacks": {item}}`, `{"Flag": {flag}}`, `{"School": {school}}`, `{"Rule": {rule}}`, `NoneCanAct`, `Closed`, `Full`) | `Act`, `TakeOut`, `PutIn`: the object does not allow that now; nothing changed. |
| `CannotBeDamaged` | | `Cast` or `Attack` at an object or a door: its kind (or the map's `door_make`) has no `durability`, or the spell strikes creatures only (`Spell.objects` false). |
| `Broken` | | The object is broken: `Cast` and `Attack` at it, `Act` on it and taking from or putting into it are refused until it is repaired. A broken door: `Cast` and `Attack` at it, `Door`, and mage hand. |
| `NothingToClear` | | `Clear`: no fallen doorway is on the faced edge. |
| `NothingToRepair` | | `Repair`, or a cast that mends: the thing has taken no damage and is not broken. |
| `Buried` | | `Repair`, or a cast that mends, at a doorway that fell in: its rubble is cleared first (`Clear`). |
| `TooLarge` | | A cast that mends: the thing is bigger than the spell's `up_to`. A door's size is its map's `door_make.size`; an object with no size written counts as Medium. |
| `NeedsTool` | `material` | `Repair`: no pack and not the stores hold a tool for things of that material. |
| `NeedsSupplies` | `material`, `have`, `need` | `Repair` of a broken thing: the party carries `have` supplies for that material and the repair takes `need`. |
| `NoSuchBeing` | `being` | `Approach`: no group of that id stands in reach (none in the map, beaten for good, or not in the party's cell or the one it faces). |
| `ChooseVerb` | `choices` (`Choice`: `Door`, `{"Being": {being}}` or `{"Object": {object, verb, option}}`, each the `Door`, `Approach` or `Act` command that does it; the door first, then the standing groups, then objects in the party's cell before the faced one) | `Interact`: more than one thing to do; nothing changed. |
| `NoDoor` | | `Door`: no door on the faced edge. `Cast` at a `Door`: no door on that edge that the party sees or knows of. |
| `NotOnGround` | `item` | `PickUp`: no pile within reach (the party's cell, the cell it faces across an open edge) holds any of it. |
| `NotInObject` | `item` | `TakeOut`: the container holds none of it. |
| `PileFull` | | `Drop`: the cell's pile holds 32 kinds, none of them this one. |
| `NotFromThere` | | `Stash`, `Destroy`: `from` names a kit or the stores; they take from the ground within reach or an open container only. |
| `Hook` | `object` (the thing whose hook it is; null for a bare cell's), `hook` (its id in its owner), `key` (the text key of its reason), `member` (the member whose worn item, condition or feature refused; left out otherwise) | `Step`, `Act`, `Interact`, `Door`, `Cast` of a hand at a door or a thing, and for a member's hook an item's `Equip`, `Unequip`, `Give`, `Stow`, `Drop`, `PutIn`, a road `Cast` and a fight's `Cast`: a hook a pack declares before the thing is done refused it. Nothing changed, no time passed, nothing was rolled. |
| `NoActionLeft` | | The turn's action is spent. |
| `NoBonusActionLeft` | | The turn's bonus action is spent. |
| `ReactionOnly` | | That costs a reaction; only a declared reaction pays for it. |
| `NotABonusAction` | `spell` | The spell cannot be paid with the bonus action. |
| `NeedsPreparation` | `spell` | The spell takes the bonus action only once readied; readying is not built. |
| `NoSuchFeature` | `feature` | The member has no feature with effect by that name key. |
| `NoUsesLeft` | `feature` | The feature's uses are spent until a rest. |
| `WrongChoice` | `feature` | The feature does not do what was asked. |
| `Tactics` | `TacticsFault` | The tactics' shape is refused (`Name`, `TooDeep`, `TooMany`, `Percent`, `NoSuchSet`, `NoDefault`). |
| `Pick` | `PickFault` | A member's choice is refused: `NoneOwed`, `NotProficient`, `AlreadyExpert`. |
| `CannotReact` | | No such reaction, or it cannot answer that trigger. |
| `NoSuchEntry` | `entry` | The default runbook has no entry there. |
| `Rule` | `RuleError` | A rule formula failed while resolving: bad pack data, reported instead of a panic. |

`OpError` (12 kinds). The world is unchanged unless the message says otherwise.

| Kind | Fields | Meaning |
|---|---|---|
| `Rejected` | `rejection` | The rules refused the command. |
| `UnknownMap` | `map` (the id given) | No such map is loaded. |
| `UnknownSlot` | `slot` | No rule slot has that name. |
| `UnknownId` | `id` (the id given) | No loaded pack defines that id, or its kind is one this engine does not read (`data.get`). |
| `TooLong` | `limit` (bytes) | A string argument is over `MAX_STRING_BYTES`. |
| `TooMany` | `limit` | A script is over `MAX_SCRIPT` commands, or a `data.text` over `MAX_KEYS` keys. |
| `HostOnly` | | Sent to `dispatch`; the op needs a host. |
| `NoEncounter` | | No encounter or fight is in progress. |
| `NoService` | | The party is not inside a service. |
| `BadRequest` | `message` | Malformed request: not JSON, not an op, a line too long, another client connected, no game running; also a `rules.set` that does not compile. |
| `Failed` | `message` | The host or the data layer failed; the message (English) says how. |
| `Invalid` | `errors` (`[string]`) | The editor refused (M5.3): the loader's words for a map or file that would not load, nothing written; or the one rule the edit broke. |

## 11. Limits

| Limit | Value | Where |
|---|---|---|
| `MAX_SCRIPT` | 10,000 commands per `sim.script` | `omnis-sim/src/ops.rs` |
| `MAX_LINE` | 1 MiB per request line on the dev socket; a longer line drops the client | `omnis-vector/src/shell/socket.rs` |
| `omnis_data::limits::MAX_STRING_BYTES` | 4 KiB per string argument (`TooLong`) | `omnis-data/src/limits.rs` |
| `MAX_FILE_BYTES` | 4 MiB per file read (a world folder's files included); symlinks refused. Also the most an `editor.check` or `editor.write` text may be (`ops::bounded_file`); on the dev socket `MAX_LINE` is the tighter cap | `omnis-data/src/limits.rs`, `ron_io::read_text` |
| `MAX_SAVE_BYTES` | 8 MiB per character save, read (`ron_io::read_save_under`) or written (`save_files` refuses a larger one). A full log and a full journal measure about 4 MB | `omnis-data/src/limits.rs` |
| `LOG_CAPACITY` | 16384 events in the party's log (`events.tail`, `history`) | `omnis-sim/src/lib.rs` |
| `LIST_DEFAULT`, `LIST_MAX` | 100 and 500 definitions per `data.list` page; a `limit` outside 1 to 500 is brought inside | `omnis-sim/src/data_ops.rs` |
| `MAX_KEYS` | 256 keys per `data.text` (`TooMany`) | `omnis-sim/src/data_ops.rs` |
| Paths | Relative; only ASCII letters, digits, `.`, `_`, `-`, `/`; no `.` or `..` components; the extension checked (`.ron` for saves, `.png` for screenshots) | `ops::client_path` |

Every argument from a client is untrusted (ARCHITECTURE.md §6.2) and bounded before it is
looked at.

## 12. Versions

| Version | Value | Covers | Moves when |
|---|---|---|---|
| `ops::PROTOCOL` | 2 | Both API tiers | A rename, a removal, or a change of meaning or units (§13). |
| `SAVE_SCHEMA` | 9 | Save files: the character save (`save::CharacterSave`, compact RON) and the world folder (`save::Manifest` with its `NameTable`, `WorldBase`, `RegionBase`, pretty RON) | The save's shape changes. Schemas 1 to 7 were whole worlds (`World::to_ron`); they migrate to 7 and are converted on load. Schema 8 named fixed encounters by row; it is converted on load (M8.5 7h2). `World::to_ron` remains the fingerprint's text and a snapshot `World::from_ron` reads. |
| `omnis_data::SCHEMA` | 1 | Pack data files | The pack file format changes; the loader refuses other schemas. |
| Pack fingerprints | `PackFingerprint { id, version, hash }` per pack, in `Status.packs` | The content a world runs on | Any edit to a pack's data or text files, or to its manifest's fields (FNV-1a 64 over them); a pack records it in `pack.ron` as `hash`, and the loader refuses one whose content no longer has it (M8.5 7h1). A save made on other packs loads by name (M8.5 7h3); one with no name table (before 7h2) is refused (`save.read` `Failed`) unless `force`. |

The three versions move independently.

## 13. Stability rules

From ARCHITECTURE.md §4.9:

- **Additions do not bump `PROTOCOL`**: a new op, a new optional field (`serde(default)`), a new
  `Event`, `Command`, `Rejection` or `Reply` variant.
- **Clients must ignore** fields they do not know and variants they do not handle (an unknown
  event is skipped, an unknown rejection shown generically).
- **A rename, a removal, or a change of meaning or units bumps `PROTOCOL`**, and the changelog
  below names the change and the migration.
- Saves and pack data are versioned separately (§12).

## 14. Known gaps

As of protocol 2:

- **Deeds are Tier 1 only, and partial.** No op returns a command's deeds, and their ids are the
  engine's own, not the string ids the wire uses. Not every change of value is a deed yet
  (`docs/deeds.md`, "What is built"), so do not audit by them until that list is complete.
- **Definitions are the author's tier.** The `data.*` ops (§7.12) answer from everything loaded,
  whatever the party has met; no op answers "what does this party know of it". Views still carry
  text keys, not text: a client resolves them with `data.text`. Text placeholders (`{ago}`) are
  left as written, and no op takes the arguments to fill them. A text key reports no supplying
  pack, and a `rules.set` hot swap is not marked in a rule's `origin`. `refers_to` reads every loaded
  definition once per call.
- **Tier 1 reads without an op**: `flags`, `flag_scope`, `journal_len`, `archive_len`, `history`, `told`, `split_report`, `split`, `join`, `step_lands`, `step_refused`, `solid_near`, `site_ahead`, `door_open`, `door_broken`, `door_collapsed`, `door_damage`, `door_scars`, `damage_degree`, `objects_on_level`. `here` is reachable only
  inside `game.status`, which also serializes the world for its fingerprint.
- **No push.** Clients poll (`events.tail`); events from a command go to whoever sent it. After
  `save.read` the log holds the saved events a full log tells (`told`), not `Visible`,
  `EncounterCheck` or `TimeAdvanced`.
- **No sliced long ops.** Every op answers within one frame; ops that take long (an ecosystem
  tick, M10) and their progress reports are not built.
- **`world.query` is debug-only** and outside the contract.
- **Event rows after a pack change.** `Rumor.rumor` and `RestEvent.entry` name rows in file order,
  so a save loaded on changed packs may retell another rumor or rest event in its log (M8.5 7h;
  every other id a save holds is found again by name).
- **Later systems.** Region events (M10, `omnis-eco`) and quest events (M11, `omnis-story`) do
  not exist yet, nor the ops `pack.validate`, `eco.region`, `eco.tick`, `story.state`,
  `story.check`. The `editor.*` ops exist since M5.3; their hosts are `Headless` and, since
  M5.4, the game's socket while its editor is open (they act on the editor the player sees, and
  answer `Failed` "the editor is not open" otherwise).
- **Triggers.** `SpellCast` and `EnemyCasts` are raised, but no action can answer them (only
  reaction spells answer, and only `Attacked`, `MemberAttacked`, `MemberWounded`,
  `MemberDying`). `EnemyFlees` and `OwnTurn` have no source; `TacticsView.auto` is stored, not
  built.
- **Stubs.** `RestEvent` changes nothing yet. `MessageKey` has one key, `NothingHere`.
- **Transport.** The dev socket has no authentication beyond loopback, one client, and exists
  only in `devtools` builds. `Failed` and `BadRequest` messages are English text, not keys.
- **No reply schemas.** Inputs have hand-written JSON Schemas in `omnis-mcp/src/schema.rs`,
  proven against the `Command` type; replies have none beyond this document.

## Changelog

### Additions within protocol 2

Additive (§13), so `PROTOCOL` stays 2:

- 2026-12-08 (detect traps, step 8 D1; `tasks/plans/detect-traps-and-expertise.md`):
  `Command::DetectTraps` (word `detect-traps`), a look for hidden traps in the party's cell and
  the one it faces by Perception, beside `Search`, which still finds them by Investigation.
  `Event::TrapsSought { member, roll }`; `Noticed.how` gains `Detect`. A rules value
  `detect_traps_minutes` (base pack: 10). 20 commands, 95 events, 84 rejections; `SAVE_SCHEMA`
  stays 9.
- 2026-12-08 (the owner's try of Detect traps): `Event::TrapsSought` gains `known`, the traps in
  reach already known to the party (in plain sight, or found earlier), so a look never says
  nothing of a trap the party can see. An addition: read as empty when absent.
- 2026-12-08 (weighing a try): `CheckView` gains `best` (`Best { member, adds }`), the member who
  would roll the check and their bonus, on every interaction's checks. An addition.
- 2026-12-10 (expertise, step 8 D3): a member gains `expertise`, a set of `Proficiency`
  (`Skill(..)` or `Tool(item id)`), left out when empty, so `SAVE_SCHEMA` stays 9 and an old
  save reads as before. Proficiency counts twice where the member is expert and proficient:
  in `MemberView.skills`' bonuses, a passive score, a check's `Roll.proficiency` and
  `CheckView.best`, all from `omnis_rules::check_bonus`. Nothing sets it yet. An addition.
- 2026-12-10 (tool proficiency, step 8 D4): `CheckKind` gains `Tool { ability, tool }`, an
  ability check made with a tool the party carries, in `Event::Check` and `CheckView.kind`
  (`CheckKind` is no longer `Copy` in the Rust tier). Data: a class and a background gain
  `tools` (item ids, left out when empty); `Requirement` gains `Tool { tool, ability, dc }`; a
  trap's `disarm` gains `ability`, and exactly one of it and `skill` is given. The base pack's
  rogue is proficient with thieves' tools and its four traps are disarmed by Dexterity using
  them (base 0.1.16). Additions; a pack's `skill: SleightOfHand` reads as before.
- 2026-12-10 (expertise picks, step 8 D5): `PartyCommand::Pick { member, pick }` with
  `Pick::Expertise(Proficiency)`, and `Rejection::Pick(PickFault)` (85 rejections; 20 commands
  and 95 events as before: a pick tells `PartyChanged`). `MemberView` gains `tools`,
  `expertise`, `expertise_owed` and `expertise_open`; `ClassOption` gains `tools` and
  `expertise_picks`. Data: a class feature gains `grants` (`Expertise(picks: n)`); what a member
  owes is the grants up to their level less the picks made, derived, so an old save's rogue
  owes two with no migration. Base 0.1.17: the rogue's Expertise at levels 1 and 6. Additions.

- 2026-12-08 (traps as objects, step 8; `docs/hooks.md`, "Traps"): `Verb` gains `Disarm`, the
  14th verb, offered by a found trap that is not in its safe state; `Act`, `VerbView` and
  `ObjectUsed` carry it as any verb. `ObjectView` gains `inside` (the id of the thing it is
  nested in; left out when it stands alone). A nested thing is listed by `objects.get` once it
  and its parent are found, is never among the viewport's drawn objects, and is acted on by its
  own id. `Cast` takes a trap that lists the spell as its target on the road and makes it safe;
  `targets` lists such traps for the spell. `Interact` never tries a `Disarm`: a trap alone in
  reach is refused with `ChooseVerb` listing it. An object kind's data gains `trap`, a placement's
  `inside` and `tune`. `editor.place`'s schema for a map's hook no longer offers `Harm`: the
  loader refuses it outside a trap kind's hook and a bearer's. No event, rejection or command is
  added (94 events, 84 rejections, 19 commands); `SAVE_SCHEMA` stays 9.

- 2026-12-04 (universal hooks, step 7): what a member bears has hooks (a worn item, a condition,
  a race's, background's or class's feature; `docs/hooks.md`). `Rejection::Hook`, `HookFired`,
  `HookMessage` and `HookRefused` gain `member`, left out when no member bears the hook (94
  events, 84 rejections, unchanged). `Bearer` gains `Member { member }`. A hook's effects gain
  `Heal { dice, whom }` and `Condition { id, set, whom }`, for a map's hooks too, and
  `editor.place`'s schema offers them. A member's spent `once` hooks are saved in the member's
  `hooked`, left out when empty (`SAVE_SCHEMA` stays 9). `casts` rows carry a hook's refusal as
  their `refusal`.

- 2026-12-01 (owner, on step 6): finds are forgotten. Event `Forgotten { object, map }` (94
  events) and the deed `Forgot { thing }`; the rules value `forget_tiles` (a code default of 10,
  not written in base). No save change: the party's found set only shrinks. A save made before
  this loses its untouched finds on other maps at the first command.
- 2026-12-01 (universal hooks, step 6): `Event::Noticed` gains `by`, the member who noticed (the
  sharpest eye, the first among equals; the searcher; left out for a spell's find), as the deed
  `Noticed` already said. Additive: 93 events, protocol 2, an older save's log reads.
- 2026-11-30 (universal hooks, step 5.6): `editor.place` takes a cell's hook (`Place::Hook`,
  removed by `Target::Hook { id }`), and an object's `hooks`; the tool's schema describes a hook
  whole (what it answers, its requirements and effects). Additive; protocol 2. A resize now moves
  a map's cell hooks and the cells its hooks name, and a removed level takes its hooks.
- 2026-11-30 (after the owner's try of step 5.5): Tier 1 gains `solid_near` and re-exports
  `Footprint`: the blocking boxes about a cell, so a client can keep the party's picture out of a
  thing inside its cell. Additive; protocol 2 unchanged.
- 2026-11-30 (universal hooks, step 5.4): a hook may hurt the party (`Harm` among a hook's effects: a
  trap). The damage is rolled once on the `object` stream; each member hit (`Everyone`: all who are
  not dead; `Front`: the first who can act) makes the trap's saving throw when it has one (`Check`
  with `Save`), and takes the damage through their own defenses, halved or spared by a passed save
  as the trap says (`Damage`, target a member). It lands as a fight's does (`Down`, `Death` when what
  is left over reaches the maximum, `Wounded` for one already down, a caster's concentration tried).
  One taken to no hit points rolls the death saves at once (`DeathSave`) until stable, dead or up;
  under permadeath the dead leave then. In a fight the fight's rounds roll them. Event `PartyFell`
  (93 events) when nobody can act afterwards. `Act` gains `Hurt { member, amount, hp }`, raised for
  a trap's damage only so far. A rule that fails in a hook's harm rejects the command (`Rule`).
  Additive; `SAVE_SCHEMA` stays 9.
- 2026-11-29 (universal hooks, step 5.3): a pack's hook may answer a thing done. Events `HookFired`,
  `HookMessage`, `HookRefused` (92 events), additive: told after the command's own events, with what
  the hook did after each `HookFired`. `Act` gains `Hooked { bearer, hook }` (the new `Bearer`, a
  `Thing` or a `Cell`); the deeds a hook makes are in the command's `Told` after it. A save keeps a
  spent `once` hook in `ObjectState.hooked` (a thing's and its kind's) or `MapState.hooked` (a cell's),
  both left out when empty (`SAVE_SCHEMA` stays 9); `journal::Change` gains `CellHook { map, hook,
  spent }`. `raise::hearers` lists the data's hooks after the saved subscribers of each topic.
  `SignalsDropped` now counts the deeds hooks made that were done and not heard: deeper than
  `MAX_DEPTH` (4), or past `MAX_SIGNALS` (64) of them in one command. The loader refuses a rolled
  requirement (`Skill`, `Ability`) on every hook, and a placement's hook with the id of one of its
  kind's.
- 2026-11-29 (universal hooks, step 5.2): a pack's hook may answer before a thing is done.
  `Rejection::Hook { object, hook, key }` (84 rejections) refuses a `Step`, an `Act`, an `Interact`,
  a `Door` or a hand cast at a door or a thing; a step whose landing a hook rewrites tells a second
  `Moved`, as through a portal. `step_lands` is `None` for a step a hook refuses and gives the
  rewritten landing; Tier 1 gains `step_refused`. `bus::Subscriber` gains `Hook(HookRef)`, never
  saved; the new `omnis_sim::hooks` (`HookRef`, `HookOwner`, `listening`, `step_refused`).

- 2026-11-28 (actions on the bus, deeds on the bus): `bus::Topic` gains `Map`, `Cell`, `Edge`, `Kind`,
  `Thing`, `Member` and is no longer `Copy` or `Hash` (a thing is named by its placement's id);
  `bus::Signal` gains `Deed { deed, map }`; `bus::topic_of(act, map)`; the new `omnis_sim::raise`
  (`within`, `chain`, `hearers`); `omnis_bus::Bus::is_empty`. `Act` gains `Noticed { thing, by }`.
  A command's events are unchanged.
- 2026-11-28 (actions on the bus, step B2 begun): Tier 1 gains `omnis_sim::enact(world, data, command)
  -> Result<Told, Rejection>`: `Told { events, deeds }`, the events as `apply` returns them and the
  command's deeds, `Deed { actor, act }` (`Actor`: `Party`, `Member(id)`, `Dev`; `Act`: `Enter`, `Door`,
  `Flag`, `Gold`, `Use`, `ObjectState`, `ObjectRemoved`, `ObjectDamaged`, `ObjectBroken`, `ObjectRepaired`,
  `DoorDamaged`, `DoorBroken`, `DoorCleared`, `DoorRepaired`, `ItemMoved`, `ItemGained`, `ItemLost`,
  `Equipped`, `Unequipped`, `ItemUsed`, `Encounter`, `GroupCleared`, `FightBegun`, `FightEnded`, `Cast`,
  `Rest`, `Trade`, `Food`, `Bank`, `Joined`, `Left`, `Down`, `Up`, `Death`, `Healed`, `Condition`,
  `Experience`, `Level`, `SpellLearned`, `Noticed` so far (`Actor` gains `Foe(stack)`), by the engine's own ids: a door is an
  `Edge`, an object a `Thing`, where items are a `Holder`). `items::consume` takes a `Told`. `apply` is unchanged. Tier 2 does not carry deeds
  yet. The public functions that took a list of events to fill (`combat::start`, `party::heal`) take a
  `Told` (`Told::default()`; it reads as the list).
- 2026-11-28 (actions on the bus, step B1, doors): a repair or a mend that hangs shut a door which was
  open when it broke now tells it, `Door { open: false }` straight after `DoorRepaired` (it used to shut
  silently). A door's open or shut has one writer in the engine. No new event, no new field.
- 2026-11-28 (actions on the bus, step B1, flags; `tasks/plans/actions-on-the-bus.md`): event
  `FlagChanged { flag, from, to }` (89 events), additive. A flag now has one writer: setting a flag to
  the value it has, or an unset flag to 0, changes nothing (it used to store the 0) and raises nothing.
  The same day, with no change to the protocol: a rejected command leaves the world untouched in every
  case (`apply` puts the world back; a `Rule` rejection could come after the command had begun).
- 2026-11-27 (latest, cracks on the side that was struck; the owner: "the damage should always show up
  from the physical interaction direction"; `tasks/plans/cracks-where-struck.md`): a thing remembers where
  it is cracked. `damage_degree(damage, whole)` (0 whole, 1 any loss, 2 at or below half its hit points
  left, 3 at or below a quarter) is the engine's; each degree a blow brings is kept with the side the blow
  came through (the way from the thing to the striker: the longer distance, a diagonal by the striker's
  facing; a door, the striker's side of its edge). `SeenObject` and `ObjectView` gain `scars`, Tier 1 gains
  `query::door_scars` (by the door's edge) and `damage_degree`. A repair clears them; a broken thing keeps
  none. The save gains `scars` on an object's state and on a door's wear, both left out when empty, so
  `SAVE_SCHEMA` stays 9 and older saves read as written (a thing damaged before this has none until its
  next degree, which fills them on the side then struck). No command, event, rejection or pack changed.
- 2026-11-26 (a mark for damaged things; combat in feet step 12, `tasks/plans/damaged-marks.md`):
  `SeenObject` gains `durability` and `damage` (as `ObjectView` has them), `TargetView` gains `hit_points`
  (`[left, whole]`), Tier 1 gains `query::door_damage` (a door's lost hit points by its edge). No command,
  event, rejection, pack or save changed.
- 2026-11-26 (the smith corrected; the owner: "the repair anything at any distance was not my
  intent"): `ServiceCommand::Repair { job }` and event `RepairBought` are **retired**: they stay in the
  types (88 events) and read from saves made with them, the command is refused as `NotOffered`, no view
  offers it and nothing tells the event. They were removed outright for an hour and saves made the day
  before would not load; the rule since: a command or event that reached a save is retired, never
  removed. **Removed, not additively**: `OfferView.broken`, the object's kind as a repair's `subject`,
  and the slot `smith.repair_cost`. Kept from that step: `ObjectRepaired.map`, and `by` of
  `ObjectRepaired` and `DoorRepaired` as a `CharacterId` or null (nothing sends null yet). `base` gains
  `base:item:repair_kit` (a `Supply` for every material, in the smith's stock; a repair by tools uses the
  supplies made for the material first) and is resealed (0.1.13).
- 2026-11-25 (the smith's repair service, removed the next day; combat in feet step 11, `tasks/plans/repair-service.md`;
  the owner: damaged things too at half, a buried doorway listed and refused, ten times the supplies):
  `ServiceCommand::Repair { job }` and the type `Job`. Event `RepairBought` (88). `OfferView` gains `broken`,
  and its `subject` is the object's kind for a repair. `base` gains the slot `smith.repair_cost` and is
  resealed (0.1.12). **Two event shapes changed, not additively** (both a day old): `ObjectRepaired` gains
  `map`, and `by` of `ObjectRepaired` and `DoorRepaired` is now a `CharacterId` or null (a smith). A reader
  that took `by` as always a member must take null.
- 2026-11-25 (repair; combat in feet step 10, `tasks/plans/repair.md`; the owner: a cleared doorway
  can be rebuilt, a failed check loses time and supplies, tool and supplies anywhere in the party, a thing
  only damaged needs no supplies): `Command::Repair { member, target }` (19 commands). Events
  `ObjectRepaired` and `DoorRepaired` (87). Rejections `NothingToRepair`, `Buried`, `TooLarge`, `NeedsTool`,
  `NeedsSupplies` (83). `Chosen` gains `"Repair"`. A spell whose effect is `Utility::Mend` is castable on the
  road at a damaged or broken object or door in touch no bigger than its `up_to` (it was `NotCastable`), and
  `targets.get` lists those things for it. `base` gains the cantrip `base:spell:mending` (cleric and
  wizard, `up_to: Small`; 21 spells) and the rules value `repair_dc` (10). **Behaviour**: a doorway whose
  rubble was cleared is no longer open for good: it is a broken door, and a repair hangs a door there.
- 2026-11-24 (a dash is said; the owner: "add the dash wording to the log"): `Event::StackMoved`
  gains `dash`, true when the move was the stack's Dash (its action spent on its speed again, made instead
  of attacking) and false for its plain move and for a throw. No behaviour changed and no count moved; a
  client that matches the event's fields by name must take the new one.
- 2026-11-24 (doorways that fall in; the owner: "destruction of the door could compromise the
  frame and cause a collapse"): a map's `door_make.collapse_percent` (0..=100, 25 and unwritten by default,
  so every map's doors now risk it; 0 for none). A door that breaks rolls a d100 on the blow's stream
  (`Event::DoorFrame`; no roll and no event at 0); at the percent or under `DoorWear.collapsed` is set and
  the doorway is rubble: `door_open` is false, a step is `Blocked` with `BlockReason::Rubble`, sight and
  reach stop, and it stays `Broken` to `Door`, mage hand and blows. `Command::Clear` (18 commands; script
  word `clear`) on the faced edge takes the rules value `rubble_clear_minutes` (base 60) and leaves the
  doorway open for good (`Event::DoorCleared`; `Rejection::NothingToClear`). 85 events, 78 rejections.
  `EdgeView::Door` gains `collapsed`; `map.text` shows `x`; Tier 1 gains `query::door_collapsed`.
  `SAVE_SCHEMA` stays 9 (`collapsed` is unwritten when false). Base is 0.1.10 (hash 4946681130225111986),
  the replays rebaselined for the hash alone.
- 2026-11-24 (Push corrected; the owner: "it should always cause damage and always move those who
  fail a saving throw. So a damage floor of 1d4 and corpses get flung"): `Spell::dice_at` counts whole
  steps of `dice_every_levels` and never fewer than one (Push: 1d4 to level 3, 2d4 at 4 and 5), where it
  rounded up. `Event::Thrown { target, feet }` (83 events) is told before the `Damage` that kills one who
  failed the save of a spell that pushes, thunderwave's too; no state changes with it. Base is 0.1.9 (hash 45611842806912938), the replays rebaselined for the hash alone.
- 2026-11-24 (Push hurts; the owner: "the push spell should cause 1d4 damage per every 2 levels"):
  `Spell.dice_every_levels` (0 and unwritten for none; for a levelled spell that rolls dice): the effect's
  dice are rolled once for every that many caster levels, rounded up (`Spell::dice_at`), for a member's
  cast in a fight, at a thing from the road, and a monster's by its `caster_level`. Push is 1d4 bludgeoning
  with `dice_every_levels: 2`, nothing on a save. A `Save` with no dice still only pushes; no base spell is
  one now. Base is 0.1.7 (hash 520674701000266426), the replays rebaselined for the hash alone.
- 2026-11-24 (Push; the owner: "a 1st level wizard spell, 'Push', that is ranged and targets one
  individual pushing them back 50ft"): `push_feet` runs to 60. A `Save` whose dice have a count of 0 is a
  spell that only pushes (it must have `push_feet`): no damage is rolled and no `Damage` event is told, for
  the party's cast and a monster's. `base:spell:push` (level 1, wizard, Strength save, 60 ft, one
  individual, 50 ft back) is on the wizard's list and sold by the guild, so a new wizard knows nine spells.
  The rules value `monster_front_stacks`, unread since combat in feet, leaves base. Base is 0.1.6 (hash
  6288048151976795439); the replays are rebaselined for the hash alone. A save from before name tables is
  numbered without the new spell. No enum or state shape changed.
- 2026-11-16 (a spell that pushes; the owner: "thunderwave does not seem to push back foes", and the
  choices "Split the stack" and "Line driven back"): `SpellEffect::Save` gains `push_feet` (a multiple of 5,
  0 to 30; 0 and unwritten for none). In a fight, the individuals of the stack caught who fail the save and
  live are thrown that far back: the whole stack when that is all of it (`StackMoved` with `to` above `from`),
  else they leave it as a new last stack (`StackSplit`). A fight holds 12 stacks at most; a full one moves
  the stack whole when half of those caught failed. A monster's push sends every stack further off when at
  least half of the front row it caught failed (`PartyDrivenBack`). A push draws no reaction. The stacks
  within melee reach fill the front's squares nearest first (it was by index, the same until a split).
  82 events. No state shape changed and `SAVE_SCHEMA` stays 9. Base is 0.1.5 (hash 16768748016642705028):
  thunderwave pushes 10 ft; the golden replays are rebaselined for the hash alone.
- 2026-11-16 (sight to an object; the owner's report "I can destroy crates on the other side of
  walls"): no wire shape changed. `targets.get` and the commands that aim at an `Object` (`Cast`, `Attack`)
  judge sight to the object's own footprint, not to its tile: a tile counts as seen when one of its corners
  shows, and an object in it was `Clear` with it. Such an object is now `Obscured` and refused `OutOfSight`.
  Objects that block sight hide other objects behind them the same way. Doors and groups are judged as before.
  The fixture pack `objects` is 0.1.10 (hash 9169258786753955413): its gate blocks sight while shut (the
  owner: "behind the door, that shouldn't be possible"), so nothing is seen or struck through the hedge's gap
  until the gate is open.
- 2026-11-13 (a terrain's face; the owner's choice "Terrain picks its face"): a pack format addition,
  no wire shape changed. `Terrain` gains `face` (`Face`: `Plain`, the default, or `Hatched`): how its block is
  drawn in the 3D view, hatched as a cliff's face is, which tells trees or rock from a wall where the two
  share a colour role. Left out of a file when plain, so no pack's seal moves. Presentation data: no rule,
  command, event or rejection reads it. The fixture pack `heights` (0.1.2) gains a hatched boulder at (8, 4)
  of its hills; `base` and `test` are untouched, so no golden moved.
- 2026-11-13 (biospheres; presentation-PRD X23, the owner's answers of that day): a pack format
  addition, no wire shape changed. Pack files `data/biospheres/<name>.ron` (`BiosphereDef { schema, id, name,
  palette }`, `palette` a map from `ColourRole` to `Ink { rgb, glow }`, `glow` per mille, 1000 when left out,
  1 to 4000): the colour of each role of the world's lines in a place. `ColourRole` is `Structure`, `Ground`,
  `Passage`, `Thing`, `Party`, `Hostile`, `Magic`, `Danger`, `Interface`; a role a palette leaves out takes the
  client's default. `RegionDef` and `MapDef` gain an optional `biosphere` (an id; unknown is a load error) and
  `Terrain` an optional `role`; all three are left out of a file when unset, so no pack's seal moves.
  `Data::biosphere_of(MapId)` (Tier 1) answers the map's own, else its region's, else none, and
  `Data::biosphere_for(&MapDef)` the same for a map being written. `biosphere` is
  the sixteenth kind of the `data.*` ops. Presentation data: no rule, command, event or rejection reads it.
  The fixture packs `objects` (0.1.5) and `levels` (0.1.2) are resealed with biospheres; `base` and `test`
  are untouched, so no golden moved.
- 2026-11-13 (found items; the owner's choice "Drop it, open the loot window"): a change in what one
  data effect does, with no wire shape added, removed or renamed. The object effect `GiveItem` lays the item
  on the ground as a pile (the object's cell where the party reaches it, else the party's) and emits
  `ItemMoved` from `{"Object": id}` to `"Ground"`; it no longer adds to the stores, and `ItemFound` is no
  longer produced by anything. A client that opened nothing on `ItemFound` loses nothing; one that wants to
  offer the find reads the `ItemMoved`. No saved shape changes and no golden moves.

- 2026-11-12 (store and destroy; the loot and ceiling plan, step 4): `ItemCommand::Stash { from,
  item, count }` and `ItemCommand::Destroy { from, item, count }` (`from` an `ItemPlace`: the ground within
  reach or an open container in reach), `Event::ItemDestroyed { item, count, from }` (74 events) and
  `Rejection::NotFromThere` (72 rejections). `ItemMoved` may now go from `"Ground"` or an `Object` to
  `"Stores"`. No saved shape changes and no golden moves.
- 2026-11-12 (the quiet after an encounter; owner's direction): the rules value
  `encounter_quiet_steps` (base: 8). When an encounter begins, placed, random or an ambush, the world's `quiet`
  is set to it; each step after that is not onto a placed group takes one off and rolls no random table, with no
  `EncounterCheck` and no draw on the `encounter` stream. A pack without the value, or with 0, rolls on every
  step as before. `World` and `Checkpoint` gain `quiet` (`u16`, left out at zero, so `SAVE_SCHEMA` stays 9 and
  an older save reads as zero). No event, command or op changes shape. `base` is resealed at 0.1.2, so the
  goldens moved: walk `244eb411d2c9856c`, fight `961b2593313f176b`.
- 2026-11-15 (additions; combat in feet, step 9: doors take damage and break; PRD §8.3). `Command::Cast`
  of a harmful spell with `objects: true` and `Command::Attack` take `{"Door": {x, y, facing}}`, a door of
  the party's level on a map whose `door_make` has a durability (the default: wood, Medium, armor class 15,
  18 hit points; a map with `door_make: (durability: None)` has doors that cannot be damaged). The rules are
  an object's: range and sight, the roll against armor class, poison and psychic and the threshold, one blow
  a command. `Event::DoorDamaged` and `Event::DoorBroken` (80 events; no new rejection). A broken door
  counts as open everywhere and is refused by `Door`, mage hand and further blows (`Broken`).
  `EdgeView::Door` gains `damage` and `broken` (left out at 0 and false); `ViewportModel` gains `door`
  (`[armor class, hit points]`, left out when the map's doors cannot be damaged). `targets.get` lists whole
  doors with the durable objects. The save keeps a door's wear in `MapState.worn_doors` (schema 9, left out
  when empty) and the journal as `Change::DoorWear`. No pack changed; no golden moved.
- 2026-11-15 (additions; combat in feet, step 8: objects take damage; PRD §8.3). `Command::Cast` of a
  harmful spell whose data says `objects: true` (base: fire bolt, acid arrow, shatter) and `Command::Attack`
  take `{"Object": {object}}`, an object of the party's level whose kind has a `durability`: one blow a
  command, a minute, no fight. A spell needs its range and, where its targeting says so, sight; a weapon
  reaches an object in the party's reach with its melee reach, else by range in feet and in sight. A spell
  attack and a weapon roll against the object's armor class; an auto-hit and a save spell land in full (a
  thing makes no save). Poison and psychic damage and damage under the kind's `threshold` do nothing.
  `Event::ObjectDamaged` and `Event::ObjectBroken` (78 events), `Rejection::CannotBeDamaged` and
  `Rejection::Broken` (77 rejections). `ObjectView` gains `durability`, `damage`, `broken`; `SeenObject`
  gains `broken` (left out when false). `targets.get` lists such objects, whole ones only, after the groups
  in sight for `Attack` and for a spell that may strike objects. A broken object blocks no step or sight
  unless its `broken_state` says so. The save keeps `damage` and `broken` on the object's state (schema 9,
  both left out at their defaults). Doors come with step 9; nothing may be struck in a fight. The fixture
  pack `objects` is 0.1.8 (hash 9841898359379817104): its crate and chest are durable.
- 2026-11-15 (fixtures only): the fixture pack `objects` is 0.1.7 (hash 7212696385307235208). Its yard was
  grown thirty cells east with `Edit::Extend` and holds the long hall behind a gate at (6, 2), the four
  shamblers at (35, 2); the separate `objects:map:hall` is gone.
- 2026-11-15 (an addition and a **behaviour** change; the editor's resize on four sides,
  `tasks/plans/editor-resize.md`). `Edit` gains `Extend { north, east, south, west }` (signed cells added on
  each side, a negative number removing them; each defaults to 0): everything on the map moves together
  by the cells added west and north, what a cut leaves outside is dropped, and the size must stay 1..=256
  a side. `Resize { width, height }` is an `Extend` on the east and south and changes in two ways: **a side
  that grows keeps its old outer wall** as an inside wall (it was silently opened), and **new ground cells
  are the first terrain that joins no level** (they were terrain 0 even when that was a stair). The undo
  step is named for what it did ("grew 3 west; cut 1 east (4 cells, 2 things lost)"). The op applies
  without asking; `Document::losses(&Edit)` (Rust tier) lists what a cut would destroy.
- 2026-11-14 (**behaviour**; the owner's "place holder for all placed foes"): every fixed encounter stands
  in view. One whose placement writes no `stand` is given the middle of its cell, facing north: it is in
  `ViewportModel.beings`, `ObjectsView.beings` and `beings_on_level`, `Approach` and Use reach it, and a
  spell or an attack from the road may be sent at it. No wire shape changed; the golden replays did not
  move. The fixture pack `objects` is 0.1.6 (hash 1128255363030300120): a second map, `objects:map:hall`
  (26 tiles of 10 ft in a row, four `objects:monster:shambler` at (20, 0)), for trying a fight at a
  distance.
- 2026-11-14 (a load check; combat in feet, step 7: the tile cap). On a map that writes `tile_feet`, a fixed
  encounter's stacks, and each row of the random table at its fullest roll, must fit the five-foot squares
  of one tile (`(tile_feet / 5)^2`), each monster taking what its type says (`per_square` to a square, a
  Large or bigger one its whole space): else the load is refused ("encounter 'rat' needs 2 five-foot
  squares; a tile of 5 ft holds 1"). A map that writes no `tile_feet` is not held to it, so no shipped pack
  is refused. No wire shape changed.
- 2026-11-14 (**behaviour**; combat in feet, step 5: areas by squares). A spell whose `reach` is
  `Area { squares }` no longer catches its whole stack: cast by a member it catches as many of the stack as
  fit those squares (`per_square` a square, or one for each `space` of a Large or bigger monster; at least
  one), the nearest first; cast by a monster it catches a member a square, the front row first. In base,
  burning hands (6 squares) catches up to 18 giant rats or 12 goblins. No wire shape changed.
- 2026-11-14 (**behaviour** and additions; combat in feet, step 4: the members fight in feet).
  `CombatCommand::Attack` picks, in this order: the melee weapon when its `reach` covers the stack's distance
  (the back row stands 5 ft further off); else the ranged weapon within its long range, at disadvantage past
  its normal range or, for a front-row member, with any stack engaged; else, for the front row, the melee
  weapon after the party's line advances, when the room for it is there (`PartyAdvanced { feet }`, 76
  events). The line moves as one: its pace a round is the speed of the slowest standing front-row member's
  race, and it stops when a stack is engaged, so a stack behind an engaged one is reached only by a ranged
  weapon, a spell or a longer reach. `CombatCommand::Advance` moves the line on the nearest stack: free
  while the round's pace lasts, then the SRD's Dash (the action, one more pace); refused `AlreadyEngaged`
  (75 rejections). `CombatView.advance` is the free feet left. A spell at a stack: `Touch` is a reach of 5
  ft from the front row with the same automatic advance (the back row is refused `OutOfReach`);
  `Tiles(n)` reaches `n` of the map's tiles in feet (`BeyondRange` past it); `Sight` any stack. A ranged
  spell attack by a front-row caster with a stack engaged has disadvantage. A casting monster offers only
  the spells that reach from where its stack stands. `TargetView.distance` for a stack is its feet from
  the party's front line (it was 0). `omnis_sim::combat::weapon_for` is `strike_for` and returns a
  `Strike { weapon, advance, hindered }`. Script word `advance`.
- 2026-11-14 (**behaviour** and an addition; combat in feet, step 6: the opening strike): the strike no longer
  surprises by itself. With the rules value `opening_strike_surprise` on (the default), every member who can
  act rolls Stealth (`Check` events of kind `Hide`, between `EncounterStarted` and `CombatStarted`) against
  the group's best passive Perception; half or more passing (the SRD's group check), the monsters are
  surprised and the strike's attack roll has advantage; otherwise `CombatStarted.surprised` is `None` and
  the strike still lands first. Written 0, the value leaves out the roll and the surprise as before.
  `Command::Attack { member, target }` (17 commands; script word `strike-<slot>-<being>`): a weapon's
  opening strike at a standing group in sight, by reach or range in feet. `targets.get` with `Attack` lists
  the groups in sight on the road (it listed nothing there). No event or rejection is new. The golden
  replays cast no strike and did not move.
- 2026-11-14 (**behaviour**; combat in feet, step 3): the monsters fight in feet. On its turn a stack with a
  melee attack closes by its `speed`, stopping at that attack's `reach` (`Event::StackMoved { stack, from, to }`,
  75 events); if it still cannot reach and cannot shoot from where it stands it dashes (its speed again, no
  attack). A stack with only ranged attacks holds. A ranged attack reaches to its long range, at disadvantage
  past its normal range or with the party upon it (the stack at 5 feet); a monster's ranged spell attack is
  hindered the same way when engaged. In melee at most as many of a stack attack as find a square: the front
  row presents one five-foot square per member standing (the back row's once the front has fallen), the stacks
  within their reach fill the squares in order, `per_square` to a square, and a reach of ten feet lets a second
  rank strike; the rest shoot if the stack can. **"In front" is now engaged**: `StackView.in_front`, a touch
  spell's reach, a member's melee and the opportunity attacks all mean the stacks at 5 feet, however many;
  `CombatView.monster_front_stacks` is gone and the rules value of that name is no longer read. An opening
  strike lands on the nearest standing stack. Members do not move yet (step 4): a stack that holds off is
  reached only by a ranged weapon or spell.
- 2026-11-14 (addition; combat in feet, step 2): `StackView.distance`, feet from the party's front line, 5
  being engaged. A fight starts at the tiles between the party and the group in the map's `tile_feet` (five
  where it states none): a group walked onto or approached a tile away, one approached on its own cell or
  come upon the party at rest at 5, an opening strike at the distance it was cast from. Each later stack
  stands `stack_spacing_feet` (a rules value, 10 unless written) behind the one before. A fight saved before
  this loads with every stack at 5 (`SAVE_SCHEMA` stays 9). Nothing acts on the distance yet: reach is still
  the front row and the front stacks.
- 2026-11-14 (data only; combat in feet, step 1 of `tasks/plans/combat-in-feet.md`): data gains, each with a
  default so a pack that writes none is unchanged: `reach` (feet, 5) and `range: Some((normal, long))` (feet,
  80 and 320 when a ranged one writes none) on a weapon and on a monster's attack; `per_square` on a monster
  (how many fit a five-foot square; by size when left out: four Tiny, one of anything else, a Large or bigger
  one taking 4, 9 or 16 squares); `tile_feet` and `door_make` on a map (unscaled; wooden, Medium, resilient);
  `Reach::Area { squares }` and `objects` on a spell; `Utility::Mend { up_to }`; `fragile` and
  `craft: Some(Tool([..]) | Supply([..]))` on an item; `durability` on an object kind's attributes (absent: it
  cannot be damaged). `data.get` shows them. Nothing reads them yet: an area still catches its whole stack and a
  mending spell is `NotCastable`; no command, event, rejection or op changes. `base` writes ranges, `per_square`
  (goblin 2, giant rat 3), the areas of burning hands (6), thunderwave (9) and shatter (12), `objects` on fire
  bolt, acid arrow and shatter, a fragile potion, and gains six items (carpenter's, smith's and mason's tools,
  timber, iron stock, cut stone; the smith sells them); it is resealed at 0.1.4 (hash 17444067960085796512), so
  the goldens moved: walk `a76da0b7797fc220`, fight `f419d0bf802466b8`. **Item numbers moved** (ids are numbered
  in sorted order): a schema 9 save is read by its name table as for any pack change; a save older than name
  tables is read on the table without the six (`NameTable::before_names`), before its migrations run.
- 2026-11-14 (targeting, step 8: links): `World` and `Checkpoint` gain `links` (a map from `CharacterId` to
  a set of `Target`; left out when empty, so `SAVE_SCHEMA` stays 9 and an older save reads as none).
  `Range::Link`, refused `BeyondRange` for everything until now, reaches what its user is linked to.
  `DevCommand::Link { member, target, linked }` forges or unforges one (16 dev commands). No pack writes a
  `Link` range and no spell forges a link, so no game changes.
- 2026-11-14 (targeting, step 7: the opening strike; PRD §8.2): `Command::Cast` of an attack, auto-hit or
  save spell at `Target::Being` starts a fight with the spell already landed (see `Cast`). **Changes of
  behaviour**: such a spell on the road was `NotCastable` and is now castable (at a stack or a member it is
  `WrongTarget`); `cast.get` lists harmful spells, so a caster's road list is longer; `Surprise::Monsters`,
  reserved until now, is produced; `EncounterStarted` and `CombatStarted` can follow a `Cast`. `CombatState`
  gains `struck` (the caster whose first action the strike was; left out when none, so `SAVE_SCHEMA` stays 9).
  A rules value, `opening_strike_surprise` (on unless a pack writes 0), turns the surprise off. `targets.get`
  lists the groups in sight for a harmful spell. No op, rejection or event is added.
- 2026-11-14 (targeting, step 6: things of the map): `Target` gains `Door { x, y, facing }`,
  `Object { object }` and `Being { being }`, so it is no longer `Copy` in Tier 1. On the road `targets.get`
  lists the doors and objects a spell that works on the world reaches, with `distance` and `sight` filled in
  (they were 0 and `Clear` for every row). `OutOfSight` is now produced; `NoDoor` and `NoSuchObject` are also
  `Cast`'s. **A change of behaviour: mage hand no longer opens the first door straight ahead.** `Command::Cast`
  of it takes a `Door` or an `Object` (a member or a stack is `WrongTarget`) and works that one: a door within
  its `targeting` in any direction, or an object by the object's own interaction. `Utility::OpenDoor` loads as
  before; its `range_tiles` is the range when no `targeting` is written. Light and detect magic refuse a thing
  of the map (`WrongTarget`). A fight's cast is unchanged, and its schema in the MCP tools takes a stack or a
  member only. `Being` is refused `WrongTarget` until the opening strike is built. No op or rejection is
  added (49 ops, 74 rejections).
- 2026-11-14 (targeting, step 3): the op `targets.get` (`Reply::Targets`, `[TargetView]`; Tier 1 `targets`,
  `Chosen`, `Sight`), 49 ops. `Rejection` gains `BeyondRange` and `OutOfSight` (74). A spell's and an item's
  `targeting` is now enforced by `Command::Cast`, `CombatCommand::Cast`, `ItemCommand::Use` and
  `CombatCommand::Use`, before anything is paid: `Own` reaches the actor only (`BeyondRange` otherwise), and in
  a fight `Touch` reaches the front stacks only (`OutOfReach`). **A change of behaviour for a pack that writes
  `Touch` on a harmful spell, as `base` 0.1.3 does** (burning hands, thunderwave, inflict wounds): they no
  longer reach a stack behind. A pack that writes no `targeting` is unchanged. Light, detect magic and mage
  hand still ignore the target they are sent.
- 2026-11-14 (data only; targeting, step 2 of `tasks/plans/targeting.md`): a spell, an item with a use and a
  class feature may write `targeting: Some((range: Own | Touch | Tiles(n) | Sight | Link, sees: bool))`
  (`omnis_data::Targeting`). Absent, it follows from the effect as the engine behaved before (a heal or a buff
  any member, an attack any stack, mage hand its range, the rest the actor), so a pack that does not write it
  is unchanged. `data.get` shows it in a definition's `def`. Nothing reads it yet: no command, event, rejection
  or op changes. `base` writes it on every spell and usable item in SRD terms at five feet a tile and is
  resealed at 0.1.3 (hash 8477582243095538951), so the goldens moved: walk `a38c7896ab66093d`, fight `65fcbdf67c94ea44`.
- 2026-11-12 (Tier 1 only): `piles_in_reach(&World, &Data)`, the piles within reach each where it lies,
  for a client that lets a drawn pile be clicked. No op and no wire change.
- 2026-11-12 (a pile in reach): no shape changes. `PickUp` and `ObjectsView.ground` reach as `Act`
  does: the pile on the party's cell, then the one in the cell it faces unless a wall, a shut door or a cliff
  stands between. `ground` is one entry an item across both piles; `PickUp` takes from the party's cell first
  and the faced pile makes up the rest, as one `ItemMoved`. `NotOnGround` now means no pile in reach holds the
  item, and reads "there is no {item} within reach on the ground". `Drop` still lays down on the party's own
  cell. A client that showed `ground` as "underfoot" shows more than before; nothing it sent is refused that
  was accepted.
- 2026-11-11 (pass time): `DevCommand::Pass { minutes }` (15 variants; additive, `PROTOCOL` stays 2):
  the party lives one to 518,400 minutes where it stands, outside a fight and an encounter. The MCP `Dev`
  schema has 15 branches.
- 2026-11-11 (rule priority): `rules.list` gains `origins` and `rules.get` / `rules.set` gain `origin`
  (`RuleOrigin`, §7.13): the file, pack and priority of each rule that stands and the definitions it beat.
  Rules files are the fifteenth kind of the `data.*` ops (`rules`). Not a wire change but a pack format one:
  every slot, value and table in a rules file states a required `priority`, a value is written
  `(priority, value)` and a table `(priority, rows)`; the highest priority stands and a tie refuses the load.
  `base` is resealed at 0.1.1, so a replay or a save names other packs than before and the goldens moved (walk
  `d48a913cec6c5735`, fight `9f52f48c5364e17f`); the compiled rules are unchanged.
- 2026-11-11 (the `data.*` ops, W1): `data.kinds`, `data.list`, `data.get` and `data.text` with their
  replies `kinds`, `definitions`, `definition` and `words`, the views `KindCount`, `DefinitionRow` and
  `DefinitionView` (§7.12), and the error kind `UnknownId`; the ops to 48, the replies to 31, the error kinds to
  12. The game's socket answers them with no game running. `omnis-cli op <name> [<args>]` sends one op from a shell. A definition's `def` is the pack format's shape (`omnis_data::SCHEMA`), outside this protocol's field
  rules. `TooMany` also answers a `data.text` over 256 keys. No pack, save or fingerprint moves.
- 2026-11-08 (Windows CI): no wire change. Pretty RON (`ron_io::to_string`) ends its lines with LF on
  every platform; ron's default is CRLF on Windows, and the pack hash, the world id and the fingerprint are taken
  over that text, so a seal, a world id or a fingerprint computed on Windows now equals macOS's. The loader's
  words in `editor.status`, `editor.check` and the editor's message name a map's file as the session does
  (`data/maps/<name>.ron`, with `/`): `MapData::resolve` takes the file it is read from instead of joining one
  with the platform's separator, a backslash on Windows (the first Windows run, 2026-11-08).
- 2026-11-07 (W1 step 3): `MapDef.start_level` (the ground when left out, so a map file whose start is on
  the ground is written as before) and `Place::Start { level, x, y, facing }` (`level` optional, the ground): the
  map's start is on a level. `editor.place` takes it; a new game and a save's `party_moved` fallback begin there;
  the loader refuses a start on a level the map lacks ("start at (x, y) is on level N, which the map does not
  have") and one off that level's ground ("start (x, y) on level N is on no ground"); `editor.edit` `LevelRemove`
  returns a start on the removed level to the ground. The MCP schema's `Start` offers `level`.
- 2026-11-07 (the fixture): no wire change. The tests and the replays run against the frozen fixture
  `crates/omnis-sim/tests/packs/test` (id `test`, 0.2.9); the owner's canvas is renamed `packs/the_lower_kingdoms` (id
  `the_lower_kingdoms`: in play the ids read `the_lower_kingdoms:map:town`), the default packs of the game, the CLI and the
  MCP server being `packs/base` and `packs/the_lower_kingdoms`. The op examples here keep the fixture's `test:` ids.
- 2026-11-07 (later still): no wire change. The owner built in `packs/test` through the editor during the hand
  test of step 2c (0.2.18, hash 6618162262592301701: the town's sites moved to rows 0 and 4, portals named and linked
  across the town, the meadow and the dungeon), so the goldens moved: walk `b8091c65a30a2d1f`, fight `81ea7ad20fd706f5`. Tests that
  pinned the inn at (1, 1) or stamped on row 4 find a site by its service and use the street.
- 2026-11-07 (later): no wire change. The portal form lists the portals it may link to under its link field
  (step 2c, the owner's direction); the form's picker and its Link... button are gone; `editor.edit` and the
  form's fields are as they were.
- 2026-11-07: no wire change. The owner's hand test of the entrances and exits enhancement moved `packs/test`
  through the editor (0.2.8 committed by the owner with the tests; 0.2.9, hash 14523718773761627429: three
  unlinked portals `portal_bank_hidden` on the town, `portal_23_0` on the dungeon, `portal_23_28` on the meadow,
  two street cells cut and the meadow's last road cell grassed), so the goldens moved: walk `0370ab07b628f193`,
  fight `c81c08bde3a070e9`. The same day the picker's Finish stopped dropping the stamp on the plan beneath it (a
  press on the frame a screen closes is that screen's; `tasks/LESSONS.md`).
- 2026-11-01 (later): **the `Portal` payload of `editor.place` changed shape** (the entrances and exits
  enhancement, step 2a, the owner's direction): a portal is `{level, x, y, id, link, facing, marker}`; the
  authored landing (`to_map`, `to_level`, `to_x`, `to_y`, `to_facing`) is gone, derived from the portal `link`
  names (the cell ahead of it, facing its way). The payload of a host-tier editor op, so `PROTOCOL` stays 2 and
  the change is recorded here; the MCP schema of `editor_place` follows. The loader's words moved with it (a
  link to nothing loaded, to itself, to a portal that links a third; a portal two portals claim; a landing ahead
  of the partner that cannot be stood on; an id shared across maps; an unlinked portal is legal and a plain tile
  in play). `packs/test` moves (0.2.5, hash 15167835935440741063: the six portals get ids, three state the
  links), so the goldens moved: walk `51c76dab1f20982e`, fight `d21d59c1f123f07e`.
- 2026-11-01: no wire change. The entrances and exits enhancement, step 1 (`omnis-data`): the loader refuses
  a portal landing the party cannot stand on, a portal without its way back directly behind its landing (the
  owner's strict mirror), a start off ground the party can enter, and a map of the pack that sets `entry` that
  has portals yet is not reached from the entry map; `Invalid` and the editor's status carry the new words.
  `packs/test` moves with it: the stairs into the dungeon and into the depths land facing east, away from the
  way back (0.2.4, hash 5777870636897639874), so the goldens moved: walk `a0530591b8f700a`, fight `f10bd7fb6604c07a`.
- 2026-10-31: no wire change. The owner drew on `packs/test` through the editor (the depths: heights, walls,
  a pile at (1, 9), three more encounters; `6a4f5f2b`, `1040d147`), sealed at 0.2.3, hash
  14938603640295087127, so the goldens moved: walk `ad11cafbd62306ec`, fight `4b3e8e1d4770f649`.
- 2026-10-25: no wire change. `packs/test` re-authored through the editor (M5.10): the four maps in
  the writer's layout, their comments as `notes/`, sealed at 0.2.0, so the goldens moved: walk
  `c5ce78d4a5d9655a`, fight `f90c92e47e6b2777`.
- 2026-10-21: the editor's 17 ops `editor.*` (M5.3; `omnis_data::edit`), their seven replies
  `editor`, `maps`, `files`, `file`, `checked`, `note`, `notes`, the error kind `Invalid`, and
  `written.version`; the ops to 44, the error kinds to 11.
- 2026-10-10: `door_open` (Tier 1) and `MemberView.can_fight` (parity P0a).
- 2026-10-10: `creation.get` and `creation_view` (`CreationView`), bringing the ops to 25
  (parity P3).
- 2026-10-11: `CastView.cost` is the points the cast charges, from the `spell_points.cost` slot,
  no longer the spell's level (parity P5).
- 2026-10-11: `MemberView.known_spells` (`KnownSpellView`: each known spell's point cost and
  `pay`); `SpellView.cost` from the cost slot as `CastView.cost` (parity P6).
- 2026-10-11: `SpellView.pay` (the definition's cost of the turn); `CombatView.items`
  (`FightItemView`: `item`, `name`, `count`, `blocked`, the acting member's usable kit rows with
  the refusal `Use` would get) (parity P7).
- 2026-10-12: elevation (M8.5 step 1a): `ViewTile.height`, `EdgeView::Ramp`,
  `BlockReason::Cliff`, `/` in `map.text`; sight follows height, and `visibility_depth` adds
  height (rule value `sight_rise_per_tile`). Flat maps see and play as before.
- 2026-10-12: levels in one map (M8.5 step 1b): `Place.level` and `Event::Door.level` (left out
  on level 0, so level-0 traffic is byte-identical); `ViewportModel.level` and `level_name`;
  `level` on `map.text`, `automap.get` and `Reply::Automap`; `DevCommand::Teleport.level`;
  `Command::Climb(Vertical)` and `Rejection::NoLadder`; `BlockReason::NoGround`; a stair or a
  hole gives a second `Moved`, as a portal does; `_` for no ground in `map.text`. Tier 1's
  `automap`, `map_text` and `door_open` take a `Level`.
- 2026-10-12: a stair's direction (M8.5 step 1c): a map lists every stair with the way it rises
  (`stairs`), and a `Step` takes a stair up only from its foot and a stair down only from its
  head; from a side it is a plain step (one `Moved`). No type changes; no shipped map has stairs,
  so shipped play and the replays are unchanged.
- 2026-10-14: objects in cells (M8.5 step 2, in progress): `BlockReason::Object`; Tier 1's
  `object_blocks` (the step check a client's mirror shares) and `ObjectState` (what a save keeps
  of a placement, written only once it changes). Sight is blocked where an object whose kind
  blocks sight rises above the line, except in the cell it stands in. No shipped map places
  objects, so shipped play,
  saves and the replays are unchanged.
- 2026-10-14: `Command::Act { object, verb, option }` (M8.5 step 2, item 9), the word
  `act-O-V[-N]`; events `ObjectUsed`, `ObjectState`, `ObjectRemoved`, `ObjectMessage`,
  `GoldFound`, `ItemFound`, `ItemSpent`; `CheckKind::Skill` and `CheckKind::Ability`;
  rejections `NoSuchObject` and `VerbRefused` (`Refusal`); `Verb::ALL`. An object's rules slot
  gets `party_level` (the mean level of members who can act, rounded down) and `party_size`
  (how many can act).
- 2026-10-15: `Command::Door` and its word `door` (M8.5 step 2, item 10); `Interact` chooses
  among the faced door and the interactions of objects in reach; rejections `ChooseVerb`
  (`Choice`) and `NoDoor`. A door alone is used as before.
- 2026-10-15: `ItemCommand::{Drop, PickUp, TakeOut, PutIn}` (M8.5 step 2, item 11);
  `ItemPlace::Ground` and `ItemPlace::Object` (so `ItemPlace` is no longer `Copy` in Rust);
  `Refusal::Closed` and `Refusal::Full`; rejections `NotOnGround`, `NotInObject`, `PileFull`.
  The save's map state gains `ground`, written only when a pile differs from the map's.
- 2026-10-15: loot (M8.5 step 2, item 12): `Death.loot` and `CombatEnded.loot` (`[Loot]`, left
  out when empty, so a fight without loot reads as before); the fight's saved state gains `loot`,
  written only when something has dropped. Base monsters carry no loot table.
- 2026-10-15: hidden objects (M8.5 step 2, item 13): `Command::Search` and its word `search`;
  events `Noticed` (`Notice`: `Passive`, `Search`, `Spell`) and `Searched`; a spell effect
  `Utility::Reveal { range_tiles, minutes }` (pack data), a lasting effect like `Light`. The
  rules values `notice_tiles` (2) and `search_minutes` (10) default in code; the base pack sets
  them (item 14) and gains `base:spell:detect_magic`.
- 2026-10-15: `objects.get` and `objects_view` (`ObjectView`, `VerbView`, `CheckView`,
  `ItemCount`), bringing the ops to 26 (M8.5 step 2, item 15); `ViewportModel.objects`
  (`[SeenObject]`) and `ViewportModel.piles` (`[PileView]`), left out when empty, so a viewport
  with no objects reads as before.
- 2026-10-15: `SeenObject.blocks` and Tier 1's `objects_on_level` (M8.5 step 2b, item 1), for a
  client that draws every object on a level, not only those in sight.
- 2026-10-16: Tier 1 re-exports `Notice` (`Event::Noticed`'s `how`) beside the other event types
  (M8.5 step 2b, item 5), so a client can word each way of noticing. The wire form is unchanged.
- 2026-10-17: `Event::Lore { key, object }` (72 events), told by `Search` after its finds; the
  save's `MapState.lore_told` and `ObjectState.told`, left out when empty (M8.5 step 2b, lore).
- 2026-10-17: groups that stand in view (M8.5 step 2c): `ViewportModel.beings` (`[BeingView]`,
  left out when empty), `ObjectsView.beings` and `Reply::Objects.beings` (those in reach, left out
  when empty) and Tier 1's `beings_on_level`; `Command::Approach { being }` (16
  commands), the word `approach-B`; `Choice::Being`; `Rejection::NoSuchBeing` (71 rejections);
  `Shape::Figure`. A fixed encounter stands only when its map gives it a `stand`, and no shipped map
  does, so shipped play, saves and the replays are unchanged.
- 2026-10-17: the journal (M8.5 7a): Tier 1's `journal_len`, the count of commands the world has
  accepted since its base (PRD D28), each kept with the party's age after it. It is not saved
  yet, so saves, fingerprints and the replays are unchanged; a load starts it at 0.
- 2026-10-17: the world in its parts (M8.5 7b): Tier 1's `split`, `join`, `split_report` and the
  types `Split`, `Manifest`, `WorldBase`, `RegionBase`, `Holdings`, `Checkpoint`, `JoinError`,
  `SplitReport` and `RegionSize`. Nothing is saved differently yet.
- 2026-10-17: flag scope (M8.5 7c): pack files `data/flags/<name>.ron` (`FlagDef { schema, id, scope }`,
  `FlagScope::{Party, World}`, `World` when left out); Tier 1's `flag_scope`; `Checkpoint.flags` (the party's)
  beside `WorldBase.flags` (the world's, and every undeclared flag); `SplitReport.party_flags` and
  `world_flags`. Declared flags are interned after those object kinds name, so no flag number a save holds moves.
- 2026-10-17: the character save (M8.5 7d, PRD D28, amended the same day), `SAVE_SCHEMA` 8:
  `save.write` writes a character save (`CharacterSave { schema, world, bases, checkpoint, journal,
  fingerprint }`: the party as it stands, and the journal of interactions, `Entry { minute, at,
  command, changes }`, each `Change` a value after: `Door`, `LevelDoor`, `DoorWear` (since 2026-11-15), `Cleared`, `Object`,
  `Ground`, `Flag`, `Clock`, `Contact`, `Stream`) and the world folder `.omnis/worlds/<id>/`
  (`manifest.ron`, `world/<hash>.ron`, `regions/<pack>/<name>/<hash>.ron`); `save.read` joins the
  bases with the party and lays the changes over them, running no rule, or converts a schema 1 to
  7 save. A command that changes only the party is not journaled. Found hidden objects and lore
  told once moved from `MapState`/`ObjectState` (`noticed`, `told`, `lore_told`) to the party's
  `World::known` (`Knowledge`); older texts carry theirs over. Tier 1: `save_files`, `load_save`,
  `FileOut`, `Restored { applied, converted_from }`, `Bases`, `WORLDS`, `apply_changes`, `Change`;
  `LoadError` gains `BadSave`, `BadBase` and `Diverged`. `ops::save_text` and `ops::load_text`
  are gone (Tier 1 only; the ops are unchanged). Both goldens rebaselined for the schema field.
- 2026-10-18: the fold (M8.5 7e, PRD D28): `DevCommand::Fold` (14 variants) and `Event::Folded
  { interactions }` (73 variants). A fold makes what the world holds its new bases and moves the
  journal to the archive (`World.archive`, `save::Archived::{Held, Named}`); a safe point (a long
  rest done, a room at the inn, coming into a settlement region) folds when the journal holds the
  rules value `fold_interactions`, 5000 in code when no pack sets it. `CharacterSave.archive`
  (`[u64]`, left out when empty) names the save's segments, written as
  `.omnis/worlds/<id>/archive/<hash>.ron`; a load restores the names and reads no segment.
  Tier 1: `fold`, `fold_at`, `due`, `FOLD_INTERACTIONS`, `FOLD_RULE`, `archive_path`,
  `archive_len`, `unnamed`, `tidy_list`. `SAVE_SCHEMA` stays 8; no golden moved.
- 2026-10-18: the party's log is saved (M8.5 7f): `World::log` holds `Logged { minute, map, event
  }`, each event stamped with the party's age and map when it was said, and keeps 16384
  (`LOG_CAPACITY`, was 4096; `events.tail` still answers with events). `CharacterSave.log`
  (`[Logged]`, left out when empty) carries the events `told` keeps, so a load gives the party's
  log back and a client retells its full log from it; a fold leaves it be. A character save may
  be 8 MiB (`MAX_SAVE_BYTES`; the world folder's files stay at 4 MiB), and `save_files` refuses a
  larger one. Tier 1: `history`, `told`, `Logged`. `SAVE_SCHEMA` stays 8 (a save without `log`
  loads with none); no golden moved.
- 2026-10-18: docs and pins (M8.5 7g): Tier 1 now re-exports what the 7e entry named (`fold`,
  `fold_at`, `due`, `FOLD_INTERACTIONS`, `FOLD_RULE`, `archive_path`, `unnamed`, `tidy_list`) and
  `Archived`; they were reachable only through `omnis_sim::save`. `save_files` refuses a world file
  over `MAX_FILE_BYTES` as well as a save over `MAX_SAVE_BYTES`, since the reader refuses both.
- 2026-10-18: the seal (M8.5 7h1): `pack.ron` gains `hash` (`PackManifest.hash`, 0 when left out),
  the hash of the pack's content at its version; the loader refuses a pack not sealed or no
  longer matching it. `PackFingerprint` is unchanged, but every pack's hash moved once (the
  manifest is now hashed by its fields), so saves made before it count as made on other packs.
- 2026-10-18: schema 9 (M8.5 7h2). A fixed encounter has a required `id` (`FixedEncounter.id`,
  `[a-z0-9_]{1,32}`, unique among the map's objects and encounters); `Stand` loses its own `id`,
  and a standing group is named by the encounter's (`BeingView.being` and `Approach` unchanged on
  the wire). `EncounterSource::Fixed` carries the id, so `EncounterStarted.source` and
  `CombatView.source` read `{"Fixed": "<id>"}` where they read the row; protocol stays 2 (the
  row was listed as numeric by design, and no client read it). `SAVE_SCHEMA` 9: `MapState.cleared`
  and `Change::Cleared` (`id`, was `index`) by id; a schema 8 save converts its rows on load
  (reported converted, not held to its fingerprint) and a row a loaded map lacks refuses it. The
  world folder's manifest carries `names` (`save::NameTable`), so every save made from now on
  writes a new world folder. `CharacterSave.archive` holds `save::Segment { world, name }`
  (a schema 8 save's bare hashes still read), and a segment folded under other packs is written
  in that world's folder (`Archived::Held { journal, from }`). Base 0 is `Bases::default()`.
  `ops::check_reload` becomes `ops::reload`, which also records the packs on the world: a save
  after `pack.reload` loads without `force`. Tier 1 adds `NameTable`, `Segment`, `Signature`.
  The goldens moved (the test pack resealed at 0.1.1, the schema): walk `8eab9a1dd95b472d`,
  fight `79ca2704c92bc312`.
- 2026-10-19: saves by name (M8.5 7h3). `save.read` loads a save made on other packs without
  `force` when its world folder has a name table: the save is rebuilt and proved in its own
  numbering, then renumbered by name and folded (its journal kept under its old world folder);
  the same names on other packs record the new packs and renumber nothing. A name the loaded
  packs lack refuses it (`LoadError::Unresolved`, listing each). `force` now matters only for a
  save with no name table. The fingerprint is checked on any packs. `Restored.fit` (`PackFit`).
  Tier 1 adds `Missing`, `NameKind`, `PackFit`. No golden moved.
- 2026-10-19: the save check (M8.5 7h4). The op `save.check` (`path`) answers `check`, a
  `SaveCheck`: the verdict, the packs as saved and as loaded, the names that moved number, those
  the packs lack with where, and the places the loaded maps no longer allow. On other packs a
  broken place loads and warns: the party moves to the nearest cell it can stand on; a pile whose
  ground went away and what a container no longer placed held are lost (only the party's inventory
  and stores are kept whatever the packs do); an open door no longer a door, a cleared encounter
  the map lost and automap tiles outside the map are dropped; the world then folds. Tier 1 adds `examine`, `restore`, `Examined`, `SaveCheck`,
  `Verdict`, `PackChange`, `PackStamp`, `PlaceWarning`, `PlaceFix`, `Spot`. `Missing` and `NameKind`
  serialize. MCP `save_check` (27 tools).
- 2026-10-19: reload by name (M8.5 7h5). `pack.reload` fits the running world to the packs on disk
  as a load fits a save: the same packs change nothing; other content records them; moved names
  renumber the world and fold it; places the maps no longer allow load and warn (the old refusal
  for a party tile the packs lack is gone). A name the packs lack refuses it with nothing changed,
  each listed. `done` gains `check` (`serde(default)`), the reload's `SaveCheck`. `ops::reload`
  takes the old packs too and answers `Result<SaveCheck, ReloadRefused>`. Tier 1 adds
  `examine_running`, `ReloadRefused`. No golden moved.

- 2026-10-19: pack migrations (M8.5 7h6). A pack keeps `migrations/NNNN.ron`, sealed with it, each
  naming the version it leads `to`; a save made on an earlier version is offered the files after
  it. Six steps (§7.11), checked at pack load with bad-pack rows. `save.read` and `pack.reload` gain
  `migrate` (default false; a bare `pack.reload` still reads). `SaveCheck` gains `migrations` and the
  verdict `needs_migration`, given only when a step finds something of the save; one they find
  nothing of loads as before, the files recorded. Tier 1: `restore` and `ops::reload` take
  `migrate`; `load_save_with`; `PackFit::Migrated`; `LoadError::NeedsMigration`; `World.migrated`
  and the character save's `migrated` (`Migrated`, `Offered`); `omnis_data::migration`. CLI:
  `migration draft`, `save check`. Ops 27, tools 27; no golden moved.

### Protocol 2 (2026-10-10)

One meaning per field name (§4; owner, 2026-10-08: "identities everywhere"). Under protocol 1,
casting Bless with `{"Cast":{"caster":2,"spell":3,...}}` raised `{"SpellCast":{"caster":2,
"spell":1}}`: in the command `caster` was a marching-order slot and `spell` a row of the
caster's list, in the event an identity and a registry number, and in the view a string id.
Saves (`SAVE_SCHEMA` 7) and replays are unchanged: the world keeps its registry numbers and
the wire types convert at the boundary.

| Where | Protocol 1 | Protocol 2 |
|---|---|---|
| Every command, rejection and view naming a member (`member`, `caster`, `with`, `Target::Member`, `Reorder.order`, `NoSuchMember`, the member refusals, `FighterView`, `OfferView.member`, `CastView.caster`) | Marching-order slot (`index`, `member`) | `CharacterId`; the member refusals' `index` and `FighterView.index` are `member`; `MemberView.index` and `CastView.caster_id` removed |
| `MemberView.id` | `CharacterId` | `member` |
| `ItemCommand::Give { from, to }` | slots | `{ giver, receiver }`, ids |
| `ItemCommand::Use.target`, `CombatCommand::Use.target`, `ItemUsed.target` | slot / id | `receiver`, id |
| `RestCommand::Short { dice }` | `[count]` by slot | `{ spend: [{member, count}] }`; `MemberTwice` new |
| `Cast.spell`, `CombatCommand::Cast.spell`, `Choose.spell`, `Learn.spell` | row of a list | spell id |
| Item commands' `item`, `Buy.item`, `Sell.item`, `Take.item` | row of the kit, stock or stores | item id (a kit and the stores count by kind) |
| `CombatCommand::Feature.feature` | row | the feature's name key |
| `PutReaction.at`, `RemoveReaction.at`, `ReactionView.index` | `at`, `index` | `entry` |
| `PutReaction.set` (`CriteriaSet`), `ReactionView.action`, `Reaction.action` | `ActionRef` and criteria with registry numbers | string ids |
| `NoSuchSpell.row`, `UnknownSpell`, `NotEnough.item`, the spell and feature refusals | rows, registry numbers | `spell`, `item`, `feature` ids; `NoSuchEntry { entry }` |
| `SpellView.{index,id}`, `FeatureView.{index,name}`, `ItemView.{index,id}`, `CastView.{spell,id}`, `OfferView.row` | a row, beside the id (a feature's `name`) | rows removed; the id is `SpellView.spell`, `FeatureView.feature`, `ItemView.item`, `CastView.spell`, the ids commands take |
| Every event field naming a spell, item, monster, condition, service or map (`SpellCast`, `EffectApplied`, `EncounterStarted.stacks`, `components_consumed`, `Bought`, `Condition`, `Door.map`, ...) | registry number | string id |
| `Moved.{from,to}`, `Status.position`, `Here.position`, `CombatView.retreat` | `Position` with a `MapId` | `Place` with the map's string id; `Status.map` and `Here.map` removed |
| `ViewportModel.map`, `ViewportModel.tileset` | registry numbers | string ids |
| `TimeAdvanced.holder`, `Reconciled.{a,b}` | `HolderId` (`{"Party":0}`) | `"party:0"` or the region's id |
| `Exchanged { a, b }` | slots | `{ member, with }`, ids |
| `Rumor.index`, `RestEvent.index` | `index` | `rumor`, `entry` |
| `StackView.index` | `index` | `stack` |
| `StackView.hp`, `StackView.front`, `MemberView.front` | `hp`, `front` | `hps`, `in_front` |
| `MemberView.equipped` | `[[slot, item]]` | `worn` |
| `FeatureView.cost` | `Cost` | `pay` |
| `CampMember.dice`, `CampMember.dice_left` | counts | `hit_dice`, `hit_dice_left` |
| `RestView.long` | `Rejection` or null | `long_refusal` |
| `Reply::Service.service` | `ServiceView` | `view` |
| A die in a `RollTrace` | `{index, raw, value}` | `{draw, raw, value}` |

**Migration.** Read members' ids from `party.get` (`MemberView.member`) and send them wherever a
member is named; send the string ids the views list (`MemberView.spells`, `ItemView.item`,
`SpellView.spell`, `FeatureView.feature`, `OfferView.command`) instead of list rows. Read
places from `position.map` and events' `Place`s. Script words (`cast-1-2`, `heal-0`) still count
slots and rows as the player sees them, and resolve against the world when applied.

### Protocol 1 (2026-10-07)

The baseline, established in M8 step 8:

- `ops::PROTOCOL` = 1, reported as `Status.protocol` and in the MCP server instructions.
- `Reply` is tagged inside (`"reply": "<snake_case>"`), so a client decodes a reply without
  knowing the op it sent.
- New ops `rest.get` (`RestView`) and `cast.get` (`[CastView]`), bringing the ops to 24.
- `Status` gained `protocol`, `may_save`, `seed` and `settings`; `query::here` (`Here`) is the
  cheap per-frame read `Status` is built from.
- `MemberView.effects` and `PartyView.effects` became `[EffectView]` rows (`spell`, `caster`,
  `minutes_left`) instead of spell ids. `MemberView` gained `background`, `alignment`,
  `age_years`, `proficiency`, `next_xp`, `hit_die`, `saves`, `skills`, `casting` and
  `modifiers`.
- `StackView.refusal`, `CombatView.bribe`, `FeatureView.choices` (`ChoiceKind`) and
  `OfferView.subject` added.
- The host ops' rules (`save_text`, `load_text`, `check_reload`, `rules_set`) live once in
  `ops.rs`; every host reads saves with the loader's limits (no symlinks, `MAX_FILE_BYTES`).
- `omnis_sim::api` re-exports exactly the Tier 1 contract, including `EdgeView`, `ViewTile` and the types inside replies (`ClockView`, `KnownTile`, `SlotView`, `RulesView`, `ShotTarget`, `Edges`).
- `rules.set` with an unknown slot answers `UnknownSlot`, as `rules.get` does (it answered `BadRequest`; B5).
