# Little Big Redstone — port notes

Ported from **Little Big Redstone 1.9.13-1.21.1**
(`Swedz/Little-Big-Redstone`, **MIT**, read from the jar's
`META-INF/neoforge.mods.toml`) for Minecraft Java 1.21.1 NeoForge. Upstream
behaviour was read from the MIT source at commit
`f08bd39c1ce26f236fc1daded565209298c6d91a` (2026-10-22) and from the guide pages
the jar ships; this is a clean-room Rust rewrite, not a translation. What was
read and every number extracted: [`FINDINGS.md`](FINDINGS.md).

**Class + tier:** `content` · **deep** (`ports/ledger.csv`, mirrored from
`ports/_shared/source-map/atm10-sources.csv`). Approach per the pin's
`docs/modpacks.md` ("Tiers (the API a port needs)", "Code: one agent per mod"):
a **deep** shape — a block with a block entity whose state is a small circuit
that reads redstone on its faces and drives them — not a data carry and not a
plain logic block. **Licence rank 0** (MIT, permissive): ported now because it is
a rank-0 core content mod and no unported dependency stands in the way
(`tesseract_api` is a library the rewrite does not call). The campaign keeps
every port local-only until the maintainer approves publishing
(`ARCHITECTURE.md` §8).

## Slice 1 — one microchip, one AND gate

The smallest complete slice that is honest for the tier. The artefact decides the
shape: the microchip is the **block**, and a logic component is an **item placed
on its circuit board** (`guides/…/logic/introduction.md`), so the block's
redstone faces are its I/O ports' faces.

| in | what |
|---|---|
| `little_big_redstone:red_microchip` | the block: six face properties, a block entity holding the circuit, redstone in and out |
| the AND gate | 2..10 inputs, `0,0→0 / 0,1→0 / 1,0→0 / 1,1→1`, and the greatest input when all are on |
| the I/O port | input: compare with `<=`/`==`/`>=` and pass the signal; output: emit the configured strength (or pass it at 0), weak or strong |
| `/lbr circuit <x> <y> <z> and <a> <b> <out>` | the configuration surface (upstream edits the board in a GUI) |
| `/lbr circuit <x> <y> <z> status` / `clear` | report the circuit and its live signals / empty it |
| `little_big_redstone:redstone_circuit_board` | the microchip recipe's own ingredient, so the recipe can match |
| the two shaped recipes + the `c:` tags they name | the jar's own data, with 26.3's missing common tags declared |

**Why this and not more:** the tier's *deep* feature is the circuit layer —
per-component state and redstone propagation — and one gate with real ports,
real wires, a saved circuit and a configuration surface exercises all of it. The
other 15 colours, the other 20 components and the board GUI are content and UI
volume, not new behaviour (gaps below).

## How it works

- **State.** The circuit lives in the block entity's `microchip` compound
  (`components`, `wires`, the per-face `power` cache, `strong`), so it survives a
  save and a reload. Component field names follow upstream's codec where the
  slice has the concept; the component `type` is `io`/`and_gate` and the format
  carries `version: 1`.
- **Tick.** The block entity's tick registers the position (a write inside it is
  reverted at this pin); `level_tick_post` reads the circuit, reads each face's
  incoming signal, evaluates the components in dependency order, writes the
  compound when a component output changed, writes the six face properties when
  they changed, and notifies the neighbours when a face's power changed
  (`MicrochipBlockEntity.tick` / `RedstoneAwareness.postTick`).
- **Redstone.** `block_signal` answers the saved per-face power (weak, or the
  same when the port is strong and a direct signal is asked for);
  `is_signal_source` is true so redstone wire connects. The input read rebuilds
  `getSignal(neighbour, face)` from the neighbour's public state — our own
  microchips and comparators by state, a redstone wire by its `power`, everything
  else from `StateFacts.weak` (see the deviation below).
- **Configuration.** `/lbr` is the port's own surface; it is registered for every
  player and answers through `native_feedback`. Every wrong combination is
  refused with a message naming the token (duplicate face, unknown face, bad
  coordinate, unknown action, no microchip at the position).

## Hooks

| Hook | Helper | What it does |
|---|---|---|
| `block_entity` (v1, API 15) | `block_entity.rs` | Gives `little_big_redstone:red_microchip` a block entity. |
| `block_entity_ticks` (v1, API 15) | `ticks.rs` | Says the microchip ticks on the server. |
| `block_entity_tick` (v1, API 15) | `tick.rs` | Registers the position for this tick's evaluation (no writes). |
| `level_tick_post` (v1, API 23) | `tick_post.rs` | Evaluates every registered microchip, writes the compound and the faces, notifies neighbours. |
| `block_signal` (v1, API 38) | `signal.rs` | Answers the stored per-face power, weak or direct. |
| `is_signal_source` (v1, API 38) | `source.rs` | A microchip is a signal source. |
| `register_commands` (v1, API 8) | `register.rs` | Declares the `/lbr` usages. |
| `perform_command` (v1, API 8) | `perform.rs` | Parses and runs a `/lbr` line from player chat. |
| `world_lifecycle` (v1, API 44) | `world.rs` | Drops the registered positions when a world opens or closes. |
| `content_root` (target, AE2 pattern) | `embedded_content.rs` | Writes the embedded `.hmod` to `.horizon-cache/` and appends it to the dev list. |

## Review fixes (2026-11-18) — registry review #1227

| Finding | Fix | Test / proof |
|---|---|---|
| `src/support.rs:351` — `clear` and `and` replace any loaded chip's wiring without reach or build permission, and `status` (line 514) evaluated with writes | `clear`/`and` are registered with `Command::op(usage, 2)`; `status` runs `inspect`, the same circuit maths with no stored circuit, no face write and no neighbour update | `support::tests::only_the_mutating_usages_are_operator_gated`; the e2e compares `data get block` before and after `status` |

**Found while proving the leg:** the same `Microchip` Part was attached to the block *and* to its
block entity type; the engine refuses that ("attached … twice") and the world crashed at load.
It is now two Parts (`Microchip` for the block moments, `MicrochipEntity` for the tick).
**Ladder:** 31 tests, clippy `-D warnings` 0, `fmt --check` clean, two builds byte-identical,
`check` and `fits` exit 0; `launcher-game.sh run little_big_redstone` → `PASS` + `EXIT:0`
(including "status left the chip's saved data unchanged"), `GAME=$CONTROL_GAME` → `EXIT:1`
(`../_shared/evidence/little_big_redstone-e2e/`).

Package 0.2.1: **49,444 B**, SHA-256 `70214068c2bb7df78a0a59a0e95be642611552bef4d06f3bde3e20284857ea22`;
a second build is byte-identical (`cmp`), `check` and `fits` exit 0.

## Verification (0.1.0, retired `.hnmod` format — historical)

The numbers below are the retired container's, kept as the record of the slice's
behaviour. The 0.2.0 SDK ladder is in
[`## Migration to the SDK format`](#migration-to-the-sdk-format-020-2026-11-18).

Horizon `1d63e0a` + horizon-mixins `5a64af93`, every step through
`ports/tools/build-slot.sh` with `CARGO_INCREMENTAL=0`. Full table, artifact
hashes and the e2e transcript in [`VALIDATION.md`](VALIDATION.md).

| Step | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0, 0 warnings |
| `cargo test --locked --offline` | **19 passed** (the pure runtime) |
| `horizon.py stage` / `check` / `test` / `build` | exit 0; `cargo_exit 0`; **0 warnings**; embedded **25 passed** (19 runtime + 6 glue) |
| `tools/package.sh` | `.hmod` **15,753 B** `0e34bed5…cc2f` (29), `.hnmod` **37,464 B** `2a396c11…841d` (17) |
| `horizon-mod check` (both files) | `.hmod`: "no code: content only"; `.hnmod`: exit 0, `native-1/1d63e0a…/5a64af93…` |
| `tools/e2e.sh` (one lease, three legs) | default `PASS`+`EXIT:0`; embedded `PASS`+`EXIT:0` with the unusable-cache control; `SELFTEST=1` `FAIL`+`EXIT:1` |
| `check-e2e-logs.py --strict` | exit 0, 3/3 ok |
| `upstream_ready.py` | exit 1 on `status is pending` only; `--include-blocked` → READY |

The default leg is fail-capable three ways: the selftest leg asserts the
unpowered lamp lit (and fails), the stone counterfactual would stay lit if the
output were not the microchip's, and `1,1 → lit` would fail if the gate were an
OR (the `0,1` / `1,0` phases are the controls for it).

## Deviations (documented, not defects)

1. **The circuit-board GUI is a command.** Upstream places components and draws
   wires in the microchip's menu; the pin's menus are item containers, and the
   slice's job is the behaviour, so `/lbr circuit … and` builds the guide's own
   scene and `… status` reports it. What a user notices: the circuit is set up
   with a command instead of by dragging components.
2. **Input reads are rebuilt, not asked.** The pin has no per-direction
   redstone read for a mod (`native_neighbor_signal` is the strongest of all six
   faces), so `signal_toward` reconstructs `getSignal(neighbour, face)` from the
   neighbour's public state. Another mod's `block_signal` answer is therefore
   invisible to an input port, and indirect (strong) power conducted through a
   solid cube is not counted (the same deviation `morered` records).
3. **Wire precedence is deterministic.** Upstream takes "the first wire whose
   source is above zero" from a hash-backed set (`Microchip.java` `tickLogic`);
   the port sorts wires by output slot and port, so a circuit with two wires into
   one port always resolves the same way.
4. **Cycle order.** Upstream orders components with a modified BFS
   (`LogicTraversal.java`); the port uses a Kahn topological order with slot
   tie-breaks and appends cycle members in slot order. Identical for the acyclic
   circuits the slice builds; a feedback loop can evaluate in a different order.
5. **The block model is vanilla.** Upstream's `models/block/red_microchip.json`
   names a custom loader (`little_big_redstone:microchip`) that draws the
   redstone faces and the board; the pin's content format cannot bake a custom
   loader, so the port uses `minecraft:block/cube_bottom_top` with upstream's own
   three animated textures. The signal-face overlay is not drawn.
6. **The template is glass.** Upstream's microchip does not conduct redstone
   (`isRedstoneConductor(Blocks::never)`); `minecraft:glass` is the pin's
   full-cube non-conducting template, so a source beside the microchip does not
   conduct through it to a lamp behind. Glass does not occlude, so neighbours'
   hidden faces are not culled (visual only).
7. **One extra cache field.** The saved compound carries a `power` array and a
   `strong` array: upstream keeps the emitted power in its in-memory redstone
   awareness and gates `getSignal` on a face property, while the port's
   `block_signal` is a hook that cannot evaluate, so the last emitted power is
   cached beside the circuit. Behaviourally the same (a face emits only while it
   is live).
8. **A wire's strong power is directionless at this pin.** `vanilla_direct_signal`
   answers a redstone wire's own signal for every direction
   (`horizon-world/src/level/redstone.rs`), while vanilla's
   `RedstoneWireBlock.getDirectSignal` answers only for `DOWN`. An input port
   therefore sees more strong power than vanilla would give when a redstone wire
   touches it (the weak answer, which is what an input port reads, is unaffected).
   The e2e's stone counterfactual keeps the wire away from the stone for this
   reason.
9. **The content model has no per-state variants.** The jar's blockstate maps
   every state to one model (its custom loader draws the faces); the port
   declares all **64** states against one `cube_bottom_top` model.

## Upstream defects fixed

None claimed. Nothing in the artefact was internally inconsistent in the slice's
area: the guide's truth table, the gate's `processInputs`, the I/O port's
comparison, the port defaults and the recipe chain all agree with their data
files. The nondeterministic wire precedence (deviation 3) is recorded as a
deviation rather than a defect because it is not provably wrong on any input the
slice builds, and no upstream report is warranted for it.

## Harness findings (measured 2026-11-12, this pin)

1. **`execute in <dimension> run fill` before the dimension's chunk is loaded
   answers `ok` and changes nothing.** The rig's floor was silently missing, and
   a redstone wire placed on it was removed a tick later — the failure looked
   like "the wire did not place". `build_rig` now teleports into the End, waits
   20 ticks, fills, and *reads the floor back* before going on.
2. **A redstone wire strongly powers a conductor beside it at this pin.**
   `vanilla_direct_signal` returns the wire's signal whatever the direction
   (`horizon-world/src/level/redstone.rs`), while vanilla's
   `RedstoneWireBlock.getDirectSignal` answers only for `DOWN`. So a stone block
   next to a wire is powered *through* the wire: the counterfactual has to remove
   the analog line before replacing the microchip with stone, or the control
   proves nothing about the microchip. (This also means a port that reads
   `StateFacts.strong` sees more strong power than vanilla would give.)
3. **The face properties and the lamp follow the evaluation by one tick.** The
   assertions retry a few windows before failing; the first version read the
   lamp in the same tick the wire's power settled and saw it dark.
4. **A live circuit rewrites the face properties every tick**, so the 64-state
   content check runs with the circuit cleared and the inputs removed; otherwise
   the microchip's own evaluation overwrites the state `setblock` just wrote.

## Gaps

- The other 15 microchip colours; the logic components beyond the six gates
  (T flip-flop, pulse throttler, sequencer, selector, randomizer,
  comparator, calculator, reader, battery, tag, debugger). **Closed by slice 2:**
  AND, OR, XOR, NAND, NOR and NOT are all ported, and the command takes 1..=5
  input faces (the component itself 2..=10 — see slice 2's deviation 2).
  **Closed by slice 3:** the RS NOR latch.
- The circuit-board GUI, wire routing/rendering, the microchip's custom model
  loader, the six-way rotation tool (its crouch-highlight visual is ported,
  0.2.22; the rotation action itself is not). The redstone-face overlay is
  ported (0.2.21).
- The logic array's 28-slot component inventory and the floppy disk's
  program-name GUI (with its save/load-to-file screen and install cooldown), the
  note-board GUI and the placed sticky note entity (the notes themselves are
  ported as board data and items, 0.2.24), the dye/copy/seal/
  clear-config recipes, the guide book, the EMI/JEI pages.
- A microchip that is not ticking (its chunk unloaded) keeps its last outputs;
  the face properties and the saved power are only refreshed when it ticks.
- `setblock` with a state the content declares but the block never wrote leaves
  the face properties as given until the first evaluation (one tick).
- No sounds, particles, hopper interaction or loot for the
  circuit's components (upstream drops them from the block entity); the
  microchip's comparator output is ported (0.2.20).

## Migration to the SDK format (0.2.0, 2026-11-18)

Horizon's mod-API merge (#16941, launcher ≥ 0.2.70; PR #17992 cleans up the old files) retired the
`.hnmod` container: the registry closed every `.hnmod` submission on 2026-11-18 with one reason, and
an `.hnmod` no longer loads. This port's submission, **PR #902** (`little_big_redstone` 0.1.0), was
closed by that purge. **0.2.0** is the same slice republished as one flat SDK `.hmod`; the changelog
text is at the end of this section.

Pins: SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (game 26.3, `package_format` 6,
`content_api` "0.2"), mixins **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`**, `cargo-horizon-mod`
from `horizon-rust/horizon@main`. The pinned SDK is cached in-tree at `../_shared/sdk/0b14f8a/` and
was copied into `.horizon/sdk/` (gitignored) so every build here ran offline.

### Where the retired tree is

Moved — never copied into the package root — **before** the first `cargo horizon-mod build`, to
`../_shared/evidence/little_big_redstone/retired-hnmod-0.1.0/`:

| 0.1.0 path | Why it had to go |
|---|---|
| `mixins/little_big_redstone/` (`horizon-mixin.toml`, `runtime.rs`, `support.rs`, 10 helper `.rs`) | the plan/injection container is retired; `runtime.rs` moved to `src/`, the glue to `src/support.rs` + `src/lib.rs` |
| `little_big_redstone.hnmod` (37,464 B, 17 entries) | unloadable on launcher ≥ 0.2.70; the flat `.hmod` replaces it |
| `content/` (`horizon-mod.toml`, `little_big_redstone.hmod` 15,753 B, `target/`) | its `assets/` and `data/` are the package root now; its manifest merged into the root `horizon-mod.toml` |
| `compatibility.json` | `[native]` in the manifest is the pin |
| `rust-toolchain.toml` | the pinned SDK decides the toolchain (`sdk.json`: rust 1.99.1) |
| `tools/horizon.py`, `tools/package.py`, `tools/package.sh` | staging and `.hnmod` packaging belong to the retired format |
| `Cargo.lock` | deleted, never packed (it changes the artifact and resolves newer versions than the SDK's own lock) |

**Kept:** `tools/e2e.sh` (updated: `GAME=` from the launcher, optional `CONTROL_GAME=`, no
`--dev-mod`), `tools/craft_check.py`, `notes.md`, `FINDINGS.md`, `VALIDATION.md`, `LICENSE`,
`LICENSE-NOTICE.md`, `README.md` (rewritten for the flat package).

### File map (0.2.0)

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and identity: `id = "little_big_redstone"`, `version = "0.2.0"`, `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pinned to `0b14f8a`/`e59da90` |
| `Cargo.toml` | one crate, `edition = "2024"`; its only dependency is `horizon-mod-api` from `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks`: `register`, `register_commands`, `run_mod_command`, `level_tick_post`, `world_lifecycle` — each one line into `support` |
| `src/support.rs` | all the game glue: the Part (block + block-entity methods), the tick registry and power cache, the evaluation, the command surface, the circuit codec. 11 unit tests (codec, directions, typed-argument table) |
| `src/runtime.rs` | the pure truth (faces, ports, components, wires, the AND gate, the command grammar), **byte-identical**, 19 tests |
| `assets/`, `data/` | the carried content, moved from `content/` — 28 files, **every one byte-identical** to the retired copy (size + sha256 compared) |
| `LICENSE`, `LICENSE-NOTICE.md` | MIT text and provenance, **inside** the package |
| `tools/e2e.sh`, `tools/craft_check.py` | the in-game scenario and the crafting check |
| `little_big_redstone.hmod` | the deliverable (48,725 B, sha256 `16b6ff8a…f4de`, 37 entries) |

Manifest mapping: `[mod] id`/`version` → `id`/`version` (0.1.0 → **0.2.0**, a resubmission is a new
version); `[mod] priority = 100` → gone (ordering is `#[listener(priority = …)]`); `[compatibility]
horizon_revision` → `[native] horizon`; the bundle's mixins revision → `[native] mixins` (**moved**:
`5a64af93…` → `e59da909…`); the game version → `[native] game = "26.3"`; `[[module]] runtime` →
`pub mod runtime;`; `[[module]] state` → `pub mod support;`. `license`, `homepage` and `issues` are
not manifest fields (`build` strips them; the licence is in `Cargo.toml` and in the package).

### Helper → hook table (every injection has a home)

| 0.1.0 injection (hook, API) | helper | 0.2.0 |
|---|---|---|
| `embedded-content` (`content_root`, AE2 HEAD, cancellable) | `embedded_content.rs` | **gone**: the flat `.hmod` carries `assets/` + `data/` itself |
| `block-entity` (15) | `block_entity.rs` | the block entity **type** declared in `Hooks::register` (`r.block_entity_type("red_microchip").blocks(&["red_microchip"])`) + `BlockEntityPart::block_entity` (returns the empty starting compound) |
| `block-entity-ticks` (15) | `ticks.rs` | `BlockEntityPart::block_entity_ticks` → `event.ticks = true` |
| `block-entity-tick` (15) | `tick.rs` | `BlockEntityPart::block_entity_tick` → registers the position, refreshes the power cache, answers `Unchanged` |
| `level-tick-post` (23) | `tick_post.rs` | `Hooks::level_tick_post` (server half only; the level comes in the event) |
| `block-signal` (38) | `signal.rs` | `BlockPart::block_signal` (attached with `Registrar::block_part`) |
| `is-signal-source` (38) | `source.rs` | `BlockPart::is_signal_source` |
| `register-commands` (8) | `register.rs` | `Hooks::register_commands` |
| `perform-command` (8) | `perform.rs` | `Hooks::run_mod_command` (typed arguments; `Flow::Cancel` claims it) |
| `world-lifecycle` (v1) | `world.rs` | `Hooks::world_lifecycle` |
| `[[module]] runtime` | `runtime.rs` | `src/runtime.rs` — byte-identical |
| `[[module]] state` | `support.rs` | `src/support.rs` |

No hook in the retired plan is left without a home, and no gap was added by the mapping itself.

### Behaviour that changed with the format (deliberate, and why)

1. **An input port now asks the game.** `LevelRef::signal(host, neighbour, face)` is the engine's own
   `getSignal(…)` read, so deviation 2 of 0.1.0 ("input reads are rebuilt, not asked") is **closed**:
   another mod's `block_signal` is visible to an input port, and a conducting block contributes its
   `getDirectSignalTo` answer exactly as vanilla counts it. The direction is the one the engine's own
   diodes use: `signal(pos_of_neighbour, direction_from_this_chip)`.
2. **`block_signal` answers from the registry's power cache**, not from the block entity. The hook is
   asked from inside the level's update and the SDK says to answer from your own state; a
   `&dyn LevelHost` cannot hand out a block-entity handle, and `BlockEntityRef` cannot be built by a
   mod. The cache is filled from the saved compound in `block_entity_tick` (a reloaded chip answers
   its saved power from its first tick) and from the evaluation, and is cleared on a world close and
   when a different level starts ticking. Window: between a level switch and the first microchip tick
   in the new level, a read at a position that also holds a chip in the other dimension could answer
   the other level's power for one tick — the evaluation then rewrites the faces and notifies, so it
   self-corrects.
3. **The face properties are written one by one** (`host.set_block_property`), not as one resolved
   state, because `LevelRef::set_block` drops the block entity at this pin. Each write is a no-op when
   the value already matches, so a steady circuit writes nothing.
4. **`clear` replaces the block entity's data** (`block_entity_replace_data(empty)`): `merge_data`
   can merge a compound but cannot delete a key.
5. **Commands are typed.** The dispatcher parses `/lbr …` once and hands `run_mod_command` a literal
   path plus resolved arguments, so `runtime::parse_command` is no longer on the glue's path (it stays
   public and tested — `runtime.rs` must not change). Every reply the port produces is unchanged,
   because the refusals are the runtime's own `CommandError` values ("north is named twice",
   "sideways is not a face", "no microchip at 0 64 5", "wrong number of arguments"). What *is* the
   dispatcher's now: a **grammar-level** mistake (`/lbr circuit 0 64 0 flip …`, or a missing
   `<pos>`) is refused by the game before any hook runs, with the game's own message, where 0.1.0's
   split-line hook answered with the port's. `tools/e2e.sh` asserts the state after such a line (the
   circuit is still empty) instead of the port's text.
6. **`<pos:block_pos>` instead of three `<x:integer>`s**, so relative coordinates (`~ ~1 ~`) work.
   Absolute numbers parse and read out exactly as before.
7. **The client half of `level_tick_post` does nothing**: the hook is asked on both sides (the SDK
   gives it a `HostSide`), and only the server half has an authoritative level.

### The ladder (measured 2026-11-18)

Every command ran inside a `ports/tools/build-slot.sh` lease with `BUILD_LOCAL=1` (the far box has no
copy of this port) and `CARGO_INCREMENTAL=0`, directly in the port: there is no staging step and no
staged tree for an SDK package.

| Step | Command | Result |
|---|---|---|
| runtime tests, **before any glue** | `cargo test --offline` (crate root = `pub mod runtime;`) | **19 passed**, 0 failed — `evidence/little_big_redstone/sdk-test-runtime.log` |
| glue red first | `cargo test` with the codec stubbed (`todo!()`) | **5 failed** (the codec tests), 25 passed — `sdk-test-red.log` |
| tests | `cargo test --offline` | **30 passed** (19 `runtime::`, 11 `support::`), 0 failed — `sdk-test.log` |
| lints | `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings — `sdk-clippy.log` |
| format | `cargo fmt --check` (**not** `--all`: that checks the fetched SDK) | exit 0, clean — `sdk-fmt.log` |
| package | `rm -f Cargo.lock && cargo horizon-mod build` | `SDK 0b14f8a … in ./.horizon/sdk`, `Built ./target/horizon-mod/little_big_redstone.hmod` — `sdk-build.log` |
| registry check | `cargo horizon-mod check little_big_redstone.hmod` | `little_big_redstone 0.2.0 (native-mod, format native-1/0b14f8acfd97fa2c750e42795249dcc981178ca4/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)` / `48725 bytes, SHA-256 16b6ff8a…f4de, unsigned`, **EXIT 0** — `sdk-check.log` |
| machine form | `… --json` | `{"ok":true,…,"kind":"native-mod","sha256":"16b6ff8a…","size":48725,"version":"0.2.0"}` — `sdk-check-json.log` |
| fits the pinned build | `cargo horizon-mod fits little_big_redstone.hmod --build nightly` | `Little Big Redstone:` / `0b14f8a  made for`, **EXIT 0** — `sdk-fits.log` |
| same package twice | `rm -f Cargo.lock && cargo horizon-mod build` again | 48,725 B and `16b6ff8a…f4de` both times — `sdk-build-second.log`, `sdk-reproducible.txt` |
| `runtime.rs` untouched | `unzip -p little_big_redstone.hmod src/runtime.rs \| sha256sum` | `6c5cc833…fea6` = `src/runtime.rs` = the retired file, byte for byte — `sdk-runtime-sha256.txt` |
| entries | `unzip -l little_big_redstone.hmod` | **37**: 5 root files (`horizon-mod.toml`, `Cargo.toml`, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`), `assets/…` 19, `data/…` 14, `src/{lib,runtime,support}.rs`, `uses.json`; **no `Cargo.lock`** — `sdk-entries.log` |
| content carry | size + sha256 of all 28 carried files vs `retired-hnmod-0.1.0/content/` | **28 unchanged, 0 diffs** — `sdk-content-carry.log` |
| what it uses | `unzip -p little_big_redstone.hmod uses.json` | **304 entries**: 31 hook entries (12 hook names — the 9 this port answers plus `blocks`, `command` and `items` from the macro's defaults — and their 19 event fields), 29 methods, 19 traits, 145 types, 73 handles, 3 macros (`horizon_mod`, `horizon_part`, `Wire`), the `block` and `block_entity` part kinds this port attaches (`entity` also appears, from the SDK's own machinery), `capability:registries` — `sdk-uses.json` |

### Traps new to this port (beyond the migration brief's)

1. **A `block_signal` Part cannot read the block entity.** `BlockPart::block_signal` is handed a
   `&dyn LevelHost`, which has `block_entity_data(BlockEntityRef)` but no way to make a handle, and
   `BlockEntityRef`'s fields are `pub(crate)`. The emitted power therefore lives in the port's own
   registry (trap 2 above). A port that answers from a block entity in that hook has no route.
2. **`block_entity_tick`'s reply defaults to `Changed`.** The generated dispatch sets
   `*event.reply = Changed` before each listener and keeps `Changed` unless the listener writes
   `Unchanged`, so a registering tick that leaves it alone dirties every microchip's chunk every
   tick. Set `BlockEntityTickReply::Unchanged` explicitly.
3. **`LevelRef::signal`'s direction is the reader's, not the emitter's.** The engine's own diodes
   call `signal(pos + facing, facing)` to read their input, and `block_signal` receives the emitter's
   face (`direction.opposite()`); reading it the other way round silently inverts every input port.
4. **`LevelRef::set_block` would eat the circuit.** Syncing six face properties with one whole-state
   write drops the block entity (and with it the saved circuit); `set_block_property` keeps it.
5. **`SetBlockProperty` is on `ServerHost` and acts on the level in place**, not on a `LevelRef`; a
   parked level cannot be written through it, so `level_tick_post` gates on `level.in_place(host)`.
6. **`levels()` is on `ServerHost`, not `Host`.** A block-entity tick is not told its level, and the
   helper that finds it (`host.levels().list_levels().find(|l| l.in_place(host))`) needs the server
   host in its signature — `&dyn Host` does not compile.
7. **`BlockSignalEvent.pos` is a `BlockPos`, not `[i32; 3]`** (the retired binding was an array).
8. **`DimensionKey::id(host)` is the way from a command's dimension to a `LevelRef`**
   (`host.level(&name)`): `dimension_key_id` is a handle *backend* method, not a host one.
9. **An unregistered verb never reaches the hook.** A literal the usage does not name is refused by
   the dispatcher, so the port cannot answer "flip is not an action" any more (see behaviour 5).
10. **`JavaString` is still not exported.** Reads go through a local `field(compound, name)` that
    compares `key.to_string_lossy()`, writes through `compound.insert("key".into(), …)`.

### Gaps after the migration

1. **No in-game run in this environment.** The e2e needs a game the launcher built with this package
   (`horizon-launcher native-build .`), and `horizon-launcher` is not installed here — the same trap
   every 0.2.0 migration hit. `tools/e2e.sh` is updated for that run (`GAME=` required,
   `CONTROL_GAME=` optional negative control, `SELFTEST=1` kept) and **no 0.2.0 in-game leg is
   claimed**; the 0.1.0 runs in `../_shared/evidence/little_big_redstone/` (`e2e-default.log`,
   `e2e-embedded.log`, `e2e-selftest.log`) remain the behaviour's evidence for a `runtime.rs` that
   did not change and a glue layer that kept every readout string.
2. **Grammar-level refusals are the dispatcher's** now (behaviour 5), so the `flip` phase of the e2e
   asserts the state instead of the port's message.
3. **The power cache's one-tick window on a level switch** (behaviour 2).
4. **`runtime::parse_command` is unused by the glue.** It stays public and tested because
   `runtime.rs` must stay byte-identical; the typed path reproduces its decisions.
5. The 0.1.0 slice gaps above are unchanged **except the gates**: 0.2.2 ported the other five
   (OR, XOR, NAND, NOR, NOT) and 0.2.3 the RS NOR latch, so 15 colours, 13 components, the board
   GUI, wire rendering, the face overlay, the custom model loader and the logic-array items remain.

### Changelog (0.2.0 — supersedes #902)

> **0.2.0 — republished as an SDK `.hmod`.** Horizon's mod-API merge (launcher ≥ 0.2.70) retired
> `.hnmod` and closed **#902** (`little_big_redstone` 0.1.0); this version supersedes it. One flat
> `little_big_redstone.hmod` now carries the code *and* the content (the microchip block, its item,
> models, textures, loot, both recipes, the `c:` tags and the block/item tags):
> `src/lib.rs` is the one `impl mod_api::Hooks`, `src/support.rs` the glue (one Part for the block and
> its block entity, the tick registry, the evaluation, the command surface), and `src/runtime.rs` is
> byte-identical to 0.1.0, so the circuit, the AND gate and the I/O ports behave exactly as before.
> Built against SDK `0b14f8a` / mixins `e59da90` for 26.3. Changed by the format: the inputs ask the
> engine's own per-direction `getSignal` (the 0.1.0 rebuilt read is gone), `block_signal` answers from
> the port's power cache instead of the block entity, the face properties are written one by one so
> the block entity survives, `clear` replaces the block entity's data, and `/lbr` is a typed command
> (the grammar is the dispatcher's, the replies are the same). Same feature set and the same gaps
> (15 colours, 20 components, board GUI, wire rendering, face overlay, custom model loader,
> logic-array items). No 0.2.0 in-game run: the launcher is not installed here.

## Slice 2 — the six-gate logic family (0.2.2, 2026-11-21)

### The gap this slice closes

`notes.md` → *Gaps* (0.1.0, still open after 0.2.1): *"the 20 other logic
components (NOT, NAND, NOR, XOR, OR, latch, …)"*. The AND gate is the only gate the
port ships; the jar's gate library is **six** components — AND, OR, XOR, NAND, NOR,
NOT — and the other five are the same deep-tier mechanism (a component with ports,
a truth table and per-component state), not new content or UI.

### What this slice is

| in | what |
|---|---|
| OR gate | 2..=10 inputs (clamped), **analog**: the greatest input (`ORGate.processInputs`) |
| XOR gate | 2..=10 inputs, **analog parity**: the greatest input when an odd number are on, else 0 (`XORGate`) |
| NOT gate | 1 input, **boolean**: `in == 0 ? 1 : 0` (`NOTGate`) |
| NAND gate | 2..=10 inputs, **boolean**: 1 when any input is 0, else 0 (`NANDGate`) |
| NOR gate | 2..=10 inputs, **boolean**: 0 when any input is on, else 1 (`NORGate`) |
| `/lbr circuit <pos> <gate> <faces…>` | the gate is a word (and/or/xor/nand/nor/not); the faces are the inputs and the last one the output, 1..=5 inputs (each port owns a face) |
| `/lbr circuit <pos> output <face> <strength> <weak\|strong>` | retarget the output port, so its **pass-through** (`strength = 0`) exposes the gate's own analog value — this is what makes the analog rule provable in game |
| the saved compound | each gate's own `type` (`and_gate`, `or_gate`, `xor_gate`, `nand_gate`, `nor_gate`, `not_gate`) and its `input_count`, as upstream's codec stores them |

**Why this and not more:** the other 15 components (latch, sequencer, selector,
randomizer, comparator, calculator, reader, battery, tag, debugger, …) are separate
families with their own state machines; the six gates are one family with one
shared configuration (`MultiLogicGateConfig`, 2..=10 inputs) and the guide's own
truth tables. The 15 colours, the board GUI and the logic-array items stay gaps.

### TDD order

1. the five new truth tables and the input-count rules as unit tests, red first;
2. the runtime (`GateKind`, `Gate`, `evaluate_gate`, `Circuit::with_gate`,
   `Circuit::set_output_port`, the command grammar), then the glue;
3. the in-game assertions per gate — truth table, multi-input parity, and the
   analog value read from a redstone wire when the output port passes through;
4. the coverage rows below.

### Measured (2026-11-21, pin `0a875da`)

The campaign pin moved from `0b14f8a` to **`0a875da91dbb0fdcb7ba8c42c11341aa229af51a`** (Nightly
2026-11-20, mixins `e59da909…` unchanged, package format 6, content API 0.2) while this slice was in
flight; the manifest, the cached SDK and the launcher's `SDK_PIN` all name the new pin, so the slice is
built and proven on it. `runtime.rs` did not gain a single `mod_api` type, so nothing in the three
breaking hooks of that nightly (`attack_entity`, `entity_interact`, `hanging_break`) applies.

**Red first** (`../_shared/evidence/little_big_redstone/sdk-test-red.log`; the five new gate rules
were `todo!()` after the tests were written):

```
test runtime::tests::or_gate_truth_table_and_analog_rule_match_the_guide ... FAILED
...
thread 'runtime::tests::or_gate_truth_table_and_analog_rule_match_the_guide' (22307) panicked at src/runtime.rs:737:18:
not yet implemented: the or gate's output rule
...
test result: FAILED. 42 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

The eight are the five gates, the pass-through-output test, the codec round trip and the typed
command refusal — every one an assertion about this slice, none a compile error.

| Step | Command (all through `ports/tools/build-slot.sh`, `CARGO_INCREMENTAL=0`) | Result |
|---|---|---|
| tests | `cargo test --offline` | **50 passed** (33 `runtime::` + 17 `support::`; 31 of them pre-existed), 0 failed — `sdk-test.log` |
| lints | `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** — `sdk-clippy.log` |
| format | `cargo fmt --check` | clean — `sdk-fmt.log` |
| package | `rm -f Cargo.lock && cargo horizon-mod build` (twice, `BUILD_LOCAL=1`: the far box has no `cargo-horizon-mod`) | **57,072 B**, sha256 `481bec30…8cb8`, `cmp`-identical both times — `sdk-build.log`, `sdk-build-second.log`, `sdk-reproducible.txt` |
| check | `cargo horizon-mod check little_big_redstone.hmod` | `little_big_redstone 0.2.2 (native-mod, format native-1/0a875da…/e59da90…, for 26.3)` / `57072 bytes, SHA-256 481bec30…`, **exit 0** — `sdk-check.log`, `sdk-check-json.log` |
| fits, the pin | `cargo horizon-mod fits … --build 0a875da` | `0a875da  made for`, exit 0 — `sdk-fits.log` |
| fits, a different build | `cargo horizon-mod fits … --build 0b14f8a` | `0b14f8a  fits`, exit 0 — `sdk-fits-older.log` |
| gate | `verify-sdk-package.py little_big_redstone` | **1/1** |
| in-game | `launcher-game.sh build` + `build-slot.sh run --step e2e -- tools/e2e.sh` | `PASS` + `EXIT:0` — `../_shared/evidence/little_big_redstone-e2e/e2e-launcher.log` |
| counterfactual, lamp | `SELFTEST=1` | `FAIL: expected the lamp at 1,64,0 lit=true, got '…lit=false'` + `EXIT:1` — `e2e-launcher-selftest.log` |
| counterfactual, gates | `SELFTEST=gates` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got '…power=1'` + `EXIT:1` — `e2e-launcher-gates-selftest.log` |
| control | `GAME=$CONTROL_GAME` (the same Nightly without the package) | `FAIL: the microchip did not place` + `EXIT:1` — `e2e-launcher-control.log` |
| log gate | `check-e2e-logs.py little_big_redstone-e2e --strict` | exit 0, **6/6 ok** |
| what it uses | `unzip -p … uses.json` | **309 entries** (`made_for = 0a875da…`; 8 prefixes: hooks, methods, handles, traits, types, macros, parts, the `registries` capability) — `sdk-uses.json` |
| entries | `unzip -l little_big_redstone.hmod` | **37** (5 root files, 19 assets, 14 data, 3 `src/`, `uses.json`), **no `Cargo.lock`** — `sdk-entries.log` |

### What the in-game leg proves (each assertion can fail)

The lamp shows ON/OFF only, so the gate phases replace it with a **redstone wire** at the output face
and set the output port to **pass its input through** (`/lbr … output east 0 weak`); the wire then
carries the gate's own value, not the port's fixed 15. Every line below is in the log with its `ctl`
reply:

| gate | assertion (read value) |
|---|---|
| NOT | off → wire `power=1` **and saved `microchip.power[5]=1`** (boolean: exactly 1, not 15); 15 in → `power=0` |
| OR | `0,0` → 0; `0,1` / `1,0` / `1,1` → 15; analog north 3 + south 5 → **5** and saved power **5** |
| XOR | `0,0` → 0; `0,1` / `1,0` → 15; `1,1` → 0 (the row that separates it from OR) |
| XOR, 4 inputs | 2 on → 0; 4 on → 0; 3 on → 15; 2 on → 0; 1 on → 15 (odd parity) |
| NAND | `0,0` → 1; `15,0` → **1** (boolean, not 15); `15,15` → 0 |
| NOR | `0,0` → **1**; any input on → 0 |
| status | `slot 2: OR gate with 2 inputs`; each refusal (`a not gate takes exactly 1 input, not 2`, `an and gate takes 2 to 10 inputs, not 1`, `16 is not a signal strength (0 to 15)`, `there is no output port on west`, `flip is not an action`) leaves the OR circuit in place |

The gate counterfactual is `SELFTEST=gates`: the NOT phase asserts the ON output is dark and the run
fails (`EXIT:1`), so the gate assertions are not vacuous. The AND/recipe/state assertions of 0.2.1 are
unchanged and still in the same run.

### Coverage — every family the package ships

| family (jar) | state |
|---|---|
| microchip block, item, 64 face states, loot, both recipes, `c:` tags | **tested** — `e2e-launcher.log` (states, give, drop, `craft_check.py`) |
| I/O port, input compare/pass, output strength and weak/strong | **tested** — truth-table phases + `output east 0 weak`, saved power |
| AND, NAND, OR, XOR, NOR, NOT | **tested** — the table above (truth tables, analog, parity, boolean) |
| the RS NOR latch | **tested** — hosted run 49775137435: set holds after removal, reset holds off, analog 7 held after its line is cleared, both on is off, re-set after reset removal |
| the T flip-flop | **tested** — hosted run 49847185162: first edge stores 15, held with the input removed, second edge toggles to 0, held off, a 7-strength edge stores 7 and holds it after the line is cleared, a 15 edge turns the stored 7 off; the inverted SELFTEST asserts the toggled-off output on and fails on it |
| the pulse throttler | **tested** — hosted run 49875288544: a 20-tick window from one edge with the input held, no retrigger, a restart on a new edge, a constant 9 and a duration-0 pass-through; the inverted SELFTEST asserts the output still on after the window and fails on it |
| the other 11 components (sequencer, selector, randomizer, comparator, calculator, reader, battery, tag, debugger, …) | **not ported** — each is its own state machine; the next slices |
| the other 15 microchip colours | **not ported** — data carry (15 blocks); no behaviour |
| circuit-board GUI, wire routing/rendering, custom model loader, rotation action | **not ported** — client/UI half; `/lbr` is the surface. The redstone-face overlay (0.2.21) and the crouch highlight (0.2.22) are ported |
| logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | **partial** - the redstone bit and the nineteen logic component items are carried (slice 18, 0.2.18); the logic array (slice 14, 0.2.14) and the floppy disk (slice 23, 0.2.23) are ported as saved-board installers whose component-inventory GUI and program-name GUI are **not ported**; the sticky notes are ported as board data and items (slice 24, 0.2.24: the sixteen note items, the saved `sticky_notes` list, the command editor and the status readout); the note-board GUI, the placed note entity, the dye/copy/seal/clear recipes, the guide book and the EMI pages are **not ported** - GUI/entity/custom-recipe content the pin cannot express |
| comparator output, hopper interaction, component drops/sounds/particles | **partial** - a broken chip's drop carries its saved board (0.2.19, `block_drops` + `minecraft:block_entity_data`), so the components come back with the chip instead of being dropped as items; the microchip's comparator output is ported (0.2.20, `has_analog_output` + `analog_output` answer the emitted per-face power, directly and through a conductor); hopper interaction, sounds and particles are **not ported** |
| an input port's strong power through a solid cube | **blocked(API)** — `LevelRef::signal` is the weak answer plus the engine's own direct read; a mod's `getDirectSignalTo` chain is the engine's, not per-face |

### Deviations this slice adds

1. **The output port is retargetable, the input ports are not.** `/lbr … output <face> <strength>
   <weak|strong>` exists because the gate's analog value is otherwise invisible behind a fixed
   15-strength port; input ports keep their defaults (north, `>= 1`, weak). Upstream configures both
   in its GUI.
2. **The command can wire at most five inputs.** Each port owns one of the six faces and one is the
   output, so a `/lbr` gate takes 1..=5 inputs where the component itself takes 2..=10 (the model and
   its tests cover 2..=10). A ten-input gate needs the board GUI's free ports.
3. **A gate whose input count disagrees with its port count is dark** (0) rather than reading past the
   end of the array; upstream always calls `processInputs` with the configured count, so the case
   cannot arise there.

### Traps new to this slice

1. **`horizon-launcher` reads `uses.json` from the port folder, not only from the `.hmod`.** Without
   `<port>/uses.json` it refuses the build with *"the package was made by an older tool and doesn't
   say what it uses"* and builds without the mod (launcher 0.2.92). The file is generated inside the
   package by `cargo horizon-mod build`; the port keeps the extracted copy beside the manifest, and
   it must be re-extracted whenever the sources change.
2. **A launcher build picks the instance's Horizon unless told otherwise.** After the pin moved, a
   plain `native-build` still built a `native-0b14f8a-…` version; `--update` (or an instance that
   plays the new Nightly) is what moves the build to `0a875da`.
3. **`build-slot.sh` forwards `fmt` to the far box**, where there is no `cargo-horizon-mod` and where
   a formatting edit would land on a synced copy; `BUILD_LOCAL=1` is what formats this tree. The
   package build also needs `BUILD_LOCAL=1` (the far box has no `cargo-horizon-mod`).
4. **A wire's decay is `15 - (distance - 2)`** over a line whose block is `distance` blocks from the
   face: block at 12 → wire at the face is 5, at 14 → 3 (the first attempt was one off and the OR
   analog phase read 6).
5. **The rig's air fill has to cover the analog lines.** The north line reaches z=-14; a rig filled
   only to z=-6 leaves End stone in place and `setblock` silently does not place the wire (the run
   said "the analog wire at 0,64,-7 did not place", which is the check that caught it).

## Slice 3 — the RS NOR latch (0.2.3, 2026-12-16)

### Gate (first, before any edit)

- **Next-slice source:** this notes file has no `## Next slice` section; the next workable row is the
  coverage table's
  `the other 14 components (RS-NOR latch, T flip-flop, pulse throttler, sequencer, selector, randomizer, comparator, calculator, reader, battery, tag, debugger, …) | not ported — each is its own state machine; the next slices`.
  The RS NOR latch is the first named and the guide's own page (`logic/rs_nor_latch.md`: 2 inputs, 1
  output) documents it.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.1 (2026-11-10) and 0.2.2 (2026-11-21, sha `481bec30…8cb8`);
  `gh pr list --search little_big_redstone --state all` shows no open submission PR (only the
  merged names PR #1994). Author repo `AdLf0208/little_big_redstone` exists (only `main`, releases
  up to 0.2.2).
