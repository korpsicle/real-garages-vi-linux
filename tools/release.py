#!/usr/bin/env python3
"""What a build needs besides cargo. Python 3.11 or newer, nothing to install.

    python3 tools/release.py lib              fetches scripts/lib and the app's languages and lots from the Real Garages VI release in tools/upstream.toml
    python3 tools/release.py check [<tag>]    is the version the same everywhere? With a tag: is this ready to be released?
    python3 tools/release.py zip              makes dist/real-garages-vi-<version>-linux-x86_64.zip, after cargo build --release
"""
import hashlib
import io
import re
import shutil
import sys
import tomllib
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIBRARY = "libreal_garages_vi.so"
LIB = ROOT / "scripts/lib"
APP = "scripts/real_garages_phone/apps/sunshine"
LANG = ROOT / APP / "lang"
LOTS = ROOT / APP / "lots"
NOT_READY = "Not ready yet"


def text(path):
    return (ROOT / path).read_text(encoding="utf-8")


def upstream():
    return tomllib.loads(text("tools/upstream.toml"))


def version():
    return tomllib.loads(text("Cargo.toml"))["package"]["version"]


def fetch_lib():
    pin = upstream()
    v = pin["version"]
    url = f"https://github.com/korpsicle/real-garages-vi/releases/download/v{v}/real-garages-vi-{v}.zip"
    with urllib.request.urlopen(url, timeout=60) as answer:
        data = answer.read()
    got = hashlib.sha256(data).hexdigest()
    if got != pin["sha256"]:
        sys.exit(f"{url}\n  has SHA-256 {got}\n  tools/upstream.toml says {pin['sha256']}")
    files, words, lots = {}, {}, {}
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in z.namelist():
            found = re.fullmatch(r"scripts/lib/([A-Za-z0-9_]+\.luau)", name)
            if found:
                files[found[1]] = z.read(name)
            elif found := re.fullmatch(re.escape(APP) + r"/lang/([a-z]+\.json)", name):
                words[found[1]] = z.read(name)
            elif found := re.fullmatch(re.escape(APP) + r"/lots/([a-z0-9_]+\.jpg)", name):
                lots[found[1]] = z.read(name)
            elif name.startswith("scripts/lib/") and not name.endswith("/"):
                sys.exit(f"a file in scripts/lib that this script doesn't know: {name}")
    if "real_garages_core.luau" not in files:
        sys.exit("the zip has no scripts/lib/real_garages_core.luau")
    if "en.json" not in words or len(words) < 2:
        sys.exit(f"the zip has no languages in {APP}/lang")
    if not lots:
        sys.exit(f"the zip has no pictures in {APP}/lots")
    for folder, content in [(LIB, files), (LANG, words), (LOTS, lots)]:
        if folder.exists():
            shutil.rmtree(folder)  # so nothing of another version stays
        folder.mkdir(parents=True)
        for name, data in content.items():
            (folder / name).write_bytes(data)
        print(f"{folder.relative_to(ROOT).as_posix()}: {len(content)} files of {v}")


def check(tag=None):
    ours, theirs = version(), upstream()["version"]
    wrong = []

    def same(where, found, wanted):
        if found != wanted:
            wrong.append(f"{where} says {found}, not {wanted}")

    def first(path, pattern):
        found = re.search(pattern, text(path))
        return found[1] if found else "nothing"

    if not re.fullmatch(re.escape(theirs) + r"-pengvin\.[1-9][0-9]*", ours):
        wrong.append(f"Cargo.toml says {ours}, not {theirs}-pengvin.<number>")
    lock = tomllib.loads(text("Cargo.lock"))["package"]
    same("Cargo.lock", next(p["version"] for p in lock if p["name"] == "real-garages-vi"), ours)
    same("mod.toml", tomllib.loads(text("mod.toml"))["version"], ours)
    same("port/entry.cpp", first("port/entry.cpp", r'fill_info\(info, "real-garages-vi", "([^"]+)"'), theirs)
    same("src/phone/app.rs", first("src/phone/app.rs", r'VERSION: &str = "([^"]+)"'), theirs)
    same("README.md", first("README.md", r"\(currently at ([0-9.]+[0-9])"), theirs)
    if tag is not None:
        same("the tag", tag, f"v{ours}")
        if NOT_READY in text("README.md"):
            wrong.append(f'README.md still says "{NOT_READY}"')
    if wrong:
        sys.exit("\n".join(wrong))
    print(f"{ours} everywhere")


def make_zip():
    library = ROOT / "target/release" / LIBRARY
    if not library.is_file():
        sys.exit(f"{library} is missing: cargo build --release --locked")
    if not all(p.is_file() for p in [LIB / "real_garages_core.luau", LANG / "en.json", LOTS / "oceanbeach.jpg"]):
        sys.exit("scripts/lib, the languages or the lots are missing: python3 tools/release.py lib")
    files = {LIBRARY: library, "LICENSE-pengvin-mod.txt": ROOT / "sdk/pengvin-mod/LICENSE"}
    for path in [ROOT / "mod.toml", ROOT / "README.md", *ROOT.glob("LICENSE*"), *(ROOT / "scripts").rglob("*")]:
        if path.is_file():
            files[path.relative_to(ROOT).as_posix()] = path
    out = ROOT / "dist" / f"real-garages-vi-{version()}-linux-x86_64.zip"
    out.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in sorted(files):
            # no time or owner of the machine that made it
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if name == LIBRARY else 0o100644) << 16
            entry.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(entry, files[name].read_bytes())
    data = out.read_bytes()
    print(f"{out.name}: {len(files)} files\nsize {len(data)}\nsha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["lib"]:
            fetch_lib()
        case ["check"]:
            check()
        case ["check", tag]:
            check(tag)
        case ["zip"]:
            make_zip()
        case _:
            sys.exit(__doc__)
