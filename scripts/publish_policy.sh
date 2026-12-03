#!/usr/bin/env bash
# Decides whether a release may be published automatically.
#
# Reads release-gates.json (written by release_gates.sh and completed by
# record_gate.sh) and prints one word to stdout:
#
#   publish   every core gate holds; create a normal release, marked latest
#   draft     a core gate failed or is missing, or this is a dry run; leave a
#             draft for a human to review
#
# A pushed tag is the maintainer saying the build is ready, so macOS signing
# and notarization do not decide this: they only shape the release notes (an
# un-notarized build's notes carry the Gatekeeper steps). What does decide it
# is whether any installed copy could take the update (a signed manifest) and
# the core release gates.
#
# Exit code is 0 for publish, 1 for draft, so a workflow step can branch on it
# with `if` as well as reading the word.
#
# Usage: publish_policy.sh <release-gates.json>
set -euo pipefail

GATES_JSON="${1:?usage: publish_policy.sh <release-gates.json>}"
[[ -f "$GATES_JSON" ]] || { echo "publish_policy: no file at $GATES_JSON" >&2; exit 2; }
command -v jq >/dev/null || { echo "publish_policy: jq is required" >&2; exit 2; }

# Every core gate must be present and true; a missing key reads as null, which
# fails `all`.
verdict="$(jq -r '
    .gates as $g
    | if ([ $g.version_match, $g.tag_plain_semver, $g.on_main, $g.ci_green,
            $g.tag_is_new, $g.linux_signed, $g.manifest_signed ] | all)
      then "publish" else "draft" end
' "$GATES_JSON")"

# A dry run never publishes.
if [[ "$(jq -r '.dry_run' "$GATES_JSON")" == "true" ]]; then
    verdict="draft"
fi

echo "$verdict"
[[ "$verdict" == "publish" ]]