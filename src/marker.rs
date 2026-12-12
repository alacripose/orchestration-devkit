//! The drift marker, read at startup.
//!
//! `drift.rs` is the marker and its check. This module is the one place that runs that check before any
//! act is dispatched, so a door whose marker does not match its own source, its parent commit or its own
//! bytes cannot perform an act at all. It carries no second copy of the rule: it measures the three
//! values the `drift` verb measures and hands them to `drift::check`.
//!
//! The path is `DEVKIT_MARKER` when that variable names one, else the office copy, so a tampered marker
//! can be measured against without touching the real one.
//!
//! Exempt verbs: the ones that inspect a marker, and the marker's own write. A stale marker is then
//! readable and repairable rather than a lockout. Every act verb is gated.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The office marker: the tree's own file, else the office's nested copy.
///
/// A clone keeps `devkit-marker.json` at its root; the office keeps it under `orchestration-devkit/`.
/// The nested file wins where both exist, so the office resolves exactly the file it always did.
pub fn default_marker() -> PathBuf {
    let office = Path::new(crate::act::office());
    let nested = office.join("orchestration-devkit").join("devkit-marker.json");
    if nested.is_file() {
        return nested;
    }
    let own = office.join("devkit-marker.json");
    if own.is_file() {
        return own;
    }
    own
}

const META: [&str; 8] = ["selftest", "verify", "hash", "envelope", "keygen", "marker", "window", "drift"];

pub fn marker_path() -> PathBuf {
    match std::env::var("DEVKIT_MARKER") {
        Ok(path) if !path.trim().is_empty() => PathBuf::from(path),
        _ => default_marker(),
    }
}

/// The three values the `drift` verb measures: parent commit, the door's own bytes, its source.
pub fn current() -> (String, String, String) {
    let exe = std::env::current_exe().map(|path| path.to_string_lossy().to_string()).unwrap_or_default();
    let door_now = match std::fs::read(&exe) {
        Ok(bytes) => format!("blake3:{}", blake3::hash(&bytes).to_hex()),
        Err(error) => format!("drift-door-unreadable: {exe}: {error}"),
    };
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let source_now = crate::drift::source_digest(&source_root).unwrap_or_else(|code| code);
    let parent_now = match crate::drift::repo_root(Path::new(env!("CARGO_MANIFEST_DIR"))) {
        Some(root) => crate::drift::head_commit(&root).unwrap_or_else(|code| code),
        None => "drift-git-unreadable: no .git above the source".to_string(),
    };
    (parent_now, door_now, source_now)
}

/// Whether this act writes the marker itself.
///
/// The marker has to come into existence, and it is re-emitted after a change to the source, so its own
/// write is the one named bootstrap. It is the same shape as the write of `tickets/<id>.md`.
fn writes_the_marker(args: &[String], marker: &Path) -> bool {
    let mut rest = args.iter().skip(1);
    while let Some(argument) = rest.next() {
        if argument == "--path" {
            let Some(named) = rest.next() else { return false };
            let clean = |value: &str| value.replace('\\', "/").to_lowercase();
            return clean(named) == clean(&marker.display().to_string());
        }
    }
    false
}

/// `None` when the act may run, else the marker's own refusal frame.
pub fn startup_gate(args: &[String]) -> Option<Value> {
    if let Some(verb) = args.first() {
        if META.contains(&verb.as_str()) {
            return None;
        }
    }
    let marker = marker_path();
    if writes_the_marker(args, &marker) {
        return None;
    }
    let (parent, door, source) = current();
    let answer = crate::drift::check(&marker.display().to_string(), &parent, &door, &source);
    if answer["held"].as_bool() == Some(true) {
        None
    } else {
        Some(answer)
    }
}
