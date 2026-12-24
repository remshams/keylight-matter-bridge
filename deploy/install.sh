#!/usr/bin/env bash
# Runs on the server, started by deploy.sh: switches the service to the uploaded binary and
# goes back to the previous one if that does not run.
set -euo pipefail

root=$1
version=$2
name=keylight-matter-bridge
service=$name.service
upload=$root/upload
current=$root/bin/$name
candidate=$name-$version

if ! command -v avahi-browse >/dev/null; then
    echo "The server needs avahi-browse" >&2
    exit 1
fi

mkdir -p "$root/bin" "$root/storage"
install -m 0755 "$upload/$name" "$root/bin/$candidate"

start() {
    # The bridge looks for lights for up to ten seconds before it opens its port. If it
    # ends by then, systemd waits before the next try, so the service is not active.
    ln -sfn "$1" "$current" &&
        sudo -n systemctl restart "$service" &&
        sleep 15 &&
        systemctl is-active --quiet "$service"
}

sed -e "s|@ROOT@|$root|g" -e "s|@USER@|$(id -un)|g" "$upload/$service" |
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
