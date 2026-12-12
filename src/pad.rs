//! The pad: one shared surface two agents edit, where every edit is an act.
//!
//! The owner asked for *"a notepad/drawing pad/code ide pad"*. That is three payloads on one mechanism, and the
//! mechanism is the part that matters: two agents editing one surface, with every edit attributable, ordered and
//! checkable afterwards.
//!
//! ## Why operations and not a saved document
//!
//! A pad that stores its current text is a pad where the last writer wins silently. The other agent's edit is gone
//! and nothing says so. So the pad stores **operations** and the document is what you get by applying them in
//! order. That makes three things true at once:
//!
//!   * every edit is attributable, because an operation names its author
//!   * every edit is ordered, because operations carry a sequence
//!   * every edit is checkable, because an operation carries its own BLAKE3 digest
//!
//! A saved document gives none of those. This is the same reason the family's ledgers are append-only.
//!
//! ## The three payloads, named rather than unified
//!
//!     Kind::Insert   text at an offset, so a notepad and a code pad both work
//!     Kind::Delete   a range, so an edit is a removal and an addition rather than a rewrite
//!     Kind::Stroke   points and a colour, so the drawing pad is the same mechanism serving a different body
//!
//! They are deliberately not collapsed into "a patch". A stroke is not a text range, and pretending it is would
//! make both worse. What they share is the **envelope**: author, sequence, time, digest. That is the real
//! abstraction and it is the only one taken.
//!
//! ## What this refuses
//!
//!     pad-operation-tampered    the body does not match the declared digest
//!     pad-operation-out-of-order   a sequence that would reorder history
//!     pad-unknown               an operation against a pad that does not exist
//!     pad-offset-refused        an offset past the current length, which would silently pad the document
//!
//! The last one matters: an insert at offset 999 into a 20-character document would either fail or fabricate 979
//! spaces. It is refused, because a pad that quietly invents content is worse than one that says no.

use crate::envelope::CheckRow;
use serde_json::{json, Value};

/// What an operation does. The payloads differ; the envelope does not.
#[derive(Debug, Clone)]
pub enum Kind {
    /// Insert text at a character offset.
    Insert { offset: usize, text: String },
    /// Delete a character range.
    Delete { offset: usize, length: usize },
    /// A drawn stroke: points and a colour, for the drawing pad.
    Stroke { points: Vec<(f32, f32)>, colour: String },
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Insert { .. } => "insert",
            Kind::Delete { .. } => "delete",
            Kind::Stroke { .. } => "stroke",
        }
    }
}

/// One edit to a pad.
#[derive(Debug, Clone)]
pub struct Operation {
    pub pad: String,
    pub sequence: u64,
    pub from: String,
    pub at_ms: u64,
    pub kind: Kind,
}

impl Operation {
    /// The canonical form the digest covers. Field separator, not JSON order, for the same reason chat's is.
    pub fn canonical(&self) -> String {
        let payload = match &self.kind {
            Kind::Insert { offset, text } => format!("insert\x1f{offset}\x1f{text}"),
            Kind::Delete { offset, length } => format!("delete\x1f{offset}\x1f{length}"),
            Kind::Stroke { points, colour } => format!(
                "stroke\x1f{colour}\x1f{}",
                points.iter().map(|(x, y)| format!("{x:.3},{y:.3}")).collect::<Vec<_>>().join(";")
            ),
        };
        format!(
            "pad\x1f{}\x1fseq\x1f{}\x1ffrom\x1f{}\x1fat\x1f{}\x1f{payload}",
            self.pad, self.sequence, self.from, self.at_ms
        )
    }

    pub fn digest(&self) -> String {
        format!("blake3:{}", blake3::hash(self.canonical().as_bytes()).to_hex())
    }

    pub fn line(&self) -> String {
        let payload = match &self.kind {
            Kind::Insert { offset, text } => json!({ "kind": "insert", "offset": offset, "text": text }),
            Kind::Delete { offset, length } => json!({ "kind": "delete", "offset": offset, "length": length }),
            Kind::Stroke { points, colour } => json!({
                "kind": "stroke",
                "colour": colour,
                "points": points.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>(),
            }),
        };
        json!({
            "v": 1,
            "pad": self.pad,
            "seq": self.sequence,
            "from": self.from,
            "at_ms": self.at_ms,
            "op": payload,
            "digest": self.digest(),
        })
        .to_string()
    }

