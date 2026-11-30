#!/usr/bin/env bash
# Merges the signing gates recorded by separate jobs into one gates file.
#
# Each build job downloads the preflight gates, records its own signing gate
# (record_gate.sh) and uploads the result under its platform name. The manifest
# and publish jobs must combine them, or a gate recorded by one job is lost
# before the publish decision (for example macOS signing discarded in favour of
# the Linux copy).
#
# Usage: merge_gates.sh <output.json> <input.json>...
#
# The identity fields (version, tag, commit, ...) come from the first input,
# which must be the preflight result. For booleans, true wins: a gate a job
# recorded as true is never lowered by a copy that did not observe it (a job
# only ever uploads its own gates, so a false in one file means that job did not
# see it pass, not that it failed). The skipped list is the union, in order.
set -euo pipefail

OUT="${1:?usage: merge_gates.sh <output.json> <input.json>...}"
shift
[[ $# -gt 0 ]] || { echo "merge_gates: need at least one input" >&2; exit 2; }

for f in "$@"; do
    [[ -f "$f" ]] || { echo "merge_gates: no file at $f" >&2; exit 2; }
done
command -v jq >/dev/null || { echo "merge_gates: jq is required" >&2; exit 2; }

mkdir -p "$(dirname "$OUT")"
tmp_out="$(mktemp "$(dirname "$OUT")/.merge-gates.XXXXXX")"
trap 'rm -f "$tmp_out"' EXIT

# jq merges: later files override scalar gates only upward (true wins), and
# skipped entries are concatenated then de-duplicated keeping first order.
jq -s '
    . as $files
    | ($files[0]) as $base
    | reduce $files[] as $f (
        $base;
        .gates = (
            .gates as $g
            | $f.gates as $h
            | reduce ($h | keys[]) as $k (
                $g;
                .[$k] = (([$g[$k], $h[$k]] | map(select(. == true)) | length) > 0)
            )
        )
        | .skipped = ((.skipped // []) + ($f.skipped // []) | reduce .[] as $s ([]; if index($s) then . else . + [$s] end))
      )
' "$@" > "$tmp_out"
mv "$tmp_out" "$OUT"

echo "merged $(($#)) gate files into $OUT"
jq -c '.gates' "$OUT"