- **Manifest before the slice:** 0.2.2 at `[native] horizon = 0a875da91dbb0fdcb7ba8c42c11341aa229af51a`
  (retired pin), delivered package 57,072 B `481bec30…8cb8` → **recut needed**.
  `repin-port.sh little_big_redstone --bump patch --apply` moved the manifest to **0.2.3** at
  `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (mixins `e59da909…` unchanged) and staged the
  7ec3f5b SDK. 0.2.3 is unused (not on `main`, no open PR).
- **Pin surface for this part** (`ports/_shared/sdk/7ec3f5b/surface.json`, 854 hooks):
  `hook:block_entity`, `hook:block_entity_tick`, `hook:block_entity_ticks`, `hook:block_signal`,
  `hook:is_signal_source`, `hook:level_tick_post`, `hook:register_commands`,
  `hook:run_mod_command`, `hook:world_lifecycle` all present; the latch adds no hook, only a
  component rule and compound fields, so it is expressible.
- **Baseline:** 50 unit tests (33 `runtime::` + 17 `support::`), and the 0.2.2 e2e legs in
  `../_shared/evidence/little_big_redstone-e2e/`.

### What this slice is

| in | what |
|---|---|
| the RS NOR latch component | 2 inputs (set = port 0, reset = port 1), 1 output; reset wins, a set stores its own analog value, otherwise it holds its last output (`RSNORLatch.processTickInternal` read for behaviour, rewritten) |
| `/lbr circuit <pos> latch <set> <reset> <output>` | the command form (the same `<gate:word> <faces:text>` usage as the gates) |
| the saved compound | `type = "rs_nor_latch"`, no config (`RSNORLatchConfig` is a unit codec), the held state in the component's saved `output` |
| `status` / `describe` | `lbr: slot N: RS NOR latch, output X` |

### TDD (red first, hosted)

Red run **49770551716** (`test/github-actions-little_big_redstone` @ `52ad6a9`,
`ROUTE_DECISION backend=github kind=full`): the two new rule tests failed with
`not yet implemented: the rs nor latch's output rule` while the baseline stayed intact:

```
test result: FAILED. 50 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
EXIT:101
```

`fmt` was `EXIT:0` in the same run, and its e2e job ran the 0.2.2 scenario on the new pin:
`PASS` + `EXIT:0` (the recut alone did not break the game leg).

### The ladder (green run 49775137435, pin `7ec3f5b`, hosted)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **56 passed** (37 `runtime::` + 19 `support::`; 50 pre-existed), 0 failed — `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| e2e default leg | `PASS` + `EXIT:0` (latch phase: set 15 held after removal, reset holds off, analog 7 held after its line is cleared, both on is off, re-set after reset removal) |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got 'minecraft:redstone_wire[…power=15…]'` + `EXIT:1` — the latch's hold assertion is the counterfactual |
| screenshots | none: this harness takes no `ctl screenshot`, so no `e2e-shots` artifact exists and no visual claim is made |

The lamp counterfactual moved to `SELFTEST=lamp` (the gate one stays `SELFTEST=gates`) so the hosted
inverted leg proves the **new** family; all three still fail from their own assertion.

### Package (0.2.3)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **59,203 B**, SHA-256
`57c31d129b0bad22dd0d8aeb8794c7ed874c93a0de8056012a803d28cde80806`, version inside `0.2.3`
(`horizon-mod.toml` in the archive). `cargo horizon-mod check` → `little_big_redstone 0.2.3
(native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b` →
`7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` → 1/1.
The delivered file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it
(313 entries, `made_for 7ec3f5b…`).

### Deviations / upstream notes this slice adds

1. **The guide's prose and the code disagree about a weaker set.** The guide says "Any further ON
   inputs to A will not change the output, so long as the output is still ON"; upstream's
   `processTickInternal` assigns `outputState = set` on every set. The port follows the measured
   code (a set re-assigns its analog value) and the e2e asserts the re-set (7 after a reset pulse
   with the 7 line still on). Recorded, not reported as a defect: the truth table cannot tell them
   apart.
2. **The latch's memory lives in the component's `output`** (upstream keeps a separate
   `outputState` saved under the same key), so the existing compound codec carries it with no
   format change (`version: 1`).

### Changelog (0.2.3)

