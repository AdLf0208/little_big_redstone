# Little Big Redstone for Horizon

A Horizon port of **Little Big Redstone 1.9.13-1.21.1**
(`Swedz/Little-Big-Redstone`, MIT) — the microchip block in all sixteen dye
colours, its I/O ports, the six logic gates, the RS NOR latch, the T flip-flop,
the pulse throttler, the sequencer, the battery, the reader, the tag, the
calculator, the comparator, the selector, the randomizer, the logic array in all sixteen dye colours, and the
logic component items with the redstone bit.

Built for Horizon's **mod API 0.2** (SDK `7ec3f5b4`, mixins `e59da9094f0c`)
against Minecraft 26.3. 0.2.0 was the first slice republished as one flat SDK
package (0.1.0 was a retired `.hnmod` container, submission PR #902); 0.2.2
added the other five gates, 0.2.3 the RS NOR latch, 0.2.4 the T flip-flop,
0.2.5 the pulse throttler, 0.2.6 the sequencer, 0.2.7 the battery, 0.2.8 the
reader, 0.2.9 the tag, 0.2.10 the calculator, 0.2.11 the comparator, 0.2.12 the
selector, 0.2.13 the randomizer, 0.2.14 the logic array, 0.2.15 the sixteen
microchip colours, 0.2.16 the sixteen logic array colours and 0.2.17 the
debugger's board view; 0.2.18 carries the nineteen logic component items and the
redstone bit.

## What it does

Upstream compacts redstone into a microchip block whose circuit board holds
logic components wired to I/O ports; each port is bound to one face of the block.
This port implements the guide's own scenes:

- `little_big_redstone:<colour>_microchip` for all sixteen dye colours (red,
  white, black, …) — the block (six face properties, a block entity holding the
  circuit, redstone in and out on its faces); every colour is the same block and
  the same block entity under its own id;
- the **six gates**, each on the jar's own truth table and source rule:
  - **AND** / **NAND** — 2..10 inputs; AND passes the greatest input when every
    input is on, NAND emits `1` unless every input is on;
  - **OR** — 2..10 inputs, analog: the greatest input;
  - **XOR** — 2..10 inputs, analog parity: the greatest input when an odd number
    are on;
  - **NOR** — 2..10 inputs, boolean: `1` only when every input is off;
  - **NOT** — one input, boolean: `1` when the input is off;
- the **RS NOR latch** — set and reset inputs, one output; reset wins, a set
  stores its own analog strength, and it holds its output across ticks;
- the **T flip-flop** — one input, one output; each rising edge toggles it (an ON
  output turns off, an OFF output stores the input's own analog strength), and
  it holds its value while the input is gone;
- the **pulse throttler** — one input, one output; a rising edge starts a pulse
  of the configured length (default one tick), the output then goes off while
  the input stays on, and a new edge restarts it; a configured strength makes
  the pulse constant and `duration = 0` passes the input through;
- the **sequencer** — an input, an optional reset input and one output; its
  counter counts to the configured delay and the output turns on when it has
  reached it, carrying the strength of the last ON input. Weak mode keeps
  counting after the input is gone, strong mode counts back down, counter mode
  holds; an auto reset makes the output a one-tick pulse and the reset port
  clears the counter;
- the **battery** — no input, one output: it emits exactly its configured
  strength (0..15, default 1) on its output port, every tick;
- the **reader** — no input, one output: it reads the block beside the chip on
  its configured face, either a container's contents (item mode, comparing its
  fill or item count against a threshold) or the block's comparator signal
  (comparator mode, compared against a 1..15 threshold);
- the **tag** — two modes on one label: an emitter (one input, no output) sends
  its input's strength, and a sensor (no input, one output) yields the
  strongest ON emitter's signal once at least its threshold are ON;
- the **calculator** — 2..10 inputs and one output: in addition mode the output
  is the sum of its wired inputs (clamped to 15), in subtraction mode the first
  input minus the rest (clamped at 0), so the order of the inputs matters;
- the **comparator** — 1..10 B inputs (plus A when the strength is 0) and one
  output: every B (all mode) or one of them (any) is compared against A with
  at most / exactly / at least, and an ON output emits A (or an override),
  never the matching B;
- the **selector** — 2..10 output ports with exactly one ON: setter mode has
  one input per output and the last ON input wins with its own analog value;
  counter mode steps the ON output with its two inputs, wrapping around, and
  holds its state with no input; without passing the signal the ON port emits
  its 1-based index;
- the **randomizer** — one input and 1..10 output ports with at most one ON:
  each tick the chance roll passes, the ON input is routed to a random output
  carrying its own strength; a failed roll (or no input) leaves every output
  off;
- the **logic array** (`little_big_redstone:<colour>_logic_array` for all
  sixteen dye colours) — a saved board that travels between microchips: a
  sneak-use on a chip stores its circuit in the array item and a plain use on
  another chip installs it there (upstream splits this between the floppy disk
  and the GUI logic array; this subset is recorded in `notes.md`);
- the **logic component items** (`little_big_redstone:<component>` for the
  jar's nineteen: the six gates, the I/O port, the latch, the flip-flop, the
  throttler, the sequencer, the battery, the reader, the tag, the calculator,
  the comparator, the selector, the randomizer and the debugger) and the
  **redstone bit** — the items a board holds, carried inert outside the board
  GUI (no use-on behaviour, exactly as upstream), each with its model, texture,
  name and the jar's own shaped recipe;
- **I/O ports**: input ports compare the signal on their face with their
  strength (`<=`, `==`, `>=`) and pass it through; output ports emit their
  configured strength (or pass the signal when the strength is 0), weakly or
  strongly;
- the circuit is saved in the block entity's compound (a flip-flop's or
  throttler's edge memory and counter, a sequencer's counter and last input
  included), so it survives a reload;
