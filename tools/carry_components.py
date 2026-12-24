#!/usr/bin/env python3
"""Carry the jar's logic component items and the redstone bit.

The family is the jar's own `logic_components` item tag (nineteen items), plus
`redstone_bit`, the ingredient every component recipe names. For each item this
tool writes:

- the item definition (`assets/.../items/<id>.json`) and its model
  (`models/item/<id>.json`): `minecraft:item/generated` over the jar's own icon
  texture. The jar's model is a custom board loader (background, border, icon
  and a colour palette); the content format cannot bake a custom loader, so one
  static icon is the honest approximation - the recorded model deviation;
- the registry declaration (`data/.../horizon/item/<id>.json`);
- the lang key from the jar's own `en_us.json`;
- the jar's shaped recipe converted to 26.3's key form (`#tag` or an item id),
  for every component the jar has one for (all but the debugger) and for the
  redstone bit.

It also declares the `c:` tags the recipes name (26.3 ships none) and the jar's
`logic_components` tag.

`--check` verifies the tree is what the jar and the rule produce (exit 1 on any
difference, listing each); without it the files are written. The jar lives in
the campaign's licence cache, so `--check` runs on the campaign tree.
"""
import argparse
import json
import pathlib
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
JAR = ROOT.parent / "_shared/licence-cache/little-big-redstone-1.9.13-1.21.1.jar"

TAG = "data/little_big_redstone/tags/item/logic_components.json"
BIT = "redstone_bit"

# The common tags the jar's recipes name, with the vanilla item each stands for
# in 26.3 (the port declares them; the game ships none of them).
COMMON_TAGS = {
    "c:ingots/copper": ["minecraft:copper_ingot"],
    "c:ingots/gold": ["minecraft:gold_ingot"],
    "c:ender_pearls": ["minecraft:ender_pearl"],
}


def lang_of(archive):
    return json.loads(archive.read("assets/little_big_redstone/lang/en_us.json"))


def family(archive):
    """The jar's logic component ids, in its tag's order, plus the redstone bit."""
    tag = json.loads(archive.read(TAG))
    ids = [value.split(":", 1)[1] for value in tag["values"]]
    return ids, tag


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


def recipe(text):
    """The jar's 1.21.1 recipe in 26.3's shape: a key is `#tag` or an item id."""
    data = json.loads(text)
    key = {}
    for name, value in data["key"].items():
        key[name] = f"#{value['tag']}" if "tag" in value else value["item"]
    out = {
        "type": data["type"],
        "category": data["category"],
        "key": dict(sorted(key.items())),
        "pattern": data["pattern"],
        "result": data["result"],
    }
    return json.dumps(out, indent=2) + "\n"


def tag(values):
    return json.dumps({"values": values}, indent=2) + "\n"


def expected_files(jar):
    """Every generated path -> its bytes, from the jar."""
    files = {}
    with zipfile.ZipFile(jar) as archive:
        components, component_tag = family(archive)
        jar_lang = lang_of(archive)
        lang = json.loads((ROOT / "assets/little_big_redstone/lang/en_us.json").read_text())
        for item in [*components, BIT]:
            texture = f"item/logic/{item}" if item != BIT else "item/redstone_bit"
            files[f"assets/little_big_redstone/items/{item}.json"] = item_definition(item).encode()
            files[f"assets/little_big_redstone/models/item/{item}.json"] = item_model(
                item, f"little_big_redstone:{texture}"
            ).encode()
            files[f"assets/little_big_redstone/textures/{texture}.png"] = archive.read(
                f"assets/little_big_redstone/textures/{texture}.png"
            )
            files[f"data/little_big_redstone/horizon/item/{item}.json"] = declaration().encode()
            name = jar_lang[f"item.little_big_redstone.{item}"]
            lang[f"item.little_big_redstone.{item}"] = name
            source = "logic" if item in components else ""
            jar_recipe = f"data/little_big_redstone/recipe/{source + '/' if source else ''}{item}.json"
            if jar_recipe in archive.namelist():
                files[f"data/little_big_redstone/recipe/{source + '/' if source else ''}{item}.json"] = recipe(
                    archive.read(jar_recipe).decode()
                ).encode()
        files["assets/little_big_redstone/lang/en_us.json"] = (
            json.dumps(dict(sorted(lang.items())), indent=2) + "\n"
        ).encode()
        files[TAG] = tag(component_tag["values"]).encode()
        for name, values in COMMON_TAGS.items():
            files[f"data/c/tags/item/{name.split(':', 1)[1]}.json"] = tag(values).encode()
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
        print(f"carry: {len(files)} files match the jar and the rule")
        return 0
    print(f"carry: wrote {len(files)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