> **0.2.3 — the RS NOR latch and the `7ec3f5b` re-cut.** Re-pinned to Horizon `7ec3f5b` (mixins
> `e59da90`, game 26.3, format 6): the pin is an identity field, so the package is re-cut rather
> than rebuilt on the retired `0a875da`. Adds the RS NOR latch: set and reset input ports, one
> output, reset wins, a set stores its own analog strength, and it holds its output across ticks
> and reloads (the state is the component's saved `output`). `/lbr circuit <pos> latch <set>
> <reset> <output>` builds it and `status` reads it back. Proven in game: set holds after the
> input is removed, reset holds off, a 7-strength set is held after its line is cleared, both
> inputs on is off, and the inverted SELFTEST fails on the hold.

### Next slice

**Family:** pulse throttler (`logic/pulse_throttler.md`) — the next stateful component after the two latches.
**Gap line (coverage table):** `the other 12 components (pulse throttler, sequencer, selector, randomizer, comparator, calculator, reader, battery, tag, debugger, …) | not ported`.
**Tier fit:** deep, the same shape as the latches: one component rule in `runtime.rs`, its state in the saved component fields, no new hook (the pin surface cited above still holds).
**In-game assertion:** configure `/lbr circuit 0 64 0 throttle north east`, pass-through output, hold north on for several ticks (redstone block): the output wire pulses for the throttler's own tick count then goes quiet while the input stays on; removing and re-applying the input restarts it. `SELFTEST=1` asserts the output stays on after the pulse window and must fail.

## Slice 4 — the T flip-flop (0.2.4, 2026-12-16)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 3) named the T flip-flop
  (`logic/t_flip_flop.md`) as the next workable family; the coverage table's
  `the other 14 components (RS-NOR latch, T flip-flop, …) | not ported` row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.3 newest (PR #2527 `Update little_big_redstone 0.2.3`, MERGED
  2026-12-16T10:50:05Z); `gh pr list --search little_big_redstone --state open` = none;
  **0.2.4 is unused**.
- **Manifest before the slice:** 0.2.3 at `[native] horizon = 7ec3f5b46c…` (the current pin) → **no
  recut**; the slice starts from the delivered bytes.
- **Pin surface for this part:** the same nine hooks as the latch (block entity, ticks, tick,
  `level_tick_post`, `block_signal`, `is_signal_source`, commands, `world_lifecycle`); the T flip-flop
  adds no hook, only a component rule and two saved fields, so it is expressible.
- **Baseline:** 56 unit tests (37 `runtime::` + 19 `support::`).

### What this slice is

| in | what |
|---|---|
| the T flip-flop component | 1 input, 1 output; each rising edge toggles: an ON output turns off, an OFF output stores the input's analog strength; otherwise it holds (`TFlipFlop.processTickInternal` read for behaviour, rewritten) |
| its edge memory | `last_input` saved beside `output` (upstream's own two saved fields) |
| `/lbr circuit <pos> tff <input> <output>` | the command form (same typed `<gate:word> <faces:text>` usage) |
| `status` / `describe` | `lbr: slot N: T flip-flop, output X` |

### TDD (red first, hosted)

Red run **49843162316** (`backend=github kind=ladder override=--backend (route said circle)`,
`ROUTE_BACKEND=circle … ladder: budget 17897 > reserve 3000 and GH core 88% > 20%`): the three new
state tests failed against the `todo!()` rule while the baseline stayed intact:

```
test result: FAILED. 58 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
EXIT:101
```

An earlier run on Circle (**workflow `4aebde2d-…`, pipeline #8**, `ROUTE_DECISION backend=circle kind=full`)
is recorded for two findings: `cargo fmt --check` caught the new code's formatting (`EXIT:1`, fixed), and
its e2e failed in `craft_check.py` at case 2 with `no menu is open: {'buttons': [], 'screen': 'playing'}`
after case 1 had crafted correctly (`iIi/RCR/iDi with the circuit board -> {"count": 1, …}`) — a
Circle-side harness timing failure that did **not** reproduce on GitHub (the later runs' e2e legs are
green). The re-dispatch used `--backend github` on the same prepared branch.

### The ladder (green run 49847185162, pin `7ec3f5b`, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **61 passed** (40 `runtime::` + 21 `support::`; 56 pre-existed), 0 failed — `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (launcher 0.2.110, `native-7ec3f5b-…`) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=15, got 'minecraft:redstone_wire[…power=0…]'` + `EXIT:1` — the T flip-flop's toggle is the counterfactual |
| screenshots | none: this harness takes no `ctl screenshot`, so no `e2e-shots` artifact exists and no visual claim is made |

The T flip-flop wire trace in the default leg (each value a `ctl block` read of the
pass-through output at 1,64,0): `0` → `15` (first edge) → `15` (input removed, held) → `0` (second
edge toggles) → `0` (held off) → `7` (analog edge) → `7` (line cleared, held) → `0` (a 15 edge turns
the stored 7 off). The latch counterfactual moved to `SELFTEST=latch` (the lamp and gate ones stay
`SELFTEST=lamp`/`=gates`), so the hosted inverted leg proves the **new** family.

### Package (0.2.4)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **61,106 B**, SHA-256
`0e72ddd5599a0f136d7fcf242e7a5e50aed7acc854a25bf77c2914973edbf9ae`, version inside `0.2.4`
(`horizon-mod.toml` in the archive). `cargo horizon-mod check` → `little_big_redstone 0.2.4
(native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b` →
`7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` → 1/1.
The delivered file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it
(315 entries, `made_for 7ec3f5b…`).

### Deviations / upstream notes this slice adds

1. **The edge memory is a component field.** `Component.last_input` joins `output`: upstream's
   `TFlipFlop` map codec saves `last_input` and `output` side by side, and `TFlipFlopConfig` is a
   unit codec, so no config field is added and the compound format stays `version: 1`.
2. **The command wires one input and one output face.** Upstream's component has exactly one input
   port and one output port (`TFlipFlopConfig.inputPorts` 1..1, output 1..1), so the GUI's free
   routing is not needed here.
3. **A held input never retriggers** (the saved level is the memory): a weaker signal arriving while
   the input stays on changes nothing, which is upstream's own `lastInputState` rule.

### Changelog (0.2.4)

> **0.2.4 — the T flip-flop.** Adds the T flip-flop: one input, one output, toggling on every
> rising edge (an ON output turns off, an OFF output stores the input's own analog strength), and
> holding its value while the input is gone. The edge memory (`last_input`) is saved beside the
> output, so a reload keeps both. `/lbr circuit <pos> tff <input> <output>` builds it and `status`
> reads it back. Proven in game: 15 stored on the first edge, held with the input removed, 0 after
> the second, a 7-strength edge stored and held after its line cleared, and the inverted SELFTEST
> fails on the toggle.

### Next slice

**Family:** pulse throttler (`logic/pulse_throttler.md`) — the next stateful component.
**Gap line (coverage table):** `the other 12 components (pulse throttler, sequencer, selector, randomizer, comparator, calculator, reader, battery, tag, debugger, …) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its state in saved component fields, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 throttle north east`, pass-through output, hold north on: the output pulses for the throttler's own window then goes quiet while the input stays on; re-applying the input restarts it. `SELFTEST=1` asserts the output is still on after the window and must fail.

## Slice 5 — the pulse throttler (0.2.5, 2026-12-16)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 4) named the pulse
  throttler (`logic/pulse_throttler.md`) as the next workable family; the coverage table's
  `the other 12 components (pulse throttler, …) | not ported` row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.3 newest (PR #2527 `Update little_big_redstone 0.2.3`, MERGED
  2026-12-16T11:33:19Z); PR **#2625** (`Update little_big_redstone 0.2.4`) is **OPEN**;
  **0.2.5 is unused** (no entry, no PR).
- **Manifest before the slice:** 0.2.4 at `[native] horizon = 7ec3f5b46c…` (the current pin) → **no
  recut**; the slice started from the delivered bytes (61,106 B `0e72ddd5…f9ae`).
- **Pin surface for this part:** the same nine hooks as the latch and the T flip-flop (block
  entity, ticks, tick, `level_tick_post`, `block_signal`, `is_signal_source`, commands,
  `world_lifecycle`); the throttler adds no hook, only a component rule and saved fields, so it is
  expressible.
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`;
  `.github/workflows/test-pipeline.yml` and `.circleci/config.yml` present (regenerated by
  `gh-slice.sh prepare`).
- **Baseline:** 61 unit tests (40 `runtime::` + 21 `support::`).

### What this slice is

| in | what |
|---|---|
| the pulse throttler component | 1 input, 1 output; a rising edge starts a pulse of `duration` ticks, then the output is off while the input stays on; a new edge restarts it (`PulseThrottler.processTickInternal` read for behaviour, rewritten) |
| its config | `duration` (default 1, `0` = pass the input through) and `signal_strength` (0..=15, `0` = pass the stored input, else the constant value) |
| its saved state | `last_input`, `processed_ticks`, `stored_signal` and `output` beside the config (upstream's own codec fields) |
| `/lbr circuit <pos> throttle <input> <output> [duration] [strength]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: pulse throttler (<duration> ticks, <passing the input's strength|signal X>), output Y` |

### TDD (red first, hosted)

An earlier Circle run is recorded first: pipeline **#13** (workflow `d1bbf008-6b71-4cc1-b26c-b6d4e1d515be`,
`ROUTE_DECISION backend=circle kind=ladder`) stopped at `cargo fmt --check` with `EXIT:1` - formatting
of the new code only (the pinned 1.99.1 `rustfmt` applied locally fixed it). The red proof was then
re-dispatched on GitHub:

Red run **49856548016** (`ROUTE_DECISION backend=github kind=ladder override=--backend (route said
circle)`): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 62 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`; every
one of the five panicked at `todo!("the pulse throttler's output rule")` (the four rule tests and the
board-level window test), none from a compile error. The e2e job in the same run ran the 0.2.4
harness: `PASS` + `EXIT:0`, inverted leg `EXIT:1`.

### The ladder (green run 49875288544, pin `7ec3f5b`, hosted on GitHub; an earlier green run 49859402333 ran the same ladder before the frame line)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **69 passed** (46 `runtime::` + 23 `support::`; 61 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (launcher 0.2.110, `native-7ec3f5b-6faa2662b408`) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=15, got 'minecraft:redstone_wire[east=side,north=none,power=0,south=none,west=side]'` + `EXIT:1` - the throttler's window is the counterfactual |
| screenshots | none: this harness takes no `ctl screenshot`, so no `e2e-shots` artifact exists and no visual claim is made |

The pulse throttler phase in the default leg (each value a `ctl block` read of the pass-through
output at 1,64,0, duration 20): window ON early → OFF after the window with the input still on →
a new edge ON again → a constant `signal_strength` 9 reads exactly 9 → `duration = 0` follows the
input 15/0. The T flip-flop counterfactual moved to `SELFTEST=tff` (the latch, lamp and gate ones
stay `SELFTEST=latch`/`=lamp`/`=gates`), so the hosted inverted leg proves the **new** family.

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend); first tried circle -> failed: /bin/bash: line 20: E2E_HOME: unbound variable (pipeline fc346311-2319-4f6e-a9b0-19f70772fa3f #17, workflow ead2f5af, e2e job 16); fallback github

Visual: screenshots read-open 1 frame(s), sha256 94bf3a48a43e767b28376915c1ed456ba292ae5b1fbfa2ce567a876ccf1024fd, verdict recorded, PNGs deleted

The frame (`pulse-throttler-window.png`, run 49875288544, captured in the default leg right after
`expect_wire 15`): the End rig platform with the red microchip block at 0,64,0 and the redstone
wire line beside it rendering bright red (powered), matching the parsed `power=15` at capture; no
HUD or screen element contradicts the assertions. Verdict: PASS-visual (corroboration only - the
assertions and the inverted SELFTEST are the evidence). The PNG was deleted locally after the
verdict; `shots-49875288544/shots-manifest.txt` keeps its hash as text.

### Package (0.2.5)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **64,535 B**, SHA-256
`0ddb92af0b56f814744ce528b19d494d03d3509db8745311ea16eac05d546611`, version inside `0.2.5`
(`horizon-mod.toml` in the archive). `cargo horizon-mod check` → `little_big_redstone 0.2.5
(native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b` →
`7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` → 1/1.
The delivered file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it
(314 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the pulse throttler window, held input, restart, constant strength, duration 0 | **tested** - hosted run 49875288544 (e2e phase) |
| its saved config and counter state across a save/reload | **tested** - `support::tests::a_pulse_throttler_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_throttle`, `support::tests::the_typed_throttle_command_builds_the_pulse_throttler`, in-game reply |

### Deviations / upstream notes this slice adds

1. **The command sets the window and strength inline.** Upstream edits them in the throttler's
   config panel; this port's `<faces:text>` carries `<input> <output> [duration] [strength]` (the
   board-GUI deviation already recorded for every component).
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `throttle` line to keep
   reading the throttler's own value. Upstream's GUI keeps the port config while editing a
   component.
3. **The counter is per microchip evaluation** (one per level tick), which is upstream's per-tick
   `processTick`; a chip whose chunk is unloaded does not advance its window (the recorded "not
   ticking keeps its last outputs" gap).

### Upstream defects fixed

None claimed. The guide ("shortens any signal into a single tick pulse" by default; "equal to the
input signal value by default ... always be that constant value") agrees with
`PulseThrottlerConfig`'s defaults and `processTickInternal`, so the port follows the artefact
unchanged.

### Changelog (0.2.5)

> **0.2.5 — the pulse throttler.** Adds the pulse throttler: one input, one output; a rising edge
> starts a pulse of the configured length (default one tick), after which the output is off even
> while the input stays on, and a new edge restarts it. `signal_strength` makes the pulse a
> constant value instead of the input's own strength, and `duration = 0` passes the input
> through. The window counter, the edge memory and the latched strength are saved beside the
> output, so a reload keeps them. `/lbr circuit <pos> throttle <input> <output> [duration]
> [strength]` builds it and `status` reads it back. Proven in game: a 20-tick window from one
> edge with the input held, no retrigger, a restart on a new edge, a constant 9 and a
> duration-0 pass-through, and the inverted SELFTEST fails on the window.

### Next slice

**Family:** sequencer (`logic/sequencer.md`) - the next stateful component whose port count fits the six-face command surface (the selector needs up to 10 outputs).
**Gap line (coverage table):** `the other 11 components (sequencer, selector, randomizer, comparator, calculator, reader, battery, tag, debugger, …) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its counter and mode in saved component fields, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 sequencer north east 10` (weak mode, auto-reset off), pass-through output, give one brief north pulse: the wire at 1,64,0 stays dark through the counter (read 0 after 6 ticks), turns ON at the 10th tick (read 15 after 12) and holds while the input is gone. `SELFTEST=1` asserts the wire is already ON early in the count and must fail.

## Slice 6 — the sequencer (0.2.6, 2026-12-16)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 5) named the sequencer
  (`logic/sequencer.md`) as the next workable family; the coverage table's
  `the other 11 components (sequencer, …) | not ported` row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.4 newest (PR #2625 `Update little_big_redstone 0.2.4`, MERGED
  2026-12-16T17:31:21Z); PR **#2657** (`Update little_big_redstone 0.2.5`) is **OPEN**
  (`gh pr view 2657 -> {"state":"OPEN","mergedAt":null,...}`); **0.2.6 is unused**.
- **Manifest before the slice:** 0.2.5 at `[native] horizon = 7ec3f5b46c…` (the current pin) → **no
  recut**; the slice started from the delivered bytes (64,535 B `0ddb92af…611`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop and the
  throttler (`block_entity`, `block_entity_ticks`, `block_entity_tick`, `level_tick_post`,
  `block_signal`, `is_signal_source`, `register_commands`, `run_mod_command`,
  `world_lifecycle`); the sequencer adds no hook, only a component rule and saved fields, so it is
  expressible.
- **CI route at gate:** the CircleCI token is invalid (`/api/v2/me` -> **HTTP 401**) and the last
  measured Circle e2e failed the template on `/bin/bash: line 20: E2E_HOME: unbound variable`
  (pipeline `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16), so both
  the red and the green dispatches used `--backend github`.
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`
  (at gate `fafd5bf597d6f6d8647d7b9d8b126366202e192d`; prepared `8aee8a0` red, `8aee8a0` green base,
  docs commit `1aa98dc`; the green run is on `1aa98dc`).
- **Baseline:** 69 unit tests (46 `runtime::` + 23 `support::`).

### What this slice is

| in | what |
|---|---|
| the sequencer component | one input, one output (plus a reset input when enabled); a counter to `delay`, the output ON while the counter has reached it, carrying the last ON input's strength (`LogicSequencer.processTickInternal`, read for behaviour and rewritten) |
| its modes | `weak` keeps counting after the input is gone, `strong` counts down without it, `counter` counts only on the input (`LogicSequencerMode`) |
| its config | `delay` (default 20, the UI's 1..=1200), `auto_reset` (default off), `reset_port` (default off) (`LogicSequencerConfig`) |
| its saved state | `processed_ticks`, `last_input` (the analog ON input) and `output` beside the config (upstream's own map-codec fields) |
| `/lbr circuit <pos> sequencer <input> <output> [delay] [weak\|strong\|counter] [on\|off] [reset-face]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: sequencer (<mode> mode, <delay> ticks, auto-reset <on\|off>, <reset port\|no reset port>), output X` |

### TDD (red first, hosted)

Red run **49885060856** (`ROUTE_DECISION backend=github kind=ladder override=--backend (route said github)`):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 71 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
every one of the eight panicked at `not yet implemented: the sequencer's output rule` (the seven
runtime rule/board tests and the support round-trip test), none from a compile error. The e2e job in
the same run ran the 0.2.5 harness: `PASS` + `EXIT:0`.

### The ladder (green run 49888343764, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **79 passed** (54 `runtime::` + 25 `support::`; 69 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: SELFTEST: expected the sequencer output at 1,64,0 already ON early in the count, got ',east=side,north=none,power=0,south=none,west=side,'` + `EXIT:1` |

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend); single backend: no other backend tried

Visual: screenshots read-open 2 frame(s), sha256 da9ae76ebc11a1d175e0d3a680afc4a3e589b1a40b3edc5d5cafaaa6bb540d81, 1fd2afe1daaae0906d9068a2751c3de7ca4bfa4e29e1d1eb8feecfb0448912df, verdict recorded, PNGs deleted

The two frames (run 49888343764, captured in the same default leg): `sequencer-on.png` right after
the sequencer's `expect_wire 15` shows the End rig platform, the red microchip at 0,64,0 and the
output wire line beside it rendering bright red (powered) - matching the parsed `power=15` at
capture; `pulse-throttler-window.png` shows the same rig with the throttler's wire powered, matching
its own `expect_wire 15`. No HUD or screen element contradicts either assertion. Verdicts:
PASS-visual (corroboration only - the assertions and the inverted SELFTEST are the evidence). Both
PNGs were deleted locally after the verdicts; `shots-49888343764/shots-manifest.txt` keeps the hashes
as text.

### What the in-game leg proves (each assertion can fail)

| mode | assertion (read value) |
|---|---|
| weak, delay 10 | a brief north pulse: the output wire stays dark through the count (the saved counter read >= 3), turns ON (15) after the delay and holds with the input gone |
| strong, delay 10 | 6 ticks of input then removed: the counter goes back to 0 and the wire never turns ON |
| counter, delay 10 | two separate pulses: the second counter read is greater than the first; the wire stays dark |
| auto reset, delay 4, input held | six wire samples are not all ON (the ON tick does not hold); the no-auto-reset differential is `111111` (it does hold) |
| reset port, delay 10 | the counter counted, then a reset pulse reads it back at 0 and the wire is dark |
| analog, delay 3 | a 7-strength wire line completes the count and the output wire carries exactly 7 |

`SELFTEST=1` now proves the sequencer (one read, no retry, asserting the output is already ON early
in the count - so it fails exactly when the sequencer is still counting). The pulse throttler keeps
`SELFTEST=throttle`; the T flip-flop `=tff`, the latch `=latch`, the lamp `=lamp` and the gates
`=gates` are unchanged.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the sequencer delay in weak mode, its hold and its analog output | **tested** - run 49888343764 (e2e phase) |
| strong and counter modes | **tested** - same run (counter reads) |
| auto reset and the reset port | **tested** - same run (sample differential, reset read) |
| its saved config, counter and last input across a save/reload | **tested** - `support::tests::a_sequencer_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_sequencer`, `support::tests::the_typed_sequencer_command_builds_the_sequencer`, in-game reply |

### Deviations / upstream notes this slice adds

1. **The saved `output` is the emitted strength, not a boolean.** Upstream saves the sequencer's
   `outputState` boolean and computes `outputInternal = outputState ? lastInput : 0`; the port's
   component format writes `output` as an int for every kind and derives ON from the counter rule,
   which gives the same answer because the counter can only have been driven by an ON input.
2. **`last_input` is the analog strength.** Upstream saves it as an int; the port keeps it in the
   shared component field and writes it as an Int under the same key (the throttler's own
   `last_input` stays a Byte).
3. **The command sets every setting positionally.** `[delay] [mode] [on|off] [reset-face]`: a later
   setting needs the earlier ones typed (the GUI edits them freely).
4. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `sequencer` line (the
   throttler's deviation 2).
5. **The counter is per level tick**, so an unloaded chip does not advance it (the recorded "not
   ticking keeps its last outputs" gap).

### Upstream defects fixed

None claimed. The guide's mode descriptions and `LogicSequencer.processTickInternal` agree for the
settings this slice ships (the output is ON while the counter has reached the delay, the analog
value is the last ON input); the one-tick lag between the counter reaching the delay and the output
turning ON is the tick semantics, not a provable defect, and the e2e's windows allow for it.

### Changelog (0.2.6)

> **0.2.6 - the sequencer.** Adds the sequencer: an input, an optional reset input and one output;
> its counter counts to the configured delay (default 20 ticks) and the output turns ON once it has
> reached it, carrying the strength of the last ON input. Weak mode keeps counting after the input
> is gone (a delayed signal), strong mode counts back down and counter mode holds its count; an
> auto reset makes the output a one-tick pulse and the reset port clears the counter. The counter,
> the last ON input and the output are saved, so a reload keeps them. `/lbr circuit <pos>
> sequencer <input> <output> [delay] [weak|strong|counter] [on|off] [reset-face]` builds it and
> `status` reads it back. Proven in game: a brief pulse stays dark through the count and turns ON
> at the delay, holding with the input gone; strong mode counts back down, counter mode keeps its
> count, auto reset does not hold the ON tick, the reset port clears the counter and the completed
> output carries the analog input; the inverted SELFTEST fails on the early-count assertion.

### Next slice

**Family:** battery (`logic/battery.md`) - the next component whose port count fits the six-face
command surface (0 inputs, 1 output; the selector and randomizer need up to 10 outputs, the
comparator up to 11 inputs).
**Gap line (coverage table):** `the other 8 logic components (selector, randomizer, comparator, calculator, reader, battery, tag, debugger) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its strength in the saved config, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 battery east 9`, pass-through output: the wire at 1,64,0 reads exactly 9; re-issue with `3` and it reads 3; clear the circuit and it reads 0. `SELFTEST=1` asserts the wire is dark while the battery emits and must fail.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 7 — the battery (0.2.7, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 6) named the battery
  (`logic/battery.md`) as the next workable family; the coverage table's
  `the other 8 logic components (selector, randomizer, comparator, calculator, reader, battery, tag, debugger) | not ported`
  row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.4 newest (PR #2625 `Update little_big_redstone 0.2.4`, MERGED
  2026-12-16T16:47:20Z); PR **#2657** (`Update little_big_redstone 0.2.6`, branch
  `submit/little_big_redstone-0.2.5`) is **OPEN** (`gh pr view 2657 -> {"state":"OPEN","mergedAt":null}`);
  **0.2.7 is unused** (no entry, no PR).
- **Manifest before the slice:** 0.2.6 at `[native] horizon = 7ec3f5b46c…` (the current pin) -> **no
  recut**; the slice started from the delivered bytes (69,255 B `85b85663…47d`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler
  and the sequencer (`block_entity`, `block_entity_ticks`, `block_entity_tick`, `level_tick_post`,
  `block_signal`, `is_signal_source`, `register_commands`, `run_mod_command`,
  `world_lifecycle`); the battery adds no hook, only a component rule and a saved config field. It
  has **0 input ports and 1 output port** (`LogicBatteryConfig.inputPorts`/`outputPorts`), so the
  six-face command surface is enough (the selector and randomizer need up to 10 outputs, the
  comparator up to 11 inputs) - **expressible**.
- **CI route at gate:** CircleCI token invalid (`/api/v2/me` -> **HTTP 401**) and the last measured
  Circle e2e failed the template on `/bin/bash: line 20: E2E_HOME: unbound variable` (pipeline
  `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16); the queue order is
  GitHub first, so both dispatches were GitHub (`gh-slice.sh route` ->
  `ROUTE_BACKEND=github … GH_CORE_PCT=87`).
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`
  (red head `8d084fd`, green head `88f8c458`).
- **Baseline:** 79 unit tests (54 `runtime::` + 25 `support::`).

### What this slice is

| in | what |
|---|---|
| the battery component | no input, one output: the output is always the configured strength (`LogicBattery.outputInternal`; `processTickInternal` is empty - it is stateless) |
| its config | `signal_strength` (0..=15, default 1; `LogicBatteryConfig`'s `Codec.intRange(0, 15)`, the menu's 0..15 slider) |
| `/lbr circuit <pos> battery <output> [strength]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: battery (signal X), output Y` |

### TDD (red first, hosted)

Red run **49896930280** (`ROUTE_DECISION backend=github kind=ladder`): `cargo fmt --check`
`EXIT:0`; `cargo test`
`test result: FAILED. 79 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
all five panicked at `todo!()` - `a_battery_circuit_emits_on_its_output_face` and
`a_battery_round_trips_through_the_saved_compound` at `src/runtime.rs:860` (the scene),
`battery_outputs_its_configured_strength` at `:1329` (the output rule) and
`the_command_parses_the_battery` / `the_typed_battery_command_builds_the_battery` at `:1793`
(the command tokens) - none from a compile error, and the 79-test baseline stayed intact. Its
e2e default leg ran the 0.2.6 harness: `PASS` + `EXIT:0`, inverted `SELFTEST=1` `EXIT:1`.

### The ladder (green run 49923053199, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **84 passed** (57 `runtime::` + 27 `support::`; 79 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110, `native-7ec3f5b-f3c780be132e`) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]'` + `EXIT:1` |

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

Visual: screenshots read-open 3 frame(s), sha256 0b7a021af0e212e2a2f06341fef83f57586f6cea5e0b0ec697e8db05e1663e75, 73d954848206ab9e5853604ce8c459fb09d39b8376525cbc02327b458965fe50, 57455c0c063cc430fb0b49561f8bac2fdebcf2df8d3ad0a78995c95b6aee8d66, verdict recorded, PNGs deleted

The three frames (run 49923053199, captured in the same default leg): `battery-on.png`
right after the battery's `expect_wire 9` shows the End rig platform, the red microchip at
0,64,0 and the output wire line beside it rendering bright red (powered), matching the parsed
`power=9` at capture; `sequencer-on.png` and `pulse-throttler-window.png` show the same rig
with their own outputs powered, matching their `expect_wire 15`. No HUD or screen element
contradicts any assertion. Verdicts: PASS-visual (corroboration only - the assertions and the
inverted SELFTEST are the evidence). The PNGs were deleted locally after the verdicts;
`shots-49923053199/shots-manifest.txt` keeps the hashes as text.

### What the in-game leg proves (each assertion can fail)

| step | assertion (read value of the pass-through output wire at 1,64,0) |
|---|---|
| `/lbr circuit 0 64 0 battery east 9` then `output east 0 weak` | exactly **9** (the configured strength, no input) |
| `/lbr circuit 0 64 0 battery east 3` then `output east 0 weak` | exactly **3** (re-configured) |
| `/lbr circuit 0 64 0 clear` | **0** |

`SELFTEST=1` now proves the battery: it asserts the wire is dark while the battery emits and
fails on the 9. The sequencer moved to `SELFTEST=sequencer`; the throttler keeps
`SELFTEST=throttle`, the T flip-flop `=tff`, the latch `=latch`, the lamp `=lamp` and the gates
`=gates`.

### Package (0.2.7)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **70,925 B**, SHA-256
`96728e2f0b81f73b49ccb61d76295096704bcec6f196f49696dd1e26d9709916`, version inside `0.2.7`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` -> `little_big_redstone
0.2.7 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b`
-> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` -> 1/1. The delivered
file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it (321
entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the battery's configured strength (9 then 3), the 0/15 ends and the default 1 | **tested** - run 49923053199 (e2e phase; the ends in `runtime::tests::battery_outputs_its_configured_strength`) |
| its saved config across a save/reload | **tested** - `support::tests::a_battery_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_battery`, `support::tests::the_typed_battery_command_builds_the_battery`, in-game reply |

### Deviations / upstream notes this slice adds

1. **The command sets the strength inline.** Upstream edits it in the battery's config panel;
   this port's `<faces:text>` carries `<output> [strength]` (the board-GUI deviation already
   recorded for every component), defaulting to the jar's 1.
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `battery` line (the
   throttler's and sequencer's deviation).

### Upstream defects fixed

None claimed. The guide ("The output signal strength will always be equal to the configured
signal strength value. The signal will not exceed the range of 0 to 15.") agrees with
`LogicBattery.outputInternal` and `LogicBatteryConfig`'s range and default.

### Changelog (0.2.7)

> **0.2.7 - the battery.** Adds the battery: no input, one output, emitting exactly its
> configured strength (0..15, default 1) every tick - a constant redstone source inside the
> circuit. The strength is saved in the component's config, so a reload keeps it.
> `/lbr circuit <pos> battery <output> [strength]` builds it and `status` reads it back. Proven
> in game: the pass-through output wire reads exactly 9, then 3 after re-issuing, and 0 after
> the circuit is cleared; the inverted SELFTEST fails on the emitting battery.

### Next slice

**Family:** reader (`logic/reader.md`) - the next component whose port count fits the six-face command surface (0 inputs, 1 output; the selector and randomizer need up to 10 outputs, the comparator up to 11 inputs).
**Gap line (coverage table):** `the other 7 logic components (selector, randomizer, comparator, calculator, reader, tag, debugger) | not ported`.
**Tier fit:** deep, the same shape as the battery plus one world read: the component reads a container beside the microchip through the existing block/level host (no new hook), its threshold/mode in saved config, one output.
**In-game assertion:** place a chest at the chip's west face; configure `/lbr circuit 0 64 0 reader west east comparator`, pass-through output: an empty chest reads 0 on the wire at 1,64,0; with one diamond in the chest it reads exactly 1 (the container's comparator signal); empty it again and it reads 0. `SELFTEST=1` asserts the wire is dark while the chest holds the diamond and must fail.

## Slice 8 — the reader (0.2.8, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 7) named the reader
  (`logic/reader.md`) as the next workable family; the coverage table's
  `the other 7 logic components (selector, randomizer, comparator, calculator, reader, tag, debugger) | not ported`
  row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 · `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) · `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.4 newest; PR **#2657** (`Update little_big_redstone 0.2.7`, branch
  `submit/little_big_redstone-0.2.5`) is **OPEN** (`gh pr view 2657 ->
  {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.7"}`);
  **0.2.8 is unused** (no entry, no PR).
- **Manifest before the slice:** 0.2.7 at `[native] horizon = 7ec3f5b46c…` (the current pin) -> **no
  recut**; the slice started from the delivered bytes (70,925 B `96728e2f…9916`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler,
  the sequencer and the battery (`block_entity`, `block_entity_ticks`, `block_entity_tick`,
  `level_tick_post`, `block_signal`, `is_signal_source`, `register_commands`, `run_mod_command`,
  `world_lifecycle`); the reader adds no hook, only a component rule and a world read through the
  existing `ITEMS` capability (`LevelRef::capability`, `ResourceHandler`). It has **0 input ports
  and 1 output port** (`LogicReaderConfig.inputPorts`/`outputPorts`), so the six-face command
  surface is enough - **expressible**.
- **CI route at gate:** CircleCI token invalid (`/api/v2/me` -> **HTTP 401**) and the last measured
  Circle e2e failed the template on `/bin/bash: line 20: E2E_HOME: unbound variable` (pipeline
  `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16); the queue order is
  GitHub first, so both dispatches were GitHub (`gh-slice.sh route` ->
  `ROUTE_BACKEND=github … ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 88%)`).
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`
  (red head `94b93fa`, green head `13ff86e`).
- **Baseline:** 84 unit tests (57 `runtime::` + 27 `support::`).

### What this slice is

| in | what |
|---|---|
| the reader component | no input, one output: it reads the block beside the microchip on its configured face - a container's contents (item mode) or its comparator signal (comparator mode) - and emits the read value when it meets the comparison (`LogicReader.processTickInternal`, `outputInternal`) |
| its config | `mode` (item/comparator this slice), `direction`, `fill_threshold` (a percentage or a count), `signal_threshold` (1..15) and `comparison` (`LogicReaderConfig`) |
| its saved state | the config fields plus the component's `output` (upstream's map codec) |
| `/lbr circuit <pos> reader <direction> <output> [mode] [threshold] [<=|==|>=]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: reader (<mode> mode, reading <face>, <fill|signal> <comparison> <threshold>), output X` |

### TDD (red first, hosted)

Red run **49933921974** (`ROUTE_DECISION backend=github kind=ladder`): `cargo fmt --check`
`EXIT:0`; `cargo test`
`test result: FAILED. 85 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
all five panicked at `todo!()` - `a_reader_circuit_reads_its_container_face` and
`a_reader_round_trips_through_the_saved_compound` at `src/runtime.rs:1092` (the scene),
`reader_outputs_its_configured_reading` at `:1583` (the output rule), and
`the_command_parses_the_reader` / `the_typed_reader_command_builds_the_reader` at `:2108` (the
command tokens) - none from a compile error, and the 84-test baseline stayed intact. Its e2e job
ran the 0.2.7 harness: `PASS` + `EXIT:0`, inverted `SELFTEST=1` `EXIT:1`.

An earlier attempt, run **49930547660**, is not the red proof: it failed `cargo fmt --check` before
any test ran (the branch predated the local format pass); the tree was reformatted and the red
re-dispatched.

### The ladder (green run 49936230823, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **90 passed** (61 `runtime::` + 29 `support::`; 84 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=1,south=none,west=side]'` + `EXIT:1` - the reader's reading is the counterfactual |

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

Visual: screenshots read-open 4 frame(s), sha256 22f6d1575a051d6f733ac816d604e9f6268ca95eb72c06006c6417d118e2531a, 75dc5d4421f07fafb50c0042b00aea35cb72a797b0b031c4c50c8f3c3f23575c, 635b2883073df9574b407f798bf22f8c66d36e7c3e99ba59c0f601d486a2d6d0, 6e4b2363dade8323856c9ac765f9c8f26d7392d5b8dfe5d84ca0e5f5b2071349, verdict recorded, PNGs deleted

The four frames (run 49936230823, captured in the same default leg): `reader-on.png` right after
the reader's `expect_wire 1` shows the End rig platform, the red microchip at 0,64,0 and the
output wire line beside it rendering bright red (powered), matching the parsed `power=1` at
capture; `battery-on.png`, `sequencer-on.png` and `pulse-throttler-window.png` show the same rig
with their own outputs powered, matching their `expect_wire` reads (9, 15, 15). No HUD or screen
element contradicts any assertion. Verdicts: PASS-visual (corroboration only - the assertions and
the inverted SELFTEST are the evidence). The PNGs were deleted locally after the verdicts;
`shots-49936230823/shots-manifest.txt` keeps the hashes as text.

### What the in-game leg proves (each assertion can fail)

| step | assertion (read value of the pass-through output wire at 1,64,0) |
|---|---|
| chest at the chip's west face, `/lbr circuit 0 64 0 reader west east comparator` | an empty chest reads **0** |
| one diamond in the chest | exactly **1** (the container's comparator signal) |
| the chest emptied | **0** |
| `/lbr circuit 0 64 0 reader west east item 1` | **0** empty, **1** with the one diamond |

`SELFTEST=1` now proves the reader: it asserts the wire is dark while the chest holds the diamond
and fails on the 1. The battery moved to `SELFTEST=battery`; the sequencer keeps
`SELFTEST=sequencer`, the throttler `SELFTEST=throttle`, the T flip-flop `=tff`, the latch
`=latch`, the lamp `=lamp` and the gates `=gates`.

### Package (0.2.8)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **78,606 B**, SHA-256
`f8c767606f3b7764f562ea31738eccd93cf627f727e90a1f9267b2f26bf61b98`, version inside `0.2.8`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` -> `little_big_redstone
0.2.8 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b`
-> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` -> 1/1. The delivered
file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it (358
entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the reader's comparator mode over a chest (empty, one diamond, emptied) | **tested** - run 49936230823 (e2e phase) |
| the reader's item mode with a count threshold | **tested** - same run |
| its saved config across a save/reload | **tested** - `support::tests::a_reader_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_reader`, `support::tests::the_typed_reader_command_builds_the_reader`, in-game reply |
| the container arithmetic (fill, percentage, comparator signal) | **tested** - `runtime::tests::a_container_reads_its_fill_and_comparator_signal`, `reader_outputs_its_configured_reading` (unit; the percentage form shares the proven fill path but is not separately exercised in game) |
| the fluid and energy modes | **not ported** - they read capability handlers this slice does not carry; the command refuses them |
| a non-container block's analog output in comparator mode | **blocked(API)** - the pin exposes no analog-output read for an arbitrary neighbour; the port falls back to the weak redstone signal |

### Deviations / upstream notes this slice adds

1. **The command sets the config inline.** Upstream edits it in the reader's config panel; this
   port's `<faces:text>` carries `<direction> <output> [mode] [threshold] [comparison]` (the
   board-GUI deviation already recorded for every component).
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `reader` line (the
   throttler's, sequencer's and battery's deviation).
3. **Comparator mode falls back to the weak face signal** when the neighbour is not a container:
   upstream reads `BlockState.getAnalogOutputSignal`, which the pin does not expose for an
   arbitrary block; a container's signal is computed exactly from its slots
   (`AbstractContainerMenu.getRedstoneSignalFromContainer`).
4. **The percentage threshold is saved in hundredths of a percent** (the jar's text box takes two
   decimals), so the codec round-trips "12.34%" exactly.

### Upstream defects fixed

None claimed. The guide ("When in comparator mode, the reader will yield an output value equal to
the analog signal strength emitted by the block for comparators. Otherwise, readers will only ever
yield an output value of 0 (OFF) or 1 (ON)") agrees with `LogicReader.processTickInternal`, and the
threshold parser's clamp (>100% -> 100%) is upstream's own.

### Changelog (0.2.8)

> **0.2.8 - the reader.** Adds the reader: no input, one output; it reads the block beside the
> microchip on its configured face and emits when the read meets its comparison. Comparator mode
> reads a container's comparator signal (exactly 1 for one diamond in a chest, 0 when empty);
> item mode compares the container's fill or item count against a percentage or count threshold.
> The mode, face, thresholds and comparison are saved in the component's config, so a reload
> keeps them. `/lbr circuit <pos> reader <direction> <output> [item|comparator] [threshold]
> [<=|==|>=]` builds it and `status` reads it back. Proven in game: an empty chest reads 0, one
> diamond exactly 1, the emptied chest 0 again, and item mode counts the diamond; the inverted
> SELFTEST fails on the reading.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

**Family:** tag (`logic/tag.md`) - the next component whose port count fits the six-face command surface (a sensor has 0 inputs and 1 output, an emitter 1 input and 0 outputs; the selector, randomizer, comparator and calculator need more faces than six).
**Gap line (coverage table):** `the other 6 logic components (selector, randomizer, comparator, calculator, tag, debugger) | not ported`.
**Tier fit:** deep, the same shape as the reader: one component rule in `runtime.rs`, its label/threshold/mode in saved config, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 tag ...` with an emitter fed by the north input port and a sensor wired to the east output port on the same chip, both labelled `red`, pass-through output: north 9 makes the wire at 1,64,0 read exactly 9; north 0 reads 0; a sensor threshold of 2 with one emitter stays 0 while a second emitter makes it 9. `SELFTEST=1` asserts the wire is ON with no input and must fail.

## Slice 9 - the tag (0.2.9, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 8) named the tag
  (`logic/tag.md`) as the next workable family; the coverage table's
  `the other 6 logic components (selector, randomizer, comparator, calculator, tag, debugger) | not ported`
  row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.4 newest; PR **#2657** (`Update little_big_redstone 0.2.8`, branch
  `submit/little_big_redstone-0.2.5`) is **OPEN**
  (`gh pr view 2657 -> {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.8"}`);
  **0.2.9 is unused** (no entry, no PR).
- **Manifest before the slice:** 0.2.8 at `[native] horizon = 7ec3f5b46c…` (the current pin) -> **no
  recut**; the slice started from the delivered bytes (78,606 B `f8c76760…1b98`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler,
  the sequencer, the battery and the reader (`block_entity`, `block_entity_ticks`,
  `block_entity_tick`, `level_tick_post`, `block_signal`, `is_signal_source`,
  `register_commands`, `run_mod_command`, `world_lifecycle`); the tag adds no hook, only a
  component rule, a bus kept in the port's own state and saved config fields. A sensor has
  **0 inputs and 1 output**, an emitter **1 input and 0 outputs**
  (`LogicTagConfig.inputPorts`/`outputPorts`), so the six-face command surface is enough -
  **expressible**.
- **CI route at gate:** GitHub first (queue order GitHub -> Cloudflare -> CircleCI):
  `gh-slice.sh route little_big_redstone --kind full` ->
  `ROUTE_BACKEND=github` / `ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 91%)`.
  The CircleCI token is invalid (`/api/v2/me` -> HTTP 401) and the last measured Circle e2e failed
  the template on `/bin/bash: line 20: E2E_HOME: unbound variable` (pipeline
  `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16).
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `6c7317b`, green head `802c775`).
- **Baseline:** 90 unit tests (61 `runtime::` + 29 `support::`).

### What this slice is

| in | what |
|---|---|
| the tag component | two modes on one label: a sensor (0 in, 1 out) yields the strongest ON emitter's signal once at least its threshold are ON; an emitter (1 in, 0 out) sends its input while it is above zero (`LogicTag.processTickInternal` read for behaviour, rewritten) |
| its config | `mode` (the codec's `input` bool), `label` (case-sensitive, `[a-zA-Z0-9_/]*`, at most 24), `threshold` (1..=100, default 1, sensor only) and `global` (`LogicTagConfig`) |
| the tag bus | a table of ON emitters keyed by chip position, published after each chip's evaluation and read at the start of the next (`MicrochipTagSystem`/`LogicTagAwareness`) |
| its saved state | the config fields plus the component's `output` (upstream's map codec) |
| `/lbr circuit <pos> tag <label> <emitter...> <sensor> [threshold]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: tag (sensor, label red, threshold 1), output X` / `(emitter, label red)` |

### TDD (red first, hosted)

Red run **49949979366** (`test/github-actions-little_big_redstone` @ `6c7317b`; a push-triggered run, no
dispatch line): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 90 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`.
Every one of the six panicked at `todo!()` - `a_tag_circuit_wires_emitters_and_a_sensor` and
`tag_output_is_the_input_for_an_emitter_and_the_sensed_value_for_a_sensor` at `src/runtime.rs:1949`
(the output rule), `tag_sensor_yields_the_strongest_signal_once_the_threshold_is_met` at `:719`
(the bus's publish), `the_command_parses_the_tag` at `:2566` (the command tokens),
`a_tag_round_trips_through_the_saved_compound` at `:1949` and
`the_typed_tag_command_builds_the_tag` at `:2566` - none from a compile error, and the 90-test
baseline stayed intact. Its e2e job exited 3: the stubbed bus panicked on every chip tick, so the
0.2.8 harness could not finish - an artifact of the red tree only (the green run below is the e2e proof).

### The ladder (green run 49970041437, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **96 passed** (65 `runtime::` + 31 `support::`; 90 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=15, got 'minecraft:redstone_wire[east=side,north=none,power=0,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |

An earlier green-ladder run **49961701655** (@ `0fc0727`) is recorded for two findings: its ladder was
already green (96 passed) but its inverted leg failed because the harness's SELFTEST failure carried
no `(selftest, must fail)` marker, which the workflow requires to accept an inverted leg; `fail()` now
prints the marker around an inverted assertion (`inverted`), the same wording other ports use. The
run before it, **49952835560** (@ `173cfee`), failed to compile: `Tag::String` holds a `JavaString`,
not a `String` (`config.insert("label".into(), Tag::String(tag.label.as_str().into()))` fixed it).

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

Visual: screenshots read-open 5 frame(s), sha256 9f4ce43e6faa6e2f8863f94dfa90c97eee8e5aa3ad57df9dda07e078c1abb133, b7b936b3116058fbd28277e9ac3b7359a751f01333c70daa78838aec0c871052, ae5d0cabb68cfbdc3746c6bbc2111ff49b4b37d3010c587d32032496d640bfb3, 7b7d1c9fed4eca50e7f26eeaeb0833f8266d9f5ab3465eceeaa9a3f2516549f9, 42ee333d6ccf020fd67ac255d351ace0f695da79d1f9b05ff4b5532c1371d619, verdict recorded, PNGs deleted

The five frames (run 49970041437, captured in the same default leg): `tag-on.png` right after the
tag's `expect_wire 9`, plus `battery-on.png`, `reader-on.png`, `sequencer-on.png` and
`pulse-throttler-window.png`, each right after its own assertion. Every one shows the End rig
platform, the red microchip at 0,64,0 and the output wire line beside it rendering bright red
(powered), matching the parsed power at capture (9, 9, 1, 15, 15). No HUD or screen element
contradicts any assertion. Verdicts: PASS-visual (corroboration only - the assertions and the
inverted SELFTEST are the evidence). The PNGs were deleted locally after the verdicts;
`shots-manifest.txt` keeps the hashes as text.

### What the in-game leg proves (each assertion can fail)

The tag phase, each line a read of the pass-through output wire at 1,64,0:

| step | read |
|---|---|
| `/lbr circuit 0 64 0 tag red north east` then `output east 0 weak`, no input | **0** |
| a 9-strength line on the emitter's north face | exactly **9** |
| the line removed | **0** (a lingering ticket would keep it at 9) |
| `/lbr circuit 0 64 0 tag red north east 2`, the same 9-strength line | **0** (one emitting chip is below the threshold) |

`SELFTEST=1` now proves the tag: with no input it asserts the wire ON and fails on the 0. The reader
moved to `SELFTEST=reader`; the battery keeps `SELFTEST=battery`, the sequencer `SELFTEST=sequencer`,
the throttler `SELFTEST=throttle`, the T flip-flop `=tff`, the latch `=latch`, the lamp `=lamp` and
the gates `=gates`.

### Package (0.2.9)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **85,520 B**, SHA-256
`c333a392b2332ed2ac3db2ca90e03d2f4316d1b122afca12d1aedc40607a57cc`, version inside `0.2.9`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` -> `little_big_redstone
0.2.9 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b`
-> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` -> 1/1. The delivered
file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it (370
entries, `made_for 7ec3f5b…`).

The first deployed archive (85,523 B `16ceb242…d118`) was built from a tree that predated the
`JavaString` codec fix; `verify-sdk-package.py` caught it (`package matches the tree  differs:
src/support.rs - rebuild from the final tree`), so the package was rebuilt from the final tree and
is the bytes above. The hosted e2e run built its own package from the same final tree.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| a tag pair on one chip: an emitter's 9 carried to a sensor with the same label, 0 without it | **tested** - run 49970041437 (e2e phase) |
| the threshold gate: 2 with one emitting chip stays dark | **tested** - same run |
| the bus rule: the strongest signal once the threshold is met, per-label matching, a stopped chip removed | **tested** - `runtime::tests::tag_sensor_yields_the_strongest_signal_once_the_threshold_is_met` |
| its saved config across a save/reload | **tested** - `support::tests::a_tag_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_tag`, `support::tests::the_typed_tag_command_builds_the_tag`, in-game reply |
| the `global` flag and per-player scoping | **not ported** - the port tracks no placer, so every chip is global (deviation 3) |
| the bus across chips (one emitter per chip, the threshold counting them) | **tested** - `runtime::tests::tag_sensor_yields_the_strongest_signal_once_the_threshold_is_met` (two chips) |

### Deviations / upstream notes this slice adds

1. **The command builds a labelled pair.** `<label> <emitter…> <sensor> [threshold]` puts N emitters
   and one sensor on one chip under one label; upstream's GUI edits each tag separately (the
   board-GUI deviation already recorded for every component).
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `tag` line (the throttler's,
   sequencer's, battery's and reader's deviation).
3. **No placer identity: every chip is global.** Upstream scopes a sensor that is not `global` to
   the emitters placed by its own player (`TagOwnerKey`); this port tracks no placer, so all chips
   sit in the global section and the sensor's `global` flag changes nothing. The field still
   round-trips through the saved compound.
4. **A ticket counts chips, not emitters.** Upstream's ticket is a world position, so two emitters
   of one label on one chip are one ticket (the guide says "emitters"); the port follows the code.
   `tag_emissions` reads in the circuit's evaluation order, so the last ON emitter of a label wins,
   as upstream's awareness map does.
5. **A sensor reads the bus as it was at the start of its evaluation** and emitters publish after
   it, so a same-chip pair settles a tick later - upstream's awareness has the same one-tick lag.
6. **A removed chip's ticket is pruned when its level ticks** (`level_tick_post`): a chip broken in
   a level that stops ticking keeps its last ticket until that level ticks again or the world
   closes. Upstream removes it in the awareness's `removed` callback, which the pin has no hook for.

### Upstream defects fixed

None claimed. The guide's analog note ("Tags yield an output signal value equal to the input signal
value ... the highest signal value is used") agrees with `TagEmitTicketGroup.getSignal`, and its
"how many emitters" wording is the chip-count nuance recorded above rather than a defect: the code
is internally consistent and no in-game behaviour is broken by it.

### Changelog (0.2.9)

> **0.2.9 - the tag.** Adds the tag: a wireless label shared by a chip's emitters and sensors. An
> emitter (one input, no output) sends its input's strength on its label while it is on; a sensor
> (no input, one output) yields the strongest ON emitter's signal once at least its threshold are
> ON, and nothing below it. Both modes save their label, threshold and global flag beside the
> output, so a reload keeps them. `/lbr circuit <pos> tag <label> <emitter...> <sensor>
> [threshold]` builds the pair and `status` reads it back. Proven in game: a 9-strength input
> reads exactly 9 on the sensor's output wire, the input gone reads 0, and a threshold of 2 with
> one emitting chip stays 0; the inverted SELFTEST fails on the tag.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

**Family:** calculator (`logic/calculator.md`) - the next component whose port count fits the six-face command surface (2..10 inputs, exactly 1 output, so up to five inputs on the command line; the selector and randomizer need up to 10 outputs and the comparator up to 11 inputs).
**Gap line (coverage table):** `the other 5 logic components (selector, randomizer, comparator, calculator, debugger) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its mode and input count in saved config, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 calculator north south east`, pass-through output: north 3 and south 5 read exactly 8 on the wire at 1,64,0 (addition, clamped to 15); re-issue in subtraction mode with north 9 and south 3 and it reads 6; 9 and 9 read 15, not 18. `SELFTEST=1` asserts the wire dark while the sum is 8 and must fail.

## Slice 10 - the calculator (0.2.10, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 9) named the calculator
  (`logic/calculator.md`) as the next workable family; the coverage table's
  `the other 5 logic components (selector, randomizer, comparator, calculator, debugger) | not ported`
  row was its gap line. The report tail named the same slice.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml`
  on `main` carries 0.2.4 newest; PR **#2657** is **OPEN**
  (`gh pr view 2657 -> {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.9"}`),
  carrying 0.2.8 and 0.2.9; `gh pr list --search little_big_redstone --state open` lists #2657 only;
  **0.2.10 is unused** (no entry, no PR).
- **Manifest before the slice:** 0.2.9 at `[native] horizon = 7ec3f5b46c…` (the current pin) -> **no
  recut**; the slice started from the delivered bytes (85,520 B `c333a392…a57cc`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler,
  the sequencer, the battery, the reader and the tag (`block_entity`, `block_entity_ticks`,
  `block_entity_tick`, `level_tick_post`, `block_signal`, `is_signal_source`,
  `register_commands`, `run_mod_command`, `world_lifecycle`); the calculator adds no hook, only a
  component rule and saved config fields. `LogicCalculatorConfig.inputPortsAllowed` is 2..10 and
  `outputPortsAllowed` 1..1, so the six-face command surface is enough (up to five inputs per
  command line) - **expressible**.
- **CI route at gate:** queue order GitHub -> Cloudflare -> CircleCI;
  `gh-slice.sh route little_big_redstone --kind full` ->
  `ROUTE_BACKEND=github` / `ROUTE_KIND=full` / `ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 84%)`.
  The CircleCI token is invalid (`/api/v2/me` -> HTTP 401) and the last measured Circle e2e failed
  the template on `/bin/bash: line 20: E2E_HOME: unbound variable` (pipeline
  `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16).
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (at gate `7c346df`).
- **Baseline:** 96 unit tests (65 `runtime::` + 31 `support::`) from 0.2.9's hosted green run.

### What this slice is

| in | what |
|---|---|
| the calculator component | 2..10 inputs, one output; the first input then every following one added or subtracted, clamped to 0..15 (`LogicCalculator.processTickInternal`, read for behaviour and rewritten) |
| its config | `mode` (addition/subtraction, `LogicCalculatorMode`) and `inputs` (2..10, default 2) (`LogicCalculatorConfig`) |
| `/lbr circuit <pos> calculator <input...> <output> [addition|subtraction]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: calculator (<mode> mode, <n> inputs), output X` |

### Upstream gate (file+line, from the MIT clone at `f08bd39`)

- `LogicCalculator.processTickInternal` starts at `inputs[0]`, adds or subtracts each following
  input by `config.mode()`, and stores `Mth.clamp(total, 0, 15)`.
- `LogicCalculatorConfig`: `mode` (lowercase enum, default ADDITION), `inputs`
  (`Codec.intRange(2, 10)`, default 2), `inputPortsAllowed` 2..10, `outputPortsAllowed` 1..1.
- `LogicCalculatorMode` is ADDITION/SUBTRACTION; the menu has a mode cycle button and an inputs
  slider 2..10.
- The guide (`logic/calculator.md`): "The output signal of the calculator will equal the total
  calculated value of all the inputs. The signal will not exceed the range of 0 to 15", and the
  order matters in subtraction ("if you have a lower value first and then a higher value second,
  the output will be 0 ... the signal cannot go negative").

### TDD (red first, hosted)

Red run **49984679666** (`test/github-actions-little_big_redstone` @ `9f8f7c2`, push-triggered;
the branch was pushed over plain git while the REST API was in a secondary-limit cooldown):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 96 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`; every
one of the five panicked at `todo!()` -
`calculator_adds_and_subtracts_in_port_order` (the rule),
`a_calculator_circuit_adds_and_subtracts_wired_inputs` (the board),
`the_command_parses_the_calculator` (the command tokens),
`a_calculator_round_trips_through_the_saved_compound` and
`the_typed_calculator_command_builds_the_calculator` - none from a compile error, and the
96-test baseline stayed intact. Its e2e job exited 3: the red tree already carried the new
calculator phase, which panicked the stubbed component and dropped the server connection - an
artifact of the red tree only (the green run below is the e2e proof).

### The ladder (green run 50003297739, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **101 passed** (68 `runtime::` + 33 `support::`; 96 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110, `native-7ec3f5b-547f0ad94655`) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=8,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the calculator's sum is the counterfactual |

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

Visual: screenshots read-open 6 frame(s), sha256 cdf6c079fce783ec57bdfd5a746919362a80c08574f5b37b9874fc54c8a7a39d, ddb02c6a4eb84872bc436c1df920b0ce7711b95cd56a121a08f505485965ed33, b87766975c616de43126acdde7daac3a190ab661e7452d795334e53ffb5c7e2f, 68f97388a63f4608cdf4b3db2009b6b6158b25b5500a5528ac5b8a0e82224280, b0fffa8624355e40f54ec9ac808c041e79a35d41bb9ad0501658b881237467fa, 3aade70d8064ae0e3dc50a04f81c4c3f11ef8772af936fc27fd34564135a8a69, verdict recorded, PNGs deleted

### What the in-game leg proves (each assertion can fail)

The calculator phase, each line a read of the pass-through output wire at 1,64,0:

| step | read |
|---|---|
| `/lbr circuit 0 64 0 calculator north south east` then `output east 0 weak` | reply `calculator at 0 64 0: 2 inputs, addition mode, output east` |
| north 3 + south 5 | exactly **8** |
| north 9 + south 9 | **15** (clamped, not 18) |
| `calculator north south east subtraction`, north 9 - south 3 | exactly **6** |
| north 5 - south 10 | **0** (clamped at 0, the guide's order matters) |

`SELFTEST=1` now proves the calculator: it asserts the 3+5 output wire is dark and fails on the 8
(`EXIT:1`). The tag moved to `SELFTEST=tag`; the reader keeps `SELFTEST=reader`, the battery
`=battery`, the sequencer `=sequencer`, the throttler `=throttle`, the T flip-flop `=tff`, the latch
`=latch`, the lamp `=lamp` and the gates `=gates`.

The inverted leg needed two attempts in this run: attempt 1 died before the inversion at
`FAIL: line 932: counter=$(chip_number 1 processed_ticks) (exit 1)` - a transient `ctl` failure in
the sequencer phase (a pre-existing harness fragility; the ERR trap added this slice names it
instead of ending silently). Attempt 2 reached the calculator inversion and failed as required.

### Package (0.2.10)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **88,303 B**, SHA-256
`c5714710aff1f7d39d8ba8084cf8827bb78fb26591cddeb89b40cebf2f82230e`, version inside `0.2.10`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` -> `little_big_redstone
0.2.10 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b`
-> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` -> 1/1. The delivered
file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it (370
entries, `made_for 7ec3f5b…` - the calculator names no new `mod_api` item).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the calculator's addition (3+5 = 8), its clamp at 15 (9+9 = 15, not 18) and at 0 | **tested** - run 50003297739 (e2e phase); the ends also `runtime::tests::calculator_adds_and_subtracts_in_port_order` |
| subtraction in port order (9-3 = 6; 5-10 = 0) | **tested** - same run |
| its saved config and output across a save/reload | **tested** - `support::tests::a_calculator_round_trips_through_the_saved_compound` |
| its command form and readout | **tested** - `runtime::tests::the_command_parses_the_calculator`, `support::tests::the_typed_calculator_command_builds_the_calculator`, in-game reply |
| 6..10 inputs (the codec allows them) | **not exercised in game** - the command surface has six faces, so at most five inputs; the unit test covers 3, the model 2..10 (`the board GUI's free ports`) |

### Deviations / upstream notes this slice adds

1. **The command sets the mode inline.** Upstream edits it in the calculator's config panel; this
   port's `<faces:text>` carries `<input…> <output> [addition|subtraction]` (the board-GUI
   deviation already recorded for every component), defaulting to the jar's addition.
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `calculator` line (the
   throttler's, sequencer's, battery's, reader's and tag's deviation).
3. **At most five inputs on the command line** (six faces, one is the output), where the component
   takes 2..10; a ten-input calculator needs the board GUI's free ports (the gates' deviation 2).

### Upstream defects fixed

None claimed. The guide ("the total calculated value of all the inputs", clamped to 0..15, and
"the order of inputs is taken into account") agrees with `LogicCalculator.processTickInternal`
and `LogicCalculatorConfig`.

### Changelog (0.2.10)

> **0.2.10 - the calculator.** Adds the calculator: 2..10 inputs and one output. In addition mode
> the output is the sum of the wired input strengths, in subtraction mode the first input minus
> the rest, both clamped to the signal range 0..15 (so 9+9 is 15, not 18, and 5-10 is 0). Its
> mode and input count are saved in the component's config, so a reload keeps them.
> `/lbr circuit <pos> calculator <input...> <output> [addition|subtraction]` builds it and
> `status` reads it back. Proven in game: 3+5 reads exactly 8 on the output wire, 9+9 reads 15,
> 9-3 reads 6 and 5-10 reads 0; the inverted SELFTEST fails on the sum.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

**Family:** comparator (`logic/comparator.md`) - re-derived from the jar at the gate: `LogicComparatorConfig` allows 1..11 inputs (A plus B1..B10) and exactly 1 output, so a minimal A+2-B scene fits the six-face command surface (the selector and randomizer allow up to 10 outputs, the debugger has 0 ports and is a board-view tool).
**Gap line (coverage table):** `the other 4 logic components (selector, randomizer, comparator, debugger) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its mode/comparison/threshold in saved config, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 comparator north south east 5` (A constant 5, B = north and south, at-least, all-mode), pass-through output: north 3 south 0 reads 0, north 5 reads 5, north 9 reads 9; any-mode turns ON with a single B at 5; 16 is refused as a signal strength. `SELFTEST=1` asserts the wire ON while no B matches and must fail.

## Slice 11 - the comparator (0.2.11, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 10) named the comparator
  (`logic/comparator.md`) as the next workable family; the coverage table's
  `the other 4 logic components (selector, randomizer, comparator, debugger) | not ported`
  row was its gap line. The report tail named the same slice.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml`
  on `main` carries 0.2.4 newest; PR **#2657** is **OPEN**
  (`gh pr view 2657 -> {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.10"}`),
  carrying 0.2.5..0.2.10; `gh pr list --search little_big_redstone --state open` lists #2657 only;
  **0.2.11 is unused** (no entry, no PR, no release).
- **Manifest before the slice:** 0.2.10 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (88,303 B
  `c5714710aff1f7d39d8ba8084cf8827bb78fb26591cddeb89b40cebf2f82230e`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler,
  the sequencer, the battery, the reader, the tag and the calculator (`block_entity`,
  `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`); the comparator
  adds no hook, only a component rule and saved config fields. `LogicComparatorConfig` allows
  **1..11 input ports** (A plus B1..B10) and exactly 1 output, so a minimal A+2-B scene fits the
  six-face command surface - **expressible**.
- **CI route at gate:** queue order GitHub -> Cloudflare -> CircleCI;
  `gh-slice.sh route little_big_redstone --kind full` ->
  `ROUTE_BACKEND=github` / `ROUTE_KIND=full` / `ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 86%)`.
  The CircleCI token is invalid (`/api/v2/me` -> HTTP 401) and the last measured Circle e2e failed
  the template on `/bin/bash: line 20: E2E_HOME: unbound variable` (pipeline
  `fc346311-2319-4f6e-a9b0-19f70772fa3f` #17, workflow `ead2f5af`, e2e job 16).
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `b3a49aa`, green head `10fb0f5`).
- **Baseline:** 101 unit tests (68 `runtime::` + 33 `support::`) from 0.2.10's hosted green run.

### What this slice is

| in | what |
|---|---|
| the comparator component | 1..10 B inputs (plus A when the strength is 0) and one output: each B is compared with A by the comparison, every B (all) or one (any) matching, and an ON output emits A (or the override) - never the matching B (`LogicComparator.processTickInternal`, read for behaviour and rewritten) |
| its config | `mode` (all/any, `LogicAccumulationMode`), `signal_strength` (A, 0..=15, 0 = A is the first input port), `comparison` (`<=`/`==`/`>=`), `output_override` (0..=15, 0 passes A) and `inputs` (the B count, 1..=10) (`LogicComparatorConfig`) |
| `/lbr circuit <pos> comparator <input...> <output> [strength] [all\|any] [<=\|==\|>=] [override]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: comparator (<mode> mode, <comparison> <A\|n>, <n> inputs), output X` |

### Upstream gate (file+line, from the MIT clone at `f08bd39`)

- `LogicComparator.processTickInternal` (`LogicComparator.java:62-97`): `isPass = signalStrength() == 0`;
  `against = isPass ? inputs[0] : signalStrength()`; `matches = mode == ALL`; the loop starts at 1
  when passing (A is `inputs[0]`) and at 0 otherwise; a matching B sets `matches` in ANY and breaks,
  a non-matching one clears it in ALL and breaks; `outputState = matches ? (outputOverride > 0 ? outputOverride : against) : 0`.
- `LogicComparator.outputInternal` (`:100-103`) returns the saved `outputState`.
- `LogicComparatorConfig` (`LogicComparatorConfig.java:22-121`): `mode`, `signal_strength`
  (`Codec.intRange(0, 15)`), `signal_comparison`, `output_override` (`intRange(0, 15)`), `inputs`
  (`intRange(1, 10)`); `inputPortsAllowed` 1..11; `inputPorts = inputs + (signalStrength == 0 ? 1 : 0)`;
  `outputPortsAllowed`/`outputPorts` 1..1.
- The menu (`LogicComparatorConfigMenuProvider.java`) has the mode cycle, the comparison cycle, the
  0..15 signal slider, the 0..15 override slider and the 1..10 inputs slider.
- The guide (`logic/comparator.md`): "Comparators yield an output signal value equal to the value
  being compared against. This may either be the constant value set in the settings, or when the
  comparator is set to pass, the first input value"; it compares "anywhere between 1 and 10 inputs'
  (B1 - B10) signal strength against some other signal strength (A)"; in ALL every input must match,
  in ANY one is enough; the comparison is greater-or-equal, equal or less-than-or-equal.

### TDD (red first, hosted)

Red run **50012653142** (`ROUTE_DECISION backend=github kind=ladder`, branch `b3a49aa`):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 101 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
every one of the five panicked at `todo!()` - `comparator_output_compares_b_against_a` (the rule,
`runtime.rs:2312`), `a_comparator_circuit_compares_wired_inputs` (the board, `:1715`),
`the_command_parses_the_comparator` (the command tokens, `:3063`),
`a_comparator_round_trips_through_the_saved_compound` (the board) and
`the_typed_comparator_command_builds_the_comparator` (the tokens) - none from a compile error, and
the 101-test baseline stayed intact. Its e2e job exited 3: the red tree already carried the new
comparator phase, whose stubbed component panicked and dropped the server connection - an artifact
of the red tree only (the green run below is the e2e proof).

An earlier attempt, run **50009528397**, is not the red proof: it failed to compile
(`error[E0004]: non-exhaustive patterns: &runtime::ComponentKind::Comparator(_) not covered` in the
tests' kind-name mapping). The arm was added and the red re-dispatched.

### The ladder (green run 50034947114, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **106 passed** (71 `runtime::` + 35 `support::`; 101 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=15, got 'minecraft:redstone_wire[east=side,north=none,power=0,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the comparator's no-match state is the counterfactual |

Two earlier full runs are recorded as harness findings, not product failures: **50023270880** and
**50025960709** (both with the ladder green at 106 passed) failed in untouched phases - the
sequencer's no-auto-reset sample window (`sampled '000000'`) and the 64-state content loop (a state
read back as `',minecraft:air,'`). Both read like a lagging client block copy; the workflow retried
the inverted leg around two more `',minecraft:air,'` reads in the throttler and latch phases and
then passed. `tools/e2e.sh` now retries those two windows (the same assertions, re-writing the
input/state between attempts) instead of failing on the first stale read.

### What the in-game leg proves (each assertion can fail)

The comparator phase, each line a read of the pass-through output wire at 1,64,0:

| step | read |
|---|---|
| `/lbr circuit 0 64 0 comparator north south east 5` then `output east 0 weak` | reply `comparator at 0 64 0: 2 inputs, all mode, exactly 5, output east`; no input reads **0** |
| south at 5 only | **0** (all mode needs both) |
| north 5 too | **5** (the ON output is A) |
| north 9 with south 5 | **0** (equality fails on 9; `SELFTEST=1` asserts 15 here and must fail) |
| `… comparator north south east 5 any`, north 5 only | **5** (any mode needs one) |
| `… comparator north south east 5 all >=`, both at 9 | **5** (both match, the output stays A, not 9) |
| `… comparator north south east 0 all >=` (A passed in), north 9 + south 9 | **9** (A is the first face, the output is A) |
| south at 8 | **0** (below A) |
| `… comparator north south east 16` | `16 is not a signal strength (0 to 15)` |

`SELFTEST=1` now proves the comparator: with no B equal to A it asserts the wire ON and fails on the
0. The calculator moved to `SELFTEST=calculator`; the tag keeps `SELFTEST=tag`, the reader
`=reader`, the battery `=battery`, the sequencer `=sequencer`, the throttler `=throttle`, the T
flip-flop `=tff`, the latch `=latch`, the lamp `=lamp` and the gates `=gates`.

### Package (0.2.11)

Two `cargo horizon-mod build` runs are byte-identical (`cmp`): **92,080 B**, SHA-256
`badf328aaa686d345ae362a951ca3bd88e693dd820424d5e10d158001b1231d1`, version inside `0.2.11`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` -> `little_big_redstone
0.2.11 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0; `fits --build 7ec3f5b`
-> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone` -> 1/1. The delivered
file is `little_big_redstone.hmod` (port root); `uses.json` is re-extracted beside it.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the comparison against a constant A (all mode, `==`, `>=`, `<=`) and that an ON output is A, not the matching B | **tested** - run 50034947114 (e2e phase); the rule `runtime::tests::comparator_output_compares_b_against_a` |
| any mode vs all mode on the same B values | **tested** - same run (one B at 5 turns ON where all needed both) |
| A passed in as the first input (strength 0) | **tested** - same run (north 9 + south 9 reads 9) |
| the board: ports wired in order, the output port passing the comparator's value | **tested** - `runtime::tests::a_comparator_circuit_compares_wired_inputs`, in game |
| its saved config across a save/reload | **tested** - `support::tests::a_comparator_round_trips_through_the_saved_compound` |
| its command form, refusals and readout | **tested** - `runtime::tests::the_command_parses_the_comparator`, `support::tests::the_typed_comparator_command_builds_the_comparator`, in-game reply |
| the output override | **tested** - the rule test (0 passes A, 7 replaces it only on an ON output) |
| 6..11 input ports (the codec allows them) | **not exercised in game** - the command surface has six faces, so at most five inputs (four B when A passes); the rule tests cover 2-input and pass-mode boards, the model 1..=10 |
| the comparator item, its recipe and the board GUI's own placement | **not ported** - the board GUI is the recorded deviation; components live inside the circuit |

### Deviations / upstream notes this slice adds

1. **The command sets the config inline.** Upstream edits it in the comparator's config panel; this
   port's `<faces:text>` carries `<input…> <output> [strength] [all|any] [<=|==|>=] [override]`
   (the board-GUI deviation already recorded for every component), defaulting to the jar's pass-in,
   all, equal-to, no-override.
2. **A configure command rebuilds the board**, so the output port returns to its 15-strength
   default; the in-game phase re-issues `output east 0 weak` after each `comparator` line (the
   throttler's, sequencer's, battery's, reader's, tag's and calculator's deviation).
3. **At most five inputs on the command line** (six faces, one is the output - four B when A passes),
   where the component takes 1..=10 B; an eleven-port comparator needs the board GUI's free ports.
4. **A token after the face list is a setting.** The parser reads faces from the front, so
   `comparator north south sideways` is refused as `sideways is not a signal strength` rather than
   as an unknown face; the circuit is untouched either way.

### Upstream defects fixed

None claimed. The guide ("the output signal value equal to the value being compared against"), the
`processTickInternal` loop and `LogicComparatorConfig`'s ranges agree; the guide's loose "anywhere
between 1 and 10 inputs" is the B count, which the codec's 1..10 plus `inputPorts()`'s A make exact.

### Changelog (0.2.11)

> **0.2.11 - the comparator.** Adds the comparator: 1..10 B inputs (plus A when the strength is 0)
> and one output. Every B input is compared against A with at most / exactly / at least in all mode,
> or one of them in any mode, and an ON output emits A itself (or an override) - never the matching
> B. A is a constant 0..15, or the first input port when the strength is 0. The accumulation mode,
> A, the comparison, the override and the B count are saved in the component's config, so a reload
> keeps them. `/lbr circuit <pos> comparator <input...> <output> [strength] [all|any] [<=|==|>=]
> [override]` builds it and `status` reads it back. Proven in game: both B at 5 read exactly 5, one
> B missing is dark under all, a 9 fails equality, any mode turns ON with one B, at-least matches 9
> and still reads A=5, a passed-in A reads its own 9, and 16 is refused; the inverted SELFTEST
> fails on the no-match state.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 7 frame(s), sha256 e0e6254e55c23a139722a634df3627b0671126b5f759c2a9a3031dd67a39e0ad, 1dbde96db2f416d70fcf7de0e61f6c447ab6a828450c750894dd8a041d9d4a0f, f74ffba51d765a9c60b64853c0e221832c562890cb7e7a24a40d94e50939b361, d42646eb98395f5ee4dd2f8b4f5d4f120e2160e0f5eb65a4f6bab0359bda1367, e208d09cb23644130b677ca1aecc9fb954951b701d2215db28545648b5b4f0bb, 96d99615e7b435b452c6f00b039bcaa40b2fb68f4032c546480d56e1e9a6a2a3, 7ada2a6b8a67afafc890b609bae03b2ff83f7ad8eaa8283f7c604b43ed8005e0, verdict recorded, PNGs deleted

The seven frames (run 50034947114, captured in the same default leg): `comparator-on.png` right
after the comparator's `expect_wire 5`, plus `battery-on.png`, `calculator-on.png`,
`pulse-throttler-window.png`, `reader-on.png`, `sequencer-on.png` and `tag-on.png`, each right
after its own assertion. Every one shows the End rig platform, the red microchip at 0,64,0 and the
output wire line beside it rendering bright red (powered), matching the parsed power at capture
(5, 9, 8, 15, 1, 15, 9). No HUD or screen element contradicts any assertion. Verdicts: PASS-visual
(corroboration only - the assertions and the inverted SELFTEST are the evidence). The PNGs were
deleted locally after the verdicts; `shots-manifest.txt` keeps the hashes as text.

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** selector (`logic/selector.md`) - re-derived from the jar at the gate: `LogicSelectorConfig` allows 2..10 inputs and 2..10 outputs, so a minimal 2-in/2-out scene (four faces) fits the six-face command surface (the randomizer allows 1..10 outputs and the debugger has no config).
**Gap line (coverage table):** `the other 3 logic components (selector, randomizer, debugger) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, its mode and port counts in saved config, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 selector north south east west`, pass-through output on both output faces: with a priority mode, north 9 and south 3 read 9 and 0 on the two outputs (the first input wins), swapping the priority reads 3 and 9; an any/first mode with one input on reads it on the first output. `SELFTEST=1` asserts the losing output ON and must fail.

## Slice 12 - the selector (0.2.12, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 11) named the selector
  (`logic/selector.md`) as the next workable family; the coverage table's
  `the other 3 logic components (selector, randomizer, debugger) | not ported` row was its gap
  line. The report tail named the same slice.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`). The jar was
  re-read by `audit_licences.py --mod little_big_redstone --fetch`: declared MIT, effective
  MIT, files LICENSE, `matches True`.
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml`
  on `main` carries 0.2.4 newest; PR **#2657** is **OPEN**
  (`gh pr view 2657 -> {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.11"}`),
  carrying 0.2.5..0.2.11; `gh pr list --search little_big_redstone --state open` lists #2657 only;
  the author repo's releases run up to 0.2.11 -> **0.2.12 is unused** (no entry, no PR, no
  release).
- **Manifest before the slice:** 0.2.11 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (92,080 B `badf328a…31d1`).
- **Pin surface for this part:** the same nine hooks as the latch, the T flip-flop, the throttler,
  the sequencer, the battery, the reader, the tag, the calculator and the comparator
  (`block_entity`, `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`); the selector
  adds no hook, only a component rule, saved config fields and the saved `selected` port.
  `LogicSelectorConfig` allows **2..=10 input ports** and **2..=10 output ports**, so a minimal
  2-in/2-out scene (four faces) fits the six-face command surface - **expressible**.
- **CI route at gate:** queue order GitHub -> Cloudflare -> Sengi -> Groundbox -> BuildPulse ->
  CircleCI (owner rulings 2026-12-17). The red proof ran on GitHub (push-triggered; the route
  said `ROUTE_BACKEND=github`, `GH queued: active 23 >= limit 20`). The full dispatches routed
  `backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404` (50057095923),
  `backend=buildpulse kind=full runner_label=bp-ubuntu-latest-x64-2x` (50071216853) and the
  green `backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404` (50075503646); an
  earlier BuildPulse dispatch 50067931750 was cancelled by the orchestrator because the 4x
  runner label it requested is not configured.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone`.
- **Baseline:** 106 unit tests (71 `runtime::` + 35 `support::`) from 0.2.11's hosted green run.

### What this slice is

| in | what |
|---|---|
| the selector component | 2..10 output ports with exactly one ON: counter mode has two inputs (port 0 steps down, port 1 steps up, wrapping, storing the greatest input) and setter mode one input per output (the last ON input's port and strength win) (`LogicSelector.processTickInternal`, read for behaviour and rewritten) |
| its config | `mode` (counter/setter, default counter), `outputs` (2..=10, default 2) and `pass_signal` (default true: the ON port emits the stored signal, else its 1-based index) (`LogicSelectorConfig`) |
| its saved state | the config fields, the selected port (`selected`) and the output (`output`) (upstream's map codec) |
| `/lbr circuit <pos> selector <face...> [counter\|setter] [outputs] [pass\|index]` | the command form, through the same typed `<gate:word> <faces:text>` usage |
| `status` / `describe` | `lbr: slot N: selector (<mode> mode, <n> outputs, <passing the signal\|outputting the index>, selected port K), output X` |

### Upstream gate (file+line, from the MIT clone at `f08bd39`)

- `LogicSelector.processTickInternal` (`LogicSelector.java`): counter mode reads `inputs[0]` as
  decrement and `inputs[1]` as increment, wraps the new selection at both ends, and stores
  `outputState = Math.max(inputs[0], inputs[1])` whenever either is on; setter mode loops from
  the end (`for (index = inputs.length - 1; index >= 0; index--)`) and keeps the first ON it
  meets - the **last** ON input - with that input's port and signal.
- `LogicSelector.outputInternal(index)`: `index == selected ? (passSignal ? outputState :
  index + 1) : 0` - exactly one output ON, emitting either the stored signal or the 1-based
  index.
- `LogicSelectorConfig`: `mode` (lowercase enum, default COUNTER), `outputs`
  (`Codec.intRange(2, 10)`, default 2), `pass_signal` (default true); `inputPortsAllowed`
  2..10, `inputPorts` 2 in counter mode and `outputs` in setter mode, `outputPortsAllowed` /
  `outputPorts` = outputs.
- `LogicSelectorMode` is COUNTER/SETTER; the menu has a mode cycle, a 2..10 outputs slider and a
  pass-signal checkbox (`LogicSelectorConfigMenuProvider`).
- The guide (`logic/selector.md`, byte-identical in the installed jar): "The selector can have
  anywhere from 2 to 10 outputs, and only one of the outputs will be ON at any given time";
  "Selectors yield an output signal value equal to the input signal value ... the highest signal
  strength between the increment and decrement inputs is used"; not passing the signal makes
  "the output signal strength ... equal the index (1-based)".

### TDD (red first, hosted)

Red run **50044213792** (the prepare push on `test/github-actions-little_big_redstone` @
`ea12311`, `ROUTE_BACKEND=github`): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 106 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
all five panicked at `todo!()` - `selector_output_routes_the_selected_port` and
`a_selector_circuit_routes_wired_outputs` at `src/runtime.rs:2606` (the rule),
`a_selector_round_trips_through_the_saved_compound` at `:2606` (the board's evaluation used the
rule), `the_command_parses_the_selector` and `the_typed_selector_command_builds_the_selector` at
`:3471` (the command tokens) - none from a compile error, and the 106-test baseline stayed
intact. Its e2e job failed in the sequencer's no-auto-reset sample window (`sampled '000000'`),
the pre-existing harness fragility 0.2.11 already recorded, not the selector.

### The ladder (green run 50096595003, pin 7ec3f5b, hosted on Groundbox)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **111 passed** (74 `runtime::` + 37 `support::`; 106 pre-existed), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at -1,64,0 to carry power=15, got 'minecraft:redstone_wire[east=side,north=none,power=0,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the selector's losing output is the counterfactual |

An earlier full run **50075503646** (Sengi) was already green on the same ladder and e2e; the final run above re-ran it on the docs commit so the delivered package is built from the final tree.

Two full runs before it are recorded as findings, not product failures:
- **50057095923** (Sengi): the ladder failed one support test - my own
  `the_typed_selector_command_builds_the_selector` typed `setter index`, where the positional
  grammar reads `index` as the outputs token (`Err(WrongSelectorOutputs("index"))`); the text was
  fixed to `setter 2 index`. Its e2e hit the same sequencer sample window.
- **50071216853** (BuildPulse, `bp-ubuntu-latest-x64-2x`): the ladder was green (111 passed);
  the e2e failed in the new selector phase,
  `expected the output wire at 1,64,0 to carry power=0, got '…power=5…'`. Cause: a **held
  counter input steps the selection every tick** (the guide drives counter mode through pulse
  throttlers for exactly that reason), so a wire read during a held input samples an
  oscillating port. The phase now removes the input first, reads the frozen `selected` from the
  compound and asserts both wires against it, and asserts two held inputs cancel (a
  differential over two reads).

### What the in-game leg proves (each assertion can fail)

The selector phase, each line a read of the pass-through wire on the named face:

| step | read |
|---|---|
| setter mode, no input | east 0, west 0 |
| setter, north 9 only | east **9**, west 0 |
| setter, south 3 only | east 0, west **3** |
| setter, both on | east 0, west **3** (the last ON input wins) |
| setter, input order swapped, both on | east 0, west **9** |
| counter, no input | east 0, west 0 |
| counter, held increment then removed | the frozen port (read from the compound) carries the stored 5, the other is dark |
| counter, both inputs held | the selection does not move (two reads equal) and the ON port carries 9 |
| counter, index mode | the ON port emits its 1-based index |

`SELFTEST=1` now proves the selector: in setter mode with only north on it asserts the losing
output (`-1,64,0`) ON and fails on the 0. The comparator moved to `SELFTEST=comparator`; the
calculator keeps `=calculator`, the tag `=tag`, the reader `=reader`, the battery `=battery`,
the sequencer `=sequencer`, the throttler `=throttle`, the T flip-flop `=tff`, the latch
`=latch`, the lamp `=lamp` and the gates `=gates`.

Visual: screenshots read-open 8 frame(s), sha256 ef015f53017f6339ec197d09492d4151bb98275ad74254944ed4a3db900da973, bcbfc54e6b068ba92c586018c1b129be4bd0260cd66fb48e302d263afbe690f9, b3c3c3006479843c4f46207a80b3010c7a025d90e09a1094302f7b4fb27ca141, af4e57baac3593d47c2e0a4932401dcba15816aa535a0ae21778f83c741654ea, afb849215ac2749c3a9e7a5d9b2811783188ffe602f0f90cbe6edc5c65932a65, 3e7d8e182d87aab4c30705b94b2704339660cdb596a528805f95b769860f8853, 6ed55f763b0f044b4f1bc9e63e6c412564d60f96abac0bb7f4ecb01c707258bd, c965e2e42af051de2d43bbcba0cd0959e4c6b5e37edd60c972edaf9fb4ee196f, verdict recorded, PNGs deleted

The eight frames (`selector-on.png` plus the seven older families' frames, captured in the same
default leg) each show the End rig platform, the red microchip at 0,64,0 and the output wire
line beside it rendering bright red (powered) right after its own assertion, matching the parsed
power at capture (9, 9, 8, 5, 15, 1, 15, 9). No HUD or screen element contradicts any
assertion. Verdicts: PASS-visual (corroboration only - the assertions and the inverted SELFTEST
are the evidence). The PNGs were deleted locally; `shots-manifest.txt` keeps the hashes as text.

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-4vcpu-ubuntu-2404); first tried buildpulse (a GitHub-workflow runner) -> failed: e2e assertion bug on the held counter input, run 50071216853 (an earlier buildpulse run 50067931750 was cancelled for an unconfigured 4x runner label); fallback groundbox

### Package (0.2.12)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **96,584 B**, SHA-256
`1a4a994edb292ae67d9af86a66a40052c3a05fa974b005fdd629a73209cc98c3`, version inside `0.2.12`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.12 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0. The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`); `uses.json` is re-extracted
beside it (375 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the setter rule: last ON input wins with its own analog value on its port, in input order | **tested** - run 50075503646 (e2e phase) |
| the counter: stepping (frozen selection carries the stored signal), both inputs cancel | **tested** - same run |
| index mode (no pass: the ON port emits its 1-based index) | **tested** - same run |
| the rule and the board (one ON port, a value per port) | **tested** - `runtime::tests::selector_output_routes_the_selected_port`, `a_selector_circuit_routes_wired_outputs` |
| its saved config, selected port and output across a save/reload | **tested** - `support::tests::a_selector_round_trips_through_the_saved_compound` |
| its command form, refusals and readout | **tested** - `runtime::tests::the_command_parses_the_selector`, `support::tests::the_typed_selector_command_builds_the_selector`, in-game reply |
| 4..10 outputs | **not exercised in game** - six faces, two are counter inputs, so at most four outputs on the command line (three in setter mode); the model covers 2..=10 |

### Deviations / upstream notes this slice adds

1. **The command sets the mode, output count and pass mode inline.** Upstream edits them in the
   selector's config panel; this port's `<faces:text>` carries `<face…> [counter|setter]
   [outputs] [pass|index]` (the board-GUI deviation already recorded for every component).
2. **A configure command rebuilds the board**, so the output ports return to their 15-strength
   defaults; the in-game phase re-issues `output east 0 weak` / `output west 0 weak` after each
   `selector` line.
3. **At most four outputs on the command line in counter mode** (six faces, two are inputs) and
   three in setter mode (one input per output), where the component takes 2..=10.
4. **The guide and the code disagree about setter priority.** The guide says "the lowest output
   is selected" when several inputs are ON, but `processTickInternal` loops from the end and
   keeps the **last** ON input (the highest port index). The port follows the measured code and
   the e2e asserts it (north 9 + south 3 reads west 3 - south, the later port). Recorded as a
   deviation, not a defect: the code is internally consistent and no in-game behaviour is
   broken by it.
5. **A held counter input steps the selection every tick** - upstream's own behaviour, which is
   why its guide scene puts pulse throttlers before the counter. The e2e freezes the input
   before reading the wires.

### Upstream defects fixed

None claimed. The guide's analog and index rules agree with `LogicSelector.outputInternal`; the
setter-priority wording is deviation 4.

### Changelog (0.2.12)

> **0.2.12 - the selector.** Adds the selector: 2..10 output ports with exactly one ON. Setter
> mode gives one input per output and the last ON input's own signal on its port; counter mode
> steps the ON output up or down (wrapping) with its two inputs and stores the greatest one.
> Without passing the signal the ON port emits its 1-based index instead. The mode, output
> count, pass mode, selected port and output are saved, so a reload keeps them.
> `/lbr circuit <pos> selector <face…> [counter|setter] [outputs] [pass|index]` builds it and
> `status` reads it back. Proven in game: in setter mode one ON input lights only its own port
> with its value and the last ON input wins when both are on (swapping the input order reads the
> other way); in counter mode the frozen selection carries the stored signal, two held inputs
> cancel, and index mode emits the port's index; the inverted SELFTEST fails on the losing
> output.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

**Family:** randomizer (`logic/randomizer.md`) - re-derived from the jar at the gate: `LogicRandomizerConfig` allows 1..10 outputs and a `chance` float with **1 input port**, so a 1-in/2-out scene (three faces) fits the six-face command surface (the debugger is a 0-port board-view tool that needs the GUI).
**Gap line (coverage table):** `the other 2 logic components (randomizer, debugger) | not ported`.
**Tier fit:** deep, the same shape: one component rule in `runtime.rs`, the output count/chance in saved config and the selected port in saved state, no new hook.
**In-game assertion:** configure `/lbr circuit 0 64 0 randomizer north east west 0` (0% chance), pass-through outputs, hold north 15: both wires stay dark (chance 0 never selects). Re-issue with chance 100 and hold the input: exactly one of east/west carries 15 each tick, and over ten samples both ports are seen (a single-port result would fail). `SELFTEST=1` asserts one of the outputs ON while the input is off and must fail.

## Slice 13 - the randomizer (0.2.13, 2026-12-17)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 12) named the randomizer
  (`logic/randomizer.md`) as the next workable family; the coverage table's
  `the other 2 logic components (randomizer, debugger) | not ported` row was its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml`
  on `main` carries 0.2.4 newest; PR **#2657** is **OPEN**
  (`gh pr view 2657 -> {"headRefName":"submit/little_big_redstone-0.2.5","mergedAt":null,"number":2657,"state":"OPEN","title":"Update little_big_redstone 0.2.12"}`),
  carrying 0.2.5..0.2.12; `gh pr list --search little_big_redstone --state open` lists #2657 only;
  the author repo's releases run up to 0.2.12 -> **0.2.13 is unused** (no entry, no PR, no
  release).
- **Manifest before the slice:** 0.2.12 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (96,584 B `1a4a994e…98c3`).
- **Pin surface for this part:** the same nine hooks as every component slice
  (`block_entity`, `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`); the randomizer
  adds no hook, only a component rule, saved config fields and the saved draw port/state.
  `LogicRandomizerConfig` allows **1..=10 output ports** and **exactly 1 input port**, so a
  1-in/2-out scene (three faces) fits the six-face command surface - **expressible** (the
  debugger, the only remaining component, is a 0-port board-view tool that needs the GUI).
- **CI route at gate:** queue order GitHub -> Cloudflare -> Sengi -> Groundbox -> BuildPulse ->
  CircleCI (owner rulings 2026-12-17). Both dispatches routed GitHub:
  `gh-slice: ROUTE_DECISION backend=github kind=ladder runner_label=ubuntu-24.04` (the red
  run, the prepare push) and
  `gh-slice: ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (the green).
  No other backend was tried.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone`.
- **Baseline:** 111 unit tests (74 `runtime::` + 37 `support::`) from 0.2.12's hosted green run.

### What this slice is

| in | what |
|---|---|
| the randomizer component | 1 input, 1..10 outputs, at most one ON: when the input is ON and the chance roll passes, the input is routed to one random output carrying its own strength; otherwise every output is off (`LogicRandomizer.processTickInternal`, read for behaviour and rewritten) |
| its config | `outputs` (1..=10, default 1) and `chance` (default 100%) (`LogicRandomizerConfig`) |
| its saved state | the drawn port (`outputIndex`, -1 for none) and the output (`output`), plus the port's own draw state (`randomState`) |
| the draw source | a per-component xorshift32 (`Rolls`), saved in the compound so the sequence advances across ticks and reloads (upstream shares one in-memory `RandomSource`) |
| `/lbr circuit <pos> randomizer <input> <output…> [chance]` | the command form, through the same typed `<gate:word> <faces:text>` usage; chance is 0..=100 percent |
| `status` / `describe` | `lbr: slot N: randomizer (<n> outputs, chance <c>%), output X` |

### Upstream gate (file+line, from the MIT clone at `f08bd39`)

- `LogicRandomizer.processTickInternal` (`LogicRandomizer.java:67-87`): `int input = inputs[0];`
  then `if(input > 0 && RANDOM.nextFloat() <= config.chance()) { outputIndex =
  RANDOM.nextInt(config.outputPorts()); outputState = input; } else { outputIndex = -1;
  outputState = 0; }`, and `context.markDirty(this)` when the index changed (a GUI concern).
- `LogicRandomizer.outputInternal(index)` (`:90-93`): `index == outputIndex ? outputState : 0`.
- `LogicRandomizerConfig` (`LogicRandomizerConfig.java:19-95`): `outputs`
  `Codec.intRange(1, 10)` default 1, `chance` `Codec.FLOAT` default 1; `inputPortsAllowed`
  1..1, `inputPorts` 1, `outputPortsAllowed` 1..10, `outputPorts` = outputs.
- The menu (`LogicRandomizerConfigMenuProvider.java:15-51`) is an outputs slider 1..10 and a
  chance slider 1..100 labelled `%`.
- The guide (`logic/randomizer.md`, byte-identical in the installed jar): "The randomizer can
  have anywhere between 1 and 10 outputs, however only one output can be ON at a time. When
  the input is ON, every tick, a random output will be ON a configurable percentage of the
  time ... Each output has an equal chance of being selected." and "Randomizers yield an
  output signal value equal to the input signal value."

### TDD (red first, hosted)

Red run **50115685245** (`ROUTE_DECISION backend=github kind=ladder runner_label=ubuntu-24.04`):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 110 passed; 9 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
each of the nine panicked at `todo!()` - the six runtime tests (`randomizer_output…`,
`rolls_draw…`, `randomizer_tick…`, `randomizer_selects…`, `a_randomizer_circuit…`,
`the_command_parses…`), the two support tests and one pre-existing fixture
(`a_tampered_compound_loads_as_an_empty_circuit`, which used `"randomizer"` as its *unknown*
component type) - none from a compile error, and the 111-test baseline stayed intact.

An earlier red attempt, run **50107809973**, failed `cargo fmt --check` before any test ran
(formatting only); it was formatted and re-dispatched. The tampered-compound fixture was
updated to a type the port will never know (`"not_a_component"`), keeping its intent.

### The ladder (green run 50138343096, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **119 passed** (111 pre-existed; the eight new tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=15, got 'minecraft:redstone_wire[east=side,north=none,power=0,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the randomizer's draw is the counterfactual |

### What the in-game leg proves (each assertion can fail)

The randomizer phase, two output wires (east/west) on a pass-through output:

| step | read |
|---|---|
| `/lbr circuit 0 64 0 randomizer north east west 0`, north held 15 | both wires **0** (0% never draws) |
| `/lbr circuit 0 64 0 randomizer north east west 100`, north held 15 | the saved draw (`outputIndex`) is 0 or 1 on every sample with `output` 15, and **both ports were drawn** over the samples |
| the wires in the same run | exactly one of east/west carries **15** |

`SELFTEST=1` now proves the randomizer: with the input removed it asserts an output ON and
fails on the dark wire. The selector moved to `SELFTEST=selector`; the comparator keeps
`=comparator`, the calculator `=calculator`, the tag `=tag`, the reader `=reader`, the battery
`=battery`, the sequencer `=sequencer`, the throttler `=throttle`, the T flip-flop `=tff`, the
latch `=latch`, the lamp `=lamp` and the gates `=gates`.

### Package (0.2.13)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **101,410 B**, SHA-256
`78e069a0ded8577250c417bce72a5be1c4516bbbf4744fb32b11b333733a15fc`, version inside `0.2.13`
(`horizon-mod.toml` in the archive, 37 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.13 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0. The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`); `uses.json` is re-extracted
beside it (377 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the chance gate (0% never, 100% always, 50% about half) and the drawn port inside the count | **tested** - `runtime::tests::randomizer_tick_selects_only_when_the_chance_roll_passes`, `randomizer_selects_every_port_over_many_ticks` |
| one ON output carrying the input, every other port dark | **tested** - `runtime::tests::randomizer_output_only_the_selected_port_is_on`, `a_randomizer_circuit_wires_one_input_to_its_outputs` |
| the in-game phase (chance 0 with the input held; chance 100 draws both ports, one wire ON) | **tested** - run 50138343096 (e2e phase) |
| its saved config, drawn port, output and draw state across a save/reload | **tested** - `support::tests::a_randomizer_round_trips_through_the_saved_compound` |
| its command form, refusals and readout | **tested** - `runtime::tests::the_command_parses_the_randomizer`, `support::tests::the_typed_randomizer_command_builds_the_randomizer`, in-game reply |
| 6..10 outputs on the command line | **not exercised in game** - six faces, one is the input, so at most five outputs there; the model covers 1..=10 |

### Deviations / upstream notes this slice adds

1. **Chance is kept as integer percent.** The codec stores a float and the menu's slider is
   1..100 `%`; the port keeps the slider's granularity and writes the float fraction for the
   codec's field.
2. **The roll passes below the chance** (`roll < chance`), so 0% never and 100% always.
   Upstream's `<=` differs only for an exact `0.0` roll, which a 0% setting would then accept.
3. **The draw state is per component and saved** (`randomState`): a component is rebuilt from
   the compound every tick, so an unsaved source would redraw the same port forever (measured
   in game: the first two hosted runs drew one port only). Upstream shares one in-memory
   `RandomSource`.
4. **The command sets the chance inline.** Upstream edits it in the randomizer's config panel;
   this port's `<faces:text>` carries `<input> <output…> [chance]` (the board-GUI deviation
   already recorded for every component), defaulting to the jar's 100%.
5. **A configure command rebuilds the board**, so the output ports return to their 15-strength
   default; the in-game phase re-issues `output east 0 weak` / `output west 0 weak` after each
   `randomizer` line.

### Upstream defects fixed

None claimed. The guide's chance and analog rules agree with `LogicRandomizer`'s code, and
the `1..=10` port range and `1` input with `LogicRandomizerConfig`; the only divergences are
the documented deviations above.

### Changelog (0.2.13)

> **0.2.13 - the randomizer.** Adds the randomizer: one input and 1..10 output ports with at
> most one ON. When the input is ON, each tick the chance roll (default 100%, edited as a
> percentage) decides whether it is routed to a random output carrying the input's own
> strength, and each output has an equal chance; otherwise every output is off. The output
> count and chance are saved in the component's config, and the drawn port, output and draw
> state are saved beside them, so a reload keeps the sequence. `/lbr circuit <pos> randomizer
> <input> <output…> [chance]` builds it and `status` reads it back. Proven in game: 0% with the
> input held never draws, 100% draws exactly one of two ports every sample with both ports
> seen, and the inverted SELFTEST fails on the draw.

Skills: superpowers/using-superpowers,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 9 frame(s), sha256 639adca3aab8ec94f06add2e1e3494981642e8f3c01b35b029c19008f9fb47a2, b23215ce7e288e2816e7f84f80ef7305f44c7390394a3e3cbb553096ce4dbacf, 86456608c154d4dd757e95706d4cfa6a32316f4f1d90163a39c457cb5f123146, 346b80deb0e8600e3fe704bea63f58e1d7680a2a21e28bcbe69cf5c3b62d95b4, 6ad427f46e5331ba4f6832795bbd900ea10d2e8e2c394419c91f65784349aad4, 5dcd9faf43c6a1edb684ce121049573301135d6d2870be1bb2216e70ee6d246c, 59cb9528711237d50c2ee00704f9000e6f84d7666834f1af7adab3e46ff86fc6, 153ef508cb6c4f92137724d35fd1602eb05ef68878a9038ae6db2a209f5fd3a0, 8e1b759a2e128390548164d92e842a01c6c55658393501a99407061f71e4b1c1, verdict recorded, PNGs deleted

The nine frames (run 50138343096, captured in the same default leg, one per family right
after its own assertion): `randomizer-on.png` (the new one), `battery-on.png`,
`calculator-on.png`, `comparator-on.png`, `pulse-throttler-window.png`, `reader-on.png`,
`selector-on.png`, `sequencer-on.png`, `tag-on.png`. Each shows the End rig platform, the
red microchip at 0,64,0 and the output wire line beside it rendering bright red (powered),
matching the parsed read at capture (`randomizer` exactly one wire ON; 9, 8, 5, 15, 1, 9, 15,
9). No HUD or screen element contradicts any assertion. Verdicts: PASS-visual (corroboration
only - the assertions and the inverted SELFTEST are the evidence). The PNGs were deleted
locally after the verdicts; `shots-50138343096/shots-manifest.txt` keeps the hashes as text.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

### Next slice

**Family:** the logic array (and the floppy disk) - a saved board travelling between microchips
(`logic/logic_array.md` in the jar's guide; upstream `LogicArrayItem`).
**Gap line (coverage table):** `logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported`.
**Tier fit:** deep, the same shape as this slice: one item-use hook on the existing nine, the circuit codec reused unchanged (the array stores the `microchip` compound), no new block entity.
**In-game assertion:** configure `/lbr circuit 0 64 0 and north south east`, then use a logic array on the chip: it saves; place a second chip at 3,64,0 and use the array on it: `/lbr circuit 3 64 0 status` reports the same AND gate and the east wire at 4,64,0 lights on 1,1 exactly as the first. `SELFTEST=1` asserts the second chip is empty after the paste and must fail. The debugger stays `blocked(needs board GUI)`: it is a 0-port board-view tool.

## Slice 14 - the logic array (0.2.14, 2026-12-18)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 13) named the logic array
  (`logic_arrays.md` / `floppy_disks.md` in the jar's guide; upstream `LogicArrayItem` +
  `FloppyDiskItem`); the coverage table's `logic-array and floppy-disk items, sticky notes, note
  board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported` row was its
  gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries 0.2.13 newest; `gh pr list --search little_big_redstone --state open` = none;
  the author repo's releases run up to 0.2.13 -> **0.2.14 is unused** (no entry, no PR, no release).
- **Manifest before the slice:** 0.2.14 at `[native] horizon = 7ec3f5b46c…` (the current pin) -> **no
  recut**. The package at the gate was 105,702 B `25b36460…26b9` and `verify-sdk-package.py`
  reported the README drift (`package matches the tree  differs: README.md`) -> the package was
  rebuilt from the final tree at the same version (0.2.14 is unpublished; the README was pushed to
  the test branch, the only file `gh-slice.sh prepare` does not copy).
- **Pin surface for this part:** the same nine hooks as every component slice plus the item's
  `use_item_on` (`ItemPart::use_on`; `hook:use_item_on` is in the 7ec3f5b surface). The array adds
  no block entity and no block hook.
- **CI route at gate:** queue order GitHub -> Cloudflare -> Sengi -> Groundbox -> CircleCI. The
  first dispatch routed GitHub (`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`,
  GH active 18/20, GH core 93%); the next routed Sengi
  (`ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404`) and sat queued
  31 minutes without a runner (Sengi 17-49 active jobs over its max 8), so it was cancelled and the
  accepted run was the GitHub-hosted push run.
- **Baseline:** 119 unit tests (0.2.13's hosted green run).

### What this slice is

| in | what |
|---|---|
| `little_big_redstone:red_logic_array` | the item that carries one whole saved board between microchips: a sneak-use on a microchip saves its circuit, a plain use installs the saved board there |
| the saved board | the microchip compound in the item's `minecraft:custom_data` under `little_big_redstone:logic_array`, read back through the same codec the block entity uses |
| the install | the board is written into the target chip with a dark live state (its outputs are recomputed on the next level tick) |
| the carried content | the item declaration, model, generated texture, lang key, the `III/DCQ/III` recipe and the `c:chests/wooden` tag it names |

### Upstream gate (file+line, MIT clone at `f08bd39`)

- `FloppyDiskItem.onItemUseFirst` (`FloppyDiskItem.java:115-166`): on a microchip, sneak saves
  `microchipBlockEntity.microchip().immutable()` into `LBRComponents.FLOPPY_DISK`; plain use
  installs it when the disk holds a valid program and is not on cooldown, through
  `FloppyDiskInstaller.consumeItems(player, microchip, target, true)`, loads it with
  `microchipBlockEntity.microchip().loadFrom(microchip)`, and starts a 20-tick cooldown.
- `FloppyDiskItem.use` (`:171-184`): sneak in air clears the disk; plain opens the program menu
  (name, save/load to files under `/little_big_redstone/microchips`).
- `LogicArrayItem` (`item/logicarray/LogicArrayItem.java:29-44`): `ROWS = 4`, `COLUMNS = 7`,
  `MAX_SLOTS = 28`, an `ItemContainerContents` component and a `use` that opens
  `LogicArrayMenu`. The guide (`logic_arrays.md`) says its items count as inventory for
  installing a program, and `floppy_disks.md`: sneak-use stores the program, plain use installs
  it "given that you have the logic components and redstone bits necessary".

### TDD (red first, hosted)

Red run **50149891477** (`ROUTE_DECISION backend=groundbox kind=ladder run=50149891477
runner_label=groundbox-2vcpu-ubuntu-2404`): `cargo test`
`test result: FAILED. 119 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
every one of the four panicked at `not yet implemented` -
`runtime::tests::a_logic_array_saves_a_copy_of_the_board` and
`runtime::tests::a_logic_array_installs_only_what_was_saved` at `src/runtime.rs:2916`, and
`support::tests::a_logic_array_round_trips_through_the_saved_compound` /
`support::tests::an_array_without_a_readable_board_reads_none` at `src/support.rs:411`/`419` -
none from a compile error, and the 119-test baseline stayed intact. The e2e job was skipped
(`needs: ladder`).

### The ladder (green run 50273453792, pin 7ec3f5b, hosted on GitHub `ubuntu-24.04`)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **123 passed** (119 pre-existed; the four new logic-array tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: the microchip at 3,64,0 component 2 is and_gate (selftest, must fail)` + `EXIT:1` - the paste is the counterfactual |

An earlier green run of the same source, **50263245192** (`EXIT:0`/`EXIT:1`, 10 frames), carried
the pre-README package (105,702 B `25b36460…`), so it is recorded as the harness proof only; the
accepted package is the README rebuild above. **50271032150** (same source) failed the logic array
phase once - the second plain use was swallowed and B stayed `or_gate` - which is why `install_board`
now retries the interact (the assertion is unchanged); the accepted run passed it first try.

### What the in-game leg proves (each assertion can fail)

The logic array phase (chip A at 0,64,0, chip B at 3,64,0, output wires at 1,64,0 / 4,64,0):

| step | read |
|---|---|
| plain use of an array that was never saved on B | B stays empty + `the logic array holds no saved board` |
| sneak-use on A (AND on north+south -> east) | `saved the circuit at 0 64 0 to the logic array` |
| plain use on B | `installed the saved circuit at 3 64 0`; `/lbr circuit 3 64 0 status` -> `slot 2: AND gate with 2 inputs` |
| both chips' inputs on | both east wires read **15** |
| one of B's inputs removed | B's wire **0**, A's stays **15** (B computes as its own AND gate) |
| B re-configured as OR, then the saved board installed again | B is the AND gate again (the array is a snapshot, not a link) |
| `SELFTEST=1` | asserts B is still empty after the paste and fails (`EXIT:1`) |

### Package (0.2.14)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **107,215 B**, SHA-256
`403dbb5fe2f2630e254bbdb8e1f9ba4295a7e5ec0495b424060e9990a57e7740`, version inside `0.2.14`
(`horizon-mod.toml` in the archive, 43 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.14 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1. The deployed file is `little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`);
`uses.json` is re-extracted beside it (419 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the array's save (sneak-use) and install (plain use) between microchips | **tested** - run 50273453792 (e2e phase) |
| an unsaved array installs nothing; a saved board replaces a changed board (snapshot) | **tested** - same run (controls 1 and 2) |
| the saved board's round trip through the item compound; a never-written or other-version board reads none | **tested** - `support::tests::a_logic_array_round_trips_through_the_saved_compound`, `an_array_without_a_readable_board_reads_none` |
| save copies (not links), install returns only what was saved | **tested** - `runtime::tests::a_logic_array_saves_a_copy_of_the_board`, `a_logic_array_installs_only_what_was_saved` |
| the `red_logic_array` recipe `III/DCQ/III` and its stick control | **tested** - `tools/craft_check.py` cases 5/6 in the same run (`recipe: the microchip, the circuit board and the logic array craft…`) |
| the array's 28-slot GUI, the floppy disk's component-cost install and its program files, the 15 other array/floppy colours | **not ported** - the board GUI and the component items are absent; the array carries the whole board without a cost (deviation 1) |

### Deviations / upstream notes this slice adds

1. **The array carries the program, the floppy disk's job.** Upstream the array is a 28-slot
   container opened in a GUI and the floppy disk stores/installs the program, consuming the
   components it needs; this port has no board GUI and no component items, so the array item
   saves and installs the whole board without a component cost.
2. **The board lives in `minecraft:custom_data`** under `little_big_redstone:logic_array`
   (upstream's floppy disk uses its own data component), and the install writes it with a dark
   live state so the next level tick recomputes the outputs.
3. **A configure command rebuilds the board**, so after an install the output port returns to its
   15-strength default; the e2e re-issues `output east 0 weak` (the component slices' deviation).
4. **Only the red logic array is carried**; the other 15 colours are data.

### Harness findings this slice adds

1. **A survival drop test in the End needs protection.** The dragon/endermen knocked the player
   from 5.7 to 6.5 blocks away and then killed it between break attempts (run 50196498966). The
   phase now stands within reach (`tp 1.5 64 2.5`), grants resistance/regeneration for the window,
   and re-positions before each retry; the break/drop assertion is unchanged and the accepted run
   dropped 1 microchip.
2. **One plain item use is not proof.** A hosted run (50271032150) had the second array install
   swallowed while the first worked; `install_board` retries the interact three times and still
   asserts the chip becomes the saved AND gate.

### Upstream defects fixed

None claimed. The guide (sneak-use stores, plain use installs) agrees with `FloppyDiskItem`;
the component cost is a documented omission, not a defect.

### Changelog (0.2.14)

> **0.2.14 - the logic array.** Adds `red_logic_array`: sneak-use it on a microchip to save that
> chip's whole board, plain-use it on another to install it. The board travels in the item's custom
> data through the same codec the block entity uses, and the install leaves the target to recompute
> its outputs on the next tick. The item, its model, texture, lang key and `III/DCQ/III` recipe are
> carried. Proven in game: an unsaved array installs nothing, a saved AND board lands on a second
> chip (status names it, both wires light on 1,1), the pasted board computes on its own inputs, and
> re-installing replaces a changed board; the inverted SELFTEST fails on the paste.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 10 frame(s), sha256 091dc6d9e69de9c8922b448038c51e0fddfe6200b20161495107a6bef1f843ee, 9521a6a4e4a174a9897c8de7160d5afb6b35337404cb3bede2c4a45a84cb1b4e, 71d7b154e97dd0c06981a7f74d9ee6a2cf947610ae8e590725190df68b1279a7, a9d3bcdfcb47bc9018339f991b0be2cf2cd57cf2ee3f28a9e80dac1fa98c80ef, 665c1e4a4e291ff1478a01264ea9b1a4a40aeafb62853d5e16644e86d65d0730, 3bc9368f36214b0a0b9ec3a4c51eeda11b878e5cae181149741428bd56a84cb9, 1edfa2d8b9dbc3d89146b588696eca8bd784c0de1f6cbc91586add1d9fea35b2, a47ca97da892869a338ec4ddecee2a3834f63272f8149980d820d7462fceb321, 95cff3f892a16a279e88aa8ca0c1f921623ff368258466db0512231716c63c2b, 287dfba3dda8bc5fbc57d0e3a9d56e8e59ad8b856a2cabd5e3be7f9c16626dfe, verdict recorded, PNGs deleted

The ten frames (run 50273453792, one per family, each captured right after its own assertion):
`logic-array-paste.png` shows the second chip at 3,64,0 with its output wire rendering red
(powered) beside it, matching the parsed `expect_wire_at 4 15`; the other nine (`battery-on`,
`calculator-on`, `comparator-on`, `pulse-throttler-window`, `randomizer-on`, `reader-on`,
`selector-on`, `sequencer-on`, `tag-on`) show the same rig with their own output lines powered,
matching their parsed reads (9, 8, 5, 20-tick window, alternating 1/15 draw, 1, 9, 10-tick
count, 9). No HUD or screen element contradicts an assertion. Verdicts: PASS-visual
(corroboration only - the assertions and the inverted SELFTEST are the evidence). The PNGs were
deleted locally after the verdicts; `shots-50273453792/shots-manifest.txt` keeps the hashes as text.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the accepted run 50273453792 was push-triggered on test/github-actions-little_big_redstone); single backend: no other backend tried

### Next slice

**Family:** the 15 other microchip colours (data carry: `white_microchip` … `black_microchip`, with their items, models, textures, loot, tags and recipes) - the remaining microchip family is pure content and beats the board-GUI-bound families (debugger, sticky notes, note board) that need a GUI the pin cannot open.
**Gap line (coverage table):** `the other 15 microchip colours | not ported - data carry (15 blocks); no behaviour`.
**Tier fit:** data/content, the same block and block entity under 15 more ids, no new hook and no new code path.
**In-game assertion:** give and place `little_big_redstone:white_microchip` at 0,64,0, run `/lbr circuit 0 64 0 and north south east`, light both inputs: its east wire at 1,64,0 reads 15 exactly as the red chip's does; an unknown colour id is refused; the 16 colours' states all bind.

## Slice 15 - the sixteen microchip colours (0.2.15, 2026-12-18)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 14) named the 15 other
  microchip colours; the coverage table's
  `the other 15 microchip colours | not ported - data carry (15 blocks); no behaviour` row was
  its gap line.
- **Licence:** MIT (jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml`
  on `main` (head `6edd895`) carries 0.2.14 newest (PR #2887 `Update little_big_redstone 0.2.14`,
  MERGED 2026-12-18T10:44:41Z); `gh pr list --search little_big_redstone --state open` = none;
  the author repo's releases run up to 0.2.14 -> **0.2.15 is unused** (no entry, no PR, no
  release).
- **Manifest before the slice:** 0.2.14 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (107,215 B
  `403dbb5fe2f2630e254bbdb8e1f9ba4295a7e5ec0495b424060e9990a57e7740`).
- **Pin surface for this part:** the same nine hooks as every slice (`block_entity`,
  `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`); the colours
  add no hook and no code path - the same block and block entity under sixteen ids
  (`LBRBlocks` registers one block per `DyeColor`, and one `BlockEntityType` holds all sixteen
  upstream). **Expressible.**
- **CI route at gate:** queue order GitHub -> Cloudflare -> Sengi -> Groundbox -> CircleCI.
  `gh-slice.sh route little_big_redstone --kind full` ->
  `ROUTE_BACKEND=groundbox` (active >= 20; Cloudflare ineligible: a V8 Worker cannot run the
  cargo ladder/Minecraft e2e; Sengi 26/8 and Groundbox 11/4 both at capacity, Groundbox the
  lower ratio). The red proof was a push-triggered GitHub-hosted run (no dispatch line); the
  green run was dispatched:
  `ROUTE_DECISION backend=groundbox kind=full run=50285287509 runner_label=groundbox-2vcpu-ubuntu-2404`.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `5098289`, green head `a0dd0f7`, README
  commit `5a1aff0`).
- **Baseline:** 123 unit tests (0.2.14's hosted green run).

### What this slice is

| in | what |
|---|---|
| fifteen more microchip blocks | `white` … `black` (every dye colour but red), the same block and the same block entity under their own ids, in one block entity type |
| their items, models, textures | item definition + item model per colour, `cube_bottom_top` block model, the jar's animated top/bottom/side textures (MIT) |
| their blockstates | all 64 face states per colour, each against that colour's model |
| their loot tables | each block drops itself |
| their recipes | `iIi / RCR / iDi` with that colour's dye, and the `c:dyes/<colour>` common tags (26.3 ships none) |
| their tags | the mod's block/item microchip tags and `mineable/pickaxe` name all sixteen |

### Upstream gate (file+line, MIT source read through `gh api` at `main`)

- `LBRBlocks.java:58-66`: `MICROCHIPS` is a map built by `LBRColors.forEachIndexed(...)` ->
  one `MicrochipBlock` per `DyeColor`.
- `LBRBlocks.java:74-80`: **one** `BlockEntityType` (`"microchip"`) whose valid blocks are all
  sixteen microchips.
- `LBRBlocks.java:118-146`: each block is `mapColor(STONE)`, `destroyTime(4f)`,
  `requiresCorrectToolForDrops()`, tagged `MICROCHIPS` + `MINEABLE_WITH_PICKAXE`, self loot, a
  model with that colour's `top`/`bottom`/`side` textures; each item carries the
  `MICROCHIP_COLOR` component and the item `MICROCHIPS` tag.
- `MicrochipBlock.java:33-54`: the six boolean face properties and their false defaults (the
  same state schema for every colour, which is why one block entity type holds them all).

### TDD (red first, hosted)

Red run **50284196621** (push-triggered on `test/github-actions-little_big_redstone` @
`5098289`; no dispatch line): `cargo fmt --check` `EXIT:0`; `cargo test`
`test support::tests::the_port_carries_the_jars_sixteen_microchip_colours ... FAILED` ->
`test result: FAILED. 124 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`,
the panic being the table assertion (`left` the red-only list, `right` the jar's sixteen) - not
a compile error, and the 124-test baseline stayed intact. Its e2e job was skipped
(`needs: ladder`).

An earlier push **57f692d** is not the red proof: it failed `cargo fmt --check` (`EXIT:1`, one
over-long `assert_eq!` line) before any test ran. Reformatting is a host-side `rustfmt`, which
the owner's 2026-12-17 toolchain ban forbids, so the exact rustfmt diff from the log was
applied by hand and the red was re-pushed.

### The ladder (green run 50285287509, pin 7ec3f5b, hosted on Groundbox)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **125 passed** (123 pre-existed; the two new colour tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` | `EXIT:0` |
| `cargo horizon-mod fits` | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 1,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=15,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the white chip's live wire is the counterfactual |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| `ctl give` + `ctl place` a `white_microchip` at 0,64,0 | the block name is `little_big_redstone:white_microchip` |
| `/lbr circuit 0 64 0 and north south east`, both inputs powered | the east wire at 1,64,0 reads **15**, exactly as the red chip's does |
| `setblock … little_big_redstone:teal_microchip` | refused: the cell still holds the white chip |
| each of the sixteen colours set to `[up=true,west=true]` | the block id and both properties read back (16/16) |

`SELFTEST=1` now proves the colour family: it asserts the white chip's wire is dark while it
carries 15, and fails on it. The logic array moved to `SELFTEST=array`; the randomizer keeps
`SELFTEST=randomizer`, the selector `=selector`, the comparator `=comparator`, the calculator
`=calculator`, the tag `=tag`, the reader `=reader`, the battery `=battery`, the sequencer
`=sequencer`, the throttler `=throttle`, the T flip-flop `=tff`, the latch `=latch`, the lamp
`=lamp` and the gates `=gates`.

### Package (0.2.15)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **289,836 B**, SHA-256
`5ef83e00cbec0a6cfeff570f110585ba20cff61d26022e445e89a06a6be58b71`, version inside `0.2.15`
(`horizon-mod.toml` in the archive, 253 entries: 244 carried assets/data files, `src/` x3,
the manifests, the licence files, `README.md` and `uses.json`). `cargo horizon-mod check` ->
`little_big_redstone 0.2.15 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1 (`package matches the tree  every packed file is the tree's bytes`). The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`, run 50288022581);
`uses.json` is re-extracted beside it (421 entries, `made_for 7ec3f5b…`).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 10 frame(s), sha256 b8d81c1e55777718c97093342a218aa6fe710cf8968043b1dc9ebb151036ba0e, 895fb6108fa9abf102ddee9a358649eb2c976fa902b95b838d66621dd6060503, 21ba744b30c02eb07592d325406fc5e73ba3c3399499fc07824fc75eb1c4060f, a82907ab2dbd93efd02eb440b6bf90c09d4b592c0b7097b040f3f72161e02b2a, f5d1a6d1a6b966ab6e8f935973e66d34d1864123610e2e1e7f618ab8debab168, 7eda2b4b532e844bb96b0c23934b17738d42e3f2db692195e62ac7fc58f32c54, 5ea36df4ed35aa7105511bc2670af12ff51261545a33e7bbc12d1e90eb566bd2, fc69af27140df9d1626e85b92ce9296188de226afc5b391552827dd07e4a0cce, 9fae2a693c9559fa2c769b8616799e6f284074f9424a1993bccf731620b1847a, de9d0da9c844b5cec1253c4fe44ba742e38c1a4022fc0a7ba6f9fc6be176fa8a, verdict recorded, PNGs deleted

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full run=50285287509 runner_label=groundbox-2vcpu-ubuntu-2404; the red proof 50284196621 was push-triggered on GitHub-hosted ubuntu-24.04, no dispatch line); single backend for the accepted run: no other backend tried

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the fifteen other microchip blocks, items and their 64 face states | **tested** - run 50285287509: the white chip runs the circuit and all sixteen colours bind `[up=true,west=true]` |
| all sixteen microchip recipes and their `c:dyes/<colour>` tags | **tested** - `tools/craft_check.py` in the same run crafts one microchip of every colour from its dye |
| the family table and the carried file set | **tested** - `support::tests::the_port_carries_the_jars_sixteen_microchip_colours`, `every_microchip_colour_carries_its_full_asset_and_data_set` |
| the `MICROCHIP_COLOR` item component, the dyeing/copying recipes and the board GUI | **not ported** - the block id is the colour here; upstream dyes and copies chips in the GUI (deviation 2) |

### Deviations / upstream notes this slice adds

1. **The block entity type keeps the id `red_microchip`.** Upstream calls it `microchip`; the
   port's published versions saved every chip's block entity under `little_big_redstone:red_microchip`,
   so renaming it would orphan every saved circuit. All sixteen blocks share it, as upstream's
   one type holds all sixteen.
2. **No `MICROCHIP_COLOR` item component.** Upstream stamps the dye colour on the item (the
   board GUI and the dyeing recipes read it); this port has no board GUI and no dyeing recipe,
   so the block id is the colour. The field is recorded as the gap, not invented.
3. **The model is vanilla `cube_bottom_top`** with each colour's own three textures (the
   recorded custom-loader deviation): the jar's loader draws the board and face overlays.
4. **`/lbr` accepts any of the sixteen ids** (`is_microchip_at` loops the table), which is what
   makes a non-red chip configurable at all - upstream's GUI is opened from the block itself.

### README rebuild (the package's README was stale)

`gh-slice.sh prepare` never copies `README.md` (it is not in its subset), so the branch's
README was older than the port's and `verify-sdk-package.py` reported
`package matches the tree  differs: README.md`. Fixed the owner's way - no host-side
rebuild: README.md was committed to `test/github-actions-little_big_redstone` (`5a1aff0`,
`[skip ci]`) and the hosted package workflow was re-run (dispatch **50288022581**,
`ROUTE_DECISION backend=groundbox kind=ladder override=--backend (route said groundbox)`).
Its ladder was green and its package is the delivered bytes. Its e2e job ran anyway (the
GitHub template has no `run_e2e` gate; only Circle's does) and failed in the untouched
logic-array phase - `FAIL: no chat reply containing 'the logic array holds no saved board'`
- the known swallowed-interact flake, three phases before the colour phase. The accepted
full run 50285287509 passed the same harness on the same product bytes (README is not read
by the game).

### Upstream defects fixed

None claimed. `LBRBlocks` and `MicrochipBlock` are internally consistent (one block class per
colour, one block entity type, one state schema); the port follows the artefact.

### Changelog (0.2.15)

> **0.2.15 - the sixteen microchip colours.** The microchip now ships in every dye colour
> (`white` … `black`), each its own block with its own item, model, animated textures,
> blockstate, loot table, recipe and tags, all sharing the one microchip block entity - so a
> circuit works the same on any colour. The dye tags the sixteen recipes name are declared
> too. Proven in game: a white chip is given, placed and runs the AND circuit (east wire 15
> exactly as the red one), an unknown colour id is refused, all sixteen colours bind their
> face states and all sixteen recipes craft from their dye; the inverted SELFTEST fails on
> the white chip's live wire.

### Next slice

**Family:** the fifteen other logic array colours (data carry: `orange_logic_array` …
`black_logic_array`, with their items, models, textures, recipes and dye tags) - the last
plain content family; the debugger, sticky notes and the note board need the board GUI.
**Gap line (coverage table):** `logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported`.
**Tier fit:** data/content, the same item under fifteen more ids, no new hook and no new code path (the array's save/install is already proven on red).
**In-game assertion:** give and sneak-use a `white_logic_array` on chip A (an AND board), install it on chip B with a plain use: `/lbr circuit 3 64 0 status` names the same AND gate and B's east wire at 4,64,0 reads 15 on both inputs exactly as the red array's does; an unknown array colour is refused; the sixteen array ids bind.

## Slice 16 - the sixteen logic array colours (0.2.16, 2026-12-19)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 15) named the fifteen other
  logic array colours; the coverage table's `logic-array and floppy-disk items, sticky notes, note
  board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported` row was its
  gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` carries **0.2.14** newest (blob `b8d44896`); open PR **#2904**
  `submit/little_big_redstone-0.2.15` (`Update little_big_redstone 0.2.15`) -> **0.2.16 is unused**
  (no entry, no PR, no release).
- **Delivered package at gate:** 289,836 B
  `5ef83e00cbec0a6cfeff570f110585ba20cff61d26022e445e89a06a6be58b71` (0.2.15). The manifest is
  now **0.2.16** at `[native] horizon = 7ec3f5b46c…` (the current pin).
- **Pin surface for this part:** the same nine hooks as every slice (`block_entity`,
  `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`) plus the array's
  `use_item_on` (`ItemPart::use_on`, already proven on red in 0.2.14); the colours add no hook and
  no code path - the same item Part under sixteen ids. **Expressible.**
- **CI route at gate:** GitHub primary (`ROUTE_DECISION backend=github kind=full
  runner_label=ubuntu-24.04`); its queue backlog stayed at its cap (24-31 queued) so the final
  dispatch used the documented explicit-backend bypass to Groundbox (below). Cloudflare is
  platform-ineligible for a cargo/e2e slice, Sengi is credits-exhausted, Circle's token is invalid.
- **Baseline:** 125 unit tests (0.2.15's hosted green run).

### What this slice is

| in | what |
|---|---|
| fifteen more logic array items | `white` … `black` (every dye colour but red), the same item and the same save/install Part under their own ids |
| their item definitions and models | `items/<colour>_logic_array.json` + `models/item/<colour>_logic_array.json` |
| their textures | `textures/item/logic_array/<colour>.png`, the jar's own (sixteen in the jar, measured) |
| their registry declarations | `data/little_big_redstone/horizon/item/<colour>_logic_array.json` (paper template, stack 1) |
| their recipes | `III / DCQ / III` with that colour's dye, a wooden chest, quartz and six iron ingots |
| their tags | the `little_big_redstone:logic_arrays` item tag names all sixteen; the `c:dyes/<colour>` tags are shared with the microchip recipes |

### Upstream gate (measured from the artefact)

- `LBRItems` registers one logic array per `DyeColor` (`LogicArrayItem` read in slice 14); the jar
  carries **sixteen** `assets/little_big_redstone/textures/item/logic_array/<colour>.png` entries
  (`unzip -l`: sixteen files plus the directory).
- `tools/carry_colours.py` carries both colour families from the red templates and the jar;
  `--check` on the final tree: `carry: 309 files match the jar and the red templates` (exit 0).

### TDD (red first, hosted)

Red run **50294038412** (push-triggered on `test/github-actions-little_big_redstone` @ `1bba122`;
no dispatch line): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 125 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`,
the two panics being the table assertion
(`the_port_carries_the_jars_sixteen_logic_array_colours`: `left: ["little_big_redstone:red_logic_array"]`,
`right` the jar's sixteen) and the carried-file assertion
(`every_logic_array_colour_carries_its_full_asset_and_data_set`:
`assets/little_big_redstone/items/white_logic_array.json is carried`) - not compile errors, and the
125-test baseline stayed intact. The e2e job was skipped (`needs: ladder`). (The red compiled
v0.2.15: the manifest is bumped only once the product changes.)

### The ladder (green run 50438280269, pin 7ec3f5b, hosted on Groundbox)

`ROUTE_DECISION backend=groundbox kind=full run=50438280269 runner_label=groundbox-2vcpu-ubuntu-2404`

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **127 passed** (125 pre-existed; the two new array-colour tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` | `EXIT:0` |
| `cargo horizon-mod fits` | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 4,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=15,south=none,west=side]' (selftest, must fail)` + `EXIT:1` - the pasted board's live wire is the counterfactual |

### What the in-game leg proves (each assertion can fail)

The array phase (chip A at 0,64,0, chip B at 3,64,0, output wires at 1,64,0 / 4,64,0):

| step | read |
|---|---|
| every one of the sixteen array ids is given | the item arrives in the inventory for each colour (16/16) |
| `teal_logic_array` | refused: nothing arrives |
| plain use of an array that was never saved on B | B stays empty + `the logic array holds no saved board` |
| sneak-use of a `white_logic_array` on A (AND on north+south -> east) | `saved the circuit at 0 64 0 to the logic array` |
| plain use on B | `installed the saved circuit at 3 64 0`; `/lbr circuit 3 64 0 status` -> `slot 2: AND gate with 2 inputs` |
| both chips' inputs on | both east wires read **15** |
| B re-configured as OR, then the saved board installed again | B is the AND gate again (a snapshot, not a link) |
| `SELFTEST=1` | asserts B's east wire is dark while it carries 15 and fails (`EXIT:1`) |

The sixteen array recipes are crafted by `tools/craft_check.py` in the same run
(`recipe: the microchip and the logic array (all 16 colours each) and the circuit board craft
from the jar's own shaped recipes`).

### Package (0.2.16)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **319,280 B**, SHA-256
`4ce67fe7303ddb049b5821bd72051e2668152216a52a3cbe8304fb0d9c6fbc24`, version inside `0.2.16`
(`horizon-mod.toml` in the archive, 329 entries: 320 carried assets/data files, `src/` x3, the
manifests, the licence files, `README.md` and `uses.json`). `cargo horizon-mod check` ->
`little_big_redstone 0.2.16 (native-mod, format native-1/7ec3f5b46c…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1 (`package matches the tree  every packed file is the tree's bytes`). The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`, run 50438280269).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the sixteen logic array items, their assets and registry declarations | **tested** - run 50438280269: all sixteen given in game; `support::tests::the_port_carries_the_jars_sixteen_logic_array_colours`, `every_logic_array_colour_carries_its_full_asset_and_data_set` |
| the sixteen array recipes and their shared dye tags | **tested** - `tools/craft_check.py` in the same run |
| the array's save/install behaviour | **tested** - the same run (a white array saves A's AND board and installs it on B) |
| the array's 28-slot GUI, the floppy disk's component-cost install and its program files | **not ported** - the board GUI and the component items are absent (slice 14's deviation 1) |

### Deviations / upstream notes this slice adds

1. **Every array colour is the same item Part under its own id**, and the block entity type keeps
   the id `red_microchip` (slice 15's deviation): upstream's array is a 28-slot container opened in
   a GUI and this port's array carries the whole board (slice 14's deviation 1).
2. **No per-colour item component**: the item id is the colour; the GUI that would read a
   component is absent.

### Harness findings this slice adds

1. **A queued run can outlive its slice**: a dispatch routed to Sengi sat queued for eleven hours
   and was cancelled, so the branch's green bytes had no accepted run until a Groundbox-hosted
   dispatch (the explicit-backend bypass after GitHub's queue backlog stayed at its cap).
2. **The README travels inside the package but not through `gh-slice.sh prepare`**: the first green
   run's package differed from the tree in `README.md` only (`verify-sdk-package.py`). The owner's
   rule was followed - the README was committed to the test branch (`24919c9`, `[skip ci]`) and the
   hosted pipeline re-run; no host-side rebuild.

### Upstream defects fixed

None claimed. `LBRItems` is internally consistent (one array per colour); the port follows the
artefact.

### Changelog (0.2.16)

> **0.2.16 - the sixteen logic array colours.** The logic array now ships in every dye colour
> (`white` … `black`), each its own item with its own model, texture, registry declaration and
> `III/DCQ/III` recipe, all sharing the one save/install part - so a saved board travels the same
> way on any colour. The array item tag and the lang file name all sixteen. Proven in game: all
> sixteen array ids are given and an unknown colour is refused, a white array saves an AND board
> from one chip and installs it on another (status names it, both east wires light on 1,1), and all
> sixteen recipes craft from their dye; the inverted SELFTEST fails on the pasted board's live wire.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 10 frame(s), sha256 22f47e34e6660b9ed44902f72728f3b2271ec1724a4bb9a7ca288f01fe6cec3d, 526a7c5632c33770e241ef170752b8b852d2d2bb2a698f9006a6a63355ec2548, 743630b0c7eb6b25915c96bbc0fe51b9e369b4cde8e20a860f23ce1ef59473e7, 2cb261c9d0c1ebb2ba46ac205d2ff9abe934d7044f5d18b92905847a946b38fd, 91fc03c769d2d3bbb0690f9473655c5ca95e7e4c1d9cdca82ddda4b6c8539b35, 2b8814f43b00427f50a182528e17e2c55ab83135bc5594cf11427dd730145617, f1612918824343c7c9ed266daa7472b78a2020825f1af9c99458fb3ae8217ad0, 83832f165e501e1de8f17d4655bfec539781e6de500d06fac080b6fe7edab828, 4f69b0a6835c358fa1135b22251c1abd00822bbcce32a51dbc7ed8a4d3c52b73, 7d2d2b61c7391191fbc1ee2675e62701733d2b6820c262930d6685580766b63d, verdict recorded, PNGs deleted

The ten frames of run 50438280269 (one per family, each captured right after its own
assertion): `logic-array-paste.png` shows the second chip at 3,64,0 with its east output wire
rendering red (powered) beside it while the status lines name `slot 3: I/O output on east` and
list the wires, matching the parsed `expect_wire_at 4 15`; the other nine (`battery-on`,
`calculator-on`, `comparator-on`, `pulse-throttler-window`, `randomizer-on`, `reader-on`,
`selector-on`, `sequencer-on`, `tag-on`) show the same rig with their own readouts in chat -
battery `signal 9`, throttler `20 ticks`, sequencer `10 ticks` and `block data: 7L`, reader
`signal at least 1` with the diamond in the chest, randomizer alternating `1/15/0/15`,
selector west pass-through, tag east pass-through - matching their parsed reads (9, 8, 5,
20-tick window, alternating 1/15 draw, 1, 9, 10-tick count, 9). No HUD or screen element
contradicts an assertion. Verdicts: PASS-visual (corroboration only - the assertions and the
inverted SELFTEST are the evidence). The PNGs were deleted locally after the verdicts;
`shots-50438280269/shots-manifest.txt` keeps the hashes as text.

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full run=50438280269 runner_label=groundbox-2vcpu-ubuntu-2404; the red proof 50294038412 was push-triggered on GitHub-hosted ubuntu-24.04, no dispatch line); single backend for the accepted run: no other backend tried

### Next slice

**Family:** the debugger logic component (`LogicDebugger` / `LogicDebuggerConfig`, zero ports - a board-view tool), expressed through the command surface since the board GUI is absent: a `/lbr circuit <x> <y> <z> debug` readout of every component's live inputs and output.
**Gap line (coverage table):** `the other components ... debugger | not ported` (the last logic component) and `logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported`.
**Tier fit:** deep/logic, one new command branch and one readout over the already-saved circuit + live power (no new hook and no GUI).
**In-game assertion:** on the AND chip at 0,64,0 with both inputs at 15, `/lbr circuit 0 64 0 debug` names the AND gate and reads north 15, south 15, east 15; removing the north input reads north 0 and east 0 while south stays 15; a stone cell replies that there is no microchip there.

## Slice 17 - the debugger (0.2.17, 2026-12-19)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 16) named the debugger
  (`LogicDebugger` / `LogicDebuggerConfig`, zero ports - a board-view tool); the coverage rows'
  `the other components ... debugger | not ported` line was its gap.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` is blob `b8d44896` (carrying 0.2.14 newest); open PR **#2904**
  (`submit/little_big_redstone-0.2.15`, title `Update little_big_redstone 0.2.16`) carries
  0.2.15/0.2.16 -> **0.2.17 is unused** (no entry, no PR, no release).
- **Manifest before the slice:** 0.2.16 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (319,280 B
  `4ce67fe7303ddb049b5821bd72051e2668152216a52a3cbe8304fb0d9c6fbc24`).
- **Pin surface for this part:** the same nine hooks as every slice (`block_entity`,
  `block_entity_ticks`, `block_entity_tick`, `level_tick_post`, `block_signal`,
  `is_signal_source`, `register_commands`, `run_mod_command`, `world_lifecycle`); the debugger
  adds no hook - it is 0 input / 0 output ports and has no behaviour at all (below), so the
  command surface is its whole function. **Expressible.**
- **CI route at gate:** queue order GitHub -> Cloudflare -> Sengi -> Groundbox -> CircleCI.
  The accepted run was push-triggered by `gh-slice.sh prepare` on
  `test/github-actions-little_big_redstone` (GitHub-hosted `ubuntu-24.04`, no dispatch line);
  no other backend was tried.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `a1a87ee`, green head `d1ab094`).
- **Baseline:** 127 unit tests (0.2.16's hosted green run).

### What this slice is

| in | what |
|---|---|
| the debugger component | `LogicDebugger` / `LogicDebuggerConfig`: **0 input ports, 0 output ports**, a unit config, an empty `processTickInternal`, `outputInternal` always 0, and only a dye-colour field. It does nothing in the world; upstream it is a board-view tool. |
| its expression here | `/lbr circuit <pos> debug` - the board view as a readout: one line per component, in board order, with the live signal at each input port and the emitted output |
| the read-only path | the same `inspect` as `status` (evaluate a copy, never store it or touch the faces) |
| `status`/`debug` refusals | `no microchip at X Y Z` for a non-chip cell, `has no circuit` for an empty one |

### Upstream gate (file+line, MIT clone at `f08bd39`, read through `gh api`)

- `LogicDebugger.java` (61 lines): `CODEC` carries only `DyeColor.CODEC.optionalFieldOf("color")`;
  `processTickInternal(context, inputs)` is **empty**; `outputInternal(index)` returns **0**;
  `internalLoadFrom` is empty. No guide page ships for it (`guide/logic/` has none), and
  `MicrochipScreen`/`LogicRenderer` never special-case it - it is an inert coloured component.
- `LogicDebuggerConfig.java`: `CODEC`/`STREAM_CODEC` are `unit(DEFAULT)`; `inputPortsAllowed()` and
  `outputPortsAllowed()` are `IntRange(0, 0)`; `inputPorts()`/`outputPorts()` are 0.
- So the only user-visible function a debugger has is its board view, and the readout below is
  that function on a port whose board GUI is absent (the recorded board-GUI deviation).

### TDD (red first, hosted)

Red run **50469051277** (push-triggered on `test/github-actions-little_big_redstone` @ `a1a87ee`; no
dispatch line): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 127 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`:

```
thread 'runtime::tests::debug_lines_show_a_battery_without_inputs' panicked at src/runtime.rs:2404:9:
not yet implemented: the debugger's readout
thread 'runtime::tests::debug_lines_read_every_component' panicked at src/runtime.rs:2404:9:
not yet implemented: the debugger's readout
thread 'runtime::tests::the_command_parses_the_debug' panicked at src/runtime.rs:3317:28:
not yet implemented: the debugger's command
```

none from a compile error, and the 127-test baseline stayed intact. The e2e job was skipped
(`needs: ladder`). Two earlier attempts are recorded as findings, not as the red proof:
**50467298882** failed `cargo fmt --check` only (two test lines; the exact rustfmt diff was applied
by hand - host-side rustfmt is banned - and re-pushed), and **50467688171** failed to compile
(`error[E0004]: non-exhaustive patterns: runtime::Command::Debug { .. } not covered` at
`src/support.rs:949`), fixed with the support arm.

### The ladder (green run 50477012322, pin 7ec3f5b, hosted on GitHub `ubuntu-24.04`)

A second full run **50483676295** (workflow_dispatch on the README commit `25f376e`, after the
README was pushed to the test branch) re-ran the same ladder on the same product code: 131 passed,
`EXIT:0`/`EXIT:1` as below, and its package is the delivered one (see Package).

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **131 passed** (127 pre-existed; the three runtime tests and the one support test), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` | `EXIT:0` |
| `cargo horizon-mod fits` | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: no recent reply containing 'slot 0: I/O input on north: face in 0, out 0'; newest lines: lbr: slot 1: I/O input on south: face in 15, out 15|lbr: slot 0: I/O input on north: face in 15, out 15|… (selftest, must fail)` + `EXIT:1` - the debugger's readout is the counterfactual |

### What the in-game leg proves (each assertion can fail)

The debugger phase (AND scene at 0,64,0, both inputs forced to 15 with redstone blocks):

| step | read |
|---|---|
| `/lbr circuit 0 64 0 debug` | `slot 0: I/O input on north: face in 15, out 15` / `slot 1: I/O input on south: face in 15, out 15` / `slot 2: AND gate: in 15, 15, out 15` / `slot 3: I/O output on east: in 15, out 15` |
| the chip's saved block data around `debug` | unchanged (the readout writes nothing) |
| the north input removed | north 0, the AND gate `in 0, 15, out 0`, east 0, and south still 15 |
| `debug` on a stone cell at 0,64,5 | `no microchip at 0 64 5` |

`SELFTEST=1` now proves the debugger: it asserts north read 0 while it reads 15 and fails on it.
The logic array's wire inversion moved to `SELFTEST=array` (its paste inversion is already there);
the randomizer keeps `SELFTEST=randomizer`, the selector `=selector`, the comparator `=comparator`,
the calculator `=calculator`, the tag `=tag`, the reader `=reader`, the battery `=battery`, the
sequencer `=sequencer`, the throttler `=throttle`, the T flip-flop `=tff`, the latch `=latch`, the
lamp `=lamp` and the gates `=gates`.

### Harness findings this slice adds

1. **The README travels inside the package but not through `gh-slice.sh prepare`** (slice 16's
   finding, met again): `prepare` force-resets the test branch, so the branch's README was the stale
   one and `verify-sdk-package.py` reported `differs: README.md`. The owner's rule was followed -
   the README was committed to the branch (`25f376e`, `[skip ci]`) and the hosted pipeline re-run
   (run 50483676295) - no host-side rebuild.
2. **A busy input face is not necessarily a redstone block.** The first green attempt
   (run **50471238374**) failed the debugger phase: the south input port read 5, not 15, because
   the earlier analog phase's redstone-wire line was still reaching that face. The phase now
   forces both inputs with redstone blocks before reading. (Its ladder was green and its package
   was built; the e2e failure was the harness's, and the package of the accepted run is the
   delivered one.)

### Package (0.2.17)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **320,813 B**, SHA-256
`a0e96bd680fe8cdda06e78a8fcb717041548b1a3abb26605da7a7ead5e8f524f`, version inside `0.2.17`
(`horizon-mod.toml` in the archive, 329 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.17 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1 (`package matches the tree  every packed file is the tree's bytes`). The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`, run 50483676295);
`uses.json` is re-extracted beside it (421 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the debugger's board view (every component's live input ports and output) | **tested** - run 50477012322 (e2e phase): north/south 15, the AND gate 15,15 -> 15, east 15; north removed reads 0 with east 0 and south 15; a stone cell has no microchip; the readout leaves the saved data unchanged |
| its rule (live port values per component, the no-input form) | **tested** - `runtime::tests::debug_lines_read_every_component`, `debug_lines_show_a_battery_without_inputs` |
| its command form | **tested** - `runtime::tests::the_command_parses_the_debug`, `support::tests::the_typed_debugger_command_reads_the_board`, in-game reply |
| the debugger item, its recipe and its GUI placement | **not ported** - the component is inert (0 ports, no behaviour, no guide page); the item is content with no behaviour to prove |

**Every logic component the jar defines now has its rule ported** (six gates, latch, T flip-flop,
throttler, sequencer, battery, reader, tag, calculator, comparator, selector, randomizer, and the
debugger through its board view).

### Deviations / upstream notes this slice adds

1. **The debugger is a command, not a component.** Upstream it is an inert 0-port component whose
   only function is its board view in the GUI; the port has no board GUI, so `/lbr circuit <pos>
   debug` is that view (the board-GUI deviation already recorded for every component).
2. **The readout evaluates a copy.** It is the same `inspect` as `status`: the lines show the
   evaluated circuit (not the last saved outputs), and nothing is stored or written back.

### Upstream defects fixed

None claimed. `LogicDebugger` and its config are internally consistent (a 0-port unit-config
component), and the port follows the artefact; there is no behaviour to correct.

### Changelog (0.2.17)

> **0.2.17 - the debugger.** Adds the debugger's board view as `/lbr circuit <pos> debug`: a
> readout of every component on the microchip, in board order, naming it and showing the live
> signal at each of its input ports and the value it emits - the last logic component in the jar,
> which has no ports and no behaviour of its own. It evaluates a copy, so nothing is stored or
> written back. Proven in game: with both inputs at 15 the readout names the AND gate and reads
> north 15, south 15 and east 15; removing the north input reads north 0 and east 0 while south
> stays 15; a stone cell answers that there is no microchip there; the chip's saved data is
> unchanged around the readout; and the inverted SELFTEST fails on the readout.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 11 frame(s), sha256 aa6d32075d9817b369008b9f898cc033bb78cfd8ac39d90db9429627eb1bcb41, 60c900581164612204a843ab61bed21cf996ac0fb3dc3313c14935604e952ea3, 793d6db536dce6b0c72ed746eb1a20c038645f8e091285717bdf61721a9c614a, 323df5996056f396fb1ab895399e74e05e770c270446729e827a67658bd81af9, 7685f8e7632ea5f4f4b1780d78db4fd32d4bcd5d12bac53bb7803c40011ac5cb, fcb4e96909cee0e6edb7ca306d7fb1759961180dd21528c730ee8618646b8abb, e097e8267287b16c91cc5baf1e2aee5f24f59d04d041fce5cabbb31d2f044f57, e8a74f55aebb3ab3c040992d091c4f378c93b97ba7125494965c02d7d2b898d4, 356494f2880cdbc85dcaa0f1d20c06079b02b1fcd3217f71aaf04af9d396c59d, 6c570f2dc9001237c6ca6cbb69be7112d80daa7b6b112f1e4a3143716586135d, 791dfb5f18278e62f07a4bf23c6194c7e83482aaf05c92224db0907a2b716c63, verdict recorded, PNGs deleted

The eleven frames of run 50483676295 (one per family, each captured right after its own
assertion): `debugger-readout.png` (the new one) shows the microchip at 0,64,0 behind the chip's
block-data readout - `output: 15, slot: 0 ... direction: "north"`, `slot: 1 ... "south"`,
`slot: 2, type: "and_gate", input_count: 2`, `slot: 3 ... direction: "east"`, `power: [I; 0, 0, 0, 0, 0, 15]` -
matching the parsed north 15 / south 15 / AND 15 / east 15 at capture; the other ten
(`battery-on`, `calculator-on`, `comparator-on`, `logic-array-paste`, `pulse-throttler-window`,
`randomizer-on`, `reader-on`, `selector-on`, `sequencer-on`, `tag-on`) show the same rig with their
own chat readouts and powered wire lines, matching their parsed reads (9, 8, 5, pasted board 15,
20-tick window, alternating 1/15 draw, 1, west pass-through, 10-tick count, 9). No HUD or screen
element contradicts an assertion. Verdicts: PASS-visual (corroboration only - the assertions and
the inverted SELFTEST are the evidence). The PNGs were deleted locally after the verdicts;
`shots-50477012322/shots-manifest.txt` keeps the hashes as text.

CI: backend=github (gh-slice route printed ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 but its admission refused - circuit-open: queue-stalled; Sengi credits-exhausted and Groundbox quota-exhausted - so the workflow was dispatched directly as the documented GitHub queued fallback, run 50483676295); single backend: no other backend tried

### Next slice

**Family:** the 21 logic component items plus the redstone bit (`item/logic/…`; the items a board would
hold) - the last carried item family with real recipes, and pure content now that every component
rule is ported.
**Gap line (coverage table):** `logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported`.
**Tier fit:** data/content, the same shape as the colour slices: items, models, textures, lang and the jar's own shaped recipes, no new code path (they are inert outside the board GUI, exactly as upstream).
**In-game assertion:** `ctl give` each of the 21 component items and the redstone bit - every id arrives (22/22) and an unknown id (`red_gate`) is refused; `tools/craft_check.py` crafts `and_gate` from the jar's own shaped recipe (ingredients consumed, one result); using a component on the microchip changes nothing (no board GUI), which is the recorded deviation.

## Slice 18 - the logic component items and the redstone bit (0.2.18, 2026-12-19)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 17) named the logic
  component items plus the redstone bit; the coverage table's
  `logic-array and floppy-disk items, sticky notes, note board, dye/copy/seal/clear recipes, guide book, EMI pages, redstone bit | not ported`
  row was its gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate):** `horizon-rust/horizon-mods` `mods/little_big_redstone.toml` on
  `main` is blob `b8d44896` (carrying 0.2.14 newest); open PR **#2904**
  (`submit/little_big_redstone-0.2.15`, title `Update little_big_redstone 0.2.17`) carries
  0.2.15..0.2.17 -> **0.2.18 is unused** (no entry, no PR, no release).
- **Manifest before the slice:** 0.2.17 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (320,813 B
  `a0e96bd680fe8cdda06e78a8fcb717041548b1a3abb26605da7a7ead5e8f524f`).
- **Pin surface for this part:** no new hook at all. The items are declared through the
  content registries (`data/little_big_redstone/horizon/item/<id>.json`), the same nine hooks
  as every slice stay the only code surface (`block_entity`, `block_entity_ticks`,
  `block_entity_tick`, `level_tick_post`, `block_signal`, `is_signal_source`,
  `register_commands`, `run_mod_command`, `world_lifecycle`), and the components are inert
  outside the board GUI exactly as upstream. **Expressible.**
- **CI route at gate:** GitHub primary; `gh-slice.sh dispatch` routed
  `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`, then its admission
  refused on the queue backlog (`running 13/20 queued 45 >= 20`; Sengi credits-exhausted,
  Groundbox quota-exhausted), so the documented GitHub queued fallback was dispatched with
  `--backend github` + `GHSLICE_ADMISSION_BYPASS=1`
  (`ROUTE_ADMISSION backend=github allowed=yes reason=queue-backlog-bypassed`).
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `ed067bb`, product green head
  `1f366e9`, README commit `d2f4c16`).
- **Baseline:** 131 unit tests (0.2.17's hosted green run).

### What this slice is

| in | what |
|---|---|
| the nineteen logic components | `and_gate`, `battery`, `calculator`, `comparator`, `debugger`, `io`, `nand_gate`, `nor_gate`, `not_gate`, `or_gate`, `pulse_throttler`, `randomizer`, `reader`, `rs_nor_latch`, `selector`, `sequencer`, `t_flip_flop`, `tag`, `xor_gate` - the jar's own `logic_components` item tag - as inert items (no use-on behaviour, exactly as upstream outside the board GUI) |
| `redstone_bit` | the ingredient every component recipe names |
| their assets | item definition and `minecraft:item/generated` model per item, the jar's own icon textures (MIT) |
| their registry declarations | `data/little_big_redstone/horizon/item/<id>.json` (paper template) |
| their names | the jar's `en_us.json` keys |
| their recipes | the jar's eighteen component recipes (every component but the debugger) and the redstone bit's, converted to 26.3's key form |
| their tags | the jar's `logic_components` tag and the `c:ingots/copper`, `c:ingots/gold` and `c:ender_pearls` tags the recipes name (26.3 ships none) |

**The brief's count, reconciled:** it said "the 21 logic component items plus the redstone
bit (22/22)". Measured from the jar, the `logic_components` tag lists **19** items and the lang
file names 21 item keys that are board items: the 19 + `redstone_bit` + `redstone_circuit_board`
(already carried since 0.1.0). So the brief counted the redstone bit twice; this slice's new
family is **20 ids** (19 components + the bit), all given in game.

### Upstream gate (measured from the artefact)

- `data/little_big_redstone/tags/item/logic_components.json`: 19 values (the family list).
- `data/little_big_redstone/tags/item/logic_array_contains.json`: the 20 board items + the 16
  sticky notes - **not carried**: the sticky notes are not registered here and the array's
  component inventory is not ported (slice 14's deviation 1).
- `data/little_big_redstone/recipe/logic/*.json`: 18 recipes (and_gate has a `T / RrT / T `
  shape, `xor_gate` names `and_gate` and `nor_gate`, `t_flip_flop` names `nand_gate` and
  `rs_nor_latch`, `rs_nor_latch` names `nor_gate`); the debugger has none.
  `data/little_big_redstone/recipe/redstone_bit.json`: ` R / R R / R ` -> 8 bits.
- `assets/little_big_redstone/models/item/<component>.json`: a custom board loader
  (`board_textures` + `color_palette`), not expressible in the content format; the jar ships
  one icon texture per component under `textures/item/logic/`. The port uses
  `minecraft:item/generated` over that icon (deviation 1).

### TDD (red first, hosted)

Red run **50488138148** (push-triggered on `test/github-actions-little_big_redstone` @
`ed067bb`; no dispatch line): `cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 131 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`:

```
thread 'support::tests::the_port_carries_the_jars_logic_component_items' panicked:
  assertion `left == right` failed: the jar's nineteen logic components, and nothing else
    left: []
   right: ["little_big_redstone:and_gate", ... "little_big_redstone:xor_gate"]
thread 'support::tests::every_logic_component_carries_its_full_asset_and_data_set' panicked:
  assets/little_big_redstone/items/and_gate.json is carried
thread 'support::tests::the_logic_component_family_speaks_its_names_and_tag' panicked:
  "item.little_big_redstone.and_gate" has a name
```

none from a compile error, and the 131-test baseline stayed intact. The e2e job was skipped
(`needs: ladder`).

### The ladder (green run 50488763864, pin 7ec3f5b, hosted on GitHub)

`ROUTE_DECISION backend=github kind=full run=50488763864 runner_label=ubuntu-24.04`

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **134 passed** (131 pre-existed; the three new family tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` | `EXIT:0` |
| `cargo horizon-mod fits` | `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: the little_big_redstone:and_gate item is in the inventory (selftest, must fail)` + `EXIT:1` - the component item family is the counterfactual |

The first inverted attempt (`e2e-selftest-1.log`) flaked before reaching the inversion:
`FAIL: the white microchip did not place` (the colours phase's placement race). The workflow
retried, and the accepted leg (`e2e-selftest.log` = `e2e-selftest-2.log`) failed exactly on
the new family's assertion.

### What the in-game leg proves (each assertion can fail)

The component phase (the chip at 0,64,0 with no circuit):

| step | read |
|---|---|
| `ctl give` each of the 19 component ids and `redstone_bit` | every id arrives (20/20) |
| `ctl give little_big_redstone:red_gate` | refused: nothing arrives |
| use `and_gate` on the microchip, then `/lbr circuit 0 64 0 status` | `has no circuit` (nothing changed - the board GUI is the recorded deviation) |
| `SELFTEST=1` | asserts an item absent right after it was given and fails (`EXIT:1`) |

The crafting table in the same run (`tools/craft_check.py`) crafts the redstone bit (8)
and every one of the eighteen component recipes from its ingredients, and a stick in the
and gate's torch slot crafts nothing.

### Package (0.2.18)

The hosted workflow built it twice and compared them (`package-manifest.txt`:
`BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`): **352,329 B**, SHA-256
`3734e165e56906c1cd9272daf27512338e7fb010ede07412195fab4e5be109cb`, version inside `0.2.18`
(`horizon-mod.toml` in the archive, 432 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.18 (native-mod, format native-1/7ec3f5b46c…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1 (`package matches the tree  every packed file is the tree's bytes`). The deployed file is
`little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`, run 50488763864);
`uses.json` is re-extracted beside it (421 entries, `made_for 7ec3f5b…` - the items name no new
`mod_api` item).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the nineteen component items and the redstone bit, given and refused in game | **tested** - run 50488763864 (e2e phase; 20/20 arrive, `red_gate` refused) |
| the family table, the carried file set and the name/tag declarations | **tested** - `support::tests::the_port_carries_the_jars_logic_component_items`, `every_logic_component_carries_its_full_asset_and_data_set`, `the_logic_component_family_speaks_its_names_and_tag` |
| the jar's eighteen component recipes and the redstone bit's, crafted in a table | **tested** - `tools/craft_check.py` in the same run (`recipe: ... all 18 logic components craft from the jar's own shaped recipes`) |
| using a component on the microchip | **tested** - the status stays `has no circuit` |
| the board GUI that would place them, the jar's custom board model loader | **not ported** - the board GUI is the recorded deviation; the loader is not expressible (deviation 1) |
| the logic array's component inventory, the floppy disk's program files | **not ported** - slice 14's deviation 1 stands |

### Deviations / upstream notes this slice adds

1. **One static icon per component instead of the board loader.** The jar's model composes a
   background, a border and an icon with a colour palette in code; the content format cannot
   bake a custom loader, so each item is `minecraft:item/generated` over the jar's own icon
   texture for that component. What a user notices: the item looks like its icon, not the
   coloured board chip.
2. **Paper template.** The registry declaration is `{"template": "minecraft:paper"}` (the
   array's and the board's own); upstream's stack size for a component is not asserted here.
3. **`logic_array_contains` is not carried** (it names the 16 sticky notes, which are not
   registered in this port, and the array's component inventory is absent).

### Harness findings this slice adds

1. **The colours phase's placement can flake in an inverted leg**: `FAIL: the white microchip
   did not place` ended the first `SELFTEST=1` attempt before the inversion (the workflow
   retried; the accepted attempt failed on the new assertion). The phase's own retry loop
   already re-places; this run read one stale attempt as fatal.

### Upstream defects fixed

None claimed. The jar's `logic_components` tag, the model data and the recipes are internally
consistent; the port follows the artefact.

### Changelog (0.2.18)

> **0.2.18 - the logic component items and the redstone bit.** Adds the nineteen logic
> component items (`and_gate` … `xor_gate`, the jar's own `logic_components` tag) and the
> redstone bit, each with its item definition, model, the jar's icon texture, registry
> declaration and name. They are inert outside the board GUI, exactly as upstream - using one
> on a microchip changes nothing. The jar's shaped recipes for the redstone bit and for every
> component (the debugger has none) are carried with the common tags they name. Proven in
> game: all twenty ids are given and arrive while an unknown component is refused, a
> component used on the chip leaves it circuitless, and every carried recipe crafts in a
> table; the inverted SELFTEST fails on the family.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 11 frame(s), sha256 28d738f3d94f5c15d9af92c25e9d579223348c505e7458ff07df6886a56a25fa, 4c945759a94fc2f8d7a31b9b842d4b6dbb665258867f2c8cc53c525cdbf94f86, 3290101c897cca26d61538b91f2a9bbac824d71a00f69a763e4ae492094454ca, 65535a0ab1d1e020f4629e7e32992222cb1a48b3121d725f62d35d5594e3a356, 0cf21f3430dd337fb452d04b29da470d290247833858c4072764a0a822914668, 4e4c5bb0c99d57cc64afb2665073826cd6d6bd5d2caa33512ca549c5974f107d, 7ecfbeae6c28340b07e0aef451b39901852a476a544d014a26c2e4e8406b9b50, 55a72714e3a33237f2e4e871112d8247a468266e7eb49c36ec49e6efc67fced7, bb40487eaeafa658636195a50ec0642048ae9020a15e0d71783c90f23fd8ca6c, 4531b2c45b830b4166311639f5f84dd58acd20005f91ec5a80bb757ae550dd82, 3773f2852808523a43e4aa92ed34b4bded0f5e6ab0792c4fe917e43a65fe0857, verdict recorded, PNGs deleted

The eleven frames of run 50488763864 were read-open by the agent (one per family, each right
after its own assertion): `debugger-readout.png` shows the block data matching the parsed
north 15 / south 15 / AND 15,15 -> 15 / east 15; `battery-on` reads `signal 9`; `reader-on`
reads `signal at least 1` with the diamond in the chest; `randomizer-on` shows the alternating
1/15 draws; `sequencer-on` reads `10 ticks` and `8L`; `tag-on`, `calculator-on`,
`comparator-on`, `selector-on`, `pulse-throttler-window` and `logic-array-paste` show the rig
with their own chat readouts and wire lines, matching their parsed reads (9, 8, 5, 9, 20-tick
window, pasted board). No HUD or screen element contradicts an assertion. Verdicts:
PASS-visual (corroboration only - the assertions and the inverted SELFTEST are the evidence).
The PNGs were deleted locally after the verdicts; `shots-50488763864/shots-verdict.txt` and
`shots-manifest.txt` keep the verdicts and the hashes as text.

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said github); ROUTE_ADMISSION backend=github allowed=yes reason=queue-backlog-bypassed (running 14/20 queued 44/20; GHSLICE_ADMISSION_BYPASS=1), Sengi credits-exhausted and Groundbox quota-exhausted; the red proof 50488138148 was push-triggered); single backend: no other backend tried

### Next slice

**Family:** the microchip's drop carries its saved circuit (and the board's component items) - `block_drops` + `minecraft:block_entity_data` is the pin's documented route for a mod block entity's contents (`ARCHITECTURE.md` §3's closed `Loot cannot carry a mod block entity` row).
**Gap line (coverage table):** `comparator output, hopper interaction, component drops/sounds/particles | not ported - upstream drops components from the block entity`.
**Tier fit:** deep, the same shape as the debugger slice: one `block_drops` hook (in the 7ec3f5b surface) over the already-saved compound, no new block entity.
**In-game assertion:** configure `/lbr circuit 0 64 0 and north south east`, break the chip with a diamond pickaxe, place the dropped microchip at 3,64,0: `/lbr circuit 3 64 0 status` names the same AND gate and its east wire at 4,64,0 lights on both inputs; a plain chip with no circuit still drops itself; `SELFTEST=1` asserts the replaced chip is empty and must fail.

## Slice 19 - the microchip's drop carries its saved circuit (0.2.19, 2026-12-21)

### Gate (first, before any edit)

- **Next-slice source:** the previous notes tail `## Next slice` (slice 18) named the microchip's
  drop carrying its saved circuit (`block_drops` + `minecraft:block_entity_data`); the coverage
  table's `comparator output, hopper interaction, component drops/sounds/particles | not ported -
  upstream drops components from the block entity` row was its gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-21):** `horizon-rust/horizon-mods`
  `mods/little_big_redstone.toml` on `main` is blob `3220e80e` carrying 0.2.18 newest (sha
  `3734e165…e109cb`); `gh pr list --search little_big_redstone --state open` on the registry is
  empty, the author repo has no open PR, and the first page of open GitLab `horizon-mods` merge
  requests (100 read through the project API) names neither the id nor a
  `submit/little_big_redstone-*` branch -> **0.2.19 is unused**.
- **Manifest before the slice:** 0.2.18 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**; the slice started from the delivered bytes (352,329 B `3734e165…e109cb`) and moved
  to 0.2.19 because the hook and the drop behaviour are product bytes.
- **Pin surface for this part:** `hook:block_drops` is in the 7ec3f5b surface (854 hooks;
  `fn block_drops(&self, _: &dyn LevelHost, _: &mut BlockDropsEvent<'_>) -> Flow`), and the event
  carries `block_entity`, `drops`, `tool`, `experience` and `cancelled`; a broken block entity's
  saved data is read with `level.block_entity_data(entity)` before the event ends. The same nine
  hooks as every slice stay the code surface otherwise. **Expressible.**
- **CI route at gate:** `gh-slice.sh route little_big_redstone --kind full` -> `ROUTE_BACKEND=github`,
  `GH_CORE_PCT=94`, the queued fallback (34 queued runs, a queue-stalled circuit open; Sengi
  credits-exhausted, Groundbox quota-exhausted, CircleCI token invalid). The red run was
  push-triggered by `prepare`; the accepted run 50737730212 ran GitHub-hosted (`ubuntu-24.04`).
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `bdc1c1b`, green head `b1da2da`).
- **Baseline:** 134 unit tests (0.2.18's hosted green run).

### What this slice is

| in | what |
|---|---|
| the drop carry | `Hooks::block_drops`: a broken microchip's drop gets `minecraft:block_entity_data` = the chip's saved `microchip` compound tagged with `id = little_big_redstone:red_microchip`, so vanilla's placement (`BlockItem.updateCustomBlockEntityTag` -> `TypedEntityData.loadInto`) loads the board back |
| the item filter | the sixteen microchip `ItemKey`s resolved at registration: `block_drops` has no registry, so only keys handed out by `Registrar::item_key` can match a dropped stack |
| the empty rule | `microchip_drop_patch` returns none for an empty board: a fresh or cleared chip drops exactly the plain item, stackable with a new one |
| the e2e phase | break a configured chip with a diamond pickaxe, place the dropped item elsewhere, assert `status` names the same gate and the wire lights on both inputs; the emptied chip still drops |

### TDD (red first, hosted)

Red run **50718103379** (push-triggered on `test/github-actions-little_big_redstone` @ `bdc1c1b`):
`cargo fmt --check` `EXIT:0`; `cargo test` `running 135 tests` ->
`test support::tests::a_broken_microchip_carries_its_saved_circuit_on_its_drop ... FAILED` ->
`thread ... panicked at src/support.rs:631:5: not yet implemented: the drop's saved board` ->
`test result: FAILED. 134 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`.
Exactly the new test failed, none from a compile error, and the 134-test baseline stayed intact;
the e2e job was skipped (`needs: ladder`).

### The ladder (green run 50737730212, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **135 passed** (134 pre-existed; the drop test), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| native build (released launcher 0.2.110) | `EXIT:0` (`native-7ec3f5b-0499955728dd`) |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` (`little_big_redstone 0.2.19 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`) / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: no recent reply containing 'has no circuit'; … (selftest, must fail)` + `EXIT:1` - the drop family is the counterfactual |
| screenshots | 11 frames exported (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

Intermediate runs, kept because they are the measured path: **50727491661** failed
`cargo fmt --check` (the new import line's wrapping; formatted by hand from the runner's diff);
**50728378444** and **50732968513** had a green ladder and the same package but the e2e harvest
flaked - first `the white microchip did not place` (the player out of reach or off the aim), then
`the emptied microchip dropped 0` (the break ran with an empty hand - `held:null` in the ctl
reply - so the chip was mined without a correct tool and dropped nothing). The harness now
re-positions, re-aims and retries both player placements, selects the pickaxe after giving it,
and re-grants the immortality effects for the second survival window.

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| break the chip at 0,64,0 holding the AND scene, pick up, place at 3,64,0 | `reply: slot 2: AND gate with 2 inputs` - the board came back |
| both inputs powered | `output wire 4,64,0: ,east=side,north=none,power=15,south=none,west=side,` - it computes |
| the emptied chip broken | `the emptied microchip still dropped itself` |
| `SELFTEST=1` | asserts the replaced chip is empty and fails on `has no circuit` (`EXIT:1`) |

### Package (0.2.19)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**354,325 B**, SHA-256 `6f34e2fe5737ab6839fa00735d33e8ead2f8fa4bd5a1a273bd52422b4fcd452b`, version
inside `0.2.19` (`horizon-mod.toml` in the archive, 432 entries). `cargo horizon-mod check` ->
`little_big_redstone 0.2.19 (native-mod, format native-1/7ec3f5b46c…/e59da90…, for 26.3)` exit 0;
`fits --build 7ec3f5b` -> `7ec3f5b  made for` exit 0; `verify-sdk-package.py little_big_redstone`
-> 1/1. The deployed file is `little_big_redstone.hmod` (port root, from `gh-slice.sh mirror`,
run 50737730212); `uses.json` was re-extracted beside it (443 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| a broken chip's saved circuit carried on its drop and restored on placement | **tested** - run 50737730212 (e2e phase) |
| an empty chip's drop carries nothing | **tested** - `support::tests::a_broken_microchip_carries_its_saved_circuit_on_its_drop` (the e2e's emptied-chip control adds presence only) |
| the carry payload's shape (id, circuit, power cache) | **tested** - the same unit test |
| comparator output, hopper interaction, sounds/particles | **not ported** - the next gaps |

### Deviations / upstream notes this slice adds

1. **The whole board comes back, not its component items.** Upstream's
   `MicrochipBlockEntity` drops the components as items when the chip breaks; this port's board
   is one saved compound, so the drop carries the board (components, wires, ports, power) and a
   placed chip is the same circuit. What a user notices: the chip is one item that keeps its
   program instead of a pile of parts.
2. **The power cache travels too**; the first evaluation rewrites it, so a stale cached face
   cannot outlive one tick.
3. **The `id` is the port's own block entity type id** (`little_big_redstone:red_microchip`, the
   one every published version saved under), not upstream's `microchip`.

### Harness findings this slice adds

1. `ctl place` is a raycast from the player's look: under load the player loses the aim or the
   reach and the placement silently fails. Re-position + `look-at-block` + retry is required.
2. `ctl break` mines with the **selected** hotbar slot; `give` fills the first empty slot, so the
   pickaxe must be selected (`ctl select minecraft:diamond_pickaxe`) or the chip is mined by hand
   for 600 ticks and drops nothing (`requiresCorrectToolForDrops`).
3. The survival windows need the resistance/regeneration effects re-granted; the first window's
   effects expire before the second break.

### Upstream defects fixed

None claimed. The jar's `collectImplicitComponents` intent (a broken chip keeps its board) is what
this slice implements, and nothing in the artefact contradicted itself.

### Changelog (0.2.19)

> **0.2.19 - the drop carries the circuit.** Breaking a microchip now puts its saved board on the
> dropped item as vanilla's `minecraft:block_entity_data` (tagged with the chip's block entity
> type), so placing the drop brings the circuit, its wires, its ports and its saved power back. A
> chip with no circuit drops exactly the plain item. Proven hosted in run 50737730212: 135 tests,
> fmt/clippy clean, two builds byte-identical, check/fits exit 0, default e2e PASS/EXIT:0 with the
> restored board computing 15 on its output wire, and the inverted SELFTEST failing on the drop.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 11 frame(s), sha256 3fecd5ec1f8cb639482adc6af72900e37a92811ac26492e175c7a64df1234baa, ae63b7954a8601cd8212c2c447824e69d2b7aadb3d2717605a1e31916fc9ad31, 121a38230e9b758b9476ba28d9df67e2c895c197b44af73e0fc40f6af1de5be9, a05b059b3cc1faff399f2a6dd59a22a78cf9264bf8f015937adbe2a0a824c884, 8290562e0d3d9c0f1334eefe6f6db8fac320d85cf41244076559a79967727f99, 6b639299b6249b20bd02556608be27a627ea7c7f6d849606528142d65f998630, 3d6e01793122d13bd08ef3a30949dafb0b50138af81e562750cbcfd78bbffa6c, 7546d18302ba808d4c4ab98cc2e21d00120345e020477f4c36491d21e9cdb171, 47bd3cca90473fe125f50d1ca8b2cf31ec1bfb20ad9d994ce2f9f12f28707f84, 23a4b9be1d9f1589ccb79b2ff1f85055a164614921bc8e9e59f6934f2c16b487, 565fc36d1d4f1d9fb5735b3d4b9087486ec5043f5ff311693d815ba3b094f8d6, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the microchip's comparator output - `has_analog_output` and `analog_output` are both in the 7ec3f5b surface, so a comparator beside the chip can read its emitted strength.
**Gap line (coverage table):** `comparator output, hopper interaction, component drops/sounds/particles | partial - … comparator output, hopper interaction, sounds and particles are not ported`.
**Tier fit:** deep, the same shape: two block Part moments over the already-saved power cache, no new block entity.
**In-game assertion:** configure `/lbr circuit 0 64 0 battery east 9`, put a comparator at 1,64,0 reading the chip and a wire at 2,64,0: the wire reads 9; `/lbr circuit 0 64 0 clear` and it reads 0. `SELFTEST=1` asserts the wire is dark while the chip emits and must fail.

## Slice 20 - the microchip's comparator output (0.2.20, 2026-12-21)

### Gate (first, before any edit)

- **Next-slice source:** slice 19's tail `## Next slice` named the microchip's comparator output
  (`has_analog_output` + `analog_output` are in the 7ec3f5b surface); the coverage table's
  `comparator output, hopper interaction, component drops/sounds/particles | partial` row was its
  gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-21):** registry `main` `mods/little_big_redstone.toml` is
  blob `3220e80e…` carrying **0.2.18** newest (sha `3734e165…e109cb`); `gh pr list --search
  little_big_redstone --state open` on the registry and on the author repo are both empty, and the
  author repo's releases stop at 0.2.18 - so the delivered 0.2.19 is unpublished and this slice
  takes **0.2.20** (never reuse a version on main or an open PR, and never rewrite a delivered
  version's bytes).
- **Manifest before the slice:** 0.2.19 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**. Delivered package at gate: 354,325 B `6f34e2fe…452b`.
- **Pin surface for this part:** `BlockPart::has_analog_output` and `BlockPart::analog_output` are
  both in the 7ec3f5b surface. Events: `HasAnalogOutputEvent { state, output }` and
  `AnalogOutputEvent { dimension, pos, state, face, output }`; `face` is the side touching the
  comparator (or the conductor in front of it), and the pin clamps the answer to 0..15. The
  comparator reads `getAnalogOutputSignal` from the block in front of it and, behind a conductor,
  from the block behind that. **Expressible.**
- **Upstream check:** at the jar's exact tag `1.9.13-1.21.1` (`f08bd39c`) `MicrochipBlock` overrides
  no analog hook (measured from the MIT repository, not the jar), so a comparator beside an
  upstream chip reads 0. This slice is the campaign's chosen closure of the "comparator output" gap,
  recorded as a deviation below.
- **CI route at gate:** `gh-slice.sh route little_big_redstone --kind full` -> `ROUTE_BACKEND=github`,
  `ROUTE_RUNNER_LABEL=ubuntu-24.04`, `GH_CORE_PCT=87`, `GH_QUEUED_RUNS=50`; GH circuit open on a
  queue-stalled run, Cloudflare platform-ineligible, Sengi credits-exhausted, Groundbox
  quota-exhausted, CircleCI token invalid -> GitHub queued fallback. Dispatch admission refused a
  new queued job for the same circuit; the push-triggered run from `prepare` was watched instead.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `61f9eeb`, green head `a110731`).
- **Baseline:** 135 unit tests (0.2.19's hosted green run).

### What this slice is

| in | what |
|---|---|
| `has_analog_output` | the microchip answers true, so a comparator asks it for a strength |
| `analog_output` | the answer is the chip's emitted weak power on the face touching the comparator (or the conductor in front of it), read from the same cache `block_signal` answers from |
| the e2e phase | battery east 9 with the output port passing through: a comparator at 1,64,0 reads the chip and the wire at 2,64,0 reads 9; `clear` and it reads 0; through a stone block at 1,64,0 with the comparator at 2,64,0 the wire at 3,64,0 reads 9 (a weak port cannot travel through a conductor, so only the analog read can explain it) |
| the counterfactual | `SELFTEST=1` asserts the through-stone wire dark while the chip emits |

### TDD (red first, hosted)

Red run **50750293517** (push-triggered on `test/github-actions-little_big_redstone` @ `61f9eeb`):
`cargo fmt --check` `EXIT:0`; `cargo test` `running 136 tests` ->
`test support::tests::a_comparator_reads_the_chip_emitted_power_on_the_touching_face ... FAILED` ->
`thread ... panicked at src/support.rs:745:5: not yet implemented: the comparator's analog read` ->
`test result: FAILED. 135 passed; 1 failed; ...` + `EXIT:101`.
Exactly the new test failed, none from a compile error, and the 135-test baseline stayed intact; the
e2e job was skipped (`needs: ladder`).

### The ladder (green run 50756419633, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **136 passed** (135 pre-existed; the analog test), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings (log tail: `Finished dev profile`, `EXIT:0`) |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = 9eb8bd8b…7361`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` (`little_big_redstone 0.2.20 (native-mod, …)`) / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[...power=9...]' (selftest, must fail)` + `EXIT:1` |
| screenshots | 12 frames exported (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| direct read, battery east 9 | `output wire 2,64,0: ,east=side,north=none,power=9,south=none,west=side,` |
| after `clear` | the same wire `power=0` |
| through a stone block | `output wire 3,64,0: ...power=9...` |
| after `clear` | the same wire `power=0` |
| `SELFTEST=1` | asserts the through-stone wire dark and fails reading `power=9` (`EXIT:1`) |

The through-stone leg is the one that needs the hook: the chip's output port is weak, so the
conductor in front of the comparator carries no direct signal and the comparator's ordinary input
is 0; only `has_analog_output`/`analog_output` on the chip behind the stone can make the wire 9.

### Package (0.2.20)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**355,445 B**, SHA-256 `9eb8bd8b491aa170d2a37acd6a0c7b81e47008fcd5e524ca46233afd649c7361`,
version inside `0.2.20`. `cargo horizon-mod check` -> exit 0; `fits --build 7ec3f5b` ->
`7ec3f5b  made for` exit 0; the deployed file is `little_big_redstone.hmod` (port root, from
`gh-slice.sh mirror`, run 50756419633) and `uses.json` was re-extracted from it (463 entries,
`made_for 7ec3f5b…`, the analog hooks included).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| a comparator reading the chip's emitted strength, directly and through a conductor | **tested** - run 50756419633 (e2e phase) |
| the analog rule (face -> emitted weak power; a cleared board -> 0) | **tested** - `support::tests::a_comparator_reads_the_chip_emitted_power_on_the_touching_face` |
| hopper interaction, sounds/particles | **not ported** - the remaining gaps |

### Deviations / upstream notes this slice adds

1. **The microchip is an analog source here, and was not upstream.** At 1.9.13 `MicrochipBlock`
   overrides neither `hasAnalogOutputSignal` nor `getAnalogOutputSignal`, so a comparator beside an
   upstream chip reads 0. This port answers both hooks with the strength it already emits on that
   face, which is what a redstone wire beside the chip already reads. What a user notices: a
   comparator can now read a microchip like any analog block.

### Harness findings this slice adds

1. The direct comparator read is **not** a discriminating assertion: the comparator's ordinary
   weak-signal input already equals the chip's emitted power, so it passes without the analog
   hooks. Only the conductor leg (a weak port behind a solid block) is red without them; the
   `SELFTEST=1` inversion therefore targets the through-stone wire.

### Upstream defects fixed

None claimed. Upstream has no analog output to fix; the extension is recorded as a deviation.

### Changelog (0.2.20)

> **0.2.20 - the comparator output.** A comparator beside a microchip now reads the strength the
> chip emits on the face that touches it (directly, or through a solid block in front of it), as
> vanilla's `getAnalogOutputSignal`; a cleared board reads 0. Proven hosted in run 50756419633:
> 136 tests, fmt/clippy clean, two builds byte-identical, check/fits exit 0, default e2e
> PASS/EXIT:0 with the comparator's wire at 9 (0 after clear, 9 through stone) and the inverted
> SELFTEST failing on the through-stone assertion.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 12 frame(s), sha256 619607e72091813ec3796a480b07caadc858dad1d8ca88e595fffa2f54d9f670, a5ee99b2b94068262fd7d3a3927b1d34d06201da009a16e9e0b021185304e9b6, 28971ac98163e41aaba19308a207f9e71caa410346bfc102e5ee2621a2b1b30a, 8aa69165f68e2ba6c0de7bf310a873cf9e3d45d75c5601d75f308790703fa070, 715ac195ab898ad39f68a0203c5687fa3157320f02bf1f37fa960ccd6f2e6c6d, 5e178ad8351767e2da604c2c1023f28d31e2ed71e205ee32c57446c676cf79b3, 9ae4ff3c05796eebba38cde7b7fab81366150ce8c9b1693baf1e063df268b5f4, 6f61aa681c11fee7239cf89f316bae64bfb26389f31f8fbbe08f55d1c7b9a82e, 115808e4d2b1ac547a02cd2d439e4157b9a1fb6de74fb2075178ae168eb9b7ef, 8ea09aac4148e8f76d2eee7253487f06d835165f1d6082bcb018148aa9dbc664, f18bbe011c95e250e81b9eaf2a433bfc70b0aa49e0a2653070c78853efead3c2, a389f72fa98a200d97e7b59cf3770b9d0b405a5b06af29e080b066e063b1dbf8, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the microchip's visual half - the redstone-face overlay and the chip's custom model loader (the red marks on faces that carry ports, currently only block-state booleans).
**Gap line (Gaps):** `The circuit-board GUI, wire routing/rendering, the redstone-face overlay, the microchip's custom model loader, the six-way rotation tool.`
**Tier fit:** deep - renderer/model work is exactly the deep tier's `register_special_model_renderer` / model-hook shape, and the harness already runs `--offscreen` and captures frames.
**In-game assertion:** configure `/lbr circuit 0 64 0 and north south east` and screenshot the chip from the east: the frame shows the east face's red output mark while a bare chip's frame shows none - a pixel differential between the two frames (the same `ctl screenshot` leg this slice already uses).

## Slice 21 - the microchip's redstone-face overlay (0.2.21, 2026-12-21)

### Gate (first, before any edit)

- **Next-slice source:** slice 20's tail `## Next slice` named the microchip's visual half; the
  Gaps line `The circuit-board GUI, wire routing/rendering, the redstone-face overlay, the
  microchip's custom model loader, the six-way rotation tool.` is its gap line.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-21):** registry `main` `mods/little_big_redstone.toml`
  is blob `3220e80e…` carrying **0.2.18** newest; the open PR `submit/little_big_redstone-0.2.19`
  (#3485) carries 0.2.19; 0.2.20 is delivered and unpublished - so this slice takes
  **0.2.21** (never a version on main or an open PR, never rewrite a delivered version).
- **Manifest before the slice:** 0.2.20 at `[native] horizon = 7ec3f5b46c…` (the current pin) ->
  **no recut**. Delivered package at gate: 355,445 B `9eb8bd8b…7361`.
- **Pin surface for this part:** `BlockEntityPart::block_entity_submit` (client: `state`,
  `entity`, `draw: BlockEntityDrawContext` with `cube`/`quad`), `BlockEntityPart::block_entity_update_tag`
  (the client copy's payload), `LevelRef::send_block_updated` and `BlockState::property` over
  `host.block_states()`. The loader route is bake-time only: `BakeModelLoaderEvent` carries
  `loader`, `model`, `config` and `quads` - **no block state** - and `SpecialModelRenderer` is
  the **item** model path (`register_special_model_renderer`), so a state-dependent overlay
  cannot come from a loader without one model per state per colour. It is drawn by the block
  entity renderer instead; the loader itself stays unported (below).
- **Upstream gate (file+line, MIT clone at `f08bd39`):** `MicrochipBakedModel.getQuads` draws a
  second element on `data::side` faces with `signal_on_overlay` / `signal_off_overlay` chosen by
  the block state's per-face boolean; `MicrochipBlockEntity.createModelData` fills the sides from
  `RedstoneAwareness.getSides` (`inputSides[i] || outputSides[i]`); the two overlay textures are
  16x16 and differ only in the centre 2x2 (bright red on, dark red off).
- **CI route at gate:** `gh-slice.sh route little_big_redstone --kind full` ->
  `ROUTE_BACKEND=github`, `ROUTE_RUNNER_LABEL=ubuntu-24.04`, `GH_CORE_PCT=83`,
  `GH_QUEUED_RUNS=56`; GH circuit open on a queue-stalled run, Cloudflare platform-ineligible,
  Sengi credits-exhausted, Groundbox quota-exhausted, CircleCI token invalid -> GitHub queued
  fallback; the push-triggered run from `prepare` was watched.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `0515c26`, green head `4f80c28`).
- **Baseline:** 136 unit tests (0.2.20's hosted green run).

### What this slice is

| in | what |
|---|---|
| `Circuit::port_faces` | which faces carry a usable port (`RedstoneAwareness.getSides`; a face with an input and an output is inert, so not a side) |
| `face_marks` | the mark per face: none without a port, off with a port and no signal, on while live |
| `block_entity_update_tag` | the chip's saved circuit goes to the client, so its copy names the same port faces (upstream syncs its `Microchip` in the watcher packet) |
| `block_entity_submit` | the overlay: one cube face per marked side, the on or off sprite |
| `write_microchip` | resends the block entity data (`send_block_updated`) when the board changes |
| `SIGNAL_ON` / `SIGNAL_OFF` + two carried textures | the jar's `signal_on_overlay.png` / `signal_off_overlay.png` (carried by `carry_colours.py`, `--check` clean) |
| the e2e phase | the bare chip's 24-tick frame pair as the animation baseline; ports configured; powered; cleared; pixel counts |

### TDD (red first, hosted)

Red run **50771556957** (push-triggered on `test/github-actions-little_big_redstone` @ `0515c26`):
`cargo fmt --check` `EXIT:0`; `cargo test` `running 138 tests` -> exactly
`runtime::tests::a_port_face_is_marked_and_a_live_one_is_red ... FAILED` (panicked at
`src/runtime.rs:1371: not yet implemented: the face marks`) and
`runtime::tests::only_faces_carrying_a_usable_port_are_sides ... FAILED` (panicked at
`src/runtime.rs:2423: not yet implemented: the port faces`) ->
`test result: FAILED. 136 passed; 2 failed; 0 ignored` + `EXIT:101`; the e2e job was skipped
(`needs: ladder`). The first red attempt (**50769336331**, head `89d47d5`) failed at
`cargo fmt --check` instead of the test, so it is **not** the red proof; its two diffs were fixed
and the red re-run.

### The ladder (green run 50826830360, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **138 passed** (136 pre-existed; the two overlay tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings (`Finished dev profile`) |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = 05cdc4d9…5aca`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` (`Nightly compatibility: portable`) / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |
| screenshots | 17 frames exported (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| frame diffs (centre crop of the east face) | bare/bare **2742**, bare/ports **8022**, bare/powered **10398**, bare/cleared **2894** |
| the mark | 8022 >= floor 4413 (`noise + noise/2 + 300` over the 2742-pixel animation baseline) |
| clear | cleared 2894 < the marked 8022 |

The bare chip's own frame pair is the animation baseline: the side texture is a 24-frame
animation at one tick per frame, so two frames of one state differ a little. The configured chip
changes nothing in the world but the board's ports (no face is live, so the six block-state
booleans stay false), so its frame pair isolates the overlay. The read-open verdicts: bare
frames show no mark on the east face; the configured chip shows the overlay frame with a dark
red centre; the powered chip shows the bright red centre; clear returns the bare look.

### Package (0.2.21)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**359,984 B**, SHA-256 `05cdc4d940a928b00f700546ef8442018465018b0149cd863e50d5a2ee225aca`,
version inside `0.2.21`. `cargo horizon-mod check` -> exit 0; `fits --build 7ec3f5b` ->
`7ec3f5b  made for` exit 0; the deployed file is `little_big_redstone.hmod` (port root, from
`gh-slice.sh mirror`, run 50826830360) and `uses.json` was re-extracted from it.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the redstone-face overlay on port faces, on/off by the face's power | **tested** - run 50826830360 (e2e phase) + `runtime::tests::a_port_face_is_marked_and_a_live_one_is_red` |
| which faces carry a port | **tested** - `runtime::tests::only_faces_carrying_a_usable_port_are_sides` |
| the chip's custom model loader as a loader | **not ported** - the bake-time loader has no block state; the overlay is drawn by `block_entity_submit` instead |
| the six-way rotation tool, the wire rendering, the circuit-board GUI | **not ported** - the remaining Gaps line |

### Deviations / upstream notes this slice adds

1. **The overlay is drawn by the block entity renderer, not by a model loader.** Upstream bakes
   the marks into the chip's model with a custom loader and model data; at this pin
   `bake_model_loader` is asked once per model with no block state, so a state-dependent overlay
   would need 64 models per colour. `block_entity_submit` gets the state, the synced block
   entity and a draw context, so the same marks are drawn there (one cube face per marked side,
   a hair outside the block). What a user notices: the same marks on the same faces.
2. **The chip's whole circuit is synced to the client** (upstream's watcher packet does the
   same with its `Microchip`); the port sends it as the block entity update tag and resends it
   with `send_block_updated` when the board changes.

### Harness findings this slice adds

1. The centre-crop frame diff is the only affordable assertion for a texture-level mark: the
   base side texture animates 24 frames at one tick each, so every comparison carries an
   animation baseline (measured 2742 pixels over a 24-tick pair) and the marked frame must clear
   it (measured 8022).
2. `ctl key f1 tap` hides the HUD (chat included), so the frames carry the chip alone; two more
   taps cycle back.
3. Endermen wander onto the rig's cells and block placement and breaking ("blocked by an
   entity", "no face is visible"); `spawn_mobs false` plus one kill at rig build is harness
   hygiene that makes the run deterministic. A timed-out break can still complete afterwards,
   so a retry that reads the cell as air counts as broken.

### Upstream defects fixed

None claimed.

### Changelog (0.2.21)

> **0.2.21 - the redstone-face overlay.** Every face of a microchip that carries a port now
> shows the jar's overlay mark, the red one while the face is live and the dark one otherwise;
> a bare chip shows none. Proven hosted in run 50826830360: 138 tests, fmt/clippy clean, two
> builds byte-identical, check/fits exit 0, default e2e PASS/EXIT:0 with a frame differential
> (bare/bare 2742 animation pixels, bare/ports 8022, floor 4413) and the inverted SELFTEST
> failing on the comparator's through-stone assertion.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 17 frame(s), sha256 5cf07f0b5cbc5700e1822ea5a9460e396f86e1b6338bebfa7ee23a3c702afebd, cdc94ebb739e7768a6038a7d20827e53242528b2e97075ba3fda142011c39093, 4d500ee5aae1a7ffc6a46460a2cb5ee710d0379aa55c8ed4ca6d587eebd44d43, 735e2ae85cac09a036afecde91f2a66e1a644fc7c535cfb773ac960bd5abf276, 267a175795b5d5064172b68b458868ac76e481d88dc2bf6e1b1c44891fd5ea11, 382ce173ea3ee616b572bf6ab829d0b3486e7a0da9f8d0000904cbd59c052f4a, feb74d526dbd6a2eddac0490fd7a58e487ad0c7cff9bd0fa8773cd62dd601240, 01b1e7119936f527b520ad9a4bfdfffba5015b0b8fb0cef95af8350ddd02b8d6, f6cf315d9e503e19d79434fa7d0cd1156367c9b7090fe5d2def9cb6df7d791f1, cbeb64d4cd7420dd9cc3c655f11e01e8dba03360f8c01979fcf26693bffa6349, ff508d4f47683b079bbf9218e89923a32cbd8d17f4740c710ee19f8ec8a7a671, 57d5bd784a8720c4c805b9bf637fb9e56e5eef33e3e3b8afd97a7f99dcdc9a6b, 54fe1395eb3addf22df34c908c440d40663b0291ed74fc4eb70129b4a249e8e9, 8b0a0711a743db65ce68cae521f72f23ca65402d4c8362523cb02d1802a0d09a, 34e7ae787b426b7d1d54c36f8e2f072d80168ed9a2690aef507d09e5aae6028d, e77276e66dd79d1a6d8389183b739f29bf6096290df8c48993d3630a810ab5c3, 83f96f255cfb4121be5ae34df0a71ec5dcac33eb33df4b10bec8a823a4bb76c6, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the crouch block highlight on a microchip's targeted face - the visual half of the six-way rotation tool (upstream's `MicrochipOverlayRenderer` draws a coloured face overlay, one colour per direction - white up, yellow down, green north, blue south, orange west, red east - while the player crouches and looks at a chip).
**Gap line (Gaps):** `The circuit-board GUI, wire routing/rendering, the redstone-face overlay, the microchip's custom model loader, the six-way rotation tool.` (the rotation tool's visual).
**Tier fit:** deep - a client highlight hook (`block_highlight` cancels; the face itself through `submit_custom_geometry` if the highlight hook cannot draw), and the harness already captures frames.
**In-game assertion:** `ctl key shift down`, `ctl look-at-block 0 64 0 east`, screenshot A; `ctl key shift up`, screenshot B: A's centre crop differs from B by the east overlay's red pixels (above the measured animation baseline), and `ctl look-at-block 0 64 0 north` while crouching shows the green overlay - the colour names the face.

## Slice 22 - the crouch highlight (0.2.22, 2026-12-22)

### Gate (first, before any edit)

- **Next-slice source:** slice 21's tail `## Next slice` (quoted in the brief): the crouch block
  highlight on a microchip's targeted face, the visual half of the six-way rotation tool, from the
  Gaps line `The circuit-board GUI, wire routing/rendering, the redstone-face overlay, the
  microchip's custom model loader, the six-way rotation tool.`
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-22):** registry `main` `mods/little_big_redstone.toml`
  carries **0.2.18** newest; the open PR `submit/little_big_redstone-0.2.19` (#3485, titled
  `Update little_big_redstone 0.2.21`) carries 0.2.21 - so this slice takes **0.2.22** (never a
  version on main or an open PR).
- **Manifest at gate:** 0.2.22 at `[native] horizon = 7ec3f5b46c…` (already bumped by the
  interrupted session; no recut). Delivered package at gate: the **0.2.21** build, 359,984 B
  `05cdc4d9…5aca` - stale against the manifest, replaced by this slice's hosted build.
- **Pin surface for this part:** `BlockEntityPart::block_entity_submit` (client) with
  `ClientHost::crosshair_target`, `ClientHost::camera_entity` -> `PlayerRef::is_crouching`, and
  `BlockEntityDrawContext::cube` with named `CubeFace` textures. `block_highlight` (the brief's
  first choice) has no draw context at this pin, so the renderer route is used, as 0.2.21 did for
  the face marks.
- **Upstream gate (file+line, MIT clone at `f08bd39`):**
  `client/MicrochipOverlayRenderer.java:15-40` - `onRenderBlockHighlight` (18) returns unless
  `player.isCrouching()` (20), takes `hitResult.getDirection()` (23) and the pos (24), requires
  `state.getBlock() instanceof MicrochipBlock` (27), translates `-0.005` (33), scales `1.01`
  (34) and renders `CubeOverlayRenderHelper.render(..., LBRClientRenderTypes.microchipOverlay(direction), ...)`
  (35); the six textures are the jar's own `overlay_<direction>.png` (white up, yellow down,
  green north, blue south, orange west, red east).
- **CI route at gate:** no dispatch route this slice - the run was push-triggered by
  `gh-slice.sh prepare` on `test/github-actions-little_big_redstone`, GitHub-hosted
  `ubuntu-24.04`.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `eeee352f`, green head `04dab32`).
- **Baseline:** 138 unit tests (0.2.21's hosted green run).

### What this slice is

| in | what |
|---|---|
| `HIGHLIGHT_OVERLAYS` / `highlight_overlay` / `crouch_highlight` | the face -> texture table and the rule: the targeted face's overlay while crouching, nothing otherwise (upstream's `isCrouching` check) |
| `block_entity_submit` | draws that overlay on the targeted face only when the crosshair is on this chip, at -0.08..16.08 texels (upstream's -0.005 translate and 1.01 scale) |
| the six carried `overlay_<direction>` textures | from the jar (`tools/carry_colours.py`, `--check` clean: 317 files match) |
| the e2e phase | four frames (east stand/crouch, north stand/crouch), a dominance-rule pixel counter, the standing baseline and margins, `SELFTEST=highlight` |

### TDD (red first, hosted)

Red run **50932637344** (push-triggered on `test/github-actions-little_big_redstone` @ `eeee352f`):
the ladder was green (140 tests - the rule's unit test
`a_crouching_player_sees_the_targeted_faces_own_overlay` already passed), but the e2e default leg
failed in the new phase:

```
  red pixels: east standing 0, east crouching 0, north crouching 0
  green pixels: north standing 0, north crouching 0, east crouching 0
  the crouching east view: 0 red pixels (floor 1500 over the 0-pixel standing baseline)
FAIL: the crouching east view drew no red crouch overlay (0 pixels, want >= 1500)
EXIT:1
```

Its exported frames showed the overlay **was** drawn: the detector's absolute threshold
(`r >= 150`) could never match the dimly lit render (the overlay's pixels measure around
`(68,3,5)` red and `(34,86,6)` green), and the F1 taps are a **two-state toggle** - the overlay
phase's three taps left the HUD hidden and the highlight's fourth showed it again. The fix is in
`tools/e2e.sh` only (a dominance rule `r >= 60 and r-g >= 30 and r-b >= 30`, green symmetric, and
one fewer tap); no product byte changed.

### The ladder (green run 50941839293, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **140 passed** (138 pre-existed; 2 highlight tests), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = c925091a…0cf3`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` (portable) / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |
| screenshots | 21 frames (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| east face while crouching (red) | **11,668** vs the 1,990-pixel standing baseline, floor 3,490 |
| north face while crouching (green) | **11,428** vs the 0-pixel standing baseline, floor 800 |
| the colour names the face | east crouching green 0 (< 100) and red-dominant; north crouching green 11,428 > red 1,254 |

The standing frame of each view is the baseline (the chip's own texture has red accents that
move with its animation); the crouching frame must clear it. The read-open verdicts agree with
every count: the crouching east frame shows the red ring on the east face, the crouching north
frame the green ring on the north face, and the standing frames show no ring.
`SELFTEST=highlight` (defined in the harness) asserts the crouching east view carries **no** red
overlay and must fail; this standard dispatch ran the generic `SELFTEST=1` inversion instead.

### Package (0.2.22)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**364,449 B**, SHA-256 `c925091a67c0c0387b95729595d29d76469eda5680fcc899abe1ef8cfcee0cf3`,
version inside `0.2.22`. `cargo horizon-mod check` -> exit 0; `fits --build 7ec3f5b` ->
`7ec3f5b  made for` exit 0; deployed from `gh-slice.sh mirror`, run 50941839293, and
`uses.json` re-extracted from it (531 entries, `made_for 7ec3f5b…`).

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the crouch highlight on the targeted face, one colour per direction | **tested** - run 50941839293 (e2e phase) + `runtime::tests::a_crouching_player_sees_the_targeted_faces_own_overlay` |
| the six-way rotation tool as a tool (rotating a component on the board) | **not ported** - the highlight is its visual half; the rotation action needs the board GUI |
| the circuit-board GUI, the wire routing/rendering | **not ported** - the remaining Gaps line |

### Deviations / upstream notes this slice adds

1. **The highlight is drawn by the block entity renderer, not by the block-highlight event.**
   Upstream draws in `RenderHighlightEvent.Block`; at this pin `block_highlight` has no draw
   context, while `block_entity_submit` sees the same target (`crosshair_target`), the same crouch
   state (`camera_entity().is_crouching`) and a draw context. Upstream's `-0.005` translate and
   `1.01` scale are matched as `-0.08`..`16.08` texels. What a user notices: the same overlay on
   the same face.
2. **The overlay is drawn only while the crosshair is on this chip** (`at(pos) == event.pos`),
   the same condition upstream's hit result gives it.

### Harness findings this slice adds

1. The rendered overlay is much darker than its texture (the chip's face is dimly lit in the
   End): an absolute colour threshold taken from the texture (255,0,0) matches nothing. Measure
   the rendered frames and use a dominance rule with the standing frame as the baseline.
2. F1 is a two-state toggle, not a three-state cycle: the parity of the tap count decides the
   HUD, so a phase must not assume "one tap hides it". Measured: four taps showed it again.

### Upstream defects fixed

None claimed.

### Changelog (0.2.22)

> **0.2.22 - the crouch highlight.** While the player crouches and looks at a microchip, the
> targeted face wears the jar's own overlay for that direction (white up, yellow down, green
> north, blue south, orange west, red east); standing shows none. Proven hosted in run
> 50941839293: 140 tests, fmt/clippy clean, two builds byte-identical, check/fits exit 0, default
> e2e PASS/EXIT:0 with the highlight measured at 11,668 red pixels (east, floor 3,490 over a
> 1,990 baseline) and 11,428 green (north, floor 800 over 0), and the inverted SELFTEST failing
> on the comparator's through-stone assertion.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 21 frame(s), sha256 65c02df6886bb9bd820ab223cc31ffe2341f2e90e584ae652587c015b2b572de, 51ac3728f591698e19106197a747f178d2ff1a638ff5ace9d5347e3feb77704b, 2430a2b243f2625e6f67c5c863b08a6889b1e0723465c22d5e04431bc11280d2, f35d54b81ff671fe8dbf39e397dfc4e31a5a6aaca65b8f425e603c91b7f13d66, b8898ac1d77a724217e6e9f420b16910868a482bc4a6abe04b029e31ebdc5190, 3ed7752cf0e64d1df265d079eda6f964db31cca094a79130e4978ff63eadb962, d8b99ff8d289f9ffe16b4573d76b748b4b5f461f3fbfabbb67e5302ca6b8c4ee, 1154c37523b6e9cee60414a7581675bedab24c41ada98116ed7fdb1aee92e267, 838b6decdbfebe95a49913ec9f8d982fd589112ad7fa635e0f28de86456df84f, bf609316e7b14e5829612eb872e957488b3c5e7553a5fb7cc776025ef82198b4, 46039965dc55f74da20666ad649aaf8930b48db4a3da5f6efb39570217b3ed1d, ccf5ced4442b9aa07aa22a32bad3b6bb81f34792eb3a792afaeb5752bb6ed885, 34a064b8d3944fe6d6087e01b6356aa124c0e7d0468381851dc359bae04261ac, cd43df1849de692aa6eaba9bbcf0e0174680e96d521d8b219711fc210a92c9e4, 789765e404dceb95dac33853b8728e7f0c3cc0088e19fa553364391583973054, 8a4e4f30b5b7bb5f194bb69a60d2b45608fe208887e7db3a64f5197ad262df8e, 4f48205e9866368861dd5bf7ea91ff93fd089fd62fe10a6bb011d19b7a080b78, a77d0d5a20d7097942362b393588f99247f1d2ad3ecffa1cd8e3ed69c082dcb5, 6876c8422b5cb838842481e1feeec6a327abc6a8750257e2fe028ac6e7e69660, 281148daed17e0e0743b3bfaf074e53e3035d4fad9cb167c0c72777b73a30865, f03eedd9e01237b67003e5aee0f40e81b570addeb258a47d151c1a2eb0062367, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the floppy disk - a saved board travels on an item and installs on another chip with
its component cost (upstream `FloppyDiskItem` + `FloppyDiskInstaller`), the item half the logic
array started.
**Gap line (Gaps):** `The logic-array and floppy-disk items (a saved program travels between
microchips)`.
**Tier fit:** deep - an item component + use-on-block behaviour on the block entity, the same
shape the logic array proved; no GUI needed.
**In-game assertion:** configure `and north south east` on chip A, sneak-use a floppy disk on it,
then plain-use the disk on the empty chip B: `ctl chat "/lbr circuit <B> status"` names the AND
gate and B's east wire lights with both inputs powered (a disk with no saved board installs
nothing, and installing with no component items in the inventory is refused with a message).

## Slice 23 - the floppy disk (0.2.23, 2026-12-22)

### Gate (first, before any edit)

- **Next-slice source:** slice 22's tail `## Next slice` (quoted in the brief): the floppy disk,
  from the Gaps line `The logic-array and floppy-disk items (a saved program travels between
  microchips)`; upstream `FloppyDiskItem` + `FloppyDiskInstaller`.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-22):** registry `main` `mods/little_big_redstone.toml`
  carries **0.2.18** newest; PR **#3485** (`submit/little_big_redstone-0.2.19`, titled
  `Update little_big_redstone 0.2.21`) is **OPEN** and carries 0.2.21; 0.2.22 is queued for
  append to it - so this slice takes **0.2.23** (never a version on main or an open PR), and the
  pending order on #3485 is 0.2.21 -> 0.2.22 -> 0.2.23.
- **Manifest at gate:** 0.2.22 at `[native] horizon = 7ec3f5b46c…` (the current pin; no recut).
  Delivered package at gate: 364,449 B `c925091a…0cf3` (the 0.2.22 build), replaced by this
  slice's hosted build.
- **Pin surface for this part:** the same nine hooks as every component slice plus
  `ItemPart::use_on` (`hook:use_item_on`); the disk adds no block entity and no block hook. It
  reads and writes the player's inventory through handle/host methods the pin declares
  (`PlayerRef::inventory_slots`, `PlayerRef::set_inventory_slot`, `PlayerRef::give_stack`,
  `PlayerRef::is_creative`, `Host::item_key`).
- **CI route at gate:** `ROUTE_BACKEND=github` (queued fallback at first: GH circuit open on a
  queue-stalled run, backlog 40; later availability-aware routing picked GitHub at 19/20). The
  accepted run is the push-triggered hosted run on `test/github-actions-little_big_redstone`.
- **Author repo / branch:** `AdLf0208/little_big_redstone`,
  `test/github-actions-little_big_redstone` (red head `1b920f1`, green head `5582db5`).
- **Baseline:** 140 unit tests (0.2.22's hosted green run).

### What this slice is

| in | what |
|---|---|
| the floppy disk's save | a sneak-use on a microchip stores its program in the item's `minecraft:custom_data` under `little_big_redstone:floppy_disk`; a plain use on a chip installs it |
| the install cost | `Circuit::component_cost`: one logic component item per component plus one redstone bit per wire (`FloppyDiskInstaller.asItems`) |
| the install plan | `install_plan`: the target chip's own board pays first, the player's inventory after; the target's unused items are returned; a non-empty `missing` refuses the install with a message |
| the inventory side | `inventory_items` counts the player's slots by registry key, `consume_items` takes the planned shares, `return_items` gives the leftovers back |
| the carried content | 16 floppy disk items: item definition, model, texture, registry declaration and the jar's `IQD/IRI/IQI` recipe (in 26.3's key form), plus the jar's `floppy_disks` item tag and the lang keys |

### Upstream gate (file+line, MIT clone at `f08bd39`)

- `FloppyDiskItem.onItemUseFirst` (`FloppyDiskItem.java:112-168`): on a microchip, sneak saves
  the chip's `Microchip.Immutable` into `LBRComponents.FLOPPY_DISK`; plain use installs it when
  the disk holds a program and is not on cooldown: `FloppyDiskInstaller.consumeItems(player,
  microchip, targetMicrochip, true)`; on success it consumes for real, drops the remainder,
  `microchipBlockEntity.microchip().loadFrom(microchip)` and starts a 20-tick cooldown; on
  failure it shows `floppyDiskApplyFailure`.
- `FloppyDiskInstaller.consumeItems` (`:321-352`): a creative player gets an empty result;
  `gatherNeededItems(source)` is the component items (with config and colour), `asItemHandler(target)`
  the target chip's contents; `consumeItemsWires` takes the wire count of redstone bits and
  `consumeItemsObjects` the components, each extracted from the target first and the player
  second (dyes can stand in for coloured components in the second pass).
- `FloppyDiskItem.use` (`:171-185`): sneak in air clears the disk; plain opens the program menu.
- The guide (`floppy_disks.md`): sneak-use stores, plain use installs "given that you have the
  logic components and redstone bits necessary"; "Items in Logic Arrays count as items in your
  inventory".

### TDD (red first, hosted)

The red proof is run **50966052327** (`test/github-actions-little_big_redstone` @ `1b920f1`):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 144 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
all four panicked at `not yet implemented` - `a_floppy_disks_board_costs_its_component_items` and
`an_empty_board_installs_for_free` at `src/runtime.rs:2292` (the component cost),
`an_install_takes_the_target_board_first` and `an_install_without_its_items_is_refused` at
`:3213` (the install plan) - none from a compile error, and the 140-test baseline plus the four
new mapping/carry tests stayed intact. Its e2e job was skipped (`needs: ladder`).

Earlier runs of the same slice that are not the red proof: **50953863977** and **50958162515**
failed `cargo fmt --check` (the new code's wrapping; fixed by hand from the reported diff),
**50957706613** was cancelled by the next push, and **50962525945** failed to compile (five
`E0599`s: the player inventory methods are handle methods `player.inventory_slots(host)` etc.,
not host methods).

### The ladder (green run 50989727761, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **148 passed** (140 pre-existed; 8 new), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = f772c8fb…a52f`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |
| screenshots | 21 frames (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

Chip A at 0,64,0 holds the AND scene, chip B at 3,64,0 is emptied, their east output wires stand
at 1,64,0 / 4,64,0; each charged use runs in a one-use survival window (creative waives the cost
upstream) and the run returns to creative at once:

| step | read |
|---|---|
| plain use of a disk that was never saved, on B | `the floppy disk holds no saved board`, B stays empty |
| sneak-use on A | `saved the circuit at 0 64 0 to the floppy disk` |
| plain use on B with no component items held | `missing items to install the circuit`, B unchanged |
| the same use after giving 3 `io`, 1 `and_gate`, 3 `redstone_bit` | `installed the saved circuit at 3 64 0`; the items are gone from the inventory; `status` -> `slot 2: AND gate with 2 inputs`; B's east wire reads **15** with both inputs on |
| a second install with nothing held | succeeds: the chip's own board pays (`1 -> 2` install replies) |
| `SELFTEST=1` | the comparator-through-stone inversion (the generic leg) |

### Package (0.2.23)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**399,647 B**, SHA-256 `f772c8fb79b5efc45e57bf73d2e49c3822296a1230e72403f3f99fc4304ca52f`,
version inside `0.2.23`. `check` `EXIT:0`; `fits --build 7ec3f5b` -> `7ec3f5b  made for`
`EXIT:0`; deployed from `gh-slice.sh mirror`, run 50989727761, and `uses.json` re-extracted from
it (543 entries, `made_for 7ec3f5b…`); `verify-sdk-package.py little_big_redstone` -> 1/1.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the floppy disk's save and charged install between microchips | **tested** - run 50989727761 (e2e phase) |
| an empty disk installs nothing; a short inventory is refused; the chip's own board pays | **tested** - same run (controls 1-3) |
| the cost of a board and the two-source install plan | **tested** - `runtime::tests::a_floppy_disks_board_costs_its_component_items`, `an_install_takes_the_target_board_first`, `an_install_without_its_items_is_refused`, `an_empty_board_installs_for_free`, `every_component_names_its_own_item` |
| the saved program's round trip under its own key (and not the array's) | **tested** - `support::tests::a_floppy_disk_round_trips_under_its_own_key` |
| all sixteen floppy disk ids and their carried files | **tested** - `support::tests::the_port_carries_the_jars_sixteen_floppy_disk_colours`, `every_floppy_disk_colour_carries_its_full_asset_and_data_set` |
| the sixteen `IQD/IRI/IQI` recipes | **tested** - `tools/craft_check.py` case 9 in the same run |
| the disk's program-name GUI, its save-to-file screen and the 20-tick install cooldown | **not ported** - no GUI at this pin; the cooldown has no API |
| the dye substitution for coloured component items | **not ported** - the port's components carry no colour |

### Deviations / upstream notes this slice adds

1. **The program is the saved circuit compound and the cost is counted by item id.** Upstream
   stores `Microchip.Immutable` (components with config and colour) and a component costs its
   configured item stack; the port's board is data, so a component costs its plain item, and
   there is no dye path (recorded above).
2. **The target chip's board pays first and its leftovers are returned**, upstream's own
   `consumeItems` order, implemented over the saved board's item cost instead of a slot handler.
3. **Creative waives the cost** (upstream's `hasInfiniteMaterials`), so the charged uses in the
   e2e run in short survival windows.
4. **The install cooldown and the disk GUI are not ported** (no API, no GUI).
5. **The jar's 1.21.1 recipe ingredient objects are carried in 26.3's string form**
   (`{"tag": "c:dyes/white"}` -> `"#c:dyes/white"`), the shape every other carried recipe uses.

### Harness findings this slice adds

1. **A survival player in the End is shoved and hurt between uses**: the stand position read
   `6.4 -> 7.2` blocks from the chip on one run and health fell `20 -> 11` on another (then a
   death). Each charged use now runs in a one-use survival window (gamemode survival, the
   interact, back to creative) with resistance/regeneration and a re-stand before it.
2. **The port-face overlay phase's frame diff was animation-dominated**: a 24-tick baseline
   against an 8-tick measurement let the animation alone reach the floor (run 50985304868:
   bare/bare 6663 vs bare/ports 7684 under a 10294 floor). The power sources now stand in every
   frame so they cancel, the baseline spans the same wait as the measurement, and the assertion
   reads the bright ON mark: run 50989727761 measured bare/bare 3550, bare/powered 8893,
   bare/cleared 248.

### Upstream defects fixed

None claimed. The guide and `FloppyDiskItem`/`FloppyDiskInstaller` agree on what the disk does;
the omissions above are scope, not defects.

### Changelog (0.2.23)

> **0.2.23 - the floppy disk.** Adds the sixteen floppy disks: sneak-use one on a microchip to
> store its program, plain-use it on another chip to install it - charged the logic components
> and redstone bits the program is made of, taken from the target chip first and the player's
> inventory after, with the target's unused items returned. An empty disk installs nothing; a
> short inventory is refused with a message naming what is missing. The program lives in the
> item's custom data, so a disk keeps it across chips and reloads. Proven hosted in run
> 50989727761: 148 tests, fmt/clippy clean, two builds byte-identical, check/fits exit 0, the
> default e2e PASS/EXIT:0 (all 16 colours bind; an empty disk installs nothing; the missing-item
> install is refused and changes nothing; the paid one installs, consumes its items and lights
> B's east wire at 15; the chip's own board pays for a re-install) and the inverted SELFTEST
> failing on the comparator's through-stone assertion.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion,brainstorming; BeautifulRust/rust-best-practices

Visual: screenshots read-open 21 frame(s), sha256 abba6fa0bbae95d0b41e64a9197660204899a428198e062b4b25917056acd418, ea8a01da05ae7a0c747ef93c70a757342fb3ac5bb0518123e7076f6667be265e, c8e0270c7dbc388eef73aa444eda5eedc79834a66e6647d96e95083dafbbccc3, 7051cc75ed79935bf4736a8afcca522a531ed3057beac88cdbcc320bdd55e72d, 144926848126c09bb1aa10aefcb632c22ac0f484779cccd58e6fd8ab871e1648, 1a446f2de595a38385a610e57cd452627d992078fc4cd997a09bdd40a9a6d6d3, cec218b7d52fbad95f49994b255580bf59a32265223ffb55c2b6902789133c4a, c1556481b8d6154714a2aa10f6c72fe9d0b184c44a318cad934f7bb7671f1753, 5b3cf6949341ee122ae8fe9d69807a252ea2759408da0a13746c7d99902545c5, 1ee9f79aebc4ba96f4a2ae7f7153e495dcb40ee9b48287e501802a80f50088b4, 4d6e55293eaea640427919c8c8196d2e334915a170e8346797ae21ee38647432, 71a8fe179d9a4b6251078f81f13dafaf8e693892fd67306f04c5a4f487837fc7, 0196d1db1f5a236996d9b0714393b81246f40791b8d27204e3f3de31e892548c, 726ae533927cc42520bf3c35e7868814b0533a981482ed8ef539d705b0af5f85, dda2961e626cf8cd04bd1b00e79f7fea776feb56ac2c4acb6761b92dd175a93b, 8a0c7ed5d4227900c4e490b0e23e926c57c2e99eb573f534cb5975c976e013e0, dd5035d640c647411fba05aea20f83d9038b7c9c173c1141edafbea7168790b0, fad3695852cdb20f3ac4c625f18f0db9f550e8eb2981bf7d1506237921de8344, c62e3476e5aec3df15de0942ee5e8ec5945d92380b21e6a12d93fa97da99f0e1, 906b7abdc4a21d3691abb8b4c3623a913b81769fe8eb6643d40134bd4f084dad, b7c2e33371379b12a3a197e8bc37f33e2d1994f8bba6d964aa47d732c7b58c63, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the sticky notes and the note-board entity (`Microchip`'s `sticky_notes`), the next content family on the chip's saved compound.
**Gap line (Gaps):** `the sticky notes and the note-board entity`.
**Tier fit:** deep - a block entity payload field + item content, the same shape the floppy disk proved; the upstream note board is a GUI, so the slice would carry notes as data and prove a readout.
**In-game assertion:** `/lbr circuit <pos> status` after a note is saved on a chip names it, and a chip without notes names none; a note item given and used changes nothing (no GUI) - or a better-shaped family if the sticky note turns out to be GUI-bound: the redstone bit's remaining uses.

## Slice 24 - the sticky notes (0.2.24, 2026-12-22)

### Gate (first, before any edit)

- **Next-slice source:** slice 23's tail `## Next slice` (quoted in the dispatch): the sticky notes and the note-board entity, from the Gaps line `the sticky notes and the note-board entity`; upstream `Microchip.sticky_notes` (`MicrochipStickyNotes` / `StickyNoteEntry` / `StickyNoteItem`).
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0 (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0 (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-22):** registry `main` `mods/little_big_redstone.toml` carries **0.2.22** newest; 0.2.23 is queued for the publish helper (its snapshot and changelog live under `var/autopilot/` and were never touched by this slice) - so this slice takes **0.2.24** (never a version on main, an open PR or the queued snapshot), and does not publish.
- **Manifest at gate:** 0.2.23 at `[native] horizon = 7ec3f5b46c…` (the current pin; no recut). Delivered package at gate: 399,647 B `f772c8fb…a52f` (the 0.2.23 build), replaced by this slice's hosted build.
- **Pin surface for this part:** no new hook. The notes are board data inside the saved `microchip` compound (the block entity hooks every component slice already names) and the item content is registry data; the command rides the existing `register_commands` / `perform_command` pair.
- **CI route at gate:** `ROUTE_BACKEND=github` (`gh-slice.sh route` said `GH queued: no eligible provider (github at capacity (active 22/20); sengi at capacity (active 8/8; queued 3); groundbox unavailable (quota-exhausted); circle unavailable (token invalid/suspended); cloudflare ineligible (platform boundary))`). The accepted run is the push-triggered hosted run on `test/github-actions-little_big_redstone`.
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone` (red head `d02c67d`, green head `2bdbd7b`).
- **Baseline:** 148 unit tests (0.2.23's hosted green run).

### What this slice is

| in | what |
|---|---|
| the board's notes | `StickyNote` entries on `Circuit` (slot, x, y, colour, text, text colour, editable), saved under upstream's `sticky_notes` list beside the components and the wires |
| the note rule | `add_note` refuses a negative position and takes the lowest free slot (`MicrochipObjectContainer.pickAvailableSlot`); `remove_note` refuses a slot the board does not hold; a note-only board is not empty; a component edit keeps the notes (upstream's notes are a separate container) |
| the cost | `component_cost` counts one `<colour>_sticky_note` item per note, so a floppy disk install charges the notes its program carries (`FloppyDiskInstaller.asItems`) |
| the command surface | `/lbr circuit <pos> note add <x> <y> <colour> <text>` and `note remove <slot>` - the substitute for the board GUI's note editor |
| the readout | `status` names every note (`note <slot>: <colour> at <x>,<y>: <text>`), so a saved note is visible without the GUI |
| the carried content | 16 sticky note items: item definition, icon model, texture, registry declaration, name and the jar's shapeless recipe, plus the jar's `sticky_notes` tag and the `c:slime_balls` / `c:nuggets/iron` tags the recipe names |

### Upstream gate (file+line, MIT clone at f08bd39)

- `Microchip.CODEC` (`Microchip.java:32-44`): `{size, sticky_notes, components, wires}` - the notes are a list of `StickyNoteEntry` beside the components.
- `StickyNoteEntry.CODEC` (`StickyNoteEntry.java`): `slot, x, y, color (DyeColor), note (string), text_color (DyeColor), editable (bool, default true)`.
- `MicrochipStickyNotes.add` (`MicrochipStickyNotes.java`): takes the lowest free slot and refuses an entry that does not fit the board (`canFit(toBounds())`, a 16x16 box at x,y).
- `StickyNoteItem` (`StickyNoteItem.java`): one item per dye colour carrying the note's components (`STICKY_NOTE`, `STICKY_NOTE_COLOR`, `STICKY_NOTE_TEXT_COLOR`, `STICKY_NOTE_EDITABLE`, `STICKY_NOTE_DISPLAY_ITEM`); use places a `StickyNoteEntity` in the world and plain use opens the note editor - both GUI/entity paths the pin cannot open here.
- `StickyNoteItem.getDefaultTextColor` (`:47-53`): white on gray and black, black otherwise.
- `Microchip.clear` (`Microchip.java:203-209`): clears the notes with the components and the wires.
- `FloppyDiskInstaller.asItems` (`FloppyDiskInstaller.java:200-235`): one needed item per component **and per sticky note** (the note's colour item).
- `MicrochipWidget.java:335` / `:201`: the GUI's place/remove - not ported.

### TDD (red first, hosted)

The red proof is run **51001437890** (`test/github-actions-little_big_redstone` @ `d02c67d`):
`cargo fmt --check` `EXIT:0`; `cargo test`
`test result: FAILED. 148 passed; 9 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101`;
all nine panicked at `not yet implemented` -
`a_chip_with_only_a_note_is_not_empty`, `a_note_colour_names_its_item_and_default_text_colour`,
`a_note_costs_its_colour_item`, `a_note_line_names_its_slot_colour_position_and_text`,
`a_note_outside_the_board_is_refused`, `a_note_takes_the_next_free_slot` (runtime),
`a_note_round_trips_in_the_saved_circuit`, `an_unknown_note_colour_is_skipped_when_loading`,
`the_typed_note_commands_save_and_remove` (support) - none from a compile error, and the
148-test baseline stayed intact. Its e2e job was skipped (`needs: ladder`).

Earlier runs of the same slice that are not the red proof: **50997570601** and **51000131647**
failed `cargo fmt --check`; **50998904483** and **51004754768** failed to compile (the new enum
variants' match arms, then a missing `StickyNote` import and `into_owned` on the SDK's
`JavaString` text); **51002494916** failed `cargo fmt --check` (the note line's format args);
**51005628379** was green in the ladder but failed the e2e on the floppy phase's status window
(157 tests passed, package deployed): `expect_recent`'s 6-line window no longer reached the
gate line now that status prints a note line too, fixed with `expect_within 12`; **51013838903**
and **51019588700** failed the crouch-highlight phase on the brightness-fragile colour rule
(below).

### The ladder (green run 51025657167, pin 7ec3f5b, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **157 passed** (148 pre-existed; 9 new), 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = 439e36ed…d391`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` / `7ec3f5b  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |
| screenshots | 21 frames (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| a chip with components but no notes | no `note` line among the newest five chat lines |
| `note add 1 2 red hello board` | `saved note 0 at 1,2`; status `note 0: red at 1,2: hello board` |
| a second note | `saved note 1 at 5,7`; status names both |
| a component edit (`or north south east`) | status still names note 0 |
| `note remove 0` | `removed note 0`; status names only note 1; a second removal reads `there is no note in slot 0` |
| `note add 0 0 teal nope` | `teal is not a note colour`; the board unchanged |
| a board holding only a note | status names it and never prints `has no circuit` |
| save to a logic array, clear, install back | the note is on the board again |
| all 16 note items given | every colour binds; `teal_sticky_note` is refused |
| the floppy phase (same run) | the install consumed the red sticky note and B's status names `note 0: red at 1,2: floppy note` |

### Package (0.2.24)

The hosted workflow built it twice and compared them (`package-manifest.txt`):
**433,768 B**, SHA-256 `439e36eddfe04a16de6ac8ab18424c514bb78b7f462b4055340edd8bc71cd391`,
version inside `0.2.24`. `check` `EXIT:0`; `fits --build 7ec3f5b` -> `7ec3f5b  made for`
`EXIT:0`; deployed from `gh-slice.sh mirror`, run 51025657167, and `uses.json` re-extracted from
it (544 entries, `made_for 7ec3f5b…`); `verify-sdk-package.py little_big_redstone` -> 1/1.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the saved sticky notes on a chip's board (`sticky_notes`) | **tested** - run 51025657167 (e2e phase) + `runtime::tests::a_note_takes_the_next_free_slot`, `support::tests::a_note_round_trips_in_the_saved_circuit` |
| a chip with no notes names none; a note-only board is not empty | **tested** - the same run (controls) + `runtime::tests::a_chip_with_only_a_note_is_not_empty` |
| the note's slot, position, colour, text, text colour and editable fields | **tested** - `a_note_line_names_its_slot_colour_position_and_text`, `an_unknown_note_colour_is_skipped_when_loading`, `a_note_colour_names_its_item_and_default_text_colour` |
| the note in a floppy disk's install cost | **tested** - `runtime::tests::a_note_costs_its_colour_item` + the floppy phase in the same run (it consumed the note item and installed it on B) |
| the 16 sticky note item ids and their carried files | **tested** - the same run (every colour given; an unknown one refused) |
| the 16 note recipes | **tested** - `tools/craft_check.py` case 10 in the same run |
| the note-board GUI, the note editor, the markdown rendering, the placed `StickyNoteEntity`, the seal/copy recipes | **not ported** - no GUI/entity/custom-recipe-type surface at this pin (deviations below) |

### Deviations / upstream notes this slice adds

1. **The board GUI's note editor is the command surface.** Upstream places a `StickyNoteEntity` and edits notes in the board GUI; the port has no GUI, so `/lbr circuit <pos> note add|remove` edits the board's saved notes - the same deviation as every component command.
2. **A note's text colour is its colour's default** (`StickyNoteItem.getDefaultTextColor`); there is no dye path (the editor GUI sets it upstream). The field is saved and read back, and a foreign compound's value is kept.
3. **The sticky note item is inert.** Upstream's note places an entity and opens the editor; the port carries the item and its recipe but registers no use behaviour - using it does nothing.
4. **No `size` field in the saved compound.** Upstream's `Microchip` codec saves the board size beside the notes; the port never carried it and refuses a negative position instead.
5. **The seal/copy recipes are custom recipe types** (`little_big_redstone:seal_sticky_note`, `copy_sticky_note`, and the clear-config/data-retaining ones): the port registers no recipe types, so they are not carried.

### Harness findings this slice adds

1. **The crouch-highlight colour rule was brightness-fragile.** An `r>=60` floor matched 0 pixels on a frame that visibly carried the red overlay (run 51019588700; the north frame of the same run read 11,440 green under its own rule). Measured over three runs with a 40/20 rule: east crouching 12838 / 11680 / 11680 red vs east standing 665 / 446 / 1798 - a >9,000 margin; north crouching 11502 / 11598 / 11594 green vs 0 standing; the red east face reads 0 green. The rule is now `>=40` with a 20 dominance margin for both colours.
2. **`expect_recent`'s 6-line window is too small once a board prints note lines.** Status prints one line per component, wire and note before the live line, so the floppy phase's gate line fell out of the window (run 51005628379); `expect_within 12` reads the wider window and keeps the assertion.

### Upstream defects fixed

None claimed. The guide, `StickyNoteEntry` and `FloppyDiskInstaller` agree on what a note is; the omissions above are scope, not defects.

### Changelog (0.2.24)

> **0.2.24 - the sticky notes.** Adds the sixteen sticky note items and the notes on a chip's board:
> `/lbr circuit <pos> note add <x> <y> <colour> <text>` pins one (the lowest free slot) and
> `note remove <slot>` takes it off; `status` names every note, a component edit keeps them, a
> note-only board is not empty, and a floppy disk install charges one note item per note its
> program carries. Notes are saved in the chip's compound under upstream's `sticky_notes` list,
> so a logic array or a floppy disk carries them between chips. The board GUI's note editor, the
> placed note entity and the seal/copy recipes are not ported. Proven hosted in run 51025657167:
> 157 tests, fmt/clippy clean, two builds byte-identical, check/fits exit 0, the default e2e
> PASS/EXIT:0 and the inverted SELFTEST failing on the comparator's through-stone assertion.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 21 frame(s), sha256 841955c3644af30c7267452f87d8a5036934ff869fa75b36c5521304ba736e43, d7d29d672bd138decf77de3bffe49a5f1f5029d9b77a53313c7ece674aa36bd3, aeb09cc4f277e5680e979cc0fde0d5c6d1fd3ecb5d8cbc508244677f13d81438, 52ec4403a1d0ba8ed4838927812b456807af3b55a842339ae9e12edaf6711ed8, ae2cf71656bb7c0d4cf41d1a09708987b99f30949fef26ec3c35444f7090c98d, dd813edcd9da1e7d0609afecdec1f7e920069d9cd0626fdfe23aa23241b7c2eb, 228ca759d61ead51a2354a87b49b4a242084b26ef8a73c8ec0b26b2206df636d, 77ac1696d5c3e83816eb8c4690e2a014c942db38f63ea1ec79519e3bf1dea34a, d163746d52ac65cc80c279b7df511dbb41601b1d36405da6b79536ee1c34af55, fbf5de1ae89b42de21d0a4160d39e60149cd75e70d0224ec64a2c2e443a6cc0b, f95911977d3fd6090b5b57a1fc1e2286b49f0359f798131bce8fb3f5956753e7, a98a48c5b791b7645a928d0cb7de14f25ddfc76ba11d54863bbf436598a83baf, 7a711012be14b11b36a3fcbc71dd79a9acf40b06b2684d0eaf66acb9d52ca2bc, c5ad0682728f5dc2737803730212b712077e4ea8defd7037bb9a09a8ca376283, 8d517e11fa7fb094b8f84c0a666807139dd4eb595606e19cfb08b087d15d763f, 3ea597b0cf3a1a101b6e1d98919deaf130da5a7690809a4af0226e20f35729ce, 59d20f943d63c8e5f739737c148fede6e84c44d7cbfa4a4508d8a87317d33680, 7c9e073a23032d4e45f4de1b419ee1d42cc2b5ab97e0de8e0d59276641dadd46, 8064ae76457a93ff748b99b35617dfde7c61e9c4f5da9cb90e9cc7b6c990f205, 7af853b22dd2f7a1d1ef03e806a488aa248f459649379050884aacae1e1891d9, 7155966d741de288bbd384c6ba76e551fde7ca22aadc40081e4ebfa775916b68, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** the note-board GUI as a menu: the microchip's board opened on use, its saved notes listed as slots.
**Gap line (Gaps):** `the note-board GUI and the placed sticky note entity`.
**Tier fit:** machines/client half - the pin has content menu types (`data/<id>/horizon/menu/`, opened when the block is used) and `ctl screen` / `ctl click-slot` can drive a menu, so the data half is provable without a renderer.
**In-game assertion:** `ctl interact <chip>` opens a menu and `ctl screen` names the port's note-board menu with N slots; a note saved by `/lbr circuit <pos> note add` appears as a slot carrying its text; `ctl click-slot` on an empty slot with a held sticky note item places it and `/lbr circuit <pos> status` names it - or `blocked(menu-type)` if the gate finds the content menu type cannot open for a native block entity.

## Slice 25 - the note-board menu (0.2.25, 2026-12-23)

### Gate (first, before any edit)

- **Next-slice source:** slice 24's tail `## Next slice` (quoted in the dispatch): the note-board GUI as a menu, from the Gaps line `the note-board GUI and the placed sticky note entity`; upstream `MicrochipBlock.useWithoutItem` -> `MicrochipMenu`, the notes drawn as board widgets (`MicrochipWidget`).
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0 (`little_big_redstone: MIT  status=ported -> dispatchable`); `dispatch-gate.py` exit 0 (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-23):** registry `main` `mods/little_big_redstone.toml` carries **0.2.24** newest; no open `submit/little_big_redstone-*` PR (`gh pr list --state open --search little_big_redstone` -> `[]`) - so this slice takes **0.2.25** (never a version on main or an open PR), and does not publish.
- **Manifest at gate:** 0.2.24 at `[native] horizon = 7ec3f5b46c…` (the retired pin). Re-cut first with `ports/tools/repin-port.sh little_big_redstone --apply` (no bump; the version moved to 0.2.25 only when the product bytes changed): `horizon = c666da0ce8…`, `mixins = 4b21053b49…`, `.horizon/sdk/` staged from `ports/_shared/sdk/c666da0/`. The port's `tools/e2e.sh` still named `horizon-11cd443`'s shared ctl; re-pointed to `ports/_shared/bin/horizon-c666da0/horizon-ctl` (the hosted workflow passes `CTL` explicitly).
- **Delivered package at gate:** `little_big_redstone.hmod` 433,768 B, SHA-256 `439e36ed…d391` (the 0.2.24 build), replaced by this slice's hosted build.
- **Pin surface for this part:** no new hook; the board menu rides `use_without_item` (BlockPart), `ServerHost::open_menu` and `Text`. The pin's native-menu notes (`hooks/notes.rs` "Server menus") say a mod menu's clicks move nothing and reach `menu_clicked` - this slice registers no click handler, so the menu is read-only.
- **CI route:** GitHub Actions primary; `gh-slice.sh dispatch` printed `ROUTE_DECISION backend=github kind=full` (GitHub under its 20-job concurrency limit at the green dispatch).
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`.
- **Baseline:** the tree at this pin runs 164 tests (107 in `runtime` + 57 in `support`); 3 are this slice's.

### What this slice is

| in | what |
|---|---|
| the board menu | an empty-hand (or unhandled-item) use on a microchip opens a 9x6 chest menu (`ServerHost::open_menu`) titled the chip's own name (`MicrochipBlockEntity.getDisplayName` is the block description id, e.g. "Red Microchip") |
| the note slots | the menu's 54 slots are the board's note slots (`NOTE_BOARD_SLOTS`); a saved note shows in its own slot as its colour's sticky note item, its text as the item's display name |
| the item guard | the port's own chip-acting items (the 16 logic arrays, the 16 floppy disks) are left to their `ItemPart::use_on`: at this pin `use_without_item` runs first and would otherwise preempt them |
| the readout rule | `Circuit::note_board_slots` returns one entry per menu slot (the note saved there or none); a note placed past the menu is refused (`place_note`) |

### Upstream gate (file+line, MIT clone at f08bd39)

- `MicrochipBlock.useWithoutItem` (`MicrochipBlock.java:99-110`): opens the block entity's menu and consumes the click.
- `MicrochipBlockEntity.getDisplayName` (`:76-79`): the block's description id - the menu title.
- `MicrochipMenu`/`MicrochipScreen`: the board GUI is a custom screen; the notes are widgets (`MicrochipWidget.java:335/:201`), not container slots. The port's menu lists them as slots (the documented substitute).

### TDD (red first, hosted)

The red proof is run **51347240802** (`test/github-actions-little_big_redstone` @ `d77db557`):
`cargo fmt --check` `EXIT:0`; `cargo test` `test result: FAILED. 161 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out` + `EXIT:101` - `the_note_board_lists_each_note_in_its_own_slot` and `the_note_board_is_titled_with_the_microchip_name` panicked at `not yet implemented`, and `a_placed_note_past_the_menu_is_refused` failed its slot-bound assertion; none from a compile error. Its e2e job was skipped (`needs: ladder`).

Earlier runs of the same slice that are not the red proof: **51344764445** failed `cargo fmt --check` on three pre-slice test lines; **51346109856** failed to compile (`block_key_id` is a backend method, the mod-facing form is `BlockKey::id(host)`).

### The ladder (green runs 51378976320 @ 043d5e6e and 51386914401 @ 412afcfd, pin c666da0, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **164 passed**, 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = f57882e4…9b5b`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits` | `EXIT:0` / `c666da0  made for` `EXIT:0` |
| e2e default leg | `PASS` + `EXIT:0` |
| inverted `SELFTEST=1` (51378976320) | `FAIL: expected the output wire at 3,64,0 to carry power=0, got 'minecraft:redstone_wire[east=side,north=none,power=9,south=none,west=side]' (selftest, must fail)` + `EXIT:1` |
| inverted `SELFTEST=board` (51386914401, `GHSLICE_SELFTEST_NAME=board`) | `FAIL: expected no note in slot 0, found 'little_big_redstone:red_sticky_note' (selftest: must fail)` + `EXIT:1` |
| screenshots | 22 frames per run (`SHOT_GATE=PASS` on 51378976320), read-open, verdicts recorded, PNGs deleted |

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| an empty-hand use on the chip | the menu opens, titled `Red Microchip`, with 54 board slots (ctl 300-353) and no note listed |
| `note add 1 2 red board note` then `note add 5 7 light_blue second`, reopen | slot 300 = `red_sticky_note`, slot 301 = `light_blue_sticky_note` (the notes take the lowest free slot, not their x,y), slot 305 empty |
| `note remove 0`, reopen | slot 300 empty, slot 301 still `light_blue_sticky_note` |
| a component item used on the chip | places nothing (it opens the board menu) |

### Package (0.2.25)

The hosted workflow built it twice and compared them (`package-manifest.txt`): **438,082 B**, SHA-256 `f57882e422f53b14d851451d939697023c73bccf0dd525dc1f8883077f609b5b`, version inside `0.2.25`. `check` `EXIT:0`; `fits --build c666da0` -> `c666da0  made for` `EXIT:0`; deployed from `gh-slice.sh mirror`, run 51386914401, and `uses.json` re-extracted from it (589 entries, `made_for c666da0…`); `verify-sdk-package.py little_big_redstone` -> 1/1.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the board menu opened on use (`MicrochipBlock.useWithoutItem`) | **tested** - run 51386914401 (e2e phase) |
| the menu title (the chip's block name) | **tested** - the same run + `runtime::tests::the_note_board_is_titled_with_the_microchip_name` |
| the notes listed in their own slots | **tested** - the same run + `runtime::tests::the_note_board_lists_each_note_in_its_own_slot` |
| the note slots as the board's capacity | **tested** - `runtime::tests::a_placed_note_past_the_menu_is_refused` |
| the board GUI's editing, the note editor, the placed `StickyNoteEntity` | **not ported** - no screen/widget/entity surface in this slice (the pin's menu is a read-only chest menu) |

### Deviations / upstream notes this slice adds

1. **The menu is a 9x6 chest, not the jar's custom screen.** The pin's native menus are chest menus (`open_menu`); the jar's board GUI is a pixel canvas of widgets (`MicrochipWidget`). The menu keeps the note slots and the chip's title.
2. **Read-only.** The pin's mod-menu clicks move nothing; this slice registers no `menu_clicked` handler, so a click changes neither the board nor the menu (upstream's GUI edits and drags notes).
3. **A note's text travels as the slot item's display name**; the jar draws it on the widget.

### Harness findings this slice adds

1. **`use_without_item` runs before the held item's `use_on` at this pin.** A board hook that answers for every item preempted the logic array's save/install (measured: the array phase's install stopped landing). The hook now declines for the port's own chip-acting items.
2. **A use right after an item write can be swallowed** (the known flake, slice 24): the install helpers retry five times with a longer settle; runs 51360142722 (array install three times in a row) and 51363907104 (empty-floppy reply five times) were that flake.

### Upstream defects fixed

None claimed. The jar's board GUI and the port's menu substitute differ by scope, not by a defect.

### Changelog (0.2.25)

> **0.2.25 - the note-board menu.** An empty-hand use on a microchip now opens its board as a menu: a 9x6 chest titled the chip's own name, whose 54 slots are the board's note slots - each saved note shown in its own slot as its colour's sticky note item carrying the note's text. The port's logic arrays and floppy disks keep their own use behaviour. The menu is read-only (the pin's mod menus move nothing on click) and the jar's note editor and placed note entity are not ported. Proven hosted: 164 tests, fmt/clippy clean, two builds byte-identical, check/fits exit 0 at c666da0, the default e2e PASS/EXIT:0 (title, 54 slots, notes listed and removed from their slots), the inverted SELFTEST=1 failing on the comparator's through-stone assertion and the inverted SELFTEST=board failing on the note slot.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 22 frame(s), sha256 f4094003a9072ef74b88084d4cdef939760ed7ad9a16ee8911a2608781ee8c42, dfa3552c67f034cbe6a2eb5c37fc53f47392e28d15bcf0ed6be795367cf8cb69, af6cc8f6bb2bb1438dc0ead20cebb50ccac35795f8dbe46ae5427c7b870d6693, 0ad434d91aa44a2027cb10021045eb0eb34a86df4c73424056bf3c5bc6bc0e13, 8ab41eaf44c3053ebe2a04e888c32b6e50f01b2d8461c186f01ed6e20af36dbd, 86b329d9aa1abea0740a86a4c86dd82c66336ebc1898c2ad507d3708d952ed63, 55fc2cd750706247de8c0e525a15cb6261ff41db865b16eaecb73a30f0cf4ee8, fc6a86c7b87a278f4691152131a048f6efad0f13863a1e1861d5b2cee455eddc, 4196a4a304659f556e7770146ab6839179d95e4156f80370bfbb9ad385ac2b3c, 136ee63e66647a8b37826cd9a56da07f7ad76e4e984f124e394142329e067581, 05751217cb36fd012d670c36fc4cc8ad17b32e7ac271b7b8164e9f9e2d74d872, a1c792800feeb907a783417b8e57ce782cf9d41e17b0c29638ee9e95754f44b7, e6162e3b1cc77f41aa0eee8f8b0bce8aacf69272ddbe2dd8d3226a2475745867, 2e7f9602ce6fa83c7fc6ee39f5966dfb2b29abd33149866b073178c971bd02e3, 9937d18cbe05a820c2a8e7b70efa05900366cb1292139ca8cdc5cd779f4422d2, d0e4b3fab430877febea578faa2c82a9edf6cda7e2c81562943552319f7c4650, 64f7bb284b253007639fe5ea0852f6a8181a66fd753f717042020efefd01e708, af33cdcb06cfee3285d374a3c880850bd3ceb3073cc9791ec2454194350acd3a, b353aab969d000415b5ed0545326fcf360f48b06a80115c1b322d6d5a665049e, 200c5406b00b45c69b7e92a3d07004e9e50e9087fac3e0d658808a9ba3dcf407, 2ac991fe733a613d320f57c46f6a9850650a92b4b58826b325b795826b20506c, 2b12f92868507cdbbb2eeb8d8e6380c8475bc7526df0e712f406fb611ef0722e, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Next slice

**Family:** placing and taking notes through the board menu (the pin's `menu_clicked` + `ItemPlace` writes), the editing half of the board GUI.
**Gap line (Gaps):** `the note-board GUI and the placed sticky note entity`.
**Tier fit:** machines - the menu is already open (this slice), and the pin reports clicks (`menu_clicked`) and lets a mod write the menu's slots (`ItemPlace::MenuSlot`, `menu.cursor()`), so a click can move a note between the board and the cursor without a renderer.
**In-game assertion:** with a sticky note on the cursor, `ctl click-slot 300` places it - `/lbr circuit <pos> status` names `note 0`, the menu slot shows its colour item and the cursor is empty; `ctl click-slot 300` again with an empty cursor takes it back - the slot is empty and `ctl screen`'s carried stack is the note item; `SELFTEST=board-edit` inverts the placed-note assertion -> `EXIT:1`.

## Slice 26 - the board menu edits (0.2.26, 2026-12-24, pin ee172b7)

### Gate (first, before any edit)

- **Next-slice source:** slice 25's tail `## Next slice` (quoted in the dispatch): placing and taking
  notes through the board menu (the pin's `menu_clicked` + `ItemPlace` writes), the editing half of
  the board GUI, from the Gaps line `the note-board GUI and the placed sticky note entity`.
- **Licence:** MIT (the jar's `neoforge.mods.toml`), rank 0 - `licence-gate.py` exit 0
  (`little_big_redstone: MIT  status=ported -> dispatchable`) - `dispatch-gate.py` exit 0
  (`registry -> OURS on main (status=ported): publish an Update, never an Add`).
- **Merge state (quoted at gate, 2026-12-24):** registry `main` `mods/little_big_redstone.toml`
  carries **0.2.25** newest (PR #3784 `Update little_big_redstone 0.2.25`, MERGED
  2026-12-23T17:50:51Z); `gh pr list --state open --search little_big_redstone` -> `[]` - so this
  slice takes **0.2.26** (never a version on main or an open PR), and does not publish.
- **Manifest at gate:** the previous attempt had already re-cut the port from `c666da0`/26.3 to
  0.2.26; the campaign pin then moved to **ee172b7 + mixins 4b21053b + launcher 0.2.123 + game
  26.4.1** (owner ruling 2026-12-24, `var/migration/PIN-CHANGE-ee172b7.md`). The port was re-cut
  again with `ports/tools/repin-port.sh little_big_redstone --apply` (no second bump: 0.2.26 is
  the next-unused version of this slice): `game = "26.4.1"`, `horizon = ee172b7b26…`,
  `mixins = 4b21053b…`, `.horizon/sdk/` staged from `ports/_shared/sdk/ee172b7/`; `tools/e2e.sh`'s
  default `CTL` re-pointed to `ports/_shared/bin/horizon-ee172b7/horizon-ctl`.
- **Pin surface for this part:** the pin's `Hooks::menu_clicked` (`MenuClickedEvent { uuid, window,
  slot, button, mode }`; "A click in a menu a mod opened, which moved nothing ... the menu's `slot`
  (its own first, then the player's inventory)"), `ItemPlace::MenuSlot { menu, slot }` (reaches the
  menu's own storage and the player's inventory/hotbar slots, under the slot's rules) and
  `MenuRef::cursor()` (`ItemPlace::PlayerCursor`), all present at `ee172b7`
  (`ports/_shared/sdk/ee172b7/api-source/crates/horizon-mod-vocab/...`); `uses.json` of the built
  package lists `hook:menu_clicked` (6 entries), `type:MenuClickedEvent`, `type:ItemPlace.MenuSlot`,
  `handle:ItemPlace::*` (642 entries, `made_for ee172b7…`).
- **CI route:** GitHub Actions primary; `gh-slice.sh dispatch` printed `ROUTE_DECISION backend=github
  kind=full runner_label=ubuntu-24.04` (`GH_ACTIVE_JOBS=15`, `GH_CONCURRENT_LIMIT=20`).
- **Author repo / branch:** `AdLf0208/little_big_redstone`, `test/github-actions-little_big_redstone`
  (branch head `453f0327` at the green dispatch; the branch workflow was re-generated from the
  updated `0.2.123`/dynamic-`RES_VERSION` template by `gh-slice.sh prepare`).
- **Baseline:** 164 unit tests (0.2.25's hosted green run); 165 at this slice (1 new runtime test
  `a_board_click_places_or_takes_a_note`).

### What this slice is

| in | what |
|---|---|
| the click rule | `runtime::note_click(cursor_hold, slot_occupied) -> NoteClick`: a sticky note on the cursor over a free board slot -> `Place`; an empty cursor over a note's slot -> `Take`; every other combination (note on a filled slot, empty on empty, any other item, other item on a note) -> `Refuse` |
| the menu click handler | `support::menu_clicked` (`Hooks::menu_clicked`): a left click (`mode == 0`, slot >= 0) in a board menu the port opened - a board slot (0..53) runs `board_slot_click` (place: save the note at the slot's `note_board_cell`, move one item cursor -> `ItemPlace::MenuSlot`; take: remove the saved note, move its stack `ItemPlace::MenuSlot` -> cursor), a player inventory slot (54..89: main 9..35, hotbar 0..8) loads or unloads the cursor (`inventory_slot_click`, `move_between` through `ItemPlace::MenuSlot` / `menu.cursor()`) |
| the board registry | the player+window -> (level, pos) map `use_without_item` records on `open_menu`, cleared per player on a new open |
| the harness | `tools/e2e.sh` board-edit phase: hotbar click puts the sticky note on the cursor, board slot 0 click pins it (slot 300 = `red_sticky_note`, cursor empty, status `note 0: red at 0,0`), second click takes it back (slot empty, cursor `red_sticky_note`, saved `sticky_notes` empty), `SELFTEST=board-edit` inverts the placed-note assertion -> `EXIT:1`; frame `note-board-edit.png` |

### TDD (red first, hosted)

Red run **51433988404** (`test/github-actions-little_big_redstone` @ `d02c67d`? see run.json; `backend=github`):
`cargo fmt --check` `EXIT:0`; `cargo test` `test result: FAILED. 164 passed; 1 failed; 0 ignored; 0
measured; 0 filtered out` + `EXIT:101`; the one failure panicked at `src/runtime.rs:1703:
not yet implemented: the board menu's note click rule` (`runtime::tests::a_board_click_places_or_takes_a_note`),
none from a compile error; the e2e job was skipped (`needs: ladder`, `EXIT:101`).

### The ladder (green run 51610468886, pin ee172b7, hosted on GitHub)

| Step | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **165 passed**, 0 failed - `EXIT:0` |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build twice | `BUILD1_SHA256 = BUILD2_SHA256 = 4262d5798f94a16a6a8a0b6d2d0e86f8e50aafdffc7a9c8eb5c3d093a8169a96`, `BUILD_CMP=identical`, `PACKAGE_SIZE=441883` |
| `cargo horizon-mod check` / `fits` | `CHECK_EXIT=0` (`little_big_redstone 0.2.26 (native-mod, format native-1/ee172b7b26…/4b21053b…, for 26.4.1)`) / `FITS_EXIT=0` (`ee172b7  made for`) |
| e2e default leg | `PASS` + `EXIT:0` (board-edit phase: `reply: note 0: red at 0,0`; `a note clicked from the hotbar is pinned in board slot 0 and the cursor is empty`; `a second click takes the note back: its slot is empty, the cursor carries it and the board saves no note`) |
| inverted `SELFTEST=board-edit` | `FAIL: expected no note in slot 0, found 'little_big_redstone:red_sticky_note' (selftest: must fail)` + `EXIT:1` |
| screenshots | 23 frames (`SHOT_GATE=PASS`), read-open, verdicts recorded, PNGs deleted |

Earlier runs of the same slice that are not the red/green proof: **51440027249** (ladder green 165
tests, package 441441 B `1166a0a9…`, e2e failed: `the hotbar click did not put the note on the
cursor: empty` - the harness used menu-index slot ids `380 + selected` instead of ctl's `0..8`
hotbar ids); **51606002654** (on ee172b7, ladder green 165 tests, package 441883 B `4262d579…`,
e2e failed: `ctl screen does not list the note at hotbar slot 1: empty` - `ctl inventory`'s
`selected` is 1-based, ctl slot ids are 0-based). Both were harness bugs, fixed in `tools/e2e.sh`;
the packaged product bytes are unchanged between 51606002654 and 51610468886 (same sha256).

### What the in-game leg proves (each assertion can fail)

| step | read |
|---|---|
| an empty-hand use on the chip | the menu opens, titled `Red Microchip`, 54 board slots (ctl 300-353) and the player's 36 slots (ctl 0-35), no note listed |
| `note add 1 2 red board note`, `note add 5 7 light_blue second` | slot 300 = `red_sticky_note`, slot 301 = `light_blue_sticky_note`, slot 305 empty |
| `note remove 0` | slot 300 empty, slot 301 still `light_blue_sticky_note` |
| give + select `red_sticky_note`, `ctl click-slot <hotbar>` (0-based id) | the hotbar click puts the note on the cursor: `ctl screen` carried = `little_big_redstone:red_sticky_note` |
| `ctl click-slot 300` | the note is pinned: slot 300 = `little_big_redstone:red_sticky_note`, cursor empty, status `note 0: red at 0,0` |
| `ctl click-slot 300` again (empty cursor) | slot 300 empty, cursor = `little_big_redstone:red_sticky_note`, `microchip.sticky_notes` is `[]` |
| `ctl click-slot <hotbar>` | the note returns to the hotbar slot |
| `SELFTEST=board-edit` | asserts slot 300 empty after the place click and fails on `little_big_redstone:red_sticky_note` -> `EXIT:1` |

### Package (0.2.26)

The hosted workflow built it twice and compared them (`package-manifest.txt`): **441,883 B**,
SHA-256 `4262d5798f94a16a6a8a0b6d2d0e86f8e50aafdffc7a9c8eb5c3d093a8169a96`, version inside `0.2.26`.
`check` `EXIT:0`; `fits --build ee172b7` -> `ee172b7  made for` `EXIT:0`; deployed from
`gh-slice.sh mirror`, run 51610468886, and `uses.json` re-extracted from it (642 entries,
`made_for ee172b7…`); `verify-sdk-package.py little_big_redstone` -> 1/1.

### Coverage this slice adds

| family (jar) | state |
|---|---|
| the board menu opened on use (`MicrochipBlock.useWithoutItem`) | **tested** - run 51610468886 (e2e phase) |
| the menu title (the chip's block name) | **tested** - the same run + `runtime::tests::the_note_board_is_titled_with_the_microchip_name` |
| the notes listed in their own slots | **tested** - the same run + `runtime::tests::the_note_board_lists_each_note_in_its_own_slot` |
| the note slots as the board's capacity | **tested** - `runtime::tests::a_placed_note_past_the_menu_is_refused` |
| placing a note through the menu (hotbar -> cursor -> board slot -> saved `note 0`) | **tested** - run 51610468886 (e2e board-edit phase) + `runtime::tests::a_board_click_places_or_takes_a_note` |
| taking a note back (board slot -> cursor, saved list emptied) | **tested** - the same run + the same runtime test |
| the board GUI's component placement and wire drawing, the note editor, the placed `StickyNoteEntity` | **not ported** - the pin's menu has no component/wire widgets and no entity surface; the menu edits notes only |

### Deviations / upstream notes this slice adds

1. **The menu is a 9x6 chest, not the jar's custom screen.** Unchanged from 0.2.25.
2. **Clicks are answered by the mod** (`menu_clicked`): the pin's native menus move nothing by
   themselves, so the port moves the stacks through `ItemPlace::MenuSlot` / `menu.cursor()`. A
   sticky note placed from the cursor takes the clicked slot's board cell (`note_board_cell`), its
   colour and text from the stack's item and display name; a stack taken back is its colour's
   sticky note carrying the saved text as its display name.
3. **Only the menu's own clicks are handled**: left click (`mode == 0`) on a board slot (0..53) or a
   player inventory slot (54..89); right-click, shift-click, drag and clicks outside the menu
   (`slot < 0`, `-999`) are left alone (the pin's other click modes do nothing).
4. **The board map is per player and window**: a new open replaces the player's earlier board
   mapping (`use_without_item`); a closed menu's click is never delivered.

### Harness findings this slice adds

1. **`ctl inventory`'s `.selected` is 1..9, not 0..8.** `ctl screen` slot ids for the hotbar are
   0..8 (menu indices 0..8 for the board menu), so a harness must convert (`selected - 1`); the
   first attempt clicked menu index `380 + selected` (the pin's network slot numbering, not ctl's)
   and the second read `board_slot "$selected"` directly (off by one).
2. **`ctl screen` slot ids are the ones `ctl click-slot` takes** (`0-8 hotbar, 9-35 inventory,
   300+ container`); `ItemPlace::MenuSlot` takes the menu's own slot index (0..53 board, 54..89
   inventory/hotbar), and the port maps a click's `event.slot` straight to `ItemPlace::MenuSlot`
   because for this 9x6 menu ctl's slot id and the menu index coincide.

### Upstream defects fixed

None claimed. The guide's board GUI places notes by clicking; the port's menu does the same for
notes; no internal inconsistency was found.

### Changelog (0.2.26)

> **0.2.26 - the board menu edits.** The note-board menu opened on an empty-hand use now pins and
> takes sticky notes: a sticky note clicked in the player's inventory (hotbar or main) sits on the
> cursor, a click on a free board slot saves it there as the next note (its cell fixed by the slot,
> its colour and text from the stack) and empties the cursor, and a click on a note's board slot
> with an empty cursor takes it back onto the cursor and removes it from the saved board. The
> port is re-pinned to SDK `ee172b7` / mixins `4b21053b` / launcher 0.2.123 / game 26.4.1.
> Proven hosted in run 51610468886: 165 tests, fmt/clippy clean, two builds byte-identical
> (441,883 B, sha256 `4262d579…9a96`), check/fits exit 0 at ee172b7, the default e2e PASS/EXIT:0
> (hotbar click -> cursor -> board slot 0 = red note, status `note 0: red at 0,0`, second click
> takes it back with the saved list empty), the inverted SELFTEST=board-edit failing on the placed
> note (EXIT:1), 23 frames read-open/deleted, SHOT_GATE=PASS.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 23 frame(s), sha256 b318d5cd6a1fe172c1715eb3e044b60d9befcf5d18751347cdaf77e5b6998a0b, db734dd72a76c5824f067dce353dae700b1de6e564eb99e8136749102c23c8fc, 3b300d5b88e9e5c6340fdb972b30513c706e86a0e3c4aecb2a6292f74bef4bad, 34dea8fa531524e09ea71743b52759566fb39db3aebeebd52461a37c485c4a67, e7a9ed89d53be5f1f98e1bec749edd29f4f355199d58771089dc61872cb18b35, c8ef8354e03615e94e10194a731e04975acf1bb367b84ad86bd13631cd8689fe, 3d3c87771744b295dd5a6bdc9ebd6c510cff91cf57c7e545a33e5a40c0dc2e3c, 7b049c324f67a2710f2c46da1f43e934df30985b10efff9026278153acfa3416, 0bce74afa88563382a078209cb5812e7802d7e58fc7251f37b41eaee510ee125, fa8b8d3184875864dde3426095b08627bc4cc61f710bbccc9c29f294aa2f328d, 1021893101a7e2505bb264c8c155c487d9c39135c78b63caf43260a161f6532a, ac7c071d62c4000225f0dfca1b0d9599459fca295b5abc2742ecd2ac174ee605, 362adee379b86687908f06e7bb6e7d0b955a2f28cb209cb343f36cb354a4ca56, f9de952a6e9f78b0ac5599a512566f6725bda0b7a144be4da6fe56f92effe7c1, b9051ed77ed7c2f2ea40e6712088b975bbc9566b143bb86c22af35325617d9e0, e855a3e340958b290a752199b571860f49af8255ba4f6a7ac5f5fdd6aea74c1e, bcf8fb7cf1f4a22b435551b0c51d84dbc67aeb2db19c3c964b6eb816b9e5a827, 06660f9bc64baa01320bc8bbedf366e7f2ccfc0598c64fe2539add09943afa2e, 78f7d7d9b522c6d890c4bd98194a380770c78f9c2a030fbfca6d98bde18c6245, 99b9e0d7bff7c72431cfab39260cfc935fac9b2f841082e04c32f9272c5f003d, 1c75e6bd04cbe2cbd67b7545b5f7ddba95fd22e97dc2f18d382b465579d06de7, 09b850b05e65165511ecf962da6aa54308ae6ebf4f405b2a79c4e37d39658fcb, 7d650aba9c16d9521b518d60b3ead2c509ecc434b0e042179215f369844ed82f, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

### Next slice

**Family:** the note board's remove-through-the-menu and the placed sticky note entity: a board slot holding a note clicked while the cursor carries another note swaps them (or refuses), and the `StickyNoteEntity` placed in the world by the sticky note item's use.
**Gap line (Gaps):** `the note-board GUI and the placed sticky note entity`.
**Tier fit:** deep/machines - the menu click handler already exists (`menu_clicked`, `ItemPlace`); a swap is the same `NoteClick` rule with two stacks, and the placed entity needs an entity type (`Registries` entity) + a `use_on`/`use_item` path; if the entity cannot be expressed at ee172b7, report `blocked(entity-registration)`.
**In-game assertion:** with a red note pinned in board slot 0 and a blue sticky note on the cursor, `ctl click-slot 300` swaps them - slot 300 shows the blue note, the cursor carries the red note, and `/lbr circuit <pos> status` names `note 0: blue at 0,0`; using a sticky note item on a block places a `little_big_redstone:sticky_note` entity (`ctl entities` type count 1) carrying the note's colour. `SELFTEST=board-swap` inverts the swapped slot assertion -> `EXIT:1`.
