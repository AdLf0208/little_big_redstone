#!/usr/bin/env python3
"""Carry the sixteen microchip, logic-array, floppy-disk and sticky-note colours from the jar and the red templates.

Upstream registers one microchip block, one logic array item, one floppy disk
item and one sticky note item per dye colour (`LBRBlocks`/`LBRItems` loop over
`DyeColor`) and every colour has the same content with its own colour. The port
carried the red ones by hand; this tool derives the other fifteen from them:

- the JSON files are the red file with the colour token replaced
  (`red_microchip` -> `<colour>_microchip`, `microchip/{top,bottom,side}/red`
  -> `.../<colour>`, `dyes/red` -> `dyes/<colour>`, `red_dye` ->
  `<colour>_dye`; the logic array's `red_logic_array` -> `<colour>_logic_array`
  and `logic_array/red` -> `logic_array/<colour>`; the floppy disk's
  `red_floppy_disk` -> `<colour>_floppy_disk`);
- the textures and their `.mcmeta` (where the jar has one) are extracted from
  the pack jar (MIT), and so are the floppy disks' models, textures and recipes;
- `lang/en_us.json`, the microchip block/item tags, the logic array and floppy
  disk item tags and the pickaxe tag list all sixteen.

`--check` verifies the tree is what the jar and the rule produce (exit 1 on any
difference, listing each); without it the files are written. The jar lives in
the campaign's licence cache, so `--check` runs on the campaign tree, not on a
hosted checkout.
"""
import argparse
import json
import pathlib
import sys
import zipfile

# The jar's sixteen dye colours, in `DyeColor` order (`LBRBlocks` loops over it).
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

ROOT = pathlib.Path(__file__).resolve().parent.parent
JAR = ROOT.parent / "_shared/licence-cache/little-big-redstone-1.9.13-1.21.1.jar"

# The red file -> the same file for a colour, with the colour token replaced.
COLOUR_FILES = [
    (
        "assets/little_big_redstone/blockstates/red_microchip.json",
        "assets/little_big_redstone/blockstates/{colour}_microchip.json",
    ),
    (
        "assets/little_big_redstone/items/red_microchip.json",
        "assets/little_big_redstone/items/{colour}_microchip.json",
    ),
    (
        "assets/little_big_redstone/models/block/red_microchip.json",
        "assets/little_big_redstone/models/block/{colour}_microchip.json",
    ),
    (
        "assets/little_big_redstone/models/item/red_microchip.json",
        "assets/little_big_redstone/models/item/{colour}_microchip.json",
    ),
    (
        "data/little_big_redstone/horizon/block/red_microchip.json",
        "data/little_big_redstone/horizon/block/{colour}_microchip.json",
    ),
    (
        "data/little_big_redstone/loot_table/blocks/red_microchip.json",
        "data/little_big_redstone/loot_table/blocks/{colour}_microchip.json",
    ),
    (
        "data/little_big_redstone/recipe/microchip/red.json",
        "data/little_big_redstone/recipe/microchip/{colour}.json",
    ),
    ("data/c/tags/item/dyes/red.json", "data/c/tags/item/dyes/{colour}.json"),
]

TEXTURE_PARTS = ("top", "bottom", "side")

# The red logic array -> the same file for a colour, with the colour token replaced.
ARRAY_FILES = [
    (
        "assets/little_big_redstone/items/red_logic_array.json",
        "assets/little_big_redstone/items/{colour}_logic_array.json",
    ),
    (
        "assets/little_big_redstone/models/item/red_logic_array.json",
        "assets/little_big_redstone/models/item/{colour}_logic_array.json",
    ),
    (
        "data/little_big_redstone/horizon/item/red_logic_array.json",
        "data/little_big_redstone/horizon/item/{colour}_logic_array.json",
    ),
    (
        "data/little_big_redstone/recipe/red_logic_array.json",
        "data/little_big_redstone/recipe/{colour}_logic_array.json",
    ),
]

# The red floppy disk -> the same file for a colour, with the colour token replaced.
FLOPPY_FILES = [
    (
        "assets/little_big_redstone/items/red_floppy_disk.json",
        "assets/little_big_redstone/items/{colour}_floppy_disk.json",
    ),
    (
        "data/little_big_redstone/horizon/item/red_floppy_disk.json",
        "data/little_big_redstone/horizon/item/{colour}_floppy_disk.json",
    ),
]


def recolour(text, colour):
    """The red file's text for one colour; `c:dusts/redstone` is not a colour token."""
    out = text.replace("red_microchip", f"{colour}_microchip")
    for part in TEXTURE_PARTS:
        out = out.replace(f"microchip/{part}/red", f"microchip/{part}/{colour}")
    out = out.replace("dyes/red", f"dyes/{colour}")
    out = out.replace("red_dye", f"{colour}_dye")
    return out


