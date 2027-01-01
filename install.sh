#!/usr/bin/env bash
# Puts Lakerek on Linux or a Mac, with everything it needs:
#   curl -fsSL https://raw.githubusercontent.com/Itihaas-Sarthi/lakerek/main/install.sh | bash
# It lives in ~/.lakerek, and the word  lakerek  works in every new terminal. Run the same line again to get the newest one.
#   bash install.sh /some/other/folder     puts it there
#   bash install.sh --remove               takes it away again (Rust stays)
set -e
say() { printf '%s\n' "$*"; }
stop() { printf '\n%s\n' "$*" >&2; exit 1; }

get_building_tools() {
  if [ "$(uname -s)" = Darwin ]; then
    xcode-select -p > /dev/null 2>&1 && return
    say "Your Mac needs Apple's building tools. A window opens: press Install. This goes on by itself when that's done."
    xcode-select --install > /dev/null 2>&1 || true
    for _ in $(seq 360); do xcode-select -p > /dev/null 2>&1 && return; sleep 5; done
    stop "The building tools aren't there yet. When they are, run this again."
  fi
  command -v cc > /dev/null && return
  say "Getting building tools. Your computer may ask for your password."
  local su=""; [ "$(id -u)" = 0 ] || su=sudo
  if command -v apt-get > /dev/null; then $su apt-get update -qq < /dev/null && $su apt-get install -y -qq build-essential < /dev/null > /dev/null
  elif command -v dnf > /dev/null; then $su dnf install -y -q gcc < /dev/null > /dev/null
  elif command -v pacman > /dev/null; then $su pacman -S --noconfirm --needed gcc < /dev/null > /dev/null
  elif command -v zypper > /dev/null; then $su zypper -q -n install gcc < /dev/null > /dev/null
  elif command -v apk > /dev/null; then $su apk add -q build-base < /dev/null
  fi
  command -v cc > /dev/null || stop "I couldn't get the building tools. Put  gcc  on this computer, then run this again."
}

main() {
  local to=$HOME/.lakerek bin=$HOME/.local/bin from="" tmp
  if [ "$1" = --remove ]; then
    to=${2:-$to}
    # only a folder that this file made
    [ -f "$to/.made-by-install" ] || stop "There's no Lakerek in $to."
    rm -rf "$to"; if grep -qsF "$to/lakerek" "$bin/lakerek"; then rm "$bin/lakerek"; fi
    say "Lakerek is gone from $to. Your own programs are still there."; return
  fi
  [ -n "$1" ] && to=$1
  case "$to" in /*) ;; *) to=$PWD/$to;; esac
  if [ -e "$to" ] && [ ! -f "$to/.made-by-install" ]; then stop "$to is already there, and it isn't mine. Pick another folder: bash install.sh /some/folder"; fi
  tmp=$(mktemp -d); trap "rm -rf '$tmp'" EXIT

  # the source: next to this file, or from GitHub
  if [ -n "${BASH_SOURCE[0]}" ] && [ -f "$(dirname "${BASH_SOURCE[0]}")/compiler/Cargo.toml" ]; then from=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
  else
    say "Getting Lakerek..."
    mkdir "$tmp/src"; curl -fsSL "https://codeload.github.com/Itihaas-Sarthi/lakerek/tar.gz/refs/heads/${LAKEREK_BRANCH:-main}" | tar -xz -C "$tmp/src" --strip-components 1 || stop "I couldn't get Lakerek. Is this computer online?"
    from=$tmp/src
  fi
  get_building_tools
  export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin"
  if ! cargo --version > /dev/null 2>&1; then
    say "Getting Rust, which Lakerek uses to make fast programs..."
    curl -fsSL https://sh.rustup.rs -o "$tmp/rustup.sh" && sh "$tmp/rustup.sh" -y -q --profile minimal < /dev/null > "$tmp/rust.txt" 2>&1 || { tail -5 "$tmp/rust.txt"; stop "I couldn't get Rust. Get it at https://rustup.rs , then run this again."; }
  fi
  say "Building Lakerek. This takes a minute or two..."
  (cd "$from/compiler" && CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_TARGET_DIR="$tmp/target" cargo build --release --quiet < /dev/null > "$tmp/build.txt" 2>&1) || { tail -20 "$tmp/build.txt"; stop "Lakerek didn't build. The lines above say why."; }

  rm -rf "$to.new"; mkdir -p "$to.new"
  cp "$tmp/target/release/lakerek" "$to.new/lakerek"
  (cd "$from" && for f in packages examples vscode/lakerek.vsix install.sh README.md TUTORIAL.md WORDS.md CHANGELOG.md LICENSE NOTICE docs-*.md; do
    if [ -e "$f" ]; then cp -R "$f" "$to.new/"; fi
  done)
  touch "$to.new/.made-by-install"
  # packages you got yourself stay
  if [ -d "$to/packages" ]; then for f in "$to"/packages/*; do if [ -e "$f" ] && [ ! -e "$to.new/packages/$(basename "$f")" ]; then cp -R "$f" "$to.new/packages/"; fi; done; fi
  rm -rf "$to"; mv "$to.new" "$to"
  mkdir -p "$bin"; printf '#!/bin/sh\nexec "%s" "$@"\n' "$to/lakerek" > "$bin/lakerek"; chmod +x "$bin/lakerek"

  # does it make a program that runs?
  printf 'print("works")\n' > "$tmp/try.lak"
  [ "$(LAKEREK_NO_ASK=1 "$bin/lakerek" run "$tmp/try.lak" < /dev/null 2> "$tmp/try.txt")" = works ] || { cat "$tmp/try.txt"; stop "Lakerek is there, but it couldn't make a program. The lines above say why."; }

  # the word  lakerek  in every new terminal
  local new="" f rc
  case ":$PATH:" in *":$bin:"*) ;; *)
    new=1
    case "${SHELL##*/}" in
      zsh) rc="$HOME/.zshrc";;
      fish) rc="$HOME/.config/fish/config.fish"; mkdir -p "$HOME/.config/fish";;
      *) rc="$HOME/.bashrc"; [ "$(uname -s)" = Darwin ] && rc="$HOME/.bash_profile";;
    esac
    grep -qsF "# lakerek" "$rc" || printf '\nexport PATH="%s:$PATH" # lakerek\n' "$bin" >> "$rc";;
  esac

  # colours and help in VS Code
  for f in code cursor codium "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code" "/Applications/Cursor.app/Contents/Resources/app/bin/cursor"; do
    if command -v "$f" > /dev/null 2>&1 && "$f" --install-extension "$to/lakerek.vsix" --force > /dev/null 2>&1 < /dev/null; then say "Added Lakerek to ${f##*/}."; fi
  done
  say ""; say "Done! $("$to/lakerek" version 2> /dev/null | head -1) is ready."
  [ -n "$new" ] && say "Open a new terminal, then type:" || say "Now type:"
  say "  lakerek play"
}
main "$@"
