"""Lists the Rust libraries inside the game with their licence texts.

    python3 tools/third_party_licenses.py > THIRD_PARTY_LICENSES.txt
"""
import collections
import json
import pathlib
import subprocess

TARGET = "x86_64-unknown-linux-gnu"
NAMES = ("license", "licence", "copying", "copyright", "notice", "unlicense", "ofl")
SKIP = {".rs", ".toml", ".py", ".html"}

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# Everything reachable without build and test dependencies.
root = meta["resolve"]["root"]
used, waiting = {root}, [root]
while waiting:
    for dep in nodes[waiting.pop()]["deps"]:
        if any(kind["kind"] is None for kind in dep["dep_kinds"]) and dep["pkg"] not in used:
            used.add(dep["pkg"])
            waiting.append(dep["pkg"])

texts, bare = collections.defaultdict(list), []
crates = sorted((packages[i] for i in used - {root}), key=lambda p: (p["name"], p["version"]))
for crate in crates:
    folder = pathlib.Path(crate["manifest_path"]).parent
    found = {f.read_text(errors="replace").strip() for f in folder.rglob("*")
             if f.is_file() and f.suffix not in SKIP and any(n in f.name.lower() for n in NAMES)}
    label = f"{crate['name']} {crate['version']}"
    for text in found:
        texts[text].append(label)
    if not found:
        bare.append(label)

print("THUNDERWAKE is written in Rust and contains the open source libraries below, together with the")
print("Rust standard library (MIT OR Apache-2.0, The Rust Project Contributors).\n")
for crate in crates:
    authors = ", ".join(a.split(" <")[0] for a in crate["authors"])
    print(f"{crate['name']} {crate['version']} | {crate['license'] or crate['license_file']} | "
          f"{crate['repository'] or ''}{' | ' + authors if authors else ''}")
print("\nThese ship no licence file of their own; the licence named above applies, its standard text is")
print("among the texts below:\n" + ", ".join(bare))
for text, users in sorted(texts.items(), key=lambda item: (-len(item[1]), item[1])):
    print(f"\n{'=' * 100}\n{', '.join(users)}\n{'-' * 100}\n{text}")