def array_recolour(text, colour):
    """A red logic array file's text for one colour."""
    out = text.replace("red_logic_array", f"{colour}_logic_array")
    out = out.replace("logic_array/red", f"logic_array/{colour}")
    out = out.replace("dyes/red", f"dyes/{colour}")
    out = out.replace("red_dye", f"{colour}_dye")
    return out


def modern_recipe(data):
    """A jar recipe in 26.3's shape: an ingredient object becomes `#tag` or `item`."""
    recipe = json.loads(data)
    for key, value in list(recipe.get("key", {}).items()):
        if isinstance(value, dict):
            if "tag" in value:
                recipe["key"][key] = "#" + value["tag"]
            elif "item" in value:
                recipe["key"][key] = value["item"]
    return (json.dumps(recipe, indent=2) + "\n").encode()


def floppy_recolour(text, colour):
    """A red floppy disk file's text for one colour."""
    out = text.replace("red_floppy_disk", f"{colour}_floppy_disk")
    out = out.replace("floppy_disk/red", f"floppy_disk/{colour}")
    return out


def note_ingredient(value):
    """A jar shapeless ingredient in 26.3's shape: `#tag` or an item id."""
    return "#" + value["tag"] if "tag" in value else value["item"]


def note_files(archive):
    """The sixteen sticky notes: item definition, icon model, texture, registry
    declaration and the jar's shapeless recipe, one per dye colour.

    The jar's item model is a custom `sticky_note_item` loader that draws the
    note's text, not expressible in the content format; the port uses
    `minecraft:item/generated` over the jar's own colour texture (the recorded
    model deviation), as the logic components do.
    """
    files = {}
    for colour in COLOURS:
        item = f"{colour}_sticky_note"
        texture = f"item/sticky_note/{colour}"
        files[f"assets/little_big_redstone/items/{item}.json"] = item_definition(item).encode()
        files[f"assets/little_big_redstone/models/item/{item}.json"] = item_model(
            item, f"little_big_redstone:{texture}"
        ).encode()
        files[f"assets/little_big_redstone/textures/{texture}.png"] = archive.read(
            f"assets/little_big_redstone/textures/{texture}.png"
        )
        files[f"data/little_big_redstone/horizon/item/{item}.json"] = declaration().encode()
        jar_recipe = f"data/little_big_redstone/recipe/sticky_note/{colour}.json"
        recipe = json.loads(archive.read(jar_recipe).decode())
        shapeless = {
            "type": recipe["type"],
            "category": recipe["category"],
            "ingredients": [note_ingredient(value) for value in recipe["ingredients"]],
            "result": recipe["result"],
        }
        files[jar_recipe] = (json.dumps(shapeless, indent=2) + "\n").encode()
    return files


def microchip_ids():
    """The sixteen block ids, alphabetically as the jar's tags list them."""
    return sorted(f"little_big_redstone:{colour}_microchip" for colour in COLOURS)


def tag(values):
    return json.dumps({"values": values}, indent=2) + "\n"


def item_definition(item):
    model = {
        "model": {"type": "minecraft:model", "model": f"little_big_redstone:item/{item}"}
    }
    return json.dumps(model, indent=2) + "\n"


def item_model(item, texture):
    model = {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": texture},
    }
    return json.dumps(model, indent=2) + "\n"


def declaration():
    return json.dumps({"template": "minecraft:paper"}, indent=2) + "\n"


