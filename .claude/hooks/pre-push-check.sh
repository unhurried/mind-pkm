#!/bin/bash
# PreToolUse hook for Bash: before a `git push`, runs the checks CI runs
# (tools/check.sh), so that a failing commit is stopped here instead of in the
# Release workflow on main. A full run that already passed for the same files
# is not repeated. Exit status 2 blocks the push and hands stderr to Claude.
set -euo pipefail

input=$(cat)
# Most commands are no push: decide those without starting Python.
case $input in *push*) ;; *) exit 0 ;; esac

python=
for candidate in python3 python; do
  if "$candidate" -c '' >/dev/null 2>&1; then python=$candidate; break; fi
done
if [ -n "$python" ]; then
  printf '%s' "$input" | PYTHONDONTWRITEBYTECODE=1 "$python" "$(dirname "$0")/git_push.py" || exit 0
else
  case $input in *'git push'*|*'git -C '*' push'*) ;; *) exit 0 ;; esac
fi

cd "${CLAUDE_PROJECT_DIR:-$(dirname "$0")/../..}"

# A hook doesn't get the PATH that session-start.sh puts in CLAUDE_ENV_FILE for
# the Bash tool: add mise's shims (openspec, node) here, as that does.
export PATH="$PATH:$HOME/.local/bin:$HOME/.local/share/mise/shims"
export OPENSPEC_TELEMETRY=0

if ! git diff --quiet HEAD --; then
  echo "Blocked: tracked files have uncommitted changes, so the checks would not test what is pushed. Commit or stash them, then push again." >&2
  exit 2
fi

log="${CARGO_TARGET_DIR:-target}/pre-push-check.log"
mkdir -p "$(dirname "$log")"
if ! bash tools/check.sh --unless-passed >"$log" 2>&1; then
  {
    echo "Blocked: tools/check.sh failed, so this push would fail CI (the Release workflow on main). Fix the cause and push again. The end of $log:"
    tail -n 60 "$log"
  } >&2
  exit 2
fi
