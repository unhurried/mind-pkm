#!/usr/bin/env bash
# Shows the GitHub Actions runs of a commit (by default HEAD) - for a push to
# main, the Release workflow, the only CI that runs the Windows checks then -
# and for a failed job its failed steps and its log up to the first error.
#
#   tools/ci-status.sh [--wait] [COMMIT]
#
# --wait waits until the commit has runs and all of them have finished (at most
# MIND_PKM_CI_WAIT_MINUTES, default 60). Exit status: 0 when every run
# succeeded, 1 when one failed, 3 while runs are missing or unfinished.
# Uses only the REST API through `gh api`, which cloud sessions allow.
set -euo pipefail

wait=false
if [ "${1:-}" = --wait ]; then wait=true; shift; fi
sha=$(git rev-parse "${1:-HEAD}^{commit}")
repo=${GH_REPO:-$(git remote get-url origin | sed -E 's#^.*github\.com[:/]##; s#^.*/git/##; s#\.git$##')}

runs() {
  gh api "repos/$repo/actions/runs?head_sha=$sha&per_page=50" \
    --jq '.workflow_runs[] | [.id, .name, .status, (.conclusion // "-"), .html_url] | @tsv'
}

deadline=$(( $(date +%s) + ${MIND_PKM_CI_WAIT_MINUTES:-60} * 60 ))
while :; do
  list=$(runs)
  pending=$(printf '%s\n' "$list" | awk -F'\t' 'NF && $3 != "completed"' | wc -l)
  if ! $wait || { [ -n "$list" ] && [ "$pending" -eq 0 ]; } || [ "$(date +%s)" -ge "$deadline" ]; then break; fi
  sleep 30
done

echo "Runs of $sha in $repo:"
if [ -z "$list" ]; then
  echo "  none yet"
  exit 3
fi
printf '%s\n' "$list" | awk -F'\t' '{ printf "  %s: %s %s %s\n", $2, $3, $4, $5 }'

status=0
while IFS=$'\t' read -r id name state conclusion _; do
  if [ "$state" != completed ]; then
    status=3
  elif [ "$conclusion" != success ] && [ "$conclusion" != skipped ]; then
    status=1
    gh api "repos/$repo/actions/runs/$id/jobs" \
      --jq '.jobs[] | select(.conclusion == "failure") | [.id, .name, ([.steps[] | select(.conclusion == "failure") | .name] | join(", "))] | @tsv' |
      while IFS=$'\t' read -r job job_name steps; do
        echo
        echo "$name / $job_name failed in: $steps. Its log up to the first error:"
        # Without the timestamps and the cleanup steps after the error, long
        # lines (environment dumps) cut short.
        gh api "repos/$repo/actions/jobs/$job/logs" | cut -c 30-330 |
          awk '{ last[NR % 40] = $0 } /^##\[error\]/ { for (i = NR - 39; i <= NR; i++) if (i > 0) print last[i % 40]; found = 1; exit }
               END { if (!found) for (i = NR - 39; i <= NR; i++) if (i > 0) print last[i % 40] }' || true
      done || true
  fi
done <<< "$list"
exit "$status"
