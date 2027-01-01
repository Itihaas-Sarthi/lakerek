#!/usr/bin/env bash
# Tests everything for code editors: the helper, the debugger and the VS Code extension. It needs node.
#   bash tests/editor/all.sh        (LAK=path/to/lakerek to test another one)
cd "$(dirname "$0")" || exit 1
if [ -n "$LAK" ]; then case "$LAK" in /*|?:*) ;; *) LAK="$OLDPWD/$LAK";; esac; export LAK; fi
bad=0
for t in lsp extension debugger; do echo "== $t"; node $t.mjs || bad=1; done
exit $bad
