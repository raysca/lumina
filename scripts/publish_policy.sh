#!/usr/bin/env bash
# Decides whether a release may be published automatically.
#
# Reads release-gates.json (written by release_gates.sh and completed by
# record_gate.sh) and prints one word to stdout:
#
#   publish            every gate holds; create a normal release
#   draft              degraded; leave a draft for a human to review
#   draft-prerelease   degraded because macOS is ad-hoc or signed-only; leave a
#                      pre-release draft (RELEASING.md's preview rules)
#
# Exit code is 0 for publish, 1 for either draft kind, so a workflow step can
# branch on it with `if` as well as reading the word.
#
# Usage: publish_policy.sh <release-gates.json>
set -euo pipefail

GATES_JSON="${1:?usage: publish_policy.sh <release-gates.json>}"
[[ -f "$GATES_JSON" ]] || { echo "publish_policy: no file at $GATES_JSON" >&2; exit 2; }
command -v jq >/dev/null || { echo "publish_policy: jq is required" >&2; exit 2; }

# A valid gates file with every relevant boolean true is publishable. The
# macos_signed/macos_notarized pair decides whether an otherwise-valid release
# may go out normally or must stay a preview.
verdict="$(jq -r '
    .gates as $g
    | ([ $g.version_match, $g.tag_plain_semver, $g.on_main, $g.ci_green,
         $g.tag_is_new, $g.linux_signed, $g.manifest_signed ] | all)
    | . as $core
    | if $core and $g.macos_signed and $g.macos_notarized then "publish"
      elif $core and ($g.macos_signed and $g.macos_notarized | not) then "draft-prerelease"
      else "draft"
      end
' "$GATES_JSON")"

# A dry run never publishes.
if [[ "$(jq -r '.dry_run' "$GATES_JSON")" == "true" ]]; then
    verdict="draft"
fi

echo "$verdict"
[[ "$verdict" == "publish" ]]