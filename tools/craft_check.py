#!/usr/bin/env python3
"""Craft the Little Big Redstone microchip in a real crafting table.

Called by `tools/e2e.sh` with the open game's control socket. Uses the harness's
crafting grid (`ctl screen`: slots 100-108 row-major, result 200), gives the
ingredients and asserts the jar's own shaped recipes:

1. `data/little_big_redstone/recipe/microchip/<colour>.json` for all sixteen
   colours - `iIi / RCR / iDi` with `i` = `c:ingots/iron`,
   `I` = `c:storage_blocks/iron`, `R` = `c:dusts/redstone`, `C` = the circuit
   board, `D` = `c:dyes/<colour>` -> one `little_big_redstone:<colour>_microchip`
   - and the stack reaches the inventory (so every colour's dye tag resolves);
2. the same grid with a stick where the circuit board belongs -> an empty
   result (the control: a recipe that matched anything would craft here);
3. `data/little_big_redstone/recipe/redstone_circuit_board.json`
   `DdD / RQR / DdD` with `D` = polished deepslate, `d` = `c:gems/diamond`,
   `R` = `c:dusts/redstone`, `Q` = `c:gems/quartz` -> one
   `little_big_redstone:redstone_circuit_board`; a stick in the quartz's place
   -> an empty result.

4. `data/little_big_redstone/recipe/<colour>_logic_array.json` for all sixteen
   colours - `III / DCQ / III` with `C` = `c:chests/wooden`, `D` =
   `c:dyes/<colour>`, `I` = `c:ingots/iron`, `Q` = `c:gems/quartz` -> one
   `little_big_redstone:<colour>_logic_array`; a stick in the chest's place ->
   an empty result.

5. `data/little_big_redstone/recipe/redstone_bit.json` - ` R / R R / R ` with
   `R` = `c:dusts/redstone` -> eight redstone bits.

6. `data/little_big_redstone/recipe/logic/*.json`, the jar's eighteen component
   recipes (every component but the debugger), read from the carried files and
   crafted in the table; a stick where the and gate's redstone torch belongs ->
   an empty result.

7. `data/little_big_redstone/recipe/floppy_disk/*.json`, the jar's sixteen
   floppy disk recipes, read from the carried files and crafted in the table.
8. `data/little_big_redstone/recipe/sticky_note/*.json`, the jar's sixteen
   sticky note recipes (shapeless: paper, a slime ball, an iron nugget and the
   colour's dye), read from the carried files and crafted in the table.

The `c:` tags are the port's own declarations (26.3 ships none), so a missing
or misnamed tag makes case 1 fail: the recipe would name an empty ingredient.

The table is replaced before every case, so a failed or untaken result cannot
leak into the next grid. Exits 1 with the observed result on the first
mismatch.
"""
import json
import pathlib
import subprocess
import sys

PORT = pathlib.Path(__file__).resolve().parent.parent

GRID = {
    "top_left": 100,
    "top": 101,
    "top_right": 102,
    "left": 103,
    "centre": 104,
    "right": 105,
    "bottom_left": 106,
    "bottom": 107,
    "bottom_right": 108,
}
RESULT = 200

# The grid's slot per pattern cell.
SLOT_NAMES = [
    ["top_left", "top", "top_right"],
    ["left", "centre", "right"],
    ["bottom_left", "bottom", "bottom_right"],
]

# One concrete vanilla item standing for each common tag a carried recipe names
# (26.3 ships none of the c: tags, the port declares them).
TAG_ITEMS = {
    "c:dusts/redstone": "minecraft:redstone",
    "c:gems/quartz": "minecraft:quartz",
    "c:ingots/copper": "minecraft:copper_ingot",
    "c:ingots/gold": "minecraft:gold_ingot",
    "c:ender_pearls": "minecraft:ender_pearl",
    "c:gems/diamond": "minecraft:diamond",
    "c:ingots/iron": "minecraft:iron_ingot",
    "c:storage_blocks/iron": "minecraft:iron_block",
    "c:chests/wooden": "minecraft:chest",
    "c:slime_balls": "minecraft:slime_ball",
    "c:nuggets/iron": "minecraft:iron_nugget",
}