def expected_files(jar):
    """Every generated path -> its bytes, from the red templates and the jar."""
    files = {}
    for template, target in COLOUR_FILES:
        text = (ROOT / template).read_text()
        for colour in COLOURS:
            files[target.format(colour=colour)] = recolour(text, colour).encode()
    for template, target in ARRAY_FILES:
        text = (ROOT / template).read_text()
        for colour in COLOURS:
            files[target.format(colour=colour)] = array_recolour(text, colour).encode()
    for template, target in FLOPPY_FILES:
        text = (ROOT / template).read_text()
        for colour in COLOURS:
            files[target.format(colour=colour)] = floppy_recolour(text, colour).encode()
    with zipfile.ZipFile(jar) as archive:
        for colour in COLOURS:
            for part in TEXTURE_PARTS:
                for suffix in ("", ".mcmeta"):
                    name = (
                        "assets/little_big_redstone/textures/block/microchip"
                        f"/{part}/{colour}.png{suffix}"
                    )
                    files[name] = archive.read(name)
            array_texture = (
                f"assets/little_big_redstone/textures/item/logic_array/{colour}.png"
            )
            files[array_texture] = archive.read(array_texture)
            # The floppy disk's model and texture are the jar's own, one file
            # per colour; its recipe is the jar's converted to 26.3's shape.
            for name in (
                f"assets/little_big_redstone/models/item/{colour}_floppy_disk.json",
                f"assets/little_big_redstone/textures/item/floppy_disk/{colour}.png",
            ):
                files[name] = archive.read(name)
            recipe = (
                f"data/little_big_redstone/recipe/floppy_disk/{colour}.json"
            )
            files[recipe] = modern_recipe(archive.read(recipe))
        files.update(note_files(archive))
        # The face overlay's sprites, shared by every colour: the model loader
        # reads the on/off ones as materials and the port's renderer draws them
        # on a port face (bright centre on, dark off); the six direction ones
        # are the crouch highlight's, one per face (white up, yellow down,
        # green north, blue south, orange west, red east).
        faces = ("down", "up", "north", "south", "west", "east")
        for name in ("signal_on_overlay", "signal_off_overlay", *(f"overlay_{face}" for face in faces)):
            overlay = (
                f"assets/little_big_redstone/textures/block/microchip/{name}.png"
            )
            files[overlay] = archive.read(overlay)
        jar_lang = json.loads(
            archive.read("assets/little_big_redstone/lang/en_us.json")
        )
    lang = json.loads((ROOT / "assets/little_big_redstone/lang/en_us.json").read_text())
    for colour in COLOURS:
        key = f"block.little_big_redstone.{colour}_microchip"
        name = jar_lang.get(key, f"{colour.replace('_', ' ').title()} Microchip")
        lang[f"block.little_big_redstone.{colour}_microchip"] = name
        lang[f"item.little_big_redstone.{colour}_microchip"] = name
        array_key = f"item.little_big_redstone.{colour}_logic_array"
        array_name = jar_lang.get(
            array_key, f"{colour.replace('_', ' ').title()} Logic Array"
        )
        lang[array_key] = array_name
        floppy_key = f"item.little_big_redstone.{colour}_floppy_disk"
        floppy_name = jar_lang.get(
            floppy_key, f"{colour.replace('_', ' ').title()} Floppy Disk"
        )
        lang[floppy_key] = floppy_name
        note_key = f"item.little_big_redstone.{colour}_sticky_note"
        note_name = jar_lang.get(
            note_key, f"{colour.replace('_', ' ').title()} Sticky Note"
        )
        lang[note_key] = note_name
    files["assets/little_big_redstone/lang/en_us.json"] = (
        json.dumps(dict(sorted(lang.items())), indent=2) + "\n"
    ).encode()
    for folder in ("block", "item"):
        files[f"data/little_big_redstone/tags/{folder}/microchips.json"] = tag(
            microchip_ids()
        ).encode()
    files["data/little_big_redstone/tags/item/logic_arrays.json"] = tag(
        sorted(f"little_big_redstone:{colour}_logic_array" for colour in COLOURS)
    ).encode()
    files["data/little_big_redstone/tags/item/floppy_disks.json"] = tag(
        sorted(f"little_big_redstone:{colour}_floppy_disk" for colour in COLOURS)
    ).encode()
    files["data/little_big_redstone/tags/item/sticky_notes.json"] = tag(
        sorted(f"little_big_redstone:{colour}_sticky_note" for colour in COLOURS)
    ).encode()
    # The sticky note recipe's two common tags, which 26.3 does not ship.
    files["data/c/tags/item/slime_balls.json"] = tag(["minecraft:slime_ball"]).encode()
    files["data/c/tags/item/nuggets/iron.json"] = tag(["minecraft:iron_nugget"]).encode()
    files["data/minecraft/tags/block/mineable/pickaxe.json"] = tag(
        microchip_ids()
    ).encode()
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="verify, write nothing")
    parser.add_argument("--jar", default=str(JAR), help="the ATM10 pack jar")
    args = parser.parse_args()
    jar = pathlib.Path(args.jar)
    if not jar.is_file():
        raise SystemExit(f"missing the pack jar: {jar}")
    files = expected_files(jar)
    diffs = []
    for name, data in sorted(files.items()):
        path = ROOT / name
        if args.check:
            if not path.is_file():
                diffs.append(f"missing {name}")
            elif path.read_bytes() != data:
                diffs.append(f"differs {name}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    if args.check:
        if diffs:
            for line in diffs:
                print(line, file=sys.stderr)
            return 1
        print(f"carry: {len(files)} files match the jar and the red templates")
        return 0
    print(f"carry: wrote {len(files)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
