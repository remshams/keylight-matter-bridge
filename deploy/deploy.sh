#!/usr/bin/env bash
# Builds a revision on the server and runs it there as a systemd service.
# See docs/deployment.md.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "usage: deploy/deploy.sh HOST ROOT [REVISION]" >&2
    exit 2
fi
host=$1
root=${2%/}
cd "$(dirname "$0")/.."
revision=$(git rev-parse --verify "${3:-HEAD}^{commit}")

# Quotes the arguments for the shell on the server.
on_server() {
    ssh -o BatchMode=yes "$host" "$(printf '%q ' "$@")"
}

echo "Deploying ${revision:0:7} to $host"
source=$root/build/source
on_server rm -rf "$source"
on_server mkdir -p "$source"
# With --touch the files are newer than the last build. Cargo would take the older times of
# the commit as unchanged and keep the binary of another commit.
git archive "$revision" | on_server tar -x --touch -C "$source"
on_server bash "$source/deploy/install.sh" "$root" "$revision"