def resolve(key):
    """A 26.3 recipe key: `#c:tag` or a plain item id."""
    if key.startswith("#c:dyes/"):
        return f"minecraft:{key[len('#c:dyes/'):]}_dye"
    if key.startswith("#"):
        return TAG_ITEMS[key[1:]]
    return key

# The jar's sixteen dye colours (LBRBlocks loops over DyeColor).
COLOURS = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
]


def main():
    sock, ctl, x, y, z = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]

    def run(*args):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=4):
        run("wait", str(ticks))

    def slots():
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"no menu is open: {screen}")
        return screen["slots"]

    def find(item):
        for slot in slots():
            if slot.get("item") == item:
                return slot["slot"]
        raise SystemExit(f"missing ingredient {item} in the inventory")

    def result():
        """The result slot's stack, or None: an empty slot has `item: null`."""
        stack = [s for s in slots() if s["slot"] == RESULT]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def setup(items):
        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        # Replace the table so its block entity, and therefore the crafting
        # grid, is fresh for this case.
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        # A client `tp` can be swallowed while the inventory screen is closing;
        # a server `/tp` moves the player even then.
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, count in items:
            run("give", item, str(count))
        wait(3)
        # The crafting menu can open late, or the interact can be swallowed while
        # the previous screen is still closing (measured 2026-12-16: case 4 read
        # "no menu is open" after a green case 3). Retry the interaction a few
        # times instead of failing the run on the race.
        for _ in range(4):
            run("interact", x, y, z)
            wait(5)
            if "slots" in run("screen"):
                return
        raise SystemExit(f"the crafting table did not open a menu: {run('screen')}")

    def place(item, targets):
        """Right-click one item into each target slot, then put the cursor back."""
        slot = find(item)
        run("click-slot", str(slot))
        wait(1)
        for target in targets:
            run("click-slot", str(target), "right")
            wait(1)
        run("click-slot", str(slot))
        wait(2)

    failures = []

    def craft(label, items, placements, want_item, want_count):
        setup(items)
        for item, targets in placements:
            place(item, targets)
        got = result()
        print(f"{label} ->", json.dumps(got))
        if not got or got.get("item") != want_item or got.get("count") != want_count:
            failures.append(f"{label}: expected {want_count} {want_item}, got {got}")
            return
        # Take the result and check it reaches the inventory.
        run("click-slot", str(RESULT))
        wait(5)
        run("click-slot", "9")
        wait(3)
        made = run("inventory")["counts"].get(want_item, 0)
        if made < want_count:
            failures.append(f"{label}: the crafted stack reached the inventory as {made}, not {want_count}")

    def empty_control(label, items, placements):
        setup(items)
        for item, targets in placements:
            place(item, targets)
        got = result()
        print(f"{label} ->", json.dumps(got))
        if got is not None:
            failures.append(f"{label}: the control crafted {got['item']}")

    def shaped(pattern, keymap):
        """A 26.3 shaped recipe's pattern + key -> (items to give, placements)."""
        by_item = {}
        for row, line in enumerate(pattern):
            for col, ch in enumerate(line):
                if ch == " ":
                    continue
                item = resolve(keymap[ch])
                by_item.setdefault(item, []).append(str(GRID[SLOT_NAMES[row][col]]))
        items = [(item, len(targets)) for item, targets in by_item.items()]
        return items, list(by_item.items())

    def craft_shaped(label, recipe):
        items, placements = shaped(recipe["pattern"], recipe["key"])
        craft(label, items, placements, recipe["result"]["id"], recipe["result"]["count"])

    def shapeless(recipe):
        """A 26.3 shapeless recipe -> (items to give, placements), one per grid cell."""
        by_item = {}
        cells = [GRID[name] for row in SLOT_NAMES for name in row]
        for cell, ingredient in zip(cells, recipe["ingredients"]):
            item = resolve(ingredient)
            by_item.setdefault(item, []).append(str(cell))
        items = [(item, len(targets)) for item, targets in by_item.items()]
        return items, list(by_item.items())

    def craft_shapeless(label, recipe):
        items, placements = shapeless(recipe)
        craft(label, items, placements, recipe["result"]["id"], recipe["result"]["count"])

    def empty_shaped_control(label, pattern, keymap):
        items, placements = shaped(pattern, keymap)
        empty_control(label, items, placements)

    # 1. The microchip, once per colour: iIi / RCR / iDi with that colour's dye.
    for colour in COLOURS:
        craft(
            f"iIi/RCR/iDi with the {colour} dye",
            [
                ("minecraft:iron_ingot", 4),
                ("minecraft:iron_block", 1),
                ("minecraft:redstone", 2),
                ("little_big_redstone:redstone_circuit_board", 1),
                (f"minecraft:{colour}_dye", 1),
            ],
            [
                (
                    "minecraft:iron_ingot",
                    [
                        str(GRID["top_left"]),
                        str(GRID["top_right"]),
                        str(GRID["bottom_left"]),
                        str(GRID["bottom_right"]),
                    ],
                ),
                ("minecraft:iron_block", [str(GRID["top"])]),
                ("minecraft:redstone", [str(GRID["left"]), str(GRID["right"])]),
                ("little_big_redstone:redstone_circuit_board", [str(GRID["centre"])]),
                (f"minecraft:{colour}_dye", [str(GRID["bottom"])]),
            ],
            f"little_big_redstone:{colour}_microchip",
            1,
        )

    # 2. The control: a stick in the circuit board's place.
    craft_control = [
        ("minecraft:iron_ingot", 4),
        ("minecraft:iron_block", 1),
        ("minecraft:redstone", 2),
        ("minecraft:stick", 1),
        ("minecraft:red_dye", 1),
    ]
    empty_control(
        "iIi/RsR/iDi with a stick",
        craft_control,
        [
            (
                "minecraft:iron_ingot",
                [
                    str(GRID["top_left"]),
                    str(GRID["top_right"]),
                    str(GRID["bottom_left"]),
                    str(GRID["bottom_right"]),
                ],
            ),
            ("minecraft:iron_block", [str(GRID["top"])]),
            ("minecraft:redstone", [str(GRID["left"]), str(GRID["right"])]),
            ("minecraft:stick", [str(GRID["centre"])]),
            ("minecraft:red_dye", [str(GRID["bottom"])]),
        ],
    )

    # 3. The circuit board: DdD / RQR / DdD.
    craft(
        "DdD/RQR/DdD",
        [
            ("minecraft:polished_deepslate", 4),
            ("minecraft:diamond", 2),
            ("minecraft:redstone", 2),
            ("minecraft:quartz", 1),
        ],
        [
            (
                "minecraft:polished_deepslate",
                [
                    str(GRID["top_left"]),
                    str(GRID["top_right"]),
                    str(GRID["bottom_left"]),
                    str(GRID["bottom_right"]),
                ],
            ),
            ("minecraft:diamond", [str(GRID["top"]), str(GRID["bottom"])]),
            ("minecraft:redstone", [str(GRID["left"]), str(GRID["right"])]),
            ("minecraft:quartz", [str(GRID["centre"])]),
        ],
        "little_big_redstone:redstone_circuit_board",
        1,
    )

    # 4. Its control: a stick where the quartz belongs.
    empty_control(
        "DdD/RsR/DdD with a stick",
        [
            ("minecraft:polished_deepslate", 4),
            ("minecraft:diamond", 2),
            ("minecraft:redstone", 2),
            ("minecraft:stick", 1),
        ],
        [
            (
                "minecraft:polished_deepslate",
                [
                    str(GRID["top_left"]),
                    str(GRID["top_right"]),
                    str(GRID["bottom_left"]),
                    str(GRID["bottom_right"]),
                ],
            ),
            ("minecraft:diamond", [str(GRID["top"]), str(GRID["bottom"])]),
            ("minecraft:redstone", [str(GRID["left"]), str(GRID["right"])]),
            ("minecraft:stick", [str(GRID["centre"])]),
        ],
    )

    # 5. The logic array, once per colour: III / DCQ / III with that colour's dye.
    for colour in COLOURS:
        craft(
            f"III/DCQ/III with the {colour} dye",
            [
                ("minecraft:iron_ingot", 6),
                (f"minecraft:{colour}_dye", 1),
                ("minecraft:chest", 1),
                ("minecraft:quartz", 1),
            ],
            [
                (
                    "minecraft:iron_ingot",
                    [
                        str(GRID["top_left"]),
                        str(GRID["top"]),
                        str(GRID["top_right"]),
                        str(GRID["bottom_left"]),
                        str(GRID["bottom"]),
                        str(GRID["bottom_right"]),
                    ],
                ),
                (f"minecraft:{colour}_dye", [str(GRID["left"])]),
                ("minecraft:chest", [str(GRID["centre"])]),
                ("minecraft:quartz", [str(GRID["right"])]),
            ],
            f"little_big_redstone:{colour}_logic_array",
            1,
        )

    # 6. Its control: a stick where the chest belongs.
    empty_control(
        "III/DsQ/III with a stick",
        [
            ("minecraft:iron_ingot", 6),
            ("minecraft:red_dye", 1),
            ("minecraft:stick", 1),
            ("minecraft:quartz", 1),
        ],
        [
            (
                "minecraft:iron_ingot",
                [
                    str(GRID["top_left"]),
                    str(GRID["top"]),
                    str(GRID["top_right"]),
                    str(GRID["bottom_left"]),
                    str(GRID["bottom"]),
                    str(GRID["bottom_right"]),
                ],
            ),
            ("minecraft:red_dye", [str(GRID["left"])]),
            ("minecraft:stick", [str(GRID["centre"])]),
            ("minecraft:quartz", [str(GRID["right"])]),
        ],
    )

    # 7. The logic component family: the jar's own shaped recipes for the
    #    redstone bit and every component, read from the carried recipe files
    #    (the port's data is what the game loads, so a wrong carried recipe
    #    fails here). The debugger has no recipe in the jar.
    bit = json.loads((PORT / "data/little_big_redstone/recipe/redstone_bit.json").read_text())
    craft_shaped("redstone bit R/RR/R", bit)
    logic_dir = PORT / "data/little_big_redstone/recipe/logic"
    logic = sorted(logic_dir.glob("*.json"))
    if len(logic) != 18:
        failures.append(f"expected the jar's 18 logic recipes, found {len(logic)}")
    for path in logic:
        recipe = json.loads(path.read_text())
        name = recipe["result"]["id"].split(":")[1]
        craft_shaped(f"{name} recipe {'/'.join(recipe['pattern'])}", recipe)

    # 8. Its control: and_gate with a stick where the redstone torch belongs.
    and_gate = json.loads((logic_dir / "and_gate.json").read_text())
    control = dict(and_gate["key"])
    control["T"] = "minecraft:stick"
    empty_shaped_control("and gate with a stick for the torch", and_gate["pattern"], control)

    # 9. The floppy disk, once per colour, read from the carried recipe files:
    #    IQD/IRI/IQI with that colour's dye.
    floppy_dir = PORT / "data/little_big_redstone/recipe/floppy_disk"
    floppy = sorted(floppy_dir.glob("*.json"))
    if len(floppy) != 16:
        failures.append(f"expected the jar's 16 floppy disk recipes, found {len(floppy)}")
    for path in floppy:
        recipe = json.loads(path.read_text())
        name = recipe["result"]["id"].split(":")[1]
        craft_shaped(f"{name} recipe {'/'.join(recipe['pattern'])}", recipe)

    # 10. The sticky notes, once per colour, read from the carried recipe files:
    #     paper + slime ball + iron nugget + that colour's dye, shapeless.
    note_dir = PORT / "data/little_big_redstone/recipe/sticky_note"
    notes = sorted(note_dir.glob("*.json"))
    if len(notes) != 16:
        failures.append(f"expected the jar's 16 sticky note recipes, found {len(notes)}")
    for path in notes:
        recipe = json.loads(path.read_text())
        name = recipe["result"]["id"].split(":")[1]
        craft_shapeless(f"{name} recipe", recipe)

    try:
        run("close")
    except SystemExit:
        pass

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1
    print(
        "recipe: the microchip and the logic array (all 16 colours each), the "
        "circuit board, the redstone bit, all 18 logic components, the 16 "
        "floppy disks and the 16 sticky notes craft from the jar's own recipes"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
