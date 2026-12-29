# Buffy's signed door route

This folder holds the signed route for Buffy. The route runs on the Windows office machine beside the door. It never changes the deployed door binary or the office marker.

## What runs

- `route/bin/buffy-route.exe` listens on a loopback port and verifies signed requests.
- `route/bin/cloudflared.exe` publishes that local port through its own quick tunnel.
- The Windows task `buffy-route-watchdog` runs `route/watch-route-hidden.vbs` through `wscript.exe` every minute.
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
| 9 | Write one lane file with `node buffy-read.mjs --key route/keys/buffy_route_ed25519 --op write --ticket T-BUFFY-0006 --path lives/buffy/tree/probes/T-BUFFY-0006/note.txt --file note.txt`. |
| 10 | Repeat step 9 to overwrite the same file with new bytes. |

The first accepted request writes the public key to `route/keys/buffy_route_ed25519.pub` on the office machine. The private key stays in Buffy's folder and never leaves it.

## Request contract

| Item | Value |
|---|---|
| Local listener | `127.0.0.1:8765` |
| Read endpoint | `POST https://<current-url>/door/read` |
| List endpoint | `POST https://<current-url>/door/list` |
| Search endpoint | `POST https://<current-url>/door/search` |
| Write endpoint | `POST https://<current-url>/door/write` |
| Health endpoint | `GET https://<current-url>/health` |
| Read body | JSON with `op`, `path`, `ticket`, and `query` for search |
| Write body | JSON with `op`, `path`, `ticket`, and `content` or `content_base64` |
| Public key header | `X-Buffy-Public-Key` holding base64 SPKI or an OpenSSH public key line |
| Time header | `X-Buffy-Time` holding unix seconds |
| Nonce header | `X-Buffy-Nonce` holding a fresh 16 byte hex nonce |
| Signature header | `X-Buffy-Signature` holding base64 Ed25519 over the canonical string |
| Canonical string | `METHOD`, path, query and body joined by newline characters |

The route accepts one Ed25519 public key fingerprint only. The pinned value is `SHA256:YQckHn9Hl8aXmtZnHFXA2cLxP9xrUTgZ6bACykmDHQM`.

A different key gets `route-key-refused`. A replayed nonce gets `route-nonce-replayed`. A stale time gets `route-request-stale`.

The route runs `read`, `list` and `search` through the deployed door. The door keeps its own scope, ticket and digest checks. The route returns the door JSON answer unchanged.

Reads take any existing `T-` ticket. The ticket must exist at `tickets/<ticket>.md` or `tickets/archive/<ticket>.md`. A nonexistent ticket gets `route-ticket-refused`.

## Write path

The route has one signed write operation. It writes one file inside Buffy's lane `lives/buffy/tree`.

The signed request must name the lane owner ticket. The route reads the owner from `lives/buffy/life.json`.

The path must start with `lives/buffy/tree/`. It must not contain `..`, `.`, backslash, drive letter or symlink segments. The write body carries UTF-8 text in `content` or bytes in `content_base64` up to 1 MiB.

The route calls the deployed door `prove-write` for the lane file. It sends the lane ticket stamp, the family release key paths and the file bytes.

The door measures the ticket window, AGENTS.md digest, proof and write. The route returns the door JSON answer unchanged, including the digest, the receipt and any refusal.

The route records a file in `route/state/created.json` after the door returns `held: true`. The route allows a later write to that same file. The route refuses a write to any other existing lane file before the door call.

A lost ledger turns old route files into overwrite refusals.

The write has no delete, rename, branch, commit, push or repo-wide act. Any other operation returns `route-op-refused`.

## Write refusals

| Situation | Answer |
|---|---|
| Write with no ticket | `route-write-ticket-absent` |
| Write outside `lives/buffy/tree/` | `route-write-lane-refused` |
| Ticket exists but does not own the lane | `route-write-ticket-refused` |
| Ticket missing or nonexistent | `route-ticket-refused` |
| Overwrite of a lane file not created through this route | `route-write-overwrite-refused` |
| Another operation such as remove | `route-op-refused` |
| Door refusal, such as a temp path | door JSON answer unchanged, with its own refusal |

## Watchdog

The `buffy-route-watchdog` Windows task runs every minute. It checks the local health endpoint and starts the route if needed. It checks the public health endpoint through the current address.

A dropped tunnel gets a fresh quick tunnel. The watchdog writes the new address to `route/state/current.json` and to the public address file.

The task runs `wscript.exe` on `route/watch-route-hidden.vbs`. That wrapper starts `route/watch-route.cmd` with window style 0, so no console window appears on the desktop.

