# Buffy's read route

This folder holds a separate read-only route for Buffy. The route runs on the Windows office machine beside the door. It never changes the deployed door binary or the office marker.

## What runs

- `route/bin/buffy-route.exe` listens on a loopback port and verifies signed requests.
- `route/bin/cloudflared.exe` publishes that local port through its own quick tunnel.
- The Windows task `buffy-route-watchdog` runs `route/watch-route.cmd` every minute.
- The watchdog publishes the current address to `route/address.json` in the public repository `alacripose/orchestration-devkit`.

## Current address and exact fetch command

| Step | Command |
|---|---|
| Fetch the current address | `curl -fsSL "https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/address.json?t=$(date +%s)"` |

The time query keeps the raw file fresh. The answer is JSON with a `url` field. The `url` field is the current way-in address.

## Exact steps from Buffy's cloud folder

| Step | Action |
|---|---|
| 1 | Fetch the address with the curl command above. |
| 2 | Fetch the client script with `curl -fsSL -o buffy-read.mjs "https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/buffy-read.mjs?t=$(date +%s)"`. |
| 3 | Keep the private key at `route/keys/buffy_route_ed25519` inside your folder. |
| 4 | Check the key with `node buffy-read.mjs --key route/keys/buffy_route_ed25519 --print-key`. |
| 5 | Confirm the printed fingerprint is `SHA256:YQckHn9Hl8aXmtZnHFXA2cLxP9xrUTgZ6bACykmDHQM`. |
| 6 | Read a file with `node buffy-read.mjs --key route/keys/buffy_route_ed25519 tickets/T-BUFFY-0035.md`. |
| 7 | List a folder with `node buffy-read.mjs --key route/keys/buffy_route_ed25519 --op list --path tickets`. |
| 8 | Search a folder with `node buffy-read.mjs --key route/keys/buffy_route_ed25519 --op search --path tickets --query route`. |

The first accepted request writes the public key to `route/keys/buffy_route_ed25519.pub` on the office machine. The private key stays in Buffy's folder and never leaves it.

## Request contract

| Item | Value |
|---|---|
| Local listener | `127.0.0.1:8765` |
| Read endpoint | `POST https://<current-url>/door/read` |
| List endpoint | `POST https://<current-url>/door/list` |
| Search endpoint | `POST https://<current-url>/door/search` |
| Health endpoint | `GET https://<current-url>/health` |
| Body | JSON with `op`, `path`, `ticket`, and `query` for search |
| Public key header | `X-Buffy-Public-Key` holding base64 SPKI or an OpenSSH public key line |
| Time header | `X-Buffy-Time` holding unix seconds |
| Nonce header | `X-Buffy-Nonce` holding a fresh 16 byte hex nonce |
| Signature header | `X-Buffy-Signature` holding base64 Ed25519 over the canonical string |
| Canonical string | `METHOD`, path, query and body joined by newline characters |

The route accepts one Ed25519 public key fingerprint only. The pinned value is `SHA256:YQckHn9Hl8aXmtZnHFXA2cLxP9xrUTgZ6bACykmDHQM`.

A different key gets `route-key-refused`. A replayed nonce gets `route-nonce-replayed`. A stale time gets `route-request-stale`.

The route runs only `read`, `list` and `search` through the deployed door. The door keeps its own scope, ticket and digest checks. The route returns the door JSON answer unchanged.

## Write path

The route has no write operation. Any other operation returns `route-op-refused`.

A write path needs a separate signed policy and a ticket. It also needs a named allowlist of write acts and explicit approval from Buffy and Ala.

## Watchdog

The `buffy-route-watchdog` Windows task runs every minute. It checks the local health endpoint and starts the route if needed. It checks the public health endpoint through the current address.

A dropped tunnel gets a fresh quick tunnel. The watchdog writes the new address to `route/state/current.json` and to the public address file.

Onlogon task creation returned access denied without elevation. The every-minute task covers a logged-in desktop. State and logs live in `route/state`.

## Build and checks

| Item | Value |
|---|---|
| Build script | `route/build.cmd` |
| Shared target folder | `F:/agent_god_build/targets/office` |
| Binary | `F:/agent_god_build/targets/office/release/buffy-route.exe` |
| Deployed door binary | unchanged at `blake3:e0b52838d95ebcc773698aa148c81345989b53e47fb32af575eb279f73e20f2f` |
| Probe signed read | `held: true`, file digest matched |
| Probe wrong key | refused `route-key-refused` |
| Probe write operation | refused `route-op-refused` |
| Probe list operation | `held: true` |
| Live route with probe key | refused `route-key-refused` |
| Live health through public address | `held: true`, fingerprint pinned to Buffy |
| Public address raw fetch | JSON with current tunnel URL |
| Watchdog drop recovery | see the ticket evidence table |

The probe uses a separate key fingerprint through environment overrides. The live route stays pinned to Buffy's fingerprint. The probe test key is not the live key.
