# devkit-example

A signed, attested call with a **gpui** surface — the family devkit convention in one self-contained
repository. No family projects needed, no Python entry point, and **no plain HTTP anywhere**.

This exists so someone can read one repository and see the convention working, rather than being told about it.

## Install, through WSL

On Windows, use a WSL distro. On Linux, skip to the next section.

```sh
wsl --install -d Debian
wsl -d Debian
```

Then, inside the distro:

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev libxkbcommon-dev     libwayland-dev libvulkan-dev libasound2-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
```

**Use WSL2 with WSLg** if you want the window. WSLg provides a display; without it the binary still runs
`selftest` and `verify`, which is where the teaching content is.

## Build and run

```sh
git clone https://github.com/alacripose/orchestration-devkit
cd orchestration-devkit
cargo build --release
```

## Build the headless door

`cargo build --release` builds the **headless** door. No feature is on by default, so the build needs
no windowing library and no display. That is the build a machine without a screen uses, and the build a
clone gets.

The headless door carries every act: `read`, `write`, `prove-write`, `remove`, `replace`, `commit`,
`repo-check`, `drift`, `hash`, `envelope`, `selftest`, `verify`, `stream`, `mcp`, `judge`, `audit`,
`sweep`, `scan`, `page`, `record` and the Debian routes. It also carries `window`, and that verb refuses
`surface-not-built` here rather than failing obscurely.

The window, the movie player and the frames written to PNG need three features:

| Feature | Adds | Needs |
|---|---|---|
| `swf` | the movie runtime, and the `film` reading | the sibling tree `../projects/swf-cell-runtime` |
| `surface` | the window and the player | `swf`, plus a display to link against |
| `nvbridge` | the NV bridge readings | the vendored `nvbridge` crate |

```sh
cargo build --release --features surface   # window and player, on a machine with a display
```

`swf` reads `../projects/swf-cell-runtime`, which is outside this repository. A clone that lacks that
tree still builds the headless door; it cannot build `swf` or `surface`.

Watch every refusal fire:

```sh
cargo run --release -- selftest
```

Open the surface:

```sh
cargo run --release
```

The first build takes a while — gpui is a large dependency graph, and a cold build is minutes, not seconds.

## What it demonstrates

**A dual-signed envelope.** A claim is canonical JSON; its identity is BLAKE3 over those bytes; it carries two
signatures from two *distinct* Ed25519 keys.

**Refusals with names.** Each one is a distinct code, so a caller learns what is wrong instead of being told
"invalid":

| refusal | when |
|---|---|
| `signature-absent` | one signature, not two |
| `signature-not-dual` | the same key used twice |
| `envelope-tampered` | the claim changed after signing |
| `signature-malformed` | a key or signature is not valid hex/bytes |
| `signature-invalid` | the signature does not verify |
| `plain-http-refused` | the transport is `http://` |
| `transport-not-https` | any scheme other than `https` |

**`selftest` proves each refusal fires.** That is the point of the repository: a check that cannot fail is not
a check. `selftest` constructs a good envelope, then breaks it four ways and requires each break to be refused.
If a refusal ever stops firing, `selftest` exits non-zero and CI goes red.

**TLS only, by construction.** `transport::parse` has no branch that returns an `http://` URL. It is not a
warning, a rewrite or an upgrade — it is a refusal. There is no fallback path to remove later, because one was
never written.

**A gpui surface.** The window shows the selftest's actual results. The four colour tokens are published as
constants: the *shape* of the family contour, not the family's asset.

## Verify a real envelope

```sh
cargo run --release -- verify envelope.json
```

## Why a Rust binary and not a script

Because the convention this example teaches is the one the family moved to: a compiled artifact with a real
UI, not a script plus a browser. A script's dependencies drift; a binary either builds or does not. And a
script makes it easy to reach for plain HTTP, so this example has no code path that permits it.

## Layout

| file | what it holds |
|---|---|
| `src/main.rs` | the entry point and the two subcommands |
| `src/envelope.rs` | signing, verification, and four refusals |
| `src/transport.rs` | HTTPS-only parsing, and the refusal that makes it real |
| `src/surface.rs` | the gpui window and the contour tokens |

## Licence

MIT.

## Python is never an execution surface

This example is Rust and C because the family moved off Python as an execution surface. The rule, from the
owner:

> *"for any agents that want to use python for anything, they must have verifiably signed civilian axis tickets
> across the entire civilians stack and stars, beyond the 9 axis ladders, they are only authorized to use python
> code snippet packages, and python is never allowed to be an execution surface for projects, not even in system
> orchestrator devkits."*

So there is no `.py` file in this repository, and no script is the entry point. What the rule permits is a
**snippet package**: inert code a typed act reads and evaluates under its own rules. What it forbids is an
**execution surface**: a process that runs project logic.

An agent may use Python only when all five hold. Each fails by name:

| requirement | refusal |
|---|---|
| a verifiably signed civilian Axis ticket | `axis-ticket-absent`, `axis-ticket-unverified` |
| covering the entire civilians stack | `civilian-stack-uncovered` |
| and the star union, beyond the 9 axis ladders | `star-union-uncovered` |
| Python used only as a snippet package | `python-execution-surface-refused` |
| never as a project's execution surface | `python-execution-surface-refused` |

**The star union is not a level.** A star belongs to the feature that carries it, so a five-star matrix display
and a six-star receipt projection are both kept, with their project and file. No project's star is dropped
because another project declares a different count. The coverage check is set-shaped for that reason: a count
would let an agent with five stars on one project claim coverage of twenty.

The framework carries this as `src/authorize.rs`, and its selftest requires every refusal above to fire.

## Scope this devkit through its MCP surface, not by reading its source

This devkit answers MCP over stdio. `./target/release/devkit-example mcp` starts it, and `.mcp.json` declares it
so a harness discovers the server instead of guessing at it.

**An audit that reads `src/*.rs` is reading a different artefact from the one this devkit produces.** The source
says what was written; the surface says what the built binary answers, and in this devkit's own history those
disagreed: a shipped binary predated the sources that carried the `stack` subcommand by six minutes, so `stack`
fell through to the window and hung while `selftest` still printed a clean total with six checks missing. An
auditor reading the source would have reported the feature present. The binary did not have it.

So an auditor calls the surface:

| tool | answers |
|---|---|
| `tools/call contour` | the ten roles, the derived ground, the frame, the material, the motion |
| `tools/call stack` | the six components, the shader path, and each join with its measured state |
| `tools/call selftest` | every check the binary actually performs, with its held count |
| `tools/call audit` | the feature-by-feature comparison against the system orchestrator's devkit |
| `tools/call judge` | whether an act is permitted: Python refused, interpolation refused, unticketed refused |

Every answer carries an `evidence_digest`, because a result with no digest is a prose claim.

Two auditors describing this devkit differently is the drift the family forbids. Both must be describing the
same binary, and only the surface can guarantee that.
