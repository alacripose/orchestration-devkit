//! The devkit drift marker: a door records where it came from and refuses when it no longer matches.
//!
//! ## The gap this closes, measured
//!
//! Ala's question is whether a second door instance can be registered and what the registration route
//! is. The door answered in its own words: `devkit-example register` is refused `unknown-subcommand`,
//! and so are `instance`, `drift`, `peer` and `enroll`; the subcommand list in `main.rs` `VERBS`
//! holds no registration, no peer and no drift. Measured, the door has no registration route and no
//! drift marker at all. So a copy of this kit, on another machine, could prove only that it is a copy
//! of *a* devkit.
//!
//! ## The marker
//!
//! One JSON object, written once and checked on every call:
//!
//! * `door_digest` — BLAKE3 of the door executable the marker was emitted by;
//! * `source_digest` — BLAKE3 over the sorted name and digest of every `src/*.rs`, so a rebuild from
//!   the same source is the same door and an edited source is not;
//! * `parent_commit` — the commit the door came from, read from `.git` and never from a caller;
//! * `signers` and `signatures` — two distinct Ed25519 signatures over the marker's own claim.
//!
//! `check` recomputes all three and refuses by name: `drift-parent-changed`, `drift-door-changed`,
//! `drift-source-changed`. It also refuses `drift-marker-absent`, `drift-marker-unreadable`,
//! `drift-marker-schema` and `drift-marker-unsigned`.
//!
//! ## Why this is the same shape as `agents-stale`
//!
//! A ticket carries the digest of the register over its path, and the door re-reads that register and
//! refuses `agents-stale` when the ticket's copy is not the live one. The marker is the same rule one
//! level up: a copy carries the digest of the door it came from, and a door refuses when its own bytes
//! or its own parent commit are not the ones the marker names. Both are checks the door performs
//! itself, so neither depends on the caller remembering a rule.
use crate::envelope::{self, CheckRow};
use ed25519_dalek::SigningKey;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SCHEMA: &str = "popit.door-drift/1";

fn refusal(code: &str, detail: impl Into<String>) -> Value {
    json!({ "held": false, "refusal": code, "detail": detail.into() })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The repository root of a path: the nearest ancestor that holds `.git`.
pub fn repo_root(start: &Path) -> Option<PathBuf> {
    let mut cursor = if start.is_dir() { start.to_path_buf() } else { start.parent()?.to_path_buf() };
    loop {
        if cursor.join(".git").exists() {
            return Some(cursor);
        }
        cursor = cursor.parent()?.to_path_buf();
    }
}

/// The commit a work tree is at, read from `.git` and never taken from a caller.
///
/// A head that names a ref is resolved by reading that ref. A detached head is its own sha. When a
/// ref is packed, `packed-refs` is read, because that is where a cloned or a fetched branch lives and
/// a marker that answered "unknown" for a normal checkout would be a marker nobody could check.
pub fn head_commit(repo: &Path) -> Result<String, String> {
    let head = std::fs::read_to_string(repo.join(".git/HEAD"))
        .map_err(|error| format!("drift-git-unreadable: {error}"))?;
    let head = head.trim();
    if let Some(reference) = head.strip_prefix("ref: ") {
        let loose = repo.join(".git").join(reference.trim());
        if let Ok(text) = std::fs::read_to_string(&loose) {
            let sha = text.trim().to_string();
            if sha.len() >= 40 {
                return Ok(sha);
            }
        }
        let packed = std::fs::read_to_string(repo.join(".git/packed-refs")).unwrap_or_default();
        for line in packed.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.starts_with('^') {
                continue;
            }
            if let Some((sha, name)) = line.split_once(' ') {
                if name.trim() == reference.trim() && sha.len() >= 40 {
                    return Ok(sha.to_string());
                }
            }
        }
        return Err(format!("drift-git-unreadable: {reference} is not in .git/refs and not in packed-refs"));
    }
    if head.len() >= 40 {
        return Ok(head.to_string());
    }
    Err(format!("drift-git-unreadable: .git/HEAD holds {head:?}"))
}

