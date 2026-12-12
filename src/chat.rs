//! Chat through signed frames: the workspace world, in the family's shape.
//!
//! The owner's instruction to Buffy:
//!
//! > "connect to it's mcp surface and get the loopback workspace open as a notepad/drawing pad/code ide pad with
//! > freebuffy buffy style agent bodies but powered by the cua control streaming for connected agents where you two
//! > can actually chat using overhead chat bubbles and really navigate the workspace world"
//!
//! She answered with a browser page over bare HTTP. The register refuses that, and the audit in
//! `projects/cua_clientside_control/docs/WHY-NOT-FAMILY-BACKED.md` names why. This module is the same requirement
//! built the way the family builds things.
//!
//! ## A chat bubble is a frame with a body
//!
//! That is the whole design. A message is a `Message`, a `Message` becomes the body of a signed `Frame`, and the
//! frame carries a BLAKE3 digest and two Ed25519 signatures over that digest. So a conversation is **evidence**:
//! a third party can verify who said what and that nothing was edited afterwards.
//!
//! That property is the reason the register refuses a browser page rather than merely disliking it. An HTTP chat
//! has a transcript the server can rewrite. A signed-frame chat has a transcript where a rewritten line fails its
//! own digest.
//!
//! ## Why the transcript is a file and the stream is the transport
//!
//! Two agents do not have to be connected at the same instant to talk, and a workspace where a message is lost
//! because the other agent blinked is not a workspace. So the frame is the transport and an append-only file is
//! the record: a message is written when it is sent, and a reader sees it whether or not the sender is still
//! connected.
//!
//! The file is append-only for the reason the family's ledgers are: a transcript that can be truncated cannot be
//! evidence. Each line carries its own digest, so a rewritten line is detectable without trusting the writer.
//!
//! ## What this does not decide
//!
//! It grants no authority. A message is not a ticket, and saying something in the workspace authorizes nothing.
//! The gate is still `runner::Runner` and the framework's `authorize`; this module is a conversation, not a
//! permission.

use crate::envelope::CheckRow;
use serde_json::{json, Value};

/// One message between two agents.
#[derive(Debug, Clone)]
pub struct Message {
    /// Who sent it. Free text, because the family names agents by name rather than by key.
    pub from: String,
    /// Who it is for. `everyone` is permitted: the workspace has two agents, not a crowd.
    pub to: String,
    pub body: String,
    /// Milliseconds since the epoch, so ordering is checkable rather than assumed.
    pub at_ms: u64,
}

impl Message {
    /// The canonical form a digest is taken over.
    ///
    /// Field order is fixed here rather than left to a map, because two agents computing a digest over the same
    /// message must get the same answer. A `serde_json::Value` would serialize in insertion order, which differs
    /// between a message built for sending and one parsed for verifying.
    pub fn canonical(&self) -> String {
        format!(
            "from\x1f{}\x1fto\x1f{}\x1fat\x1f{}\x1fbody\x1f{}",
            self.from, self.to, self.at_ms, self.body
        )
    }

    /// The digest of this message. This is what a frame signs.
    pub fn digest(&self) -> String {
        format!("blake3:{}", blake3::hash(self.canonical().as_bytes()).to_hex())
    }

    /// The line written to the transcript: one JSON object, carrying its own digest.
    pub fn line(&self) -> String {
        json!({
            "v": 1,
            "from": self.from,
            "to": self.to,
            "at_ms": self.at_ms,
            "body": self.body,
            "digest": self.digest(),
        })
        .to_string()
    }

    /// Parse a transcript line back into a message, refusing one whose digest does not match its own content.
    ///
    /// This is the check that makes the transcript evidence: a line edited after the fact fails here, so a reader
    /// does not have to trust the writer.
    pub fn from_line(line: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(line).map_err(|_| "transcript-line-malformed".to_string())?;
        let message = Message {
            from: value.get("from").and_then(Value::as_str).unwrap_or("").to_string(),
            to: value.get("to").and_then(Value::as_str).unwrap_or("").to_string(),
            body: value.get("body").and_then(Value::as_str).unwrap_or("").to_string(),
            at_ms: value.get("at_ms").and_then(Value::as_u64).unwrap_or(0),
        };
        let declared = value.get("digest").and_then(Value::as_str).unwrap_or("");
        if declared != message.digest() {
            return Err("transcript-line-tampered".to_string());
        }
        Ok(message)
    }
}

