# Deploy the bridge

`deploy/deploy.sh` builds a commit on the server and runs it there as a systemd
service. Run it from a checkout on your workstation:

```sh
deploy/deploy.sh HOST ROOT [REVISION]
```

`HOST` is the SSH destination and `ROOT` an absolute folder on the server, which holds
everything the bridge needs. Only committed work is deployed, `HEAD` by default.

## What the server needs

- Debian 12, IPv6, and the same network as the lights and the home hub
- SSH access without a password prompt, and `sudo` without one for that user
- Docker for that user, to build the binary. The bridge itself runs without Docker.
- the packages `avahi-daemon` and `avahi-utils`
- UDP ports 5540 (Matter) and 5353 (mDNS) open for the local network

## What the script does

1. It uploads the commit to `ROOT/build/source` and builds it in a Rust container.
   Later builds reuse the caches in `ROOT/build`.
2. It installs the binary as `ROOT/bin/keylight-matter-bridge-<commit>` and points the
   link `ROOT/bin/keylight-matter-bridge` at it.
3. It writes the unit `keylight-matter-bridge.service` and restarts the service, which
   runs as the SSH user.
4. If the new binary isn't running after 15 seconds, it goes back to the previous
   one and ends with an error. Run the script with an older commit to go back later.

`ROOT/storage` holds the pairing data and the known lights. Deployments don't touch it.
To start over and pair the bridge again, stop the service, delete the contents of the
folder and start the service. Keep the folder itself, the service doesn't start without it.

## Settings

Put settings that differ from the defaults into `ROOT/bridge.env` on the server, for
example `KEYLIGHT_BRIDGE_PORT=5541`, and restart the service. The names are in
`src/config.rs`. Only the storage folder is fixed, because the service can't write anywhere
else.

## Pair with Apple Home

1. Restart the service, which allows pairing for 15 minutes:
   `sudo systemctl restart keylight-matter-bridge`
2. Read the pairing code: `journalctl -u keylight-matter-bridge -n 50`
3. In Apple Home, add an accessory and enter the code by hand. Confirm that the
   accessory isn't certified.
