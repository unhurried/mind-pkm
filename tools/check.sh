#!/usr/bin/env bash
# The checks of Mind PKM, for CI and local development alike.
#
#   tools/check.sh                  all checks
#   tools/check.sh --fast           the same without the app::perf tests, which
#                                   take nearly all of the test time (for use
#                                   while iterating)
#   tools/check.sh --unless-passed  skip the checks if a full run already passed
#                                   for exactly the files there are now
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
mode=full
while [ $# -gt 0 ]; do
  case $1 in
    --fast) mode=fast ;;
    --unless-passed) mode=unless-passed ;;
    *) echo "usage: tools/check.sh [--fast | --unless-passed]" >&2; exit 2 ;;
  esac
  shift
done

# A hash of the files in the working tree (tracked and untracked, without the
# ignored ones), the same for the same contents whatever is committed.
tree_hash() {
  local index
  index=$(mktemp)
  cp "$(git rev-parse --git-path index)" "$index" 2>/dev/null || true
  GIT_INDEX_FILE=$index git add -A >/dev/null 2>&1 && GIT_INDEX_FILE=$index git write-tree
  rm -f "$index"
}
stamp="${CARGO_TARGET_DIR:-target}/check-passed"

if [ "$mode" = unless-passed ]; then
  if [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$(tree_hash)" ]; then
    echo "check: a full run already passed for these files" >&2
    exit 0
  fi
  mode=full
fi

python=python
python -c 'import sys; sys.exit(sys.version_info < (3, 11))' 2>/dev/null || python=python3
tools=(cargo "$python")
if [ -d openspec ]; then tools+=(openspec); fi
for tool in "${tools[@]}"; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "check: $tool is not installed" >&2
    exit 1
  fi
done

step() {
  local name=$1 status=0
  shift
  if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::group::$name"; else echo "== $name" >&2; fi
  "$@" || status=$?
  if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::endgroup::"; fi
  if [ "$status" -ne 0 ]; then
    echo "check: $name failed" >&2
    exit 1
  fi
}

# What a full run checks, remembered for --unless-passed if nothing changed
# while it ran (not in CI, where it would not be used).
checked=
if [ "$mode" = full ] && [ -z "${GITHUB_ACTIONS:-}" ]; then checked=$(tree_hash) || checked=; fi

# No __pycache__ left in the tree (it would also change what --unless-passed sees).
export OPENSPEC_TELEMETRY=0 PYTHONDONTWRITEBYTECODE=1
step "License review fingerprint" "$python" tools/check_licenses.py
step "Release script tests" "$python" .github/scripts/test_release.py
if [ -f tools/test_publish.py ]; then step "Publish script tests" "$python" tools/test_publish.py; fi
if [ -d openspec ]; then step "OpenSpec validation" openspec validate --all --strict; fi
step "Formatting" cargo fmt --check
step "Clippy" cargo clippy --all-targets --locked -- -D warnings
if [ "$mode" = fast ]; then
  step "Tests (without app::perf)" cargo test --locked -q -- --skip app::perf
  echo "check: passed (fast: the app::perf tests were skipped)" >&2
else
  step "Tests" cargo test --locked -q
  if [ -n "$checked" ] && [ "$(tree_hash)" = "$checked" ]; then
    mkdir -p "$(dirname "$stamp")"
    echo "$checked" > "$stamp"
  fi
  echo "check: passed" >&2
fi
