#!/usr/bin/env bash
# Puts Lakerek on Linux or a Mac.     bash install.sh
# It builds Lakerek, keeps it in ~/.lakerek, and makes the word  lakerek  work in a terminal.
#   bash install.sh /some/other/folder     puts it there
#   bash install.sh --remove               takes it away again
set -e
cd "$(dirname "$0")"
say() { printf '%s\n' "$*"; }
to=$HOME/.lakerek; bin=$HOME/.local/bin
if [ "$1" = --remove ]; then
  to=${2:-$to}
  # only a folder that this file made
  [ -f "$to/.made-by-install" ] || { say "There's no Lakerek in $to."; exit 1; }
  rm -rf "$to"; grep -qsF "$to/lakerek" "$bin/lakerek" && rm "$bin/lakerek" || true
  say "Lakerek is gone from $to. Your own programs are still there."; exit 0
fi
[ -n "$1" ] && to=$1
case "$to" in /*) ;; *) to=$PWD/$to;; esac
if [ -e "$to" ] && [ ! -f "$to/.made-by-install" ]; then say "$to is already there, and it isn't mine. Pick another folder: bash install.sh /some/folder"; exit 1; fi
if ! command -v cargo > /dev/null; then
  say "Lakerek needs Rust to make fast programs. Get it at https://rustup.rs , open a new terminal, and run this again."; exit 1
fi
if ! command -v cc > /dev/null; then
  [ "$(uname -s)" = Darwin ] && say "Your Mac needs its building tools first:  xcode-select --install" || say "This computer needs its building tools first, like:  sudo apt install build-essential"
  exit 1
fi
say "Building Lakerek. The first time takes a minute or two."
(cd compiler && cargo build --release --quiet)
out=${CARGO_TARGET_DIR:-compiler/target}/release/lakerek
new=$to.new; rm -rf "$new"; mkdir -p "$new"
cp "$out" "$new/lakerek"
for f in packages examples README.md TUTORIAL.md WORDS.md CHANGELOG.md docs-*.md; do [ -e "$f" ] && cp -R "$f" "$new/"; done
touch "$new/.made-by-install"
rm -rf "$to"; mv "$new" "$to"
mkdir -p "$bin"; printf '#!/bin/sh\nexec "%s" "$@"\n' "$to/lakerek" > "$bin/lakerek"; chmod +x "$bin/lakerek"
say "Done. $("$to/lakerek" version 2>/dev/null | head -1) is in $to."
case ":$PATH:" in *":$bin:"*) say "Try it:  lakerek run $to/examples/hello.lak";; *)
  say "One more step, so the word lakerek works everywhere. Put this line in ~/.bashrc or ~/.zshrc and open a new terminal:"
  say "  export PATH=\"$bin:\$PATH\"";; esac
