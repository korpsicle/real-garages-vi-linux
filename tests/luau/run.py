#!/usr/bin/env python3
"""Checks that the mod's scripts compile, and runs the *_spec.luau files beside this one.

    python3 tests/luau/run.py [folder with luau and luau-compile]

Needs Luau's own programs, luau and luau-compile (https://github.com/luau-lang/luau/releases), on the PATH or in that folder.
scripts/lib comes from Real Garages VI (tools/release.py lib): checked too when it's there.
"""
import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
SCRIPTS = HERE.parents[1] / 'scripts'


def quoted(text):
    """A Luau long string that holds exactly this text."""
    level = 0
    while ']' + '=' * level + ']' in text or text.endswith(']' + '=' * level):
        level += 1
    return '[' + '=' * level + '[\n' + text + ']' + '=' * level + ']'


def main():
    where = str(pathlib.Path(sys.argv[1]).resolve()) if len(sys.argv) > 1 else None
    luau, compiler = shutil.which('luau', path=where), shutil.which('luau-compile', path=where)
    if not luau or not compiler:
        sys.exit("luau and luau-compile weren't found: put them on the PATH, or give their folder")
    bad = 0
    scripts = sorted(SCRIPTS.rglob('*.luau'))
    for script in scripts:
        r = subprocess.run([compiler, '--null', script], capture_output=True, text=True, encoding='utf-8')
        if r.returncode:
            bad += 1
            print(r.stdout + r.stderr)
    print(f'{len(scripts) - bad} of {len(scripts)} scripts compile')
    # luau has no way to read a file, so the entry scripts are written in front of the spec for its load_file(name): the line
    # numbers in a spec's error count them too
    files = ''.join(f'files["{p.name}"] = {quoted(p.read_text(encoding="utf-8"))}\n' for p in SCRIPTS.glob('*.luau'))
    load = ('local files = {}\n' + files + 'local function load_file(name)\n'
            '\tif not files[name] then return nil, "no file " .. name end\n\treturn loadstring(files[name], "=" .. name)\nend\n')
    for spec in sorted(HERE.glob('*_spec.luau')):
        with tempfile.TemporaryDirectory() as folder:
            whole = pathlib.Path(folder, spec.name)
            whole.write_text(load + spec.read_text(encoding='utf-8'), encoding='utf-8', newline='\n')
            r = subprocess.run([luau, whole], capture_output=True, text=True, encoding='utf-8')
        print((r.stdout + r.stderr).strip() or f'{spec.name}: nothing said')
        bad += r.returncode != 0
    sys.exit(bad != 0)


if __name__ == '__main__':
    main()
