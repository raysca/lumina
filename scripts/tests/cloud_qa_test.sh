#!/usr/bin/env bash
# Runs `cloud_qa_linux.sh up` against stub hcloud/gh/ssh/scp: it must reach
# "Ready" with a password, and its timer must delete the server by ID,
# retrying when the first try fails, even when setup fails.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-cloud-qa-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
mkdir "$WORK/bin"
export WORK

cat >"$WORK/bin/hcloud" <<'EOF'
#!/usr/bin/env bash
case "$1 $2" in
    "context active") echo test ;;
    "server create") exit "${CREATE_EXIT:-0}" ;;
    "server describe") echo 4242 ;;
    "server ip") echo 192.0.2.1 ;;
    "server delete")
        echo "$HCLOUD_CONTEXT $3" >>"$WORK/deletes"
        (($(wc -l <"$WORK/deletes") > 1)) || { echo "network is down" >&2; exit 1; } ;;
esac
EOF
cat >"$WORK/bin/gh" <<'EOF'
#!/usr/bin/env bash
if [[ "$2" == list ]]; then echo 1; else mkdir -p "${!#}" && touch "${!#}/lumina.deb"; fi
EOF
printf '#!/usr/bin/env bash\n' | tee "$WORK/bin/ssh" >"$WORK/bin/sleep"
printf '#!/usr/bin/env bash\nexit "${SCP_EXIT:-0}"\n' >"$WORK/bin/scp"
chmod +x "$WORK/bin/"*

unset HCLOUD_TOKEN HCLOUD_CONTEXT
run_up() {
    rm -f "$WORK/deletes"
    PATH="$WORK/bin:$PATH" TMPDIR="$WORK" HCLOUD_SSH_KEY=k LUMINA_QA_HOURS="$1" \
        "$ROOT_DIR/scripts/cloud_qa_linux.sh" up 2>&1
}
expect_deleted() {
    for _ in $(seq 50); do
        [[ "$(cat "$WORK/deletes" 2>/dev/null)" == $'test 4242\ntest 4242' ]] && return
        sleep 0.1
    done
    echo "FAIL $1: the timer did not retry and delete server 4242" >&2
    exit 1
}

out="$(run_up 0)" || { echo "FAIL up exited $?: $out" >&2; exit 1; }
grep -Eq 'password: [0-9a-f]{20}$' <<<"$out" || { echo "FAIL no password: $out" >&2; exit 1; }
expect_deleted "after a good setup"

if SCP_EXIT=1 run_up 0 >/dev/null; then echo "FAIL a failed copy must fail up" >&2; exit 1; fi
expect_deleted "after a failed setup"

if out="$(CREATE_EXIT=1 run_up 0)"; then echo "FAIL a failed create must fail up" >&2; exit 1; fi
grep -q 'hcloud server list' <<<"$out" || { echo "FAIL no billing warning: $out" >&2; exit 1; }

if run_up 1.5 >/dev/null; then echo "FAIL 1.5 hours must be refused" >&2; exit 1; fi
echo "ok   cloud QA script"