Onlogon task creation returned access denied without elevation. The every-minute task covers a logged-in desktop. State and logs live in `route/state`.

## Build and checks

| Item | Value |
|---|---|
| Build script | `route/build.cmd` |
| Shared target folder | `F:/agent_god_build/targets/office` |
| Binary | `F:/agent_god_build/targets/office/release/buffy-route.exe` |
| Live binary | `route/bin/buffy-route.exe`, `blake3:45541ccfdf8ed11b6b788a1e0cb029316a398c7846ca77ff2a23e320cef812d3` |
| Deployed door binary | unchanged at `blake3:e0b52838d95ebcc773698aa148c81345989b53e47fb32af575eb279f73e20f2f` |
| Probe signed read and write | read and write held, digests matched |
| Probe wrong key | refused `route-key-refused` |
| Probe no ticket write | refused `route-write-ticket-absent` |
| Probe outside lane write | refused `route-write-lane-refused` |
| Probe overwrite of existing lane file | refused `route-write-overwrite-refused` |
| Probe temp path door refusal | door JSON answer unchanged |
| Probe other operation | refused `route-op-refused` |
| Live route with probe key | refused `route-key-refused` on read and write |
| Live health through public address | `held: true`, `write_routes: ["write"]` |
| Public address raw fetch | JSON with current tunnel URL |

The probe uses a separate key fingerprint through environment overrides. The live route stays pinned to Buffy's fingerprint. The probe test key is not the live key.

## Signed main-merge path

The route now carries one signed merge endpoint. It verifies the same pinned key, canonical string, 300 second window and nonce replay check as the other routes, then pipes the exact request text to the deployed door `main-merge --signed-request -` and returns the door JSON answer unchanged.

| Item | Value |
|---|---|
| Endpoint | `POST https://<current-url>/door/main-merge` |
| Body | JSON with `op` equal to `main-merge`, `branch`, `ticket` and optional `repo` |
| Canonical string | `METHOD`, path, query and exact body joined by newline characters |
| Door signature check | Ed25519 over the same canonical string against `route/keys/buffy_route_ed25519.pub` |
| Time window | 300 seconds |
| Nonce | Fresh 16 byte hex nonce; one use; route keeps it in memory and the door persists it under `route/state/main-merge-nonces` |
| Merge rules | Fast-forward local `main` only, ticket file required, no worktree may hold `main`, every worktree must be clean, branch must exist and not be `main` |
| Result | Door JSON answer and one commons row from the live door binary |

Fetch the client from Buffy's cloud folder:

```text
curl -fsSL -o buffy-main-merge.mjs "https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/buffy-main-merge.mjs?t=$(date +%s)"
```

Run the self-test first. It sends a safe `main` branch request and requires a named door refusal before any merge request is signed:

```text
node buffy-main-merge.mjs --self-test --key route/keys/buffy_route_ed25519
```

Make a signed merge request. The client always performs the same safe self-test before it sends the named branch:

```text
node buffy-main-merge.mjs --branch <branch> --ticket T-BUFFY-0051 --key route/keys/buffy_route_ed25519
```

The client reads the current tunnel address from the public `route/address.json` file unless `--url <address>` is given. The private key stays in Buffy's folder and is never sent to the office machine.

## Signed main-push path

The route carries one signed push endpoint on its own path. `main-merge` and `push` stay unchanged. The route verifies the same pinned key, canonical string, 300 second window and nonce replay check as the other routes, then pipes the exact request text to the deployed door `main-push --signed-request -` and returns the door JSON answer unchanged.

| Item | Value |
|---|---|
| Endpoint | `POST https://<current-url>/door/main-push` |
| Body | JSON with `op` equal to `main-push`, `ticket`, `old` and `new`, and optional `repo` |
| `old` | The remote `main` sha the request expects |
| `new` | The local `main` sha the request expects |
| Canonical string | `METHOD`, path, query and exact body joined by newline characters |
| Door signature check | Ed25519 over the same canonical string against `route/keys/buffy_route_ed25519.pub` |
| Time window | 300 seconds |
| Nonce | Fresh 16 byte hex nonce; one use; route keeps it in memory and the door persists it under `route/state/main-push-nonces` |
| Push rules | `old` must be an ancestor of `new`; local `main` must equal `new`; the real remote `main` must equal `old`; one push uses `--force-with-lease=refs/heads/main:<old>` with the same `old`; the remote ref must read back as `new` |
| Ticket | A ticket file at `tickets/<id>.md` or `tickets/archive/<id>.md` is required |
| Result | Door JSON answer, one commons row under Buffy from the live door binary, and the remote read-back |