    /// Parse a line back, refusing a body that no longer matches its digest.
    pub fn from_line(line: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(line).map_err(|_| "pad-line-malformed".to_string())?;
        let op = value.get("op").cloned().unwrap_or(json!({}));
        let kind = match op.get("kind").and_then(Value::as_str).unwrap_or("") {
            "insert" => Kind::Insert {
                offset: op.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize,
                text: op.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
            },
            "delete" => Kind::Delete {
                offset: op.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize,
                length: op.get("length").and_then(Value::as_u64).unwrap_or(0) as usize,
            },
            "stroke" => Kind::Stroke {
                points: op
                    .get("points")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|pair| {
                                let pair = pair.as_array()?;
                                Some((
                                    pair.first()?.as_f64()? as f32,
                                    pair.get(1)?.as_f64()? as f32,
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                colour: op.get("colour").and_then(Value::as_str).unwrap_or("").to_string(),
            },
            other => return Err(format!("pad-kind-unknown: {other}")),
        };
        let operation = Operation {
            pad: value.get("pad").and_then(Value::as_str).unwrap_or("").to_string(),
            sequence: value.get("seq").and_then(Value::as_u64).unwrap_or(0),
            from: value.get("from").and_then(Value::as_str).unwrap_or("").to_string(),
            at_ms: value.get("at_ms").and_then(Value::as_u64).unwrap_or(0),
            kind,
        };
        let declared = value.get("digest").and_then(Value::as_str).unwrap_or("");
        if declared != operation.digest() {
            // The body was edited after it was written. Named, not skipped.
            return Err("pad-operation-tampered".to_string());
        }
        Ok(operation)
    }
}

/// Where the pad's operations live. One file per pad, so two pads do not have to share a sequence.
pub fn path_for(pad: &str) -> String {
    format!("workspace.pad.{pad}.jsonl")
}

/// Append an operation, refusing one that would reorder history or land outside the document.
pub fn apply(operation: &Operation) -> Result<String, String> {
    if operation.pad.trim().is_empty() {
        return Err("pad-unknown: a pad needs a name".to_string());
    }
    let existing = operations(&operation.pad)?;

    // Sequence must be exactly the next one. A gap or a repeat is a rewrite of history, which the transcript
    // exists to make impossible.
    let expected = existing.len() as u64 + 1;
    if operation.sequence != expected {
        return Err(format!(
            "pad-operation-out-of-order: expected {expected}, got {}",
            operation.sequence
        ));
    }

    // An offset past the current length would fabricate content. Refuse rather than pad the document.
    let text = render_text(&existing);
    match &operation.kind {
        Kind::Insert { offset, .. } => {
            if *offset > text.chars().count() {
                return Err(format!(
                    "pad-offset-refused: offset {offset} past length {}",
                    text.chars().count()
                ));
            }
        }
        Kind::Delete { offset, length } => {
            let total = text.chars().count();
            if offset.saturating_add(*length) > total {
                return Err(format!(
                    "pad-offset-refused: {offset}+{length} past length {total}"
                ));
            }
        }
        Kind::Stroke { points, .. } => {
            if points.is_empty() {
                return Err("pad-stroke-empty: a stroke with no points draws nothing".to_string());
            }
        }
    }

    use std::io::Write;
    let line = operation.line();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path_for(&operation.pad))
        .map_err(|_| "pad-unwritable".to_string())?;
    writeln!(file, "{line}").map_err(|_| "pad-unwritable".to_string())?;
    Ok(line)
}

/// Read a pad's operations, refusing any that no longer match their digest.
pub fn operations(pad: &str) -> Result<Vec<Operation>, String> {
    let text = std::fs::read_to_string(path_for(pad)).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        out.push(Operation::from_line(line)?);
    }
    Ok(out)
}

/// What the pad reads as, from its operations applied in order.
pub fn render_text(operations: &[Operation]) -> String {
    let mut text = String::new();
    for operation in operations {
        match &operation.kind {
            Kind::Insert { offset, text: inserted } => {
                let index = char_index(&text, *offset);
                text.insert_str(index, inserted);
            }
            Kind::Delete { offset, length } => {
                let start = char_index(&text, *offset);
                let end = char_index(&text, offset + length);
                text.replace_range(start..end, "");
            }
            Kind::Stroke { .. } => {}
        }
    }
    text
}

/// A byte index for a character offset, so a multi-byte character is never split.
fn char_index(text: &str, offset: usize) -> usize {
    text.char_indices().nth(offset).map(|(index, _)| index).unwrap_or(text.len())
}

/// A pad as the surface reports it: the text, the strokes, and how many operations built it.
pub fn read(pad: &str) -> Value {
    match operations(pad) {
        Ok(operations) => {
            let strokes: Vec<Value> = operations
                .iter()
                .filter_map(|operation| match &operation.kind {
                    Kind::Stroke { points, colour } => Some(json!({
                        "colour": colour,
                        "points": points.len(),
                        "author": operation.from,
                    })),
                    _ => None,
                })
                .collect();
            let text = render_text(&operations);
            json!({
                "pad": pad,
                "operations": operations.len(),
                "text": text,
                "strokes": strokes,
                "authors": operations.iter().map(|operation| operation.from.clone())
                    .collect::<std::collections::BTreeSet<String>>(),
                "digest": format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex()),
            })
        }
        Err(refusal) => json!({ "pad": pad, "held": false, "refusal": refusal }),
    }
}

