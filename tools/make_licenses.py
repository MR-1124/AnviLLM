"""Collects the licenses of the Rust libraries in the program, for "All licenses" in the About page.

    python3 tools/make_licenses.py

Writes data/library-licenses.txt for Windows and data/library-licenses-linux.txt. Run it again when Cargo.lock has changed. It only reads the
libraries' own files, which cargo has already downloaded.
"""

import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHOICE = ["--features", "strata"]
TARGETS = {"x86_64-pc-windows-msvc": "library-licenses.txt", "x86_64-unknown-linux-gnu": "library-licenses-linux.txt"}
NAMES = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)", re.I)
# Ours, or named by itself in src/about/licenses.rs.
OWN = re.compile(r"^(anvillm|rusting_strata)")
# Slint can be had under three licenses. AnviLLM uses this one.
SLINT = "LicenseRef-Slint-Royalty-free-2.0"
LINE = "=" * 80


def cargo(*words):
    return subprocess.run(["cargo", *words], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def used(target):
    """Name and version of everything that ends up in the program."""
    tree = cargo("tree", *CHOICE, "--target", target, "-e", "normal", "--prefix", "none", "-f", "{p}")
    return {(line.split()[0], line.split()[1].lstrip("v")) for line in tree.splitlines() if line.strip()}


def files(folder, license):
    """The license files of a library. Where one may choose and MIT is offered, that one is enough."""
    found = [f for f in folder.rglob("*") if f.is_file() and NAMES.match(f.name) and f.suffix in ("", ".md", ".txt", ".MIT")]
    found += [f for f in folder.glob("LICENSES/*") if f.is_file() and f not in found]
    if SLINT in license:
        return [f for f in found if f.stem == SLINT]
    top = [f for f in found if f.parent == folder]
    mit = [f for f in top if "MIT" in f.name.upper()]
    if mit and re.search(r"\bOR\b|/", license) and " AND " not in license:
        return mit + [f for f in found if f.parent != folder or f.name.upper().startswith("NOTICE")]
    return found


def write(target, out):
    wanted = used(target)
    packages = json.loads(cargo("metadata", "--format-version", "1", *CHOICE))["packages"]
    texts, lines, without = {}, [], []
    for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name = f"{package['name']} {package['version']}"
        if (package["name"], package["version"]) not in wanted or OWN.match(name):
            continue
        license = package["license"] or "see its text"
        lines.append(f"{name}: {license}")
        found = files(Path(package["manifest_path"]).parent, license)
        if not found:
            without.append((name, license, package["authors"], package["repository"]))
        for file in sorted(found):
            text = file.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            texts.setdefault(" ".join(text.split()), (text, []))[1].append(name)

    parts = ["\n".join(lines)]
    if without:
        rows = [f"{name}: {license}\n    {', '.join(re.sub(r' *<.*?>', '', a) for a in authors)} {page or ''}".rstrip()
                for name, license, authors, page in without]
        parts.append("These came without a license file. Their authors name the license above:\n\n" + "\n".join(rows))
    for text, names in texts.values():
        parts.append(f"{', '.join(dict.fromkeys(names))}\n\n{text}")
    out.write_text(f"\n\n{LINE}\n".join(parts) + "\n", "utf-8", newline="\n")
    print(f"{len(lines)} libraries, {len(texts)} texts, {len(without)} without one: {out.stat().st_size // 1024} KB")
    for name, license, *_ in without:
        print("  ", name, license)


for target, name in TARGETS.items():
    write(target, ROOT / "data" / name)