The route only pushes local `main` to `origin/main` for the named repo. It refuses other refs, tags and remotes by construction. A refusal touches nothing.

The named refusals include `main-push-old-invalid`, `main-push-old-mismatch`, `main-push-local-main-mismatch`, `main-push-not-fast-forward`, `main-push-lease-refused`, `main-push-push-failed`, `main-push-readback-failed`, `main-push-signature-invalid`, `main-push-request-stale`, `main-push-nonce-replayed`, `main-push-ticket-absent` and `main-push-buffy-key-unreadable`.

Fetch the client from Buffy's cloud folder:

```text
curl -fsSL -o buffy-main-push.mjs "https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/buffy-main-push.mjs?t=$(date +%s)"
```

Run the self-test first. It sends a safe request with a non-sha `old` and requires the named refusal `main-push-old-invalid` before any push request is signed or sent:

```text
node buffy-main-push.mjs --self-test --key route/keys/buffy_route_ed25519
```

Make a signed push request. The client always performs the same safe self-test first:

```text
node buffy-main-push.mjs --old <remote main sha> --new <local main sha> --ticket T-BUFFY-0051 --key route/keys/buffy_route_ed25519
```

Use the real `origin/main` sha for `old` and the real local `main` sha for `new`. The client reads the current tunnel address from the public `route/address.json` file unless `--url <address>` is given. The private key stays in Buffy's folder and is never sent to the office machine. The client prints the self-test refusal on stderr before it sends the named request.

## Signed account-file path

The route carries one signed account-file endpoint on its own path. `main-merge`, `main-push`, read, list, search and write stay unchanged. The route verifies the same pinned key, canonical string, 300 second window and nonce replay check as the other routes, then pipes the exact request text to the deployed door `account-file --signed-request -` and returns the door JSON answer unchanged.

| Item | Value |
|---|---|
| Endpoint | `POST https://<current-url>/door/account-file` |
| Body | JSON with `op` equal to `account-file`, `ticket`, `path`, `sha256` and `content_base64` |
| `path` | One relative path under `private/commons/` ending in `.json`; no `..`, backslash, control characters or leading slash |
| `sha256` | Lowercase hex SHA-256 of the file content |
| `content_base64` | Base64 of the file content, up to 1 MiB |
| Canonical string | `METHOD`, path, query and exact body joined by newline characters |
| Door signature check | Ed25519 over the same canonical string against `route/keys/buffy_route_ed25519.pub` |
| Time window | 300 seconds |
| Nonce | Fresh 16 byte hex nonce; one use; route keeps it in memory and the door persists it under `route/state/account-file-nonces` |
| Write rules | Path must stay under `private/commons/`; path must be untracked in Git; no symlink; sha256 must match content; file is written untracked with owner-only permissions |
| Ticket | A ticket file at `tickets/<id>.md` or `tickets/archive/<id>.md` is required |
| Result | Door JSON answer and one commons row under Buffy from the live door binary |

The named refusals include `account-file-path-refused`, `account-file-tracked-refused`, `account-file-signature-invalid`, `account-file-nonce-used`, `account-file-sha256-invalid`, `account-file-sha256-mismatch`, `account-file-content-invalid`, `account-file-content-too-large`, `account-file-ticket-absent`, `account-file-permissions-failed`, `account-file-request-stale` and `account-file-buffy-key-unreadable`.

Fetch the client from Buffy's cloud folder:

```text
curl -fsSL -o buffy-account-file.mjs "https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/buffy-account-file.mjs?t=$(date +%s)"
```

Place the account file in Buffy's folder at `route/buffy-inbox/buffy.json`. Run the self-test first. It sends a safe request that requires the named refusal `account-file-op-refused` before any account-file request is signed or sent:

```text
node buffy-account-file.mjs --self-test --key route/keys/buffy_route_ed25519
```

Place the account file with one signed request. The client always performs the same safe self-test first, reads `route/buffy-inbox/buffy.json`, computes its sha256 and base64, and sends only the signed request:

```text
node buffy-account-file.mjs --ticket T-BUFFY-0051 --key route/keys/buffy_route_ed25519
```

The default target path is `private/commons/buffy.json`. Use `--file <path>` to choose another inbox file and `--path <private/commons/name.json>` to choose another target path under `private/commons/`. The client reads the current tunnel address from the public `route/address.json` file unless `--url <address>` is given. The private key and the file content stay in Buffy's folder; the client never prints the file content. The client exits 0 only when the door answer has `held: true`.