/// BLAKE3 over the sorted name and digest of every `src/*.rs` in one source directory.
pub fn source_digest(root: &Path) -> Result<String, String> {
    let entries = std::fs::read_dir(root)
        .map_err(|error| format!("drift-source-absent: {}: {error}", root.display()))?;
    let mut rows: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("").to_string();
        let bytes = std::fs::read(&path).map_err(|error| format!("drift-source-absent: {name}: {error}"))?;
        rows.push((name, format!("blake3:{}", blake3::hash(&bytes).to_hex())));
    }
    rows.sort();
    let canonical = rows.iter().map(|(name, digest)| format!("{name}\x1f{digest}")).collect::<Vec<_>>().join("\n");
    Ok(format!("blake3:{}", blake3::hash(canonical.as_bytes()).to_hex()))
}

/// The claim two keys sign: the marker without its signatures, serialized with a fixed field order.
fn claim(parent: &str, door_digest: &str, source_digest: &str, emitted_at: &str) -> String {
    json!({
        "schema": SCHEMA,
        "parent_commit": parent,
        "door_digest": door_digest,
        "source_digest": source_digest,
        "emitted_at": emitted_at,
    })
    .to_string()
}

/// Build a marker, signed by two distinct keys.
pub fn build(parent: &str, door_digest: &str, source_digest: &str, emitted_at: &str,
             key_a: &SigningKey, key_b: &SigningKey) -> String {
    let claim = claim(parent, door_digest, source_digest, emitted_at);
    let signed = envelope::sign(&claim, key_a, key_b);
    json!({
        "schema": SCHEMA,
        "parent_commit": parent,
        "door_digest": door_digest,
        "source_digest": source_digest,
        "emitted_at": emitted_at,
        "signed_claim_digest": signed.digest,
        "signers": signed.signers,
        "signatures": signed.signatures,
    })
    .to_string()
}

/// Check a marker against the door that is running now. Everything compared is measured here.
pub fn check_text(text: &str, parent_now: &str, door_now: &str, source_now: &str) -> Value {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => return refusal("drift-marker-unreadable", format!("the marker is not JSON: {error}")),
    };
    if value.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
        return refusal("drift-marker-schema",
                       format!("the marker does not declare {SCHEMA}"));
    }
    let field = |name: &str| value.get(name).and_then(Value::as_str).unwrap_or("").to_string();
    let (parent, door, source) = (field("parent_commit"), field("door_digest"), field("source_digest"));
    if parent.is_empty() || door.is_empty() || source.is_empty() {
        return refusal("drift-marker-unreadable",
                       "the marker is missing its parent commit, its door digest or its source digest");
    }
    // The signatures come first, because a comparison against an unsigned marker proves the bytes and
    // not the claim they make.
    let signed = claim(&parent, &door, &source, &field("emitted_at"));
    let signature_rows = value.get("signatures").and_then(Value::as_array).cloned().unwrap_or_default();
    let signer_rows = value.get("signers").and_then(Value::as_array).cloned().unwrap_or_default();
    if signature_rows.len() != 2 || signer_rows.len() != 2 {
        return refusal("drift-marker-unsigned",
                       format!("the marker carries {} signature(s) and {} signer(s)", signature_rows.len(), signer_rows.len()));
    }
    let envelope = envelope::Envelope {
        claim: signed,
        digest: hex(blake3::hash(
            claim(&parent, &door, &source, &field("emitted_at")).as_bytes(),
        ).as_bytes()),
        signers: signer_rows.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        signatures: signature_rows.iter().filter_map(Value::as_str).map(str::to_string).collect(),
    };
    if let Err(code) = envelope::verify(&envelope) {
        return refusal("drift-marker-unsigned", format!("the marker's own envelope refuses: {code}"));
    }
    let mut compared: Vec<(&str, String, String)> = Vec::new();
    compared.push(("drift-parent-changed", parent.clone(), parent_now.to_string()));
    compared.push(("drift-door-changed", door.clone(), door_now.to_string()));
    compared.push(("drift-source-changed", source.clone(), source_now.to_string()));
    for (code, carried, now) in compared {
        if carried != now {
            return json!({
                "held": false,
                "refusal": code,
                "carried": carried,
                "measured": now,
                "detail": format!("the marker carries {carried} and this door is {now}"),
            });
        }
    }
    json!({
        "held": true,
        "refusal": Value::Null,
        "schema": SCHEMA,
        "parent_commit": parent,
        "door_digest": door,
        "source_digest": source,
        "emitted_at": field("emitted_at"),
        "signers": envelope.signers.len(),
        "detail": "the parent commit, the door bytes and the source all match the marker",
    })
}

