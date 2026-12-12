# What this snapshot holds

This repository carries the office devkit source. The office sits at `F:/Documents/systems_orchestration_manager`. A second agent can clone this repository and read the same rules.

## Held

| Path | Content |
|---|---|
| `src/` | the door's Rust source |
| `scope/projects.json` | the declared family roots |
| `Cargo.toml`, `Cargo.lock` | build files |
| `build-family.cmd` | the build entry point |
| `.github/workflows/ci.yml` | CI definition |
| `LICENSE` | MIT |
| `README.md` | the devkit description |
| `fixture/AGENTS.md` | the fixture this devkit enforces |
| `devkit-marker.json` | the drift marker |
| `PUBLISH-SCOPE.md` | this file |

## Left out

| Path | Reason |
|---|---|
| `target/` | build output |
| `evidence/` | session transcripts |
| `runlogs/` | ledger rows and session logs |
| `reports/` | generated receipts |
| `probes/` | kept probe output |
| `nvbridge/` | a vendored crate with its own build output |
| `*.log`, `selftest-*.txt` | command output |
| `.mcp.json` | a local session config |
| `.freebuff/`, `.cloud-attachments/` | working files |

## The marker

`devkit-marker.json` holds five fields. A table follows.

| Field | Meaning |
|---|---|
| `schema` | `popit.door-drift/1` |
| `parent_commit` | the commit the door came from, read from `.git` |
| `door_digest` | BLAKE3 of the door executable |
| `source_digest` | BLAKE3 over every `src/*.rs` name and digest |
| `signers`, `signatures` | two distinct Ed25519 signatures over the claim |

`src/marker.rs` runs the check before any act. A mismatch refuses by name. The codes are `drift-parent-changed`, `drift-door-changed`, `drift-source-changed`, `drift-marker-absent`, `drift-marker-schema` and `drift-marker-unsigned`.

The shape matches `agents-stale`. The marker states a value. The door measures the live value, and the refusal carries both.

`source_digest` is the identity claim. One changed rule changes the value.

A checkout emits its own marker. The `parent_commit` value names the commit above the source, so a marker cannot name its own commit.

```sh
devkit-example drift --emit --path devkit-marker.json --ticket <id> --key-a <seed> --key-b <seed>
devkit-example drift --check --path devkit-marker.json --ticket <id>
```

`DEVKIT_MARKER` selects another marker file. A suspected copy can meet the check without disturbing the live one.

## One declared change

A host address never enters a public file. Four source lines carried one.

Publication replaces it with the placeholder `<debian-host>` in `src/act.rs` and `src/debian.rs`. The streaming selftest moved its non-loopback case to a TEST-NET-3 documentation address.

Nothing else changed. The rules, the refusals, the scope list and the fixture stand as written.

The office holds the exact lines in the authority log, under `logs/authority`.

This checkout does not build alone. `Cargo.toml` reaches three sibling bins and two path dependencies outside this repository. A build difference also changes `door_digest` while `source_digest` holds.
