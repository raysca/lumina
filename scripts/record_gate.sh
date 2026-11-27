#!/usr/bin/env bash
# Records the result of a signing gate into release-gates.json.
#
# Each job that owns a signing decision calls this when it knows the answer, so
# the publish job reads one file instead of re-deriving step outcomes.
#
# Usage: record_gate.sh <gates.json> <gate-name> <true|false> [reason]
#
# gate-name is one of the signing gates: macos_signed, macos_notarized,
# linux_signed, manifest_signed. A false value also appends the reason to the
# file's `skipped` list when one is given, so the summary says why.
set -euo pipefail

GATES="${1:?usage: record_gate.sh <gates.json> <gate> <true|false> [reason]}"
NAME="${2:?missing gate name}"
VALUE="${3:?missing true/false}"
REASON="${4:-}"

case "$NAME" in
    macos_signed|macos_notarized|linux_signed|manifest_signed) ;;
    *) echo "record_gate: unknown gate '$NAME'" >&2; exit 2 ;;
esac
case "$VALUE" in
    true|false) ;;
    *) echo "record_gate: value must be true or false, got '$VALUE'" >&2; exit 2 ;;
esac
[[ -f "$GATES" ]] || { echo "record_gate: no file at $GATES" >&2; exit 2; }
command -v jq >/dev/null || { echo "record_gate: jq is required" >&2; exit 2; }

tmp="$(mktemp "${GATES}.XXXXXX")"
# Only add a reason line for a false gate; a true gate needs none.
if [[ "$VALUE" == "false" && -n "$REASON" ]]; then
    # Append the reason, dropping an earlier duplicate so a re-run does not
    # repeat itself, while keeping the order reasons were added in.
    jq --arg n "$NAME" --argjson v "$VALUE" --arg r "$NAME: $REASON" \
        '.gates[$n] = $v
         | .skipped = ((.skipped // []) | map(select(. != $r)) + [$r])' \
        "$GATES" > "$tmp"
else
    jq --arg n "$NAME" --argjson v "$VALUE" \
        '.gates[$n] = $v' "$GATES" > "$tmp"
fi
mv "$tmp" "$GATES"
echo "recorded $NAME=$VALUE"