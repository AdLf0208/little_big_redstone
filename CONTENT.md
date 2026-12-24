# Content inventory — little_big_redstone

The package ships these files (595 carried files: 376 assets and 219 data, plus `src/`, the
manifests, the licence files, `README.md` and the generated `uses.json`). The block and item
textures are the upstream jar's own (MIT), carried byte for byte; the JSON files are the
port's.

*0.2.25 (the note-board menu) adds no content files: the board opens as a native
chest menu whose slots list the saved notes, so the carried assets and data are
unchanged.*

*0.2.24 (the sticky notes) adds 83 content files: for each of the sixteen colours its item
definition, item model, texture, registry declaration and shapeless recipe (16 × 5), the jar's
`sticky_notes` item tag and the `c:slime_balls` / `c:nuggets/iron` tags its recipe names; it also
extends the lang file to name all sixteen.*

*0.2.23 (the floppy disk) adds 81 content files: for each of the sixteen colours its item
definition, item model, texture, registry declaration and recipe (16 × 5), and the jar's
`floppy_disks` item tag; it also extends the lang file to name all sixteen.*

*0.2.22 (the crouch highlight) adds 6 content files: the jar's six `overlay_<direction>` block
textures, drawn on the targeted face while the player crouches (white up, yellow down, green
north, blue south, orange west, red east).*