/// Prove an edit round-trips, that a tampered operation is refused, and that order is enforced.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows: Vec<CheckRow> = Vec::new();
    let probe_pad = format!("selftest-{}", std::process::id());
    let _ = std::fs::remove_file(path_for(&probe_pad));

    let first = Operation {
        pad: probe_pad.clone(),
        sequence: 1,
        from: "lattice".into(),
        at_ms: 1_700_000_000_000,
        kind: Kind::Insert { offset: 0, text: "hello ".into() },
    };
    rows.push(CheckRow {
        state: if apply(&first).is_ok() { "held" } else { "REFUSED" },
        check: "a-first-edit-lands",
        detail: first.digest(),
    });

    // Sequence must be the next one. Skipping ahead is a rewrite of history.
    let skipping = Operation { sequence: 5, ..first.clone() };
    rows.push(CheckRow {
        state: if apply(&skipping).is_err() { "held" } else { "REFUSED" },
        check: "an-out-of-order-edit-is-refused",
        detail: "sequence 5 after sequence 1".to_string(),
    });

    // An offset past the end would fabricate content.
    let too_far = Operation {
        sequence: 2,
        kind: Kind::Insert { offset: 999, text: "x".into() },
        ..first.clone()
    };
    rows.push(CheckRow {
        state: if apply(&too_far).is_err() { "held" } else { "REFUSED" },
        check: "an-offset-past-the-end-is-refused",
        detail: "offset 999 into a 6 character pad".to_string(),
    });

    let second = Operation {
        sequence: 2,
        from: "buffy".into(),
        kind: Kind::Insert { offset: 6, text: "world".into() },
        ..first.clone()
    };
    let second_ok = apply(&second).is_ok();
    let rendered = operations(&probe_pad).map(|ops| render_text(&ops)).unwrap_or_default();
    rows.push(CheckRow {
        state: if second_ok && rendered == "hello world" { "held" } else { "REFUSED" },
        check: "two-agents-editing-one-pad-produce-one-document",
        detail: format!("{rendered:?} from 2 authors"),
    });

    // A stroke shares the envelope and carries a different body.
    let stroke = Operation {
        sequence: 3,
        from: "buffy".into(),
        kind: Kind::Stroke {
            points: vec![(0.0, 0.0), (0.5, 0.5), (1.0, 0.25)],
            colour: "#f0c454".into(),
        },
        ..first.clone()
    };
    rows.push(CheckRow {
        state: if apply(&stroke).is_ok() { "held" } else { "REFUSED" },
        check: "a-stroke-draws-on-the-same-pad",
        detail: "3 points, family gold".to_string(),
    });

    let with_stroke = read(&probe_pad);
    rows.push(CheckRow {
        state: if with_stroke.get("strokes").and_then(Value::as_array).map(Vec::len) == Some(1) {
            "held" } else { "REFUSED" },
        check: "the-pad-reports-its-strokes-separately-from-its-text",
        detail: with_stroke.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
    });

    // An operation edited after the fact must be refused.
    let forged = first.line().replace("hello ", "HELLO ");
    rows.push(CheckRow {
        state: if Operation::from_line(&forged).is_err() { "held" } else { "REFUSED" },
        check: "a-tampered-pad-operation-is-refused",
        detail: format!("{:?}", Operation::from_line(&forged).err()),
    });

    // Two agents must agree on the digest, so the envelope cannot depend on map order.
    let same = Operation { at_ms: first.at_ms, ..first.clone() };
    rows.push(CheckRow {
        state: if same.digest() == first.digest() { "held" } else { "REFUSED" },
        check: "the-same-operation-digests-the-same",
        detail: first.digest(),
    });

    let _ = std::fs::remove_file(path_for(&probe_pad));
    rows
}
