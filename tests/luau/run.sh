#!/bin/sh
# Compiles the mod's scripts and runs the specs beside this file, with the Luau sources in vise/third_party/luau and the
# Contractor's runner. Needs a C++17 compiler. The runner is kept in $1 (default: a temporary folder).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mod=$(cd "$here/../.." && pwd)
luau=$mod/../vise/third_party/luau
runner=$mod/../the-contractor/tests/luau/runner.cpp
if [ $# -gt 0 ]; then mkdir -p "$1"; out=$(cd "$1" && pwd); else out=$(mktemp -d); trap 'rm -rf "$out"' EXIT; fi
if [ ! -x "$out/runner" ] || [ "$runner" -nt "$out/runner" ]; then
	(cd "$out" && ls "$luau"/Common/src/*.cpp "$luau"/Ast/src/*.cpp "$luau"/Bytecode/src/*.cpp "$luau"/Compiler/src/*.cpp \
		"$luau"/VM/src/*.cpp "$runner" | xargs -P "$(nproc)" -n 1 "${CXX:-c++}" -std=c++17 -O1 -w -c \
		-I"$luau/Common/include" -I"$luau/Ast/include" -I"$luau/Bytecode/include" -I"$luau/Compiler/include" \
		-I"$luau/VM/include" -I"$luau/VM/src")
	"${CXX:-c++}" "$out"/*.o -o "$out/runner"
fi
# scripts/lib comes with the installed mod (README.md): checked when it's there
"$out/runner" check $(find "$mod/scripts" -name '*.luau')
bad=0
for spec in "$here"/*_spec.luau; do
	"$out/runner" run "$mod/scripts" "$spec" || bad=1
done
exit $bad
