#!/usr/bin/env bash
# Builds the bridge on this machine and runs it on the server as a systemd service.
# See docs/deployment.md.
set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "usage: deploy/deploy.sh HOST ROOT" >&2
    exit 2
fi
host=$1
root=${2%/}
target=aarch64-unknown-linux-musl
cd "$(dirname "$0")/.."
# The version names the binary to go back to, so it has to stand for one state of the code.
if ! git diff --quiet HEAD; then
    echo "Commit your changes first" >&2
    exit 1
fi
version=$(git rev-parse --short=7 HEAD)

# Quotes the arguments for the shell on the server.
on_server() {
    ssh -o BatchMode=yes "$host" "$(printf '%q ' "$@")"
}

cargo build --release --locked --target "$target" --target-dir target

echo "Deploying $version to $host"
upload=$root/upload
on_server mkdir -p "$upload"
tar -c -C deploy install.sh keylight-matter-bridge.service \
    -C "../target/$target/release" keylight-matter-bridge | on_server tar -x -C "$upload"
on_server bash "$upload/install.sh" "$root" "$version"