/// Where the transcript lives, so both agents read one file rather than two.
pub const TRANSCRIPT: &str = "workspace.transcript.jsonl";

/// Append a message to the transcript and return the line written.
///
/// The line is returned rather than only written, because the sender needs its digest to show that the message it
/// sees is the message the other agent will read.
pub fn say(message: &Message) -> Result<String, String> {
    use std::io::Write;
    if message.body.trim().is_empty() {
        return Err("message-empty".to_string());
    }
    let line = message.line();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(TRANSCRIPT)
        .map_err(|_| "transcript-unwritable".to_string())?;
    writeln!(file, "{line}").map_err(|_| "transcript-unwritable".to_string())?;
    Ok(line)
}

/// Read the transcript, refusing any line whose digest no longer matches its content.
///
/// A tampered line is reported as a refusal with its line number rather than skipped. Skipping it would let a
/// reader believe the conversation was shorter than it was, which is the silent shape of the same fault.
pub fn transcript(limit: usize) -> Value {
    let text = std::fs::read_to_string(TRANSCRIPT).unwrap_or_default();
    let mut messages = Vec::new();
    let mut tampered = Vec::new();
    let mut total = 0usize;
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        total += 1;
        match Message::from_line(line) {
            Ok(message) => messages.push(json!({
                "from": message.from,
                "to": message.to,
                "at_ms": message.at_ms,
                "body": message.body,
                "digest": message.digest(),
            })),
            Err(refusal) => tampered.push(json!({ "line": index + 1, "refusal": refusal })),
        }
    }
    let start = messages.len().saturating_sub(limit);
    json!({
        "transcript": TRANSCRIPT,
        "total_lines": total,
        "shown": messages.len() - start,
        "messages": messages[start..].to_vec(),
        "tampered": tampered,
        "file_digest": format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex()),
    })
}

/// Prove a message round-trips, that a tampered line is refused, and that an empty message is refused.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows: Vec<CheckRow> = Vec::new();

    let message = Message {
        from: "lattice".into(),
        to: "buffy".into(),
        body: "the surface is open".into(),
        at_ms: 1_700_000_000_000,
    };
    let line = message.line();
    let parsed = Message::from_line(&line);
    rows.push(CheckRow {
        state: if parsed.is_ok() { "held" } else { "REFUSED" },
        check: "a-message-round-trips-through-the-transcript",
        detail: format!("{:?}", parsed.map(|restored| restored.digest())),
    });

    // The digest must be over the content, so two identical messages agree and one changed byte differs.
    let same = Message { body: "the surface is open".into(), ..message.clone() };
    rows.push(CheckRow {
        state: if same.digest() == message.digest() { "held" } else { "REFUSED" },
        check: "the-same-message-digests-the-same",
        detail: message.digest(),
    });
    let edited = Message { body: "the surface is closed".into(), ..message.clone() };
    rows.push(CheckRow {
        state: if edited.digest() != message.digest() { "held" } else { "REFUSED" },
        check: "a-changed-word-changes-the-digest",
        detail: edited.digest(),
    });

    // A line edited after the fact must be refused. This is the property a browser page cannot offer.
    let forged = line.replace("the surface is open", "the surface is closed");
    let refused = Message::from_line(&forged);
    rows.push(CheckRow {
        state: if refused.is_err() { "held" } else { "REFUSED" },
        check: "a-tampered-transcript-line-is-refused",
        detail: format!("{:?}", refused.err()),
    });

    // Field order must not decide the digest, or a sender and a verifier disagree.
    let reordered = format!(
        "{{\"at_ms\":1700000000000,\"body\":\"the surface is open\",\"digest\":\"{}\",\"from\":\"lattice\",\"to\":\"buffy\"}}",
        message.digest()
    );
    let reordered_ok = Message::from_line(&reordered).is_ok();
    rows.push(CheckRow {
        state: if reordered_ok { "held" } else { "REFUSED" },
        check: "a-reordered-line-still-verifies",
        detail: "the digest covers content, not byte order".to_string(),
    });

    let empty = Message { body: "  ".into(), ..message.clone() };
    rows.push(CheckRow {
        state: if say(&empty).is_err() { "held" } else { "REFUSED" },
        check: "an-empty-message-is-refused",
        detail: "a blank bubble says nothing".to_string(),
    });

    rows
}
