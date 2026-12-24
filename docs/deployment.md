# Deploy the bridge

`deploy/deploy.sh` builds the bridge on your workstation and runs it on the server as a
systemd service. Run it from a checkout:

```sh
rustup target add aarch64-unknown-linux-musl # once
deploy/deploy.sh HOST ROOT
```

`HOST` is the SSH destination and `ROOT` an absolute folder on the server, which holds
everything the bridge needs. The script deploys the commit that is checked out and refuses
uncommitted changes.

## What the server needs

- an aarch64 processor, Linux with systemd, IPv6, and the same network as the lights and the home hub
- SSH access without a password prompt, and `sudo` without one for that user
- the packages `avahi-daemon` and `avahi-utils`
- UDP ports 5540 (Matter) and 5353 (mDNS) open for the local network

## What the script does

1. It builds a binary that needs no libraries on the server and copies it to
   `ROOT/upload`. Never build on the server: the compiler can take 5 GB of memory, which
   stops other services on a small machine.
2. It installs the binary as `ROOT/bin/keylight-matter-bridge-<commit>` and points the
   link `ROOT/bin/keylight-matter-bridge` at it.
3. It writes the unit `keylight-matter-bridge.service` and restarts the service, which
   runs as the SSH user.
4. If the new binary isn't running after 15 seconds, it goes back to the previous
   one and ends with an error. Older binaries stay in `ROOT/bin`. To go back later, point
   the link at one of them and restart the service.

`ROOT/storage` holds the pairing data and the known lights. Deployments don't touch it.
To start over and pair the bridge again, stop the service, delete the contents of the
folder and start the service. Keep the folder itself, the service doesn't start without it.

## Settings

Put settings that differ from the defaults into `ROOT/bridge.env` on the server, for
example `KEYLIGHT_BRIDGE_PORT=5541`, and restart the service. The names are in
`src/config.rs`. Only the storage folder is fixed, because the service can't write anywhere
else.

## Log

`journalctl -u keylight-matter-bridge` shows when a light goes on or off, appears or
disappears, and what went wrong. To see every change of brightness and color too, add this
line to `ROOT/bridge.env` and restart the service:

```sh
RUST_LOG=info,keylight_matter_bridge=debug,rs_matter=warn,rs_matter_node=info
```

systemd deletes the oldest entries of all services once its log reaches a limit, by default
10 % of the disk and at most 4 GB.

## Pair with Apple Home

1. Restart the service, which allows pairing for 15 minutes:
   `sudo systemctl restart keylight-matter-bridge`
2. Read the pairing code: `journalctl -u keylight-matter-bridge -n 50`
3. In Apple Home, add an accessory and enter the code by hand. Confirm that the
   accessory isn't certified.
