#!/usr/bin/env bash
# Runs on the server, started by deploy.sh: builds the uploaded source, switches the
# service to the new binary, and goes back to the previous one if that does not run.
set -euo pipefail

root=$1
revision=$2
name=keylight-matter-bridge
service=$name.service
build=$root/build
current=$root/bin/$name
candidate=$name-${revision:0:7}

for tool in docker avahi-browse; do
    if ! command -v "$tool" >/dev/null; then
        echo "The server needs $tool" >&2
        exit 1
    fi
done

mkdir -p "$root/bin" "$root/storage" "$build/cargo-home" "$build/target"

# Debian 12 on both sides, so that the binary finds the C library it was built for.
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$build/source:/source:ro" -w /source \
    -v "$build/cargo-home:/cargo-home" -e CARGO_HOME=/cargo-home \
    -v "$build/target:/target" -e CARGO_TARGET_DIR=/target \
    rust:1-bookworm cargo build --release --locked
install -m 0755 "$build/target/release/$name" "$root/bin/$candidate"

start() {
    # The bridge looks for lights for up to ten seconds before it opens its port. If it
    # ends by then, systemd waits before the next try, so the service is not active.
    ln -sfn "$1" "$current" &&
        sudo -n systemctl restart "$service" &&
        sleep 15 &&
        systemctl is-active --quiet "$service"
}

sed -e "s|@ROOT@|$root|g" -e "s|@USER@|$(id -un)|g" "$build/source/deploy/$service" |
    sudo -n tee "/etc/systemd/system/$service" >/dev/null
sudo -n systemctl daemon-reload

previous=$(readlink "$current" || true)
if start "$candidate"; then
    sudo -n systemctl enable --quiet "$service"
    echo "$candidate is running"
    exit 0
fi
echo "$candidate does not run. The log is in: journalctl -u $service" >&2
if [[ -n $previous && $previous != "$candidate" ]] && start "$previous"; then
    echo "$previous is running again" >&2
else
    sudo -n systemctl stop "$service"
fi
exit 1
