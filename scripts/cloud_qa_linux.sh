#!/usr/bin/env bash
# A throwaway x86_64 Ubuntu 24.04 desktop on Hetzner Cloud for the manual
# Linux QA pass (docs/linux-release-qa.md), with the amd64 .deb from the
# latest green CI run on main installed.
#
#   scripts/cloud_qa_linux.sh up      create it, install Lumina, print how to connect
#   scripts/cloud_qa_linux.sh connect open the SSH tunnel for Remote Desktop
#   scripts/cloud_qa_linux.sh down    delete it (billing stops)
#
# A background timer on this computer also deletes the server LUMINA_QA_HOURS
# (default 4) after it was created, or when the computer next wakes. It does
# not survive a restart, so still run `down` when finished.
#
# Needs: hcloud (logged in: `hcloud context create lumina`), gh (logged in),
# and an SSH key uploaded to Hetzner, named by HCLOUD_SSH_KEY.
# The desktop is XFCE over xrdp, reached only through an SSH tunnel: the
# firewall allows SSH alone. No GPU, so Lumina renders in software (Mesa
# lavapipe): check behaviour, not speed. GNOME, Wayland and sound are for
# the local VM pass.
# ponytail: Hetzner only; add another provider if one is ever needed.
set -euo pipefail

NAME="${LUMINA_QA_NAME:-lumina-qa}"
TYPE="${LUMINA_QA_TYPE:-cpx32}"            # 4 vCPU, 8 GB, x86_64
LOCATION="${LUMINA_QA_LOCATION:-fsn1}"
HOURS="${LUMINA_QA_HOURS:-4}"
LOCAL_PORT="${LUMINA_QA_RDP_PORT:-13389}"
STATE_DIR="${TMPDIR:-/tmp}/lumina-qa"

need() { command -v "$1" >/dev/null || { echo "Missing $1: $2" >&2; exit 1; }; }

ip_of() { hcloud server ip "$NAME"; }

ssh_root() {
    ssh -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile="$STATE_DIR/known_hosts" \
        "root@$(ip_of)" "$@"
}

# Deletes server $1 once the clock passes $2 (epoch seconds). Wall-clock, so
# time asleep counts; by ID, so a later server with the same name is safe.
# Retries until the server is gone: the network may be down on wake.
delete_later() {
    local id="$1" deadline="$2" out
    while (($(date +%s) < deadline)); do sleep 60; done
    until out="$(hcloud server delete "$id" 2>&1)" || [[ "$out" == *"not found"* ]]; do
        sleep 60
    done
}

up() {
    need hcloud "brew install hcloud"
    need gh "brew install gh"
    : "${HCLOUD_SSH_KEY:?set HCLOUD_SSH_KEY to the name of your SSH key in Hetzner}"
    [[ "$HOURS" =~ ^[0-9]+$ ]] || { echo "LUMINA_QA_HOURS must be a whole number" >&2; exit 1; }
    mkdir -p "$STATE_DIR"

    # The package first: no server is billed if there is nothing to test.
    local run
    run="$(gh run list --repo raysca/lumina --workflow ci.yml --branch main \
        --status success --limit 1 --json databaseId --jq '.[0].databaseId')"
    [[ -n "$run" ]] || { echo "No green CI run on main" >&2; exit 1; }
    rm -rf "$STATE_DIR/deb"
    gh run download "$run" --repo raysca/lumina -n lumina-linux-amd64-unsigned -D "$STATE_DIR/deb"
    local deb
    deb="$(find "$STATE_DIR/deb" -name '*.deb' | head -1)"
    [[ -n "$deb" ]] || { echo "CI run $run has no .deb" >&2; exit 1; }
    echo "Package from CI run $run: $(basename "$deb")"

    local password
    password="$(openssl rand -hex 10)"
    cat >"$STATE_DIR/cloud-init.yml" <<EOF
#cloud-config
package_update: true
packages: [xfce4, xfce4-terminal, xrdp, dbus-x11, mesa-vulkan-drivers, ufw]
users:
  - default
  - name: qa
    shell: /bin/bash
    groups: [sudo]
    lock_passwd: false
    plain_text_passwd: "$password"
runcmd:
  - echo xfce4-session > /home/qa/.xsession && chown qa:qa /home/qa/.xsession
  - adduser xrdp ssl-cert
  - systemctl enable --now xrdp
  # SSH only; Remote Desktop goes through the tunnel.
  - ufw default deny incoming && ufw allow OpenSSH && ufw --force enable
EOF

    # The timer must delete from this project even if the context changes later.
    if [[ -z "${HCLOUD_TOKEN:-}" && -z "${HCLOUD_CONTEXT:-}" ]]; then
        HCLOUD_CONTEXT="$(hcloud context active)"
        export HCLOUD_CONTEXT
    fi
    hcloud server create --name "$NAME" --type "$TYPE" --image ubuntu-24.04 \
        --location "$LOCATION" --ssh-key "$HCLOUD_SSH_KEY" \
        --user-data-from-file "$STATE_DIR/cloud-init.yml" >/dev/null || {
        # It can fail after the server exists. No timer here: the name may
        # belong to a server that was already there.
        echo "Could not create $NAME. Check 'hcloud server list': if it is there, it bills until '$0 down'" >&2
        exit 1
    }
    # Before anything else can fail, so a broken setup is deleted too.
    local id
    id="$(hcloud server describe "$NAME" -o format='{{.ID}}')" || {
        echo "No auto-delete timer: run '$0 down' to stop billing" >&2
        exit 1
    }
    nohup "$0" delete-later "$id" "$(($(date +%s) + 10#$HOURS * 3600))" </dev/null >/dev/null 2>&1 &
    # A reused IP has a new host key.
    rm -f "$STATE_DIR/known_hosts"
    echo "Server $NAME at $(ip_of); waiting for setup (a few minutes)..."
    until ssh_root true 2>/dev/null; do sleep 5; done
    ssh_root cloud-init status --wait >/dev/null || true

    scp -o UserKnownHostsFile="$STATE_DIR/known_hosts" "$deb" "root@$(ip_of):/tmp/lumina.deb"
    ssh_root "DEBIAN_FRONTEND=noninteractive apt-get install -y /tmp/lumina.deb >/dev/null"
    echo "$password" >"$STATE_DIR/password"
    chmod 600 "$STATE_DIR/password"

    cat <<EOF

Ready. Lumina is installed (Applications > Lumina, or 'lumina' in a terminal).
  1. scripts/cloud_qa_linux.sh connect      (keep it open)
  2. Remote Desktop to localhost:$LOCAL_PORT  (Windows App on macOS)
     user: qa   password: $password
  3. scripts/cloud_qa_linux.sh down         when finished; it bills until then.
If you forget, this computer deletes it $HOURS hours after it was created, as
long as it has not been restarted.
EOF
}

connect() {
    echo "Tunnel open: Remote Desktop to localhost:$LOCAL_PORT (Ctrl+C to close)"
    ssh -N -L "$LOCAL_PORT:localhost:3389" -o UserKnownHostsFile="$STATE_DIR/known_hosts" \
        "root@$(ip_of)"
}

down() {
    hcloud server delete "$NAME"
    rm -rf "$STATE_DIR"
}

case "${1:-}" in
    up) up ;;
    connect) connect ;;
    down) down ;;
    delete-later) delete_later "$2" "$3" ;; # internal: the timer `up` starts
    *) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
