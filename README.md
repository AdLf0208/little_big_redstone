# Little Big Redstone for Horizon

A Horizon port of **Little Big Redstone 1.9.13-1.21.1**
(`Swedz/Little-Big-Redstone`, MIT) — the microchip block in all sixteen dye
colours, its I/O ports, the six logic gates, the RS NOR latch, the T flip-flop,
the pulse throttler, the sequencer, the battery, the reader, the tag, the
calculator, the comparator, the selector, the randomizer, the logic array, the floppy disk and the sticky notes in all sixteen dye colours, and the
logic component items with the redstone bit.

Built for Horizon's **mod API 0.2** (SDK `ee172b7b`, mixins `4b21053b`)
against Minecraft 26.4.1. 0.2.0 was the first slice republished as one flat SDK
package (0.1.0 was a retired `.hnmod` container, submission PR #902); 0.2.2
added the other five gates, 0.2.3 the RS NOR latch, 0.2.4 the T flip-flop,
0.2.5 the pulse throttler, 0.2.6 the sequencer, 0.2.7 the battery, 0.2.8 the
reader, 0.2.9 the tag, 0.2.10 the calculator, 0.2.11 the comparator, 0.2.12 the
selector, 0.2.13 the randomizer, 0.2.14 the logic array, 0.2.15 the sixteen
microchip colours, 0.2.16 the sixteen logic array colours and 0.2.17 the
debugger's board view; 0.2.18 carries the nineteen logic component items and the
redstone bit, and 0.2.19 makes a broken microchip's drop carry its saved circuit;
0.2.20 lets a comparator read the microchip's emitted strength, and 0.2.21 draws
the redstone-face overlay: a mark on every face carrying a port, red while that
face is live; 0.2.22 adds the crouch highlight: the targeted face wears the jar's
own overlay for that direction while the player crouches; 0.2.23 adds the
floppy disk: a chip's program stored on an item and installed on another chip
for the logic components and redstone bits it is made of; 0.2.24 adds the
sticky notes: notes saved on a chip's board, named by `/lbr circuit status`,
kept by a component edit and charged as part of a floppy disk install; 0.2.25
opens the board as a menu on use: its saved notes listed in their own slots as
their colours' sticky note items; 0.2.26 lets that menu edit the board: a
sticky note clicked from the player's hotbar sits on the cursor, clicking a free
board slot pins it there as the saved note, and clicking the note's slot with an
empty cursor takes it back (the port is also re-pinned to SDK `ee172b7` / game
26.4.1).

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
  another chip installs it there (upstream's array is a GUI container; this
  subset is recorded in `notes.md`);
- the **floppy disk** (`little_big_redstone:<colour>_floppy_disk` for all
  sixteen dye colours) — the charged route: a sneak-use stores a chip's
  program, a plain use installs it on another chip only when the logic
  components and redstone bits it needs are in the player's inventory (or
  already on the target chip), consuming them; an empty disk installs nothing
  and a short inventory is refused with a message;
- the **sticky notes** (`little_big_redstone:<colour>_sticky_note` for all
  sixteen dye colours) - notes pinned on a chip's board:
  `/lbr circuit <x> <y> <z> note add <note-x> <note-y> <colour> <text>` saves
  one and `note remove <slot>` takes it off; `status` names them, a component
  edit keeps them, and they travel with the board on a logic array or a
  floppy disk (upstream places and edits them in the board GUI);
- the **note board menu**: an empty-hand use on a microchip opens a menu
  titled with the chip's own name, whose 54 slots are the board's note slots -
  each saved note shown in its own slot as its colour's sticky note item
  carrying the note's text, exactly as the board holds it (upstream draws them
  as widgets in its board GUI; the menu is the port's GUI substitute). The
  menu also edits the board: a click on a sticky note in the player's inventory
  (hotbar 0..8, inventory 9..35) puts it on the cursor, a click on a board slot
  pins it there as the saved note (its cell fixed by the slot, its colour and
  text from the stack), and a click on a note's board slot with an empty cursor
  takes it back onto the cursor and removes it from the saved board;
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
- **comparator output**: a comparator beside the chip reads the strength it
  emits on the face that touches it (directly or through a solid block in front
  of it), as vanilla's `getAnalogOutputSignal`;
- **the redstone-face overlay**: every face carrying a port shows the jar's
  mark, the red one while that face is live and the dark one otherwise (a face
  with no port shows none);
- **the crouch highlight**: while the player crouches and looks at a chip, the
  targeted face wears the jar's own overlay for that direction (white up,
  yellow down, green north, blue south, orange west, red east) - the visual
  half of the six-way rotation tool;
- the circuit is saved in the block entity's compound (a flip-flop's or
  throttler's edge memory and counter, a sequencer's counter and last input
  included), so it survives a reload, and breaking the chip carries it on the
  dropped item as vanilla's `minecraft:block_entity_data`, so placing the drop
  brings the board back;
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

The circuit-board GUI's full editing canvas (the board opens as a menu whose
slots list, pin and take sticky notes; the jar's pixel canvas, component
placement and wire drawing are not ported), the wire rendering, the microchip's
custom model loader *as a model loader* (the port draws its port-face overlay
from the block entity renderer instead, because the pin's model bake cannot
read a block state; the crouch highlight is drawn there too, as the block
highlight event has no draw context), the six-way rotation tool itself (only
its visual half is ported), the logic array's 28-slot component inventory, the
floppy disk's program-name GUI and its save-to-file screen, the install
cooldown, and the placed sticky note entity. See `notes.md`.

## Licence

MIT. The original is Copyright (c) 2024 Swedz; see `LICENSE` and
`LICENSE-NOTICE.md`, which travel inside the package.
