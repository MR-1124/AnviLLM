"""Looks through the two finished Linux packages: is everything in them, and nothing about who built them?

    python3 -I linux/check-package.py <folder with the packages> <version>

It looks for home folders, keys, mail addresses and names of owners. It knows no private names, because this file is
public. Ends with 1 when something is wrong, and says what.
"""
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

NEEDED = ["anvillm", "anvillm-tune", "libnvrtc.so.12", "libnvrtc-builtins.so.12.9"]
CARDS = 6
# A folder below /home, or root's own, as compilers leave them in programs. `home` itself is what package.sh writes there.
HOME = re.compile(rb"(?:/home/[A-Za-z0-9_.-]+|/root|/Users/[A-Za-z0-9_.-]+)/[A-Za-z0-9_.-]+|[A-Z]:\\Users\\[A-Za-z0-9_.-]+", re.A)
# A real key has digits all through it. Names that lie side by side in a program ("mask-border-mode...") have hardly any.
KEY = re.compile(rb"sk-(?=(?:[A-Za-z_-]{0,30}[0-9]){3})[A-Za-z0-9_-]{20,}|gh[oprsu]_(?=(?:[A-Za-z]*[0-9]){3})[A-Za-z0-9]{20,}|github_pat_\w{20,}|-----BEGIN [A-Z ]*PRIVATE KEY")
MAIL = re.compile(rb"[A-Za-z0-9_.+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+")
MAINTAINER = b"r00tw00t@users.noreply.github.com"
# The licenses name their authors, and the libraries are NVIDIA's own.
OTHERS = re.compile(r"LICENSE|copyright|libnvrtc|\.cubin$")


def look(folder: Path) -> list[str]:
    found = []
    for file in sorted(path for path in folder.rglob("*") if path.is_file() and not path.is_symlink()):
        name, data = file.relative_to(folder).as_posix(), file.read_bytes()
        # Windows keeps texts in two bytes a letter, and so do some libraries.
        for text in (data, data.replace(b"\0", b"")):
            found += [f"{name}: a home folder, {hit.decode()}" for hit in sorted(set(HOME.findall(text)))[:5]]
            # Never print it: the log is public.
            found += [f"{name}: looks like a key"] * bool(KEY.search(text))
        if not OTHERS.search(name) and b"\0" not in data:
            found += [f"{name}: a mail address" for mail in set(MAIL.findall(data)) if mail != MAINTAINER]
    return sorted(set(found))


def complete(names: list[str], package: str) -> list[str]:
    found = [f"{package}: {name} is missing" for name in NEEDED if name not in names]
    cards = sum(name.startswith("card-") and name.endswith(".cubin") for name in names)
    return found + [f"{package}: code for {cards} kinds of cards, not {CARDS}"] * (cards != CARDS)


def main(folder: Path, version: str) -> list[str]:
    archive, deb = folder / f"anvillm-{version}-linux-x64.tar.xz", folder / f"anvillm_{version}_amd64.deb"
    problems = [f"{file.name} is not there" for file in (archive, deb) if not file.is_file()]
    if problems:
        return problems
    with tempfile.TemporaryDirectory() as place:
        with tarfile.open(archive) as tar:
            owners = {(entry.uid, entry.gid, entry.uname, entry.gname) for entry in tar}
            if owners != {(0, 0, "", "")}:
                problems.append(f"{archive.name}: it names an owner")
            tar.extractall(f"{place}/tar", filter="data")
        subprocess.run(["dpkg-deb", "-R", deb, f"{place}/deb"], check=True)
        listed = subprocess.run(["dpkg-deb", "-c", deb], check=True, capture_output=True, text=True).stdout
        if any(line.split()[1] != "root/root" for line in listed.splitlines()):
            problems.append(f"{deb.name}: it names an owner")
        if f"\nVersion: {version}\n" not in Path(place, "deb/DEBIAN/control").read_text():
            problems.append(f"{deb.name}: another version inside")
        for part, inner, package in (("tar", archive.name[:-7], archive), ("deb", "usr/lib/anvillm", deb)):
            inside = Path(place, part, inner)
            names = [path.name for path in inside.iterdir()] if inside.is_dir() else []
            problems += complete(names, package.name) + look(Path(place, part))
    return problems


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    wrong = main(Path(sys.argv[1]), sys.argv[2])
    print(*wrong or ["Both packages are complete, and nothing private was found."], sep="\n")
    sys.exit(bool(wrong))