/// Check a marker file against the door that is running now.
pub fn check(path: &str, parent_now: &str, door_now: &str, source_now: &str) -> Value {
    match std::fs::read_to_string(path) {
        Ok(text) => check_text(&text, parent_now, door_now, source_now),
        Err(error) => refusal("drift-marker-absent", format!("{path}: {error}")),
    }
}

/// Prove each refusal fires. No marker file is written: every row is built in memory.
pub fn selftest() -> Vec<CheckRow> {
    use rand::rngs::OsRng;
    let row = |state: &'static str, check: &'static str, detail: String| CheckRow { state, check, detail };
    let mut rows = Vec::new();
    let key_a = SigningKey::generate(&mut OsRng);
    let key_b = SigningKey::generate(&mut OsRng);
    let marker = build("c0ffee", "blake3:door", "blake3:source", "2026-12-12T00:00:00Z", &key_a, &key_b);

    let held = check_text(&marker, "c0ffee", "blake3:door", "blake3:source");
    rows.push(match held["refusal"].as_str() {
        None if held["held"].as_bool() == Some(true) => row("held", "drift-marker-holds-on-a-matching-door",
                                                            "parent, door and source all agree".into()),
        other => row("refused", "drift-marker-holds-on-a-matching-door", format!("answered {other:?}")),
    });
    let parent = check_text(&marker, "beef", "blake3:door", "blake3:source");
    rows.push(match parent["refusal"].as_str() {
        Some("drift-parent-changed") => row("held", "drift-parent-changed",
                                            "a marker from another commit is refused by name".into()),
        other => row("refused", "drift-parent-changed", format!("answered {other:?}")),
    });
    let door = check_text(&marker, "c0ffee", "blake3:other-door", "blake3:source");
    rows.push(match door["refusal"].as_str() {
        Some("drift-door-changed") => row("held", "drift-door-changed",
                                          "a marker over other door bytes is refused by name".into()),
        other => row("refused", "drift-door-changed", format!("answered {other:?}")),
    });
    let source = check_text(&marker, "c0ffee", "blake3:door", "blake3:other-source");
    rows.push(match source["refusal"].as_str() {
        Some("drift-source-changed") => row("held", "drift-source-changed",
                                            "a marker over other source is refused by name".into()),
        other => row("refused", "drift-source-changed", format!("answered {other:?}")),
    });
    // The same marker with one signature removed: the bytes still compare, the claim does not hold.
    let mut stripped: Value = serde_json::from_str(&marker).unwrap_or(Value::Null);
    stripped["signatures"] = json!([stripped["signatures"][0].clone()]);
    let unsigned = check_text(&stripped.to_string(), "c0ffee", "blake3:door", "blake3:source");
    rows.push(match unsigned["refusal"].as_str() {
        Some("drift-marker-unsigned") => row("held", "drift-marker-unsigned",
                                             "one signature is refused by name".into()),
        other => row("refused", "drift-marker-unsigned", format!("answered {other:?}")),
    });
    // The same key twice is not a dual signature, and the envelope says so.
    let doubled = build("c0ffee", "blake3:door", "blake3:source", "2026-12-12T00:00:00Z", &key_a, &key_a);
    let not_dual = check_text(&doubled, "c0ffee", "blake3:door", "blake3:source");
    rows.push(match not_dual["refusal"].as_str() {
        Some("drift-marker-unsigned") => row("held", "drift-marker-not-dual",
                                             "one key used twice is refused by name".into()),
        other => row("refused", "drift-marker-not-dual", format!("answered {other:?}")),
    });
    let absent = check("F:/Documents/systems_orchestration_manager/no-such-marker.json",
                       "c0ffee", "blake3:door", "blake3:source");
    rows.push(match absent["refusal"].as_str() {
        Some("drift-marker-absent") => row("held", "drift-marker-absent",
                                           "a missing marker is refused by name".into()),
        other => row("refused", "drift-marker-absent", format!("answered {other:?}")),
    });
    let schema = check_text("{\"schema\":\"something/else\"}", "c0ffee", "blake3:door", "blake3:source");
    rows.push(match schema["refusal"].as_str() {
        Some("drift-marker-schema") => row("held", "drift-marker-schema",
                                           "a marker of another schema is refused by name".into()),
        other => row("refused", "drift-marker-schema", format!("answered {other:?}")),
    });
    rows
}