*0.2.21 (the redstone-face overlay) adds 2 content files: the jar's `signal_on_overlay` and
`signal_off_overlay` block textures, drawn on every port face by the block entity renderer (the
pin's model bake cannot read a block state).*

*0.2.18 (the logic component items and the redstone bit) adds 103 content files: the jar's
nineteen logic components and the redstone bit, each with its item definition, model, texture
and registry declaration (twenty of each), the jar's eighteen component recipes plus the
redstone bit's, the `logic_components` item tag, and the three common tags those recipes name
(`c:ingots/copper`, `c:ingots/gold`, `c:ender_pearls`); it also extends the lang file.*

*0.2.15 (the sixteen microchip colours) adds 210 content files: for each of the fifteen
new colours its blockstate, item definition, block and item models, three textures and
their `.mcmeta`, block declaration, loot table, recipe and dye tag; it also rewrites the
lang file and the three tag lists to name all sixteen.*

*0.2.16 (the sixteen logic array colours) adds 75 content files: for each of the fifteen
new colours its item definition, item model, texture, registry declaration and recipe (the
dye tag is shared with the microchip colours); it also extends the logic array item tag
and the lang file to name all sixteen.*

## Block and item ids

| id | what |
|---|---|
| `little_big_redstone:<colour>_microchip` for the sixteen dye colours (`white`, `orange`, `magenta`, `light_blue`, `yellow`, `lime`, `pink`, `gray`, `light_gray`, `cyan`, `purple`, `blue`, `brown`, `green`, `red`, `black`) | the microchip block: 64 face states (`down/up/north/south/west/east`), a block entity holding the circuit, redstone in and out; one block per colour, all sharing one block entity type |
| `little_big_redstone:redstone_circuit_board` | the microchip recipe's own ingredient |
| `little_big_redstone:<colour>_logic_array` for the sixteen dye colours | carries a microchip's saved board to another microchip (sneak-use saves, plain use installs); every colour is the same item under its own id |
| `little_big_redstone:<colour>_floppy_disk` for the sixteen dye colours | carries a microchip's saved program and installs it on another chip for the logic components and redstone bits it needs (sneak-use saves, plain use installs); every colour is the same item under its own id |
| `little_big_redstone:<component>` for the jar's nineteen `logic_components` (`and_gate`, `battery`, `calculator`, `comparator`, `debugger`, `io`, `nand_gate`, `nor_gate`, `not_gate`, `or_gate`, `pulse_throttler`, `randomizer`, `reader`, `rs_nor_latch`, `selector`, `sequencer`, `t_flip_flop`, `tag`, `xor_gate`) and `little_big_redstone:redstone_bit` | the items a board holds, inert outside the board GUI exactly as upstream (no use-on behaviour); the redstone bit is the ingredient every component recipe names |

## Assets (`assets/little_big_redstone/`)

| file | what |
|---|---|
| `blockstates/<colour>_microchip.json` (16) | all 64 states map to that colour's model |
| `items/<colour>_microchip.json` (16), `items/redstone_circuit_board.json`, `items/<colour>_logic_array.json` (16), `items/<colour>_floppy_disk.json` (16) | item definitions |
| `models/block/<colour>_microchip.json` (16) | `minecraft:block/cube_bottom_top` with that colour's three textures |
| `models/item/<colour>_microchip.json` (16), `models/item/redstone_circuit_board.json`, `models/item/<colour>_logic_array.json` (16), `models/item/<colour>_floppy_disk.json` (16) | item models |
| `lang/en_us.json` | the blocks' and items' names |
| `textures/block/microchip/{top,bottom,side}/<colour>.png` (+ `.mcmeta`) (16 × 3 × 2) | animated textures, from the jar |
| `textures/block/microchip/signal_{on,off}_overlay.png` | the port-face overlay sprites, from the jar |
| `textures/block/microchip/overlay_<direction>.png` (6) | the crouch-highlight sprites, one per face, from the jar |
| `textures/item/redstone_circuit_board.png` | the board item |
| `textures/item/logic_array/<colour>.png` (16) | the logic array, from the jar |
| `textures/item/floppy_disk/<colour>.png` (16) | the floppy disk, from the jar |
| `items/<component>.json` (19) + `items/redstone_bit.json`, `models/item/<component>.json` (19) + `models/item/redstone_bit.json` | the component items' definitions and models (`minecraft:item/generated`) |
| `textures/item/logic/<component>.png` (19), `textures/item/redstone_bit.png` | the component icons and the bit, from the jar |

## Data (`data/`)

| file | what |
|---|---|
| `little_big_redstone/horizon/block/<colour>_microchip.json` (16), `horizon/item/redstone_circuit_board.json`, `horizon/item/<colour>_logic_array.json` (16), `horizon/item/<colour>_floppy_disk.json` (16) | the registry declarations |
| `little_big_redstone/loot_table/blocks/<colour>_microchip.json` (16) | each block drops itself |
| `little_big_redstone/recipe/microchip/<colour>.json` (16) | `iIi / RCR / iDi` with that colour's dye -> one microchip |
| `little_big_redstone/recipe/redstone_circuit_board.json` | `DdD / RQR / DdD` -> one circuit board |
| `little_big_redstone/recipe/<colour>_logic_array.json` (16) | `III / DCQ / III` with that colour's dye -> one logic array |
| `little_big_redstone/recipe/floppy_disk/<colour>.json` (16) | `IQD / IRI / IQI` with that colour's dye -> one floppy disk |
| `little_big_redstone/tags/{block,item}/microchips.json`, `tags/item/logic_arrays.json`, `tags/item/floppy_disks.json` | the mod's own tags (all sixteen of each) |
| `minecraft/tags/block/mineable/pickaxe.json` | every microchip is pickaxe-mined |
| `c/tags/item/{dusts/redstone,gems/diamond,gems/quartz,ingots/iron,storage_blocks/iron,chests/wooden}.json` and `c/tags/item/dyes/<colour>.json` (16) | the common tags the recipes name (26.3 ships none, so the port declares them) |
| `little_big_redstone/horizon/item/<component>.json` (19) + `horizon/item/redstone_bit.json` | the component items' registry declarations |
| `little_big_redstone/recipe/logic/<component>.json` (18) + `recipe/redstone_bit.json` | the jar's own shaped recipes, in 26.3's key form (the debugger has no recipe) |
| `little_big_redstone/tags/item/logic_components.json` | the mod's own component tag (all nineteen) |
| `c/tags/item/{ingots/copper,ingots/gold,ender_pearls}.json` | the further common tags the component recipes name |
