"""Collects the licences of everything that is packed into the app, as THIRD_PARTY.txt.

Usage: python tools/licences.py (cargo must be on the path)
"""
import collections
import json
import subprocess
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
TARGET = "aarch64-apple-darwin"
OURS = {
    "whisper.txt": "Whisper large v3 turbo, the model that writes down speech",
    "silero.txt": "Silero VAD, the model that notices silence",
    "qwen.txt": "Qwen 3.5 2B, the model for the styles, which is fetched on request",
    "handy.txt": "Handy, whose way of putting text at the cursor this app follows",
}
NAMES = ("licen", "copying", "copyright", "notice", "unlicense")


def packed():
    """The packages that end up in the programs, without build tools and tests."""
    told = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
                          cwd=HOME, capture_output=True, text=True, check=True).stdout
    data = json.loads(told)
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    todo, seen = list(data["workspace_members"]), set()
    while todo:
        one = todo.pop()
        if one not in seen:
            seen.add(one)
            todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return [p for p in data["packages"] if p["id"] in seen and p["id"] not in data["workspace_members"]]


def main():
    users, bare = collections.defaultdict(list), []
    for file, name in OURS.items():
        users[(HOME / "third_party/licences" / file).read_text().strip()].append(name)
    packages = packed()
    for package in packages:
        name = f"{package['name']} {package['version']} ({package['license'] or 'see its text'})"
        folder = Path(package["manifest_path"]).parent
        files = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.lower().startswith(NAMES)]
        # whisper.cpp and llama.cpp lie inside the packages that build them
        files += [f for engine in ("whisper.cpp", "llama.cpp") if (f := folder / engine / "LICENSE").is_file()]
        for file in files:
            users[file.read_text(errors="replace").strip()].append(name)
        if not files:
            bare.append(f"{name}  {package['repository'] or ''}")
    line = "=" * 100
    parts = ["Talkthread contains the work of many others. Thank you. These are their licences.\n"]
    for text, names in sorted(users.items(), key=lambda pair: (pair[1][0] not in OURS.values(), pair[1][0].lower())):
        parts.append(f"{line}\n" + "\n".join(dict.fromkeys(names)) + f"\n{line}\n\n{text}\n")
    parts.append(f"{line}\nThese name a licence and bring no text of it\n{line}\n\n" + "\n".join(sorted(bare)) + "\n")
    (HOME / "THIRD_PARTY.txt").write_text("\n".join(parts))
    print(f"{len(packages)} packages, {len(users)} different texts, {len(bare)} without a text")
    kinds = collections.Counter(p["license"] or "?" for p in packages)
    print("\n".join(f"{n:4d}  {kind}" for kind, n in kinds.most_common()))


if __name__ == "__main__":
    main()