- `/lbr circuit <x> <y> <z> <gate> <input…> <output>` builds a gate
  (`and`, `or`, `xor`, `nand`, `nor`, `not`), `… latch <set> <reset> <output>`
  the latch, `… tff <input> <output>` the T flip-flop, `… throttle <input>
  <output> [duration] [strength]` the pulse throttler, `… sequencer <input>
  <output> [delay] [weak|strong|counter] [on|off] [reset-face]` the sequencer,
  `… battery <output> [strength]` the battery, `… reader <direction> <output>
  [item|comparator] [threshold] [<=|==|>=]` the reader, `… tag <label>
  <emitter…> <sensor> [threshold]` a tag pair, `… calculator <input…>
  <output> [addition|subtraction]` the calculator, `… comparator <input…>
  <output> [strength] [all|any] [<=|==|>=] [override]` the comparator,
  `… selector <input…> <output…> [counter|setter] [outputs] [pass|index]`
  the selector, `… randomizer <input> <output…> [chance]` the randomizer,
  `… output <face> <strength> <weak|strong>` retargets the output port,
  `… status` reports the circuit and its live signals, `… debug` reads out
  every component's live inputs and output (the debugger's board view), and
  `… clear` empties it.

## Install

One file: `little_big_redstone.hmod`. It is the code **and** the content in one
package (`horizon-mod.toml`, `Cargo.toml`, `src/`, `assets/`, `data/`, the
generated `uses.json`), so the microchip block, its item, models, textures,
loot, recipes and tags arrive with it. Build it with `cargo horizon-mod build`;
the game must be built by `horizon-launcher native-build` against the same
pinned Horizon build (the launcher reads `uses.json` from the port folder).

## What it does not do yet

The circuit-board GUI (replaced by `/lbr`),
the wire rendering, the redstone-face overlay, the microchip's custom model
loader, the logic array's 28-slot component inventory and the floppy disk. See
`notes.md`.

## Licence

MIT. The original is Copyright (c) 2024 Swedz; see `LICENSE` and
`LICENSE-NOTICE.md`, which travel inside the package.
