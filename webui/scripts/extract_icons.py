#!/usr/bin/env python3
"""Best-effort item icon extractor for GTNH Stock.

Reads item keys from the webui SQLite database (or --keys) and copies matching
16x16 item/block texture PNGs from mod jars and the Minecraft 1.7.10 asset cache
into the icon directory served at /icons/<key>.png.

This is intentionally a best effort: generated or NBT-specific mod textures
(notably many GregTech meta items) are not in the jars as individual PNGs and
will keep the UI's pixel placeholder until a client-exported icon pack is used.
"""
import argparse
import json
import os
import shutil
import sqlite3
import sys
import zipfile


def load_keys(args):
    if args.keys:
        with open(args.keys) as handle:
            return [line.strip() for line in handle if line.strip()]
    if not args.db or not os.path.exists(args.db):
        raise SystemExit("pass --db path/to/webui.sqlite or --keys keys.txt")
    conn = sqlite3.connect(args.db)
    try:
        return [row[0] for row in conn.execute("SELECT key FROM items ORDER BY key")]
    finally:
        conn.close()


def index_assets_cache(cache_dir):
    index_path = os.path.join(cache_dir, "indexes", "1.7.10.json")
    if not os.path.exists(index_path):
        return {}
    with open(index_path) as handle:
        objects = json.load(handle).get("objects", {})
    result = {}
    for path, info in objects.items():
        if not path.endswith(".png") or "/textures/items/" not in path and "/textures/blocks/" not in path:
            continue
        parts = path.split("/")
        if len(parts) < 5 or parts[0] != "assets":
            continue
        modid = parts[1]
        stem = os.path.splitext(parts[-1])[0].lower()
        hash_value = info.get("hash", "")
        file_path = os.path.join(cache_dir, "objects", hash_value[:2], hash_value)
        if os.path.exists(file_path):
            result.setdefault((modid.lower(), stem), file_path)
    return result


def index_mod_jars(mods_dir, extra_jars=None):
    result = {}
    jar_paths = []
    if mods_dir and os.path.isdir(mods_dir):
        jar_paths.extend(
            os.path.join(mods_dir, name)
            for name in sorted(os.listdir(mods_dir))
            if name.endswith(".jar")
        )
    if extra_jars:
        jar_paths.extend(extra_jars)
    for jar_path in jar_paths:
        if not os.path.exists(jar_path):
            continue
        try:
            with zipfile.ZipFile(jar_path) as archive:
                for entry in archive.namelist():
                    if not entry.endswith(".png"):
                        continue
                    parts = entry.split("/")
                    if len(parts) < 5 or parts[0] != "assets":
                        continue
                    if parts[2] != "textures" or parts[3] not in ("items", "blocks"):
                        continue
                    modid = parts[1].lower()
                    stem = os.path.splitext(parts[-1])[0].lower()
                    # Prefer the item texture over block texture, and first seen over later jars.
                    preference = 0 if parts[3] == "items" else 1
                    key = (modid, stem)
                    if key not in result or preference < result[key][0]:
                        result[key] = (preference, jar_path, entry)
        except zipfile.BadZipFile:
            continue
    return result


def find_icon(key, vanilla, mods):
    base = key
    damage = 0
    bits = key.rsplit(":", 1)
    if len(bits) == 2 and bits[1].isdigit():
        base, damage = bits[0], int(bits[1])
    if ":" not in base:
        return None
    modid, name = base.split(":", 1)
    modid = modid.lower()
    name = name.lower()
    candidates = []
    if damage:
        candidates.append(f"{name}_{damage}")
    candidates.append(name)
    candidates.append(name.replace(" ", "_"))
    for stem in candidates:
        source = vanilla.get((modid, stem))
        if source:
            return ("file", source)
        mod = mods.get((modid, stem))
        if mod:
            return ("jar", mod[1], mod[2])
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", help="path to webui.sqlite")
    parser.add_argument("--keys", help="newline-separated item keys file")
    parser.add_argument("--mods", help="path to the GTNH mods folder")
    parser.add_argument("--assets", help="path to the Minecraft assets cache")
    parser.add_argument("--client-jar", action="append", default=[], help="extra jar such as the 1.7.10 Minecraft client jar")
    parser.add_argument("--out", default="webui-data/icons", help="output icons directory")
    args = parser.parse_args()

    keys = load_keys(args)
    vanilla = index_assets_cache(args.assets) if args.assets else {}
    mods = index_mod_jars(args.mods, args.client_jar)
    os.makedirs(args.out, exist_ok=True)
    matched = 0
    missing = []
    jars = {}
    for key in keys:
        source = find_icon(key, vanilla, mods)
        if not source:
            missing.append(key)
            continue
        target = os.path.join(args.out, key + ".png")
        if source[0] == "file":
            shutil.copyfile(source[1], target)
        else:
            _, jar_path, entry = source
            archive = jars.get(jar_path)
            if archive is None:
                archive = zipfile.ZipFile(jar_path)
                jars[jar_path] = archive
            with archive.open(entry) as src, open(target, "wb") as dst:
                shutil.copyfileobj(src, dst)
        matched += 1
    for archive in jars.values():
        archive.close()
    print(f"matched {matched}/{len(keys)} item icons into {args.out}")
    if missing:
        print("no texture file found for:")
        for key in missing[:80]:
            print(" ", key)
        if len(missing) > 80:
            print(f"  ... and {len(missing) - 80} more")
    return 0


if __name__ == "__main__":
    sys.exit(main())
