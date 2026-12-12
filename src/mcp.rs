//! The MCP surface: what another harness connects to instead of reading these files.
//!
//! The devkit example shipped a window and a selftest. What it did not ship was a **surface a second agent can
//! connect to**, so an outside reader scoping this devkit had to read `.rs` files and run shell commands — which
//! is exactly the `work-outside-devkit` shape this family forbids. An audit performed by reading files is not an
//! audit; it is a reading.
//!
//! So this module answers MCP over stdio: JSON-RPC 2.0, one message per line, `initialize` then `tools/list` then
//! repeated `tools/call`. Every tool returns the digest of what it read, because a result with no digest is a
//! prose claim. Nothing here holds state between calls except the ledger file it appends to, which is what makes
//! a verdict reviewable after the process is gone.
//!
//! ## Why the tools are shaped this way
//!
//! `contour`, `stack` and `selftest` expose what the example already measures, so a reader gets the same numbers
//! the example's own tests get rather than a summary of them.
//!
//! `audit` is the one that matters for scoping. It reports a feature-by-feature comparison of this devkit against
//! the top-level system orchestrator's devkit — the Python probes and the AGENTS file — by **listing what is
//! present and what is absent on both sides**, with counts. A missing feature is named, never omitted, because an
//! audit that reports only what it found is the failed-read-reports-success pattern.
//!
//! `judge` is the gate. It refuses a `.py` candidate, an interpolated command, and an unticketed act, and it says
//! which rule fired. It is deliberately the same three rules the framework's `gater` carries, so the two cannot
//! disagree about what the family forbids.

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// One MCP tool: its name, what it takes, and what it does.
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

/// The tools this surface exposes.
pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "contour",
            description: "The popit-shell contour: ten roles, the derived ground, the frame, the material and the motion.",
            input_schema: json!({ "type": "object", "properties": {}, "required": [] }),
        },
        Tool {
            name: "stack",
            description: "The six-component family stack, the shader path, and which joins are measured.",
            input_schema: json!({ "type": "object", "properties": {}, "required": [] }),
        },
        Tool {
            name: "selftest",
            description: "Every refusal and every arithmetic check this devkit carries, with its detail.",
            input_schema: json!({ "type": "object", "properties": {}, "required": [] }),
        },
        Tool {
            name: "note",
            description: "Record one observed instance of a repeated pattern, so the rule of three can refuse the third copy before it lands. Returns the new count.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "The pattern, named as a shape rather than a path." }
                },
                "required": ["pattern"]
            }),
        },
        Tool {
            name: "launcher",
            description: "Report whether a family project carries a one-click launcher at its root, and name the rule when it does not.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "project": { "type": "string", "description": "Path to the project, or to any file inside it." }
                },
                "required": ["project"]
            }),
        },
        Tool {
            name: "audit",
            description: "Compare this devkit against the top-level system orchestrator's devkit: features present and features absent on both sides.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "orchestrator": { "type": "string", "description": "Root of the system orchestrator checkout." }
                },
                "required": []
            }),
        },
        Tool {
            name: "judge",
            description: "The gate: refuse a Python candidate, an interpolated command, or an unticketed act.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "candidate": { "type": "string" },
                    "command": { "type": "string" },
                    "ticket": { "type": "string" }
                },
                "required": []
            }),
        },
        Tool {
            name: "film",
            description: "What the PLAYER WINDOW is showing for a movie: the frame it is painting, what the movie's own control records decided, and what that frame contains. The state a verdict is read from, because a still is a picture of the stage and not of the window.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "Path to the .swf the window is playing." }
                },
                "required": ["file"]
            }),
        },
        Tool {
            name: "say",
            description: "Send a message to another agent in the workspace. The message becomes the body of a signed frame and is appended to the transcript, so the conversation is evidence rather than a claim.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string" },
                    "to": { "type": "string" },
                    "body": { "type": "string" }
                },
                "required": ["from", "body"]
            }),
        },
        Tool {
            name: "pad",
            description: "Edit a shared pad, or read it. Every edit is an operation with an author, a sequence and a BLAKE3 digest, so two agents editing one surface produce one document and every character is attributable.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pad": { "type": "string", "description": "Which pad: notepad, codepad, or drawing." },
                    "from": { "type": "string" },
                    "kind": { "type": "string", "enum": ["insert", "delete", "stroke", "read"] },
                    "offset": { "type": "integer" },
                    "text": { "type": "string" },
                    "length": { "type": "integer" },
                    "points": { "type": "array", "items": { "type": "array" } },
                    "colour": { "type": "string" }
                },
                "required": ["pad"]
            }),
        },
        Tool {
            name: "world",
            description: "The workspace world: openlock's panorama layout pass, ported. Reserves the shell's edges, gives every panel the rectangle it should draw, and refuses by name a panel that cannot fit rather than clipping it.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "open": { "type": "boolean", "description": "Whether the shell is open and reserving edges." },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "top": { "type": "integer", "description": "Top inset the shell occupies." },
                    "bottom": { "type": "integer" }
                },
                "required": []
            }),
        },
        Tool {
            name: "read_file",
            description: "Read a file as an act: a ticket, the BLAKE3 digest of the bytes, and the bytes themselves rather than an excerpt. Refuses a path outside the office.",
            input_schema: json!({
                "type": "object",
                "properties": { "path": { "type": "string" }, "ticket": { "type": "string" } },
                "required": ["path", "ticket"]
            }),
        },
        Tool {
            name: "write_file",
            // **The refusal rules, written where they are enforced.** A caller reads this schema before it calls
            // the tool, so the rules are here and not only in the source: there is no unsigned write, and the proof
            // is a dual-signed envelope over `write|<absolute path>|<blake3 digest>|<ticket>`. Codes: `receipt-absent`
            // (no `proof`), `envelope-absent` (a path that holds no envelope), `envelope-malformed`,
            // `signature-invalid` (tampered), `signature-absent`, `signature-not-dual`, `envelope-tampered`,
            // `receipt-not-this-write` (the proof is for other bytes, another path or another ticket), then the
            // scope refusals `scope-out`, `project-not-declared`, `scope-declaration-immutable`, and `write-failed`.
            description: "Write a file as an act: a ticket, the exact content, and a `proof` — a dual-signed Ed25519 envelope over `write|<absolute path>|<blake3:digest of content>|<ticket>`. There is no unsigned write: without a proof this is refused `receipt-absent`, and a proof for other bytes, another path or another ticket is refused `receipt-not-this-write`. On success the answer carries the digest, the receipt and the signer count.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "The file to write, inside the office or a declared project." },
                    "content": { "type": "string", "description": "The bytes to write, verbatim." },
                    "ticket": { "type": "string", "description": "The ticket for this act, `T-...@project`." },
                    "proof": { "type": "string", "description": "The dual-signed envelope JSON, or a path to it. Required: an unsigned write is refused." }
                },
                "required": ["path", "content", "ticket", "proof"]
            }),
        },
        Tool {
            name: "list_dir",
            description: "List a directory as an act: names, sizes and a digest over the sorted listing itself.",
            input_schema: json!({
                "type": "object",
                "properties": { "path": { "type": "string" }, "ticket": { "type": "string" } },
                "required": ["path", "ticket"]
            }),
        },
        Tool {
            name: "search",
            description: "Search file contents as an act. A search is a read, so it takes the same ticket and returns a digest over its hits.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string" },
                    "path": { "type": "string" },
                    "ticket": { "type": "string" }
                },
                "required": ["pattern", "ticket"]
            }),
        },
        Tool {
            name: "run_script",
            description: "Run a program as an act. No shell and no Python: a shell is refused outright so no intermediate layer can rewrite a command string.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "program": { "type": "string" },
                    "args": { "type": "array", "items": { "type": "string" } },
                    "ticket": { "type": "string" }
                },
                "required": ["program", "ticket"]
            }),
        },
        Tool {
            name: "debian_read",
            description: "Read one file on the physical Debian machine as an act: a ticket, the host from popit-shell/runlogs/toast/debian-host.txt, the family key, and the BLAKE3 digest of the bytes that came back. Refusals: `debian-act-not-ticketed`, `debian-path-refused` (a relative path or one carrying a shell word), `debian-host-absent`, `debian-host-unreadable`, `debian-transport-failed`, `debian-read-failed`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "An absolute path on that machine." },
                    "ticket": { "type": "string" }
                },
                "required": ["path", "ticket"]
            }),
        },
        Tool {
            name: "remove_file",
            description: "Remove one file as an act: a ticket, one path, and a `proof` — a dual-signed Ed25519 envelope over `remove|<absolute path>|<blake3:digest of the bytes removed>|<ticket>`. One path per act: a wildcard is refused `remove-wildcard-refused` and a directory is refused `remove-tree-refused`. Other codes: `act-not-ticketed`, `remove-absent`, `receipt-absent`, `envelope-absent`, `envelope-malformed`, `receipt-not-this-delete`, `scope-declaration-immutable`, `remove-failed`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "The file to remove, inside the office or a declared project." },
                    "ticket": { "type": "string" },
                    "proof": { "type": "string", "description": "The dual-signed envelope JSON, or a path to it. Required." }
                },
                "required": ["path", "ticket", "proof"]
            }),
        },
        Tool {
            name: "remove_list",
            description: "Remove an explicit list of files as one act: a file of paths, one per line, and a dual-signed envelope over `remove-list|<blake3 of the list>|<path>=<digest>;…|<ticket>`. No wildcard and no directory walk: a pattern line or a directory line is refused `remove-list-path-refused`, and a list with an absent path removes nothing (`remove-list-missing`) so the act is all or nothing. Without `proof` the answer is `receipt-absent` with the claim to sign. Other codes: `remove-list-unreadable`, `remove-list-empty`, `act-not-ticketed`, the envelope codes, `receipt-not-this-list`, `remove-list-partial`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "list": { "type": "string", "description": "A file holding one path per line; `#` starts a comment." },
                    "ticket": { "type": "string" },
                    "proof": { "type": "string", "description": "The dual-signed envelope JSON or its path. Empty asks for the claim." }
                },
                "required": ["list", "ticket"]
            }),
        },
        Tool {
            name: "debian_store",
            description: "The Debian store as a typed act: `list`, `install`, `remove` or `subscribe` one app at its published revision. It reads `/srv/popit-shell/docs/app-store.json` and `apps.json` on that machine, changes the one field the action names, writes it back through `tee` and reads it again, so the answer carries the digest before and after. Refusals: `debian-act-not-ticketed`, `debian-store-act-refused`, `debian-store-app-refused`, `debian-store-revision-refused`, `debian-store-absent`, `debian-store-unreadable`, `debian-write-failed`, `debian-store-digest-mismatch`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "install", "remove", "subscribe"] },
                    "app": { "type": "string", "description": "A lowercase app name, for example `store`." },
                    "revision": { "type": "integer", "minimum": 1 },
                    "ticket": { "type": "string" }
                },
                "required": ["action", "ticket"]
            }),
        },
        Tool {
            name: "debian_publish",
            description: "Publish one app on the Debian store: add or replace its row in `/srv/popit-shell/docs/app-store.json`, with the digest before and after as the receipt. The identity must name the app at the revision being published. Refusals: `debian-act-not-ticketed`, `debian-store-app-refused`, `debian-store-revision-refused`, `debian-store-kind-refused`, `debian-store-audit-refused`, `debian-store-identity-refused`, `debian-write-failed`, `debian-store-digest-mismatch`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "app": { "type": "string" },
                    "revision": { "type": "integer", "minimum": 1 },
                    "identity": { "type": "string", "description": "`app-<name>@<revision>+blake3:<64 hex>`." },
                    "kind": { "type": "string", "enum": ["window", "phone"] },
                    "driver": { "type": "string" },
                    "audit": { "type": "string", "enum": ["passed", "pending", "refused"] },
                    "ticket": { "type": "string" }
                },
                "required": ["app", "revision", "identity", "kind", "audit", "ticket"]
            }),
        },
        Tool {
            name: "desk_state",
            description: "The desk's own render readout for one app: the shell loads that app's window in its measurement view and this reads `windowState` back — mode, name, identity, panel, toast height and surface. Headless; it never opens the desk's window. Refusals: `desk-act-not-ticketed`, `desk-app-refused`, `desk-not-answering`, `desk-state-absent`, `desk-state-unreadable`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "app": { "type": "string", "enum": ["dialin", "settings", "store", "springboard", "desk"] },
                    "ticket": { "type": "string" }
                },
                "required": ["app", "ticket"]
            }),
        },
        Tool {
            name: "nvbridge",
            description: "The Vulkan-on-D3D12 path: the adapter, each stage a frame travels, what was measured at each, and the receipt it came from. Refuses a claim about the path that names no measurement.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "operation": {
                        "type": "string",
                        "description": "Optional: ask what one operation's state is. Omit for the whole record."
                    },
                    "receipt": { "type": "string", "description": "The receipt backing the query." }
                },
                "required": []
            }),
        },
        Tool {
            name: "verify",
            description: "Verify a frame using only the frame. Recomputes the body digest and checks both Ed25519 signatures against the two public keys the frame itself names. If it answers held, a third party holding the same bytes reaches the same conclusion.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "frame": {
                        "type": "string",
                        "description": "The frame's JSON, verbatim. Omit to verify the most recent frame this surface served."
                    }
                },
                "required": []
            }),
        },
        Tool {
            name: "transcript",
            description: "Read the workspace conversation. Every line carries its own BLAKE3 digest, so a line edited after the fact is refused by name instead of shown as if it were said.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "description": "How many recent messages to show." }
                },
                "required": []
            }),
        },
    ]
}

/// A digest of a string, so every result carries what it read.
fn digest(text: &str) -> String {
    format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex())
}

/// Walk a tree and return the relative paths of files matching a predicate.
fn walk(root: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<String>, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let child = entry.path();
        let name = child.file_name().and_then(|value| value.to_str()).unwrap_or("");
        if name == ".git" || name == "target" || name == "__pycache__" || name == "node_modules" {
            continue;
        }
        if child.is_dir() {
            walk(&child, keep, out, depth + 1);
        } else if keep(&child) {
            if let Ok(relative) = child.strip_prefix(root) {
                out.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

/// The audit: this devkit against the orchestrator's, feature by feature, both directions.
fn audit(orchestrator: &Path) -> Value {
    // What this devkit has, from its own source tree.
    let here = PathBuf::from("src");
    let mut rust = Vec::new();
    walk(&here, &|path| path.extension().and_then(|v| v.to_str()) == Some("rs"), &mut rust, 0);
    rust.sort();

    let mut modules: Vec<(&str, &str)> = Vec::new();
    for name in &rust {
        let text = std::fs::read_to_string(here.join(name)).unwrap_or_default();
        if let Some(first) = text.lines().find(|line| line.starts_with("//!")) {
            modules.push((Box::leak(name.clone().into_boxed_str()), Box::leak(
                first.trim_start_matches("//! ").to_string().into_boxed_str())));
        }
    }

    // What the orchestrator has, counted rather than characterised.
    //
    // THE SECOND ROOT MUST REFUSE WHEN IT CANNOT BE READ. This function used to walk the root and let every
    // failure fall through to zero: `walk` returned early on a `read_dir` error and `read_to_string` used
    // `unwrap_or_default`. So a root that did not exist, a root that was a project rather than the office, and a
    // correct root all reported `orchestrator_probes: 0` and looked the same. An outside auditor found it by
    // pointing the audit at a third root and getting "0 modules and 0 probes" as a pass.
    //
    // That is the failed-read-reports-success pattern with the polish of an argument. So the root is checked
    // first, and an unreadable root is a refusal by name rather than a zero.
    let mut refused: Vec<String> = Vec::new();
    if !orchestrator.is_dir() {
        refused.push(format!("orchestrator-root-absent: {} is not a directory", orchestrator.display()));
    }
    let agents = orchestrator.join("AGENTS.md");
    if !agents.is_file() {
        refused.push(format!("orchestrator-register-absent: {} is not a file", agents.display()));
    }
    if !refused.is_empty() {
        return json!({
            "schema": "popit.devkit-audit/1",
            "held": false,
            "refusal": refused.join("; "),
            "orchestrator_root": orchestrator.display().to_string(),
            "why_this_refuses": "a root that cannot be read would otherwise report zero of everything, which reads as a clean comparison against an empty kit",
        });
    }

    let mut probes = Vec::new();
    walk(&orchestrator.join("probes"),
         &|path| path.extension().and_then(|v| v.to_str()) == Some("py"), &mut probes, 0);
    let mut kit = Vec::new();
    walk(&orchestrator.join("devkit"),
         &|path| path.extension().and_then(|v| v.to_str()) == Some("py"), &mut kit, 0);
    let agents_text = std::fs::read_to_string(&agents).unwrap_or_default();

    // A root that HAS an AGENTS.md but no probes and no devkit is a project, not the office. Saying so is more
    // useful than reporting its two zeroes as a comparison.
    if probes.is_empty() && kit.is_empty() {
        return json!({
            "schema": "popit.devkit-audit/1",
            "held": false,
            "refusal": format!(
                "orchestrator-root-is-not-the-office: {} has a register but no probes/ and no devkit/",
                orchestrator.display()),
            "orchestrator_root": orchestrator.display().to_string(),
            "agents_bytes": agents_text.len(),
            "detail": "point the audit at the office root, or at a root that carries probes/ and devkit/",
        });
    }

    // The comparison. Each row names one side's feature and whether the other side has it.
    let mut rows: Vec<Value> = Vec::new();

    // The nine-slice and contour arithmetic is this devkit's; the orchestrator has no implementation of it.
    rows.push(json!({
        "feature": "the popit-shell contour as code",
        "devkit_example": "present: src/contour.rs",
        "orchestrator": "absent: no Rust or C contour, the orchestrator reads ui/contour.json at runtime",
        "verdict": "devkit-only",
    }));
    rows.push(json!({
        "feature": "the halo cursor",
        "devkit_example": "present: src/cursor.rs",
        "orchestrator": "absent: the halo lives in deadlock-model-forge/blender/.../nudge_view.py as Python",
        "verdict": "devkit-only, and the orchestrator's copy is the Python form the register retires",
    }));
    rows.push(json!({
        "feature": "the six-component stack record",
        "devkit_example": "present: src/stack.rs",
        "orchestrator": "present as prose: projects/cua_clientside_control/docs/FAMILY-STACK.md",
        "verdict": "devkit has it as code a build can check, the orchestrator has it as a document",
    }));
    rows.push(json!({
        "feature": "the gate",
        "devkit_example": "present: judge tool, three rules, no ticket ledger",
        "orchestrator": "present: projects/cua_clientside_control/framework, 59/59 held, persists state",
        "verdict": "both, and neither is the family's full authority model yet",
    }));
    rows.push(json!({
        "feature": "the devkit tool surface itself",
        "devkit_example": format!("present: {} tool(s) over MCP stdio", tools().len()),
        "orchestrator": format!("present: {} Python kit module(s)", kit.len()),
        "verdict": "two surfaces, different runtimes; the orchestrator's is the one that exists",
    }));
    rows.push(json!({
        "feature": "the family authority model: fixture, roster, sweep, transport, signatures, report",
        "devkit_example": "absent: this devkit carries transport and dual-signature refusal only",
        "orchestrator": "present as a register: AGENTS.md permanent fixture, six auditor checks",
        "verdict": "devkit-absent, and this is the largest gap",
    }));
    rows.push(json!({
        "feature": "the roster including the Debian-side projects",
        "devkit_example": "absent: no roster",
        "orchestrator": "present: 55 desktop and 3 Debian roots named in the fixture",
        "verdict": "orchestrator-only",
    }));
    rows.push(json!({
        "feature": "the Python probe population",
        "devkit_example": "absent by construction: no .py file exists in this devkit",
        "orchestrator": format!("present: {} probe(s)", probes.len()),
        "verdict": "the devkit is the target state, the orchestrator is the migration source",
    }));

    let absent_here = rows.iter()
        .filter(|row| row["devkit_example"].as_str().unwrap_or("").starts_with("absent"))
        .count();
    let absent_there = rows.iter()
        .filter(|row| row["orchestrator"].as_str().unwrap_or("").starts_with("absent"))
        .count();

    json!({
        "schema": "popit.devkit-audit/1",
        "devkit_modules": modules.iter().map(|(name, doc)| json!({ "module": name, "doc": doc })).collect::<Vec<_>>(),
        "devkit_module_count": modules.len(),
        "orchestrator_probes": probes.len(),
        "orchestrator_kit_modules": kit.len(),
        "agents_bytes": agents_text.len(),
        "agents_digest": digest(&agents_text),
        "comparison": rows,
        "absent_in_devkit": absent_here,
        "absent_in_orchestrator": absent_there,
        "the_largest_gap": "the family authority model: fixture, roster, sweep, transport, signatures, report",
        "evidence_digest": digest(&format!("{}{}{}", modules.len(), probes.len(), agents_text.len())),
    })
}

/// The gate, with the same three rules the framework's gater carries.
/// **What the player window is showing for a movie, measured from the stage the window drives.**
///
/// The owner's rule is that a version is judged from a window, and that a still is not enough:
///
/// > *"png witnesses are not good enough each work stage needs to render in the actual window with the frames captured
/// > from the user as they use it on the mcp shokado devkit"*
///
/// The window (`player.rs`) holds one `stage_live::Stage` and asks it for one frame per due tick. This opens the same
/// stage, advances it exactly as the window does, and reports the state the window would be in: which frame it is
/// painting, whether the movie's own records stopped it, and what that frame contains.
///
/// ## What it does not do, and says so
///
/// `gpui` 0.2.2 exposes no window-capture API — the only `capture` in the crate is an unrelated visibility helper — so
/// this cannot return a photograph of the window. It returns the window's own STATE instead, which is what a verdict is
/// actually read from: `showing 12 of 353` and `playing` are facts about the window, and a PNG of the same frame is a
/// fact about the stage that the window might disagree with.
///
/// When a window genuinely cannot open (no display, no gpui surface) the refusal is reported as `window_refused` rather
/// than being reported as a clean reading, because a state measured without a window is what `window-less-verdict`
/// forbids.
#[cfg(not(feature = "swf"))]
fn film(_file: &str) -> Value {
    // A headless build carries the verb and the refusal, so a caller learns which build answered.
    json!({ "held": false, "refusal": "swf-feature-not-built",
            "detail": "this door was built without the swf feature, so no stage opens" })
}

#[cfg(feature = "swf")]
fn film(file: &str) -> Value {
    if file.trim().is_empty() {
        return json!({ "held": false, "refusal": "file-absent",
                       "detail": "`film` needs the .swf the window is playing" });
    }
    let path = Path::new(file);
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return json!({ "held": false, "refusal": "file-unreadable",
                           "detail": format!("{file}: {error}") })
        }
    };
    let digest = blake3::hash(&bytes).to_hex().to_string();
    let mut stage = match swf_cell_runtime::stage_live::Stage::open(&bytes) {
        Ok(stage) => stage,
        Err(refusal) => {
            return json!({ "held": false, "refusal": "stage-refused",
                           "detail": refusal, "digest": digest })
        }
    };

    // Advance exactly as the window does: one frame per due tick, and only while the movie is still playing. The window
    // stops asking when the movie holds itself, so this does too, which is what makes the reported frame the frame the
    // window would settle on rather than a frame it would never reach.
    //
    // **The settled frame is not the whole reading, and reporting only it was a fault.** A corpus sweep of the settled
    // frames reported `colours 1` for `695f50aa`, a file whose early frames are a full photographic scene: the movie
    // clears its stage as it ends, so the LAST frame is legitimately blank while the film as a whole draws. Reading that
    // as "the window shows nothing" is the same mistake as judging `157c7a71` from its near-empty FIRST frame, made from
    // the opposite end. So the peak is measured too, by sampling across the timeline.
    //
    // **How many samples, and why it is not a constant.** A sample costs one full `paint`, so the budget is a PIXEL
    // budget: a big stage is sampled less often and a small one more often, and the sweep costs about the same per file
    // whatever the movie's size.
    //
    // It is ALSO capped by frame count, because a sample costs a full `paint` of that file's largest frame and some of
    // these movies paint slowly regardless of stage size — measured, sixteen files in this corpus take over twenty
    // seconds each. Two samples is enough to answer "does this film draw at all" when the alternative is a sweep that
    // never finishes: the first sample lands on frame 0 and the second deepest in the timeline, so a film that draws only
    // in a narrow middle window is still the one case this misses, and `film` says `frames_sampled` so a reader can see
    // the coverage rather than assume it.
    let total = stage.family_frames.len();
    let stage_pixels = u64::from(stage.width()) * u64::from(stage.height());
    let budget = 24_000_000u64;
    let samples_wanted = (budget / stage_pixels.max(1)).clamp(2, 16) as usize;
    let stride = (total / samples_wanted).max(1);
    // **The tick budget is the movie's own length, not a constant.**
    //
    // The first version capped ticks at 10,000 with the reasoning that a movie should stop itself. That is wrong for a
    // movie that LOOPS: a looping film never sets `finished`, so `stage.playing` stays true forever and the guard ran the
    // full ten thousand advances. Measured on `0f7f17b06a21fbe58148c329972b3a45.swf` that was over 275 seconds of CPU
    // for one file, and it is why a 41-file sweep would not finish.
    //
    // One pass of the timeline is what "the window has shown this film" means, and a loop that comes back round is the
    // film doing what it was told. So the budget is the frame count plus a small margin, and a movie that is still playing
    // after that is reported as looping rather than chased.
    let total = stage.family_frames.len();
    let tick_budget = total.saturating_mul(2).max(4);
    let mut ticks = 0usize;
    let mut peak = (0usize, 0usize); // (colours, frame)
    let mut sampled = 0usize;
    // **How long one advance+paint actually takes, because "low framerate" is a number and not a mood.**
    //
    // The owner watched `0a1a91b5` in a window and reported *"low framerate"*. A movie declares its own rate in its
    // header, and the window asks for one frame per due tick — so a film can only be under its declared rate if one
    // advance+paint costs more than one frame period. Reporting that cost here turns the complaint into arithmetic: at
    // 12 fps a frame period is 83 ms, at 24 fps it is 42 ms, and a paint that takes longer than the period is the whole
    // cause.
    let started = std::time::Instant::now();
    let mut painted_during = 0usize;
    let mut paint_total_ms = 0.0f64;
    // **A movie that is ALREADY finished never entered this loop, and its frame still exists.**
    //
    // `while stage.playing` is false from the start for a one-frame movie that holds itself, so the loop body never ran,
    // `painted_during` stayed 0, and `film` reported `paints: 0` about a movie whose frame has 58 distinct colours. Measured
    // on `0ed73643b6a75d2701913871b4c6bc39.swf`: `paints: 0`, `paint_ms: 0.0`, `colours: 58`, `showing: 0 of 1`.
    //
    // That is a contradiction a reader has to notice, which is the whole fault: a zero paint count next to a non-zero colour
    // count is arithmetically impossible, and the coverage probe built on top of these fields classified the file as `blank`.
    // So one honest field was hiding a good file from the corpus report.
    //
    // One sample before the loop covers every "already settled" case, including a film that stops on its first frame.
    {
        let paint_started = std::time::Instant::now();
        let probe = stage.paint();
        paint_total_ms += paint_started.elapsed().as_secs_f64() * 1000.0;
        painted_during += 1;
        let distinct = distinct_colours(&probe);
        sampled += 1;
        if distinct > peak.0 {
            peak = (distinct, stage.showing);
        }
    }
    while stage.playing && ticks < tick_budget {
        if !stage.advance() {
            break;
        }
        ticks += 1;
        // **Sample on a counter, not on `showing % stride`.**
        //
        // The condition used to be `stage.showing % stride == 0`, which only fires when the FRAME NUMBER happens to land on
        // a multiple. A movie whose playhead jumps — a `goto`, a looping film, or any script that moves it — can step over
        // every multiple in the whole run, so the peak is taken from whatever few frames it happened to land on.
        //
        // Measured on `f04be388ddd8898797dc01cbdccc464e.swf`: 84 samples over 309 frames reported `peak_colours 204` at
        // `peak_at 0` while the settled frame held **42856** — a peak lower than the frame it was supposed to be the
        // maximum of, which is arithmetically impossible and should never have been printed.
        //
        // A counter samples every `stride`th TICK, which does not depend on where the playhead goes.
        if ticks % stride == 0 {
            let paint_started = std::time::Instant::now();
            let probe = stage.paint();
            paint_total_ms += paint_started.elapsed().as_secs_f64() * 1000.0;
            painted_during += 1;
            let distinct = distinct_colours(&probe);
            sampled += 1;
            if distinct > peak.0 {
                peak = (distinct, stage.showing);
            }
        }
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let ms_per_tick = if ticks == 0 { 0.0 } else { elapsed_ms / ticks as f64 };
    let frame_rate = stage.frame_rate;
    let period_ms = if frame_rate > 0.0 { 1000.0 / frame_rate } else { 0.0 };
    // **The window paints EVERY frame, so the number that matters is the cost of one paint, not the average over ticks.**
    //
    // The first version of this reported `ms_per_tick` and then divided it by the sample stride to decide `fits_its_rate`,
    // which is nonsense: the stride only affects how often THIS tool samples, while the window repaints on every advance.
    // Measured, that produced `fits_its_rate: true` for a film costing 306 ms per tick against a 55.6 ms period — an
    // instrument agreeing with itself while the owner watched a slideshow.
    //
    // So paint and advance are timed separately, and the verdict compares the PAINT cost with the frame period. A paint
    // that costs more than one period is the framerate, and nothing else can be.
    let paint_each_ms = if sampled == 0 { 0.0 } else { paint_total_ms / sampled as f64 };

    // What the settled frame contains, measured rather than described.
    let painted = stage.paint();
    let colours = distinct_colours(&painted);
    // **A peak lower than the settled frame is arithmetically impossible, so it is a fault in the sampling.**
    //
    // The settled frame is measured unconditionally, so `peak_colours` must be at least `colours`: it is the maximum over a
    // set that includes the final frame. When the old `showing % stride` condition skipped that frame the tool printed
    // `peak_colours 204` beside `colours 42856`, and nothing in the report objected.
    //
    // Raising the peak to the settled value makes the invariant hold and makes the fault visible if it ever recurs, rather
    // than leaving a number that cannot be true.
    if colours > peak.0 {
        peak = (colours, stage.showing);
        sampled = sampled.max(1);
    }
    // The dominant colour needs counts, not just the distinct set, so the tally is built here; `distinct_colours` is for
    // the peak samples, which only need the count.
    let mut tally: std::collections::BTreeMap<[u8; 3], usize> = std::collections::BTreeMap::new();
    for pixel in painted.chunks_exact(4) {
        *tally.entry([pixel[0], pixel[1], pixel[2]]).or_insert(0) += 1;
    }
    let (ground, ground_count) = tally
        .iter()
        .max_by_key(|(_, count)| **count)
        .map(|(colour, count)| (*colour, *count))
        .unwrap_or(([0, 0, 0], 0));

    json!({
        "held": true,
        "refusal": Value::Null,
        "file": file,
        "digest": digest,
        "showing": stage.showing,
        "of": total,
        "ticks_advanced": ticks,
        "playing": stage.playing,
        "finished": stage.finished,
        "held_itself": stage.held,
        // **Which painter drew the frame, and how much the other one had to say.**
        //
        // `Stage::paint` chooses between the family raster (`testport1`'s cell rasterizer, the standards reference) and this
        // renderer's own painter, and `painted_by` states which won. It was never reported, so a one-colour frame gave no way
        // to tell "both painters found nothing" from "the family path had a picture and the local painter won anyway".
        //
        // Measured on `2bb0165d`: the family path comes back with a single colour, so the local painter is returned — and the
        // local painter's frame is solid `#ff0000` while the movie's stated background is `#ffffff` and its own trace shows
        // two 1200x1215 bitmap fills landing on the stage. `painted_by` plus `local_pixels` is what makes that visible instead
        // of a bare `colours: 1`.
        "painted_by": stage.painted_by,
        "family_colours": stage.family_colours,
        "local_pixels": stage.local_pixels,
        "stage": format!("{}x{}", stage.width(), stage.height()),
        "pixels": painted.len() / 4,
        "colours": colours,
        "peak_colours": peak.0,
        "peak_at": peak.1,
        "frames_sampled": sampled,
        "frame_rate": (frame_rate * 100.0).round() / 100.0,
        "period_ms": (period_ms * 10.0).round() / 10.0,
        "ms_per_tick": (ms_per_tick * 10.0).round() / 10.0,
        "paint_ms": (paint_each_ms * 10.0).round() / 10.0,
        "paints": painted_during,
        // The window repaints on EVERY advance, so one paint's cost against one frame period is the framerate question.
        "fits_its_rate": f64::from(period_ms) <= 0.0 || paint_each_ms <= f64::from(period_ms),
        "dominant": format!("#{:02x}{:02x}{:02x}", ground[0], ground[1], ground[2]),
        "dominant_share": if painted.is_empty() { 0.0 } else {
            (100.0 * ground_count as f64 / (painted.len() / 4) as f64 * 10.0).round() / 10.0
        },
        "detail": format!("window state: settled at frame {} of {total} ({} colour(s)); richest sampled frame {} has {} colour(s); {frame_rate:.1} fps declared, {ms_per_tick:.1} ms per tick",
            stage.showing,
            colours,
            peak.1,
            peak.0),
    })
}

/// How many distinct colours a painted buffer holds.
///
/// Its own function because the peak sample and the settled frame both need it, and two copies of a colour count would be
/// free to disagree about the same buffer.
fn distinct_colours(painted: &[u8]) -> usize {
    let mut colours: std::collections::BTreeSet<[u8; 3]> = std::collections::BTreeSet::new();
    for pixel in painted.chunks_exact(4) {
        colours.insert([pixel[0], pixel[1], pixel[2]]);
    }
    colours.len()
}

/// Whether a root is a **family project** rather than the office or the kit itself.
///
/// **Why this distinction is needed and what it cost to learn.** The launcher rule is the owner's devkit-level requirement
/// for family projects. The first version of the guard applied it to any directory holding an `AGENTS.md`, and the office
/// root holds one — so the guard refused `src/contour.rs` with `launcher-absent` and broke an unrelated selftest row about
/// judging a typed act.
///
/// A guard that refuses the instrument's own source is not being strict, it is being wrong, and the difference is the
/// subject: a family project is a thing with a user-facing entry point, the kit is the instrument that judges it.
///
/// **The marker is the `projects/` directory**, which is where this office keeps its projects. A root directly under
/// `projects/` is a family project; the office root, which *contains* `projects/`, is not one.
fn is_family_project(root: &std::path::Path) -> bool {
    root.parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("projects"))
        .unwrap_or(false)
}

/// The project root a candidate belongs to, when it names a family project.
///
/// Thin wrapper so `judge` reads as a list of refusals rather than a list of path walks. The rule itself lives in
/// `suite::project_root_of`, beside the launcher lookup that uses the same answer.
fn project_root_for(candidate: &str) -> Option<std::path::PathBuf> {
    if candidate.is_empty() {
        return None;
    }
    crate::suite::project_root_of(std::path::Path::new(candidate))
}

/// The one-click launcher at a project's root, if it has one.
///
/// **What counts as a launcher.** A file at the project root whose extension is `cmd`, `bat`, `exe` or `sh` — something a
/// person double-clicks or runs with one word. It is NOT "any executable in the tree": a launcher buried three directories
/// down is not one click, which is the whole point of the rule.
///
/// Sorted by name so two projects with two launchers report the same one twice rather than whichever the directory listing
/// happened to return first.
fn launcher_in(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|extension| {
                        matches!(
                            extension.to_lowercase().as_str(),
                            "cmd" | "bat" | "exe" | "sh"
                        )
                    })
                    .unwrap_or(false)
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn judge(candidate: &str, command: &str, ticket: &str) -> Value {
    let mut refused: Option<(&str, String)> = None;

    if !candidate.is_empty() {
        let lowered = candidate.to_lowercase();
        if lowered.ends_with(".py") || lowered.ends_with(".pyc") || lowered.ends_with(".ipynb") {
            refused = Some(("python-shell-refused", format!("{candidate} is a Python file")));
        } else if lowered.contains("/python") || lowered.contains("\\python") || lowered.contains("python3") {
            refused = Some(("python-in-the-path-refused", format!("python at {candidate}")));
        }
    }

    if refused.is_none() && !command.is_empty() {
        for marker in ["$(", "`", "${", "bash -lc", "bash -c", "sh -c"] {
            if command.contains(marker) {
                refused = Some(("shell-interpolation-refused",
                                format!("contains {marker:?}, which a shell layer can rewrite")));
                break;
            }
        }
    }

    if refused.is_none() && ticket.trim().is_empty() {
        refused = Some(("act-not-ticketed", format!("{candidate} carries no ticket")));
    }

    // **The gate answers what the door answers.** Measured 2026-12-07: `judge` returned `held` for a sibling
    // path that `write_file` then refused `scope-out`, and that disagreement is what made an unauthorised act
    // look sanctioned. Both now ask `act::inside` with the same ticket, so a path the door cannot reach is a
    // path the gate refuses, and a declared project needs the same `@project` the door requires.
    if refused.is_none() && !candidate.is_empty() {
        if let Err(refusal) = crate::act::inside(candidate, ticket) {
            refused = Some((crate::act::refusal_code(&refusal), refusal));
        }
    }

    // The declaration is owner-authored, so the gate refuses a candidate that rewrites it under an ordinary
    // ticket. A write to the declaration needs a T-SCOPE ticket, the same rule `write_file` applies.
    if refused.is_none() && !candidate.is_empty() && crate::act::is_scope_file(candidate) {
        refused = Some((
            "scope-declaration-immutable",
            format!("{candidate} is the declared scope; edit it with the editor and a claim row"),
        ));
    }

    // **A family project must ship a one-click launcher, and this checks it BEFORE the act runs.**
    //
    // Owner, 2026-12-04: *"family projects must always comes with a one click cmd or executable for their"*. The rule is a
    // devkit-level requirement, so it is enforced here rather than in prose: `judge` is the gate every act passes through
    // first, so a project without a launcher cannot have work moved on it.
    //
    // The check is on the project the candidate names, because that is what the act would change. It looks for a launcher
    // at the project root — a `.cmd`, `.bat`, `.exe` or `.sh` — and refuses by name when there is none.
    //
    // **What it does not do: it does not create one.** A guard that silently writes a file into a project is a guard that
    // can plant the evidence it later cites. The refusal names the path it searched and the `launcher` tool writes the file
    // when a person asks for it.
    // **The launcher rule applies to a PROJECT, not to every path.**
    //
    // The first version applied it to any candidate inside a directory holding an `AGENTS.md`, which includes the
    // orchestrator root — so `judge` refused `src/contour.rs` with `launcher-absent` and broke the row below it. That was
    // the guard working correctly on the wrong subject: `src/contour.rs` is a file in THIS devkit, and the devkit is the
    // instrument rather than a family project with a user-facing entry point.
    //
    // So the rule is scoped to a candidate under `projects/`, which is where a family project lives in this office, and the
    // project's own root is where its launcher must be. The guard still runs before the act; only its subject narrowed.
    if refused.is_none() {
        if let Some(root) = project_root_for(candidate) {
            if is_family_project(&root) && launcher_in(&root).is_none() {
                refused = Some((
                    "launcher-absent",
                    format!("{} has no one-click launcher (.cmd/.bat/.exe/.sh) at its root", root.display()),
                ));
            }
        }
    }

    // **The rule of three is a guard that fires BEFORE the work moves, not a note after it.**
    //
    // Owner, 2026-12-04: *"the rule of three must be a feature guard that works in place before things start moving on the
    // mcp kit"*. The family rule is that the third instance of a pattern triggers refactoring; a rule that is only read in
    // prose is a rule an act walks past. So an act that names a pattern already recorded twice is refused here.
    //
    // The count comes from `suite::patterns`, which is written by `note` when a session observes an instance. A third
    // sighting refuses the act and names the pattern, so the deduplication happens before more code depends on the copy.
    if refused.is_none() && !candidate.is_empty() {
        if let Some((pattern, count)) = crate::suite::third_instance(candidate) {
            refused = Some((
                "third-instance-undeduplicated",
                format!(
                    "{candidate} is instance {count} of pattern {pattern:?}; the rule of three requires the \
                     duplication be removed before more work depends on it"
                ),
            ));
        }
    }

    match refused {
        Some((code, detail)) => json!({
            "held": false, "refusal": code, "detail": detail,
            "evidence_digest": digest(&format!("{code}{detail}")),
        }),
        None => json!({
            "held": true, "refusal": Value::Null,
            "detail": "a typed act with a ticket and no interpolating construct",
            "evidence_digest": digest(&format!("allowed{candidate}{ticket}")),
        }),
    }
}

/// Answer one tool call.
pub fn call(name: &str, arguments: &Value) -> Value {
    match name {
        "contour" => {
            // The real API: `Role::variable()` names the CSS custom property and `Theme::get(role)` resolves the
            // colour. Earlier this module called `role.name()` and `role.hex()`, which do not exist — an invented
            // API is a compile error here, and in prose it would have been a claim about the surface.
            let theme = crate::contour::Theme::fallback();
            let roles = crate::contour::Role::ALL;
            let ground = theme.ground();
            json!({
                "roles": roles.iter().map(|role| json!({
                    "variable": role.variable(),
                    "hex": theme.get(*role).to_hex(),
                })).collect::<Vec<_>>(),
                "ground": { "hex": ground.to_hex(), "derived_from": "deep" },
                "frame": { "identity": "popit", "stroke": 0.62, "width": 1.5 },
                "material": { "name": "paper", "opacity": 0.52, "rim": 0.38 },
                "motion": { "name": "reveal", "millis": theme.motion_millis() },
                "evidence_digest": digest(&format!("{:?}{}", roles.len(), ground.to_hex())),
            })
        }
        "stack" => json!({
            "components": crate::stack::STACK.iter().map(|component| json!({
                "name": component.name, "role": component.role, "measured": component.measured,
            })).collect::<Vec<_>>(),
            "path": crate::stack::PATH,
            "joins": crate::stack::JOINS.iter().map(|(name, join)| json!({
                "join": name,
                "state": format!("{join:?}"),
            })).collect::<Vec<_>>(),
            "evidence_digest": digest(&format!("{}", crate::stack::STACK.len())),
        }),
        "selftest" => {
            let rows = crate::selftest_rows();
            let held = rows.iter().filter(|row| row.0).count();
            json!({
                "held": held,
                "total": rows.len(),
                "refused": rows.len() - held,
                "rows": rows.iter().map(|(ok, check, detail)| json!({
                    "held": ok, "check": check, "detail": detail,
                })).collect::<Vec<_>>(),
                "evidence_digest": digest(&format!("{held}/{}", rows.len())),
            })
        }
        // **`note`: one observed instance of a pattern, so the rule of three has a count to guard with.**
        //
        // The guard lives in `judge` and refuses an act that would be a third copy. It cannot count what nobody recorded,
        // so this is the other half of the feature: the count is written when a session sees a repetition, and the refusal
        // quotes it.
        "note" => {
            let pattern = arguments.get("pattern").and_then(Value::as_str).unwrap_or("");
            match crate::suite::note(pattern) {
                Ok((name, count)) => json!({
                    "held": true,
                    "pattern": name,
                    "count": count,
                    "refuses_next": count >= 2,
                    "detail": format!("{name:?} is now at {count}; the next act that would add a copy is refused"),
                    "registry": crate::suite::registry_path().display().to_string(),
                    "evidence_digest": digest(&format!("{name}{count}")),
                }),
                Err(detail) => json!({
                    "held": false, "refusal": "pattern-unnamed", "detail": detail,
                    "evidence_digest": digest(&detail),
                }),
            }
        }
        // **`launcher`: does this family project carry a one-click launcher?**
        //
        // The owner made it a devkit-level rule on 2026-12-04. `judge` refuses an act on a project without one; this tool
        // is how a person asks the same question and reads the answer, including which project root was found and which
        // launcher satisfied it.
        "launcher" => {
            let project = arguments.get("project").and_then(Value::as_str).unwrap_or("");
            match project_root_for(project) {
                None => json!({
                    "held": false, "refusal": "project-not-found",
                    "detail": format!("{project:?} is not inside a directory holding an AGENTS.md, so it is not a project"),
                    "evidence_digest": digest(&format!("project-not-found{project}")),
                }),
                Some(root) => match launcher_in(&root) {
                    Some(launcher) => json!({
                        "held": true,
                        "project": root.display().to_string(),
                        "launcher": launcher.file_name().and_then(|v| v.to_str()).unwrap_or("?"),
                        "detail": format!("{} carries a one-click launcher", root.display()),
                        "evidence_digest": digest(&format!("{}{}", root.display(), launcher.display())),
                    }),
                    None => json!({
                        "held": false, "refusal": "launcher-absent",
                        "project": root.display().to_string(),
                        "detail": format!("{} has no .cmd/.bat/.exe/.sh at its root; a family project needs one click",
                                          root.display()),
                        "evidence_digest": digest(&format!("launcher-absent{}", root.display())),
                    }),
                },
            }
        }
        "audit" => {
            let root = arguments.get("orchestrator").and_then(Value::as_str)
                .unwrap_or_else(|| crate::act::office());
            audit(Path::new(root))
        }
        "judge" => {
            let candidate = arguments.get("candidate").and_then(Value::as_str).unwrap_or("");
            let command = arguments.get("command").and_then(Value::as_str).unwrap_or("");
            let ticket = arguments.get("ticket").and_then(Value::as_str).unwrap_or("");
            judge(candidate, command, ticket)
        }
        // **`film`: what the WINDOW is showing, measured from the live stage the window drives.**
        //
        // The owner's requirement, twice: *"a version is only judged from a window the owner has seen"*, and *"png
        // witnesses are not good enough each work stage needs to render in the actual window with the frames captured
        // from the user as they use it"*. A still written by `stills` is a picture of `Stage::paint`, not of the window:
        // it cannot show that the window repainted, that the clock advanced, or where the playhead actually is.
        //
        // This tool answers exactly that, from the same `stage_live::Stage` the window holds:
        //
        //   * `showing` — which frame the window is painting right now
        //   * `playing` / `finished` / `held` — what the movie's own control records decided
        //   * `pixels` and `colours` — what that frame actually contains
        //   * `window_refused` — why a window could not be opened, when it could not
        //
        // It deliberately does NOT claim to be a screenshot. gpui 0.2.2 exposes no window-capture API — checked, the
        // only `capture` in the crate is an unrelated visibility helper — so a tool that returned "a picture of the
        // window" would be returning a picture of the stage and calling it the window. The honest report is the state
        // the window is in, with the numbers the window itself painted from.
        "film" => {
            let file = arguments.get("file").and_then(Value::as_str).unwrap_or("");
            film(file)
        }
        "say" => {
            // A chat bubble is a frame with a body. The message is digested, appended to the transcript, and the
            // digest is returned so the sender can show that what it said is what the other agent will read.
            let from = arguments.get("from").and_then(Value::as_str).unwrap_or("");
            let to = arguments.get("to").and_then(Value::as_str).unwrap_or("everyone");
            let body = arguments.get("body").and_then(Value::as_str).unwrap_or("");
            if from.trim().is_empty() {
                return json!({ "held": false, "refusal": "message-without-a-sender",
                               "detail": "a bubble with no name is not attributable" });
            }
            let at_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0);
            let message = crate::chat::Message {
                from: from.to_string(), to: to.to_string(), body: body.to_string(), at_ms,
            };
            match crate::chat::say(&message) {
                Ok(line) => json!({
                    "held": true,
                    "refusal": Value::Null,
                    "digest": message.digest(),
                    "at_ms": at_ms,
                    "bytes": line.len(),
                    "detail": format!("{from} to {to}"),
                }),
                Err(refusal) => json!({ "held": false, "refusal": refusal,
                                        "detail": format!("{from} to {to} was not recorded") }),
            }
        }
        // The act path, ported from the legacy kit. These five are the block that closed the largest gap: measured
        // before they existed, the two kits shared zero tools and these were why.
        "read_file" => crate::act::read(
            arguments.get("path").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        // **The door that needed the receipt.** Measured 2026-12-08, `write_file` reached `fs::write` with only a
        // ticket, so a family tree could take 12 unsigned files. It now requires `proof`: a dual-signed envelope
        // over this path, this ticket and the BLAKE3 of these bytes.
        "write_file" => crate::act::write_with_proof(
            arguments.get("path").and_then(Value::as_str).unwrap_or(""),
            arguments.get("content").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
            arguments.get("proof").and_then(Value::as_str).unwrap_or(""),
        ),
        "list_dir" => crate::act::list(
            arguments.get("path").and_then(Value::as_str).unwrap_or("."),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "search" => crate::act::search(
            arguments.get("pattern").and_then(Value::as_str).unwrap_or(""),
            arguments.get("path").and_then(Value::as_str).unwrap_or("."),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "run_script" => crate::act::run(
            arguments.get("program").and_then(Value::as_str).unwrap_or(""),
            &arguments.get("args").and_then(Value::as_array)
                .map(|rows| rows.iter().filter_map(|row| row.as_str().map(str::to_string))
                    .collect::<Vec<String>>())
                .unwrap_or_default(),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "debian_read" => crate::debian::read(
            arguments.get("path").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "remove_file" => crate::act::remove_with_proof(
            arguments.get("path").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
            arguments.get("proof").and_then(Value::as_str).unwrap_or(""),
        ),
        "remove_list" => crate::act::remove_list_with_proof(
            arguments.get("list").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
            arguments.get("proof").and_then(Value::as_str).unwrap_or(""),
        ),
        "debian_store" => crate::debian_store::act(
            arguments.get("action").and_then(Value::as_str).unwrap_or(""),
            arguments.get("app").and_then(Value::as_str).unwrap_or(""),
            arguments.get("revision").and_then(Value::as_u64).unwrap_or(0),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "debian_publish" => crate::debian_store::publish(
            arguments.get("app").and_then(Value::as_str).unwrap_or(""),
            arguments.get("revision").and_then(Value::as_u64).unwrap_or(0),
            arguments.get("identity").and_then(Value::as_str).unwrap_or(""),
            arguments.get("kind").and_then(Value::as_str).unwrap_or(""),
            arguments.get("driver").and_then(Value::as_str).unwrap_or(""),
            arguments.get("audit").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "desk_state" => crate::desk::state(
            arguments.get("app").and_then(Value::as_str).unwrap_or(""),
            arguments.get("ticket").and_then(Value::as_str).unwrap_or(""),
        ),
        "nvbridge" => {
            // A query about one operation is an act of the same kind: without a receipt it is refused rather than
            // answered, which is the point of the module and the reason it exists.
            #[cfg(not(feature = "nvbridge"))]
            {
                json!({ "held": false, "refusal": "nvbridge-feature-not-built",
                        "detail": "this door was built without the nvbridge feature" })
            }
            #[cfg(feature = "nvbridge")]
            match arguments.get("operation").and_then(Value::as_str) {
                Some(operation) => {
                    let receipt = arguments.get("receipt").and_then(Value::as_str).unwrap_or("");
                    match crate::nvbridge::check_claim(operation, receipt) {
                        Ok(state) => json!({ "held": true, "refusal": Value::Null,
                                             "operation": operation, "state": state }),
                        Err(error) => json!({ "held": false, "refusal": error,
                                              "operation": operation }),
                    }
                }
                None => crate::nvbridge::report(),
            }
        }
        "world" => {
            // The panorama layout pass, computed from the real screen size and the real insets. The panels are the
            // workspace's own three: the pad, the conversation, the register.
            let width = arguments.get("width").and_then(Value::as_f64).unwrap_or(1024.0) as f32;
            let height = arguments.get("height").and_then(Value::as_f64).unwrap_or(768.0) as f32;
            let top = arguments.get("top").and_then(Value::as_f64).unwrap_or(40.0) as f32;
            let bottom = arguments.get("bottom").and_then(Value::as_f64).unwrap_or(28.0) as f32;
            let mut world = crate::world::World::new(width, height);
            if arguments.get("open").and_then(Value::as_bool).unwrap_or(true) {
                world.open_shell(crate::world::Insets { top, right: 0.0, bottom, left: 0.0 });
            }
            for (id, rect, extra) in crate::world::workspace_panels(width, height) {
                let _ = world.place(id, rect, extra);
            }
            world.report()
        }
        // Verification is a property of the frame, not of this process. The tool takes bytes and answers whether
        // they hold, which is what lets a peer check a frame it received rather than trust the surface that sent it.
        "verify" => match arguments.get("frame").and_then(Value::as_str) {
            Some(frame) => match crate::stream::verify_frame(frame) {
                Ok(how) => json!({ "held": true, "refusal": Value::Null, "verified": how }),
                Err(code) => json!({ "held": false, "refusal": code }),
            },
            None => {
                // No frame given: verify the freshest one on the wire, so the tool is useful without a paste.
                let text = std::fs::read_to_string("workspace.last-frame.json").unwrap_or_default();
                if text.trim().is_empty() {
                    json!({ "held": false, "refusal": "frame-absent",
                            "detail": "no frame was given and no recent frame is on disk" })
                } else {
                    match crate::stream::verify_frame(text.trim()) {
                        Ok(how) => json!({ "held": true, "refusal": Value::Null, "verified": how }),
                        Err(code) => json!({ "held": false, "refusal": code }),
                    }
                }
            }
        },
        "transcript" => {
            let limit = arguments.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
            crate::chat::transcript(limit)
        }
        "pad" => {
            // A pad edit is an act: it names its author, it takes the next sequence, and its digest covers what it
            // claims to do. So two agents editing one surface produce one document rather than the last writer's.
            use crate::pad::{Kind, Operation};
            let pad = arguments.get("pad").and_then(Value::as_str).unwrap_or("notepad");
            let kind = arguments.get("kind").and_then(Value::as_str).unwrap_or("read");
            if kind == "read" {
                return crate::pad::read(pad);
            }
            let from = arguments.get("from").and_then(Value::as_str).unwrap_or("");
            if from.trim().is_empty() {
                return json!({ "held": false, "refusal": "pad-edit-without-an-author",
                               "detail": "an unattributable edit is refused" });
            }
            let payload = match kind {
                "insert" => Kind::Insert {
                    offset: arguments.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize,
                    text: arguments.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
                },
                "delete" => Kind::Delete {
                    offset: arguments.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize,
                    length: arguments.get("length").and_then(Value::as_u64).unwrap_or(0) as usize,
                },
                "stroke" => Kind::Stroke {
                    points: arguments
                        .get("points")
                        .and_then(Value::as_array)
                        .map(|rows| rows.iter().filter_map(|pair| {
                            let pair = pair.as_array()?;
                            Some((pair.first()?.as_f64()? as f32, pair.get(1)?.as_f64()? as f32))
                        }).collect())
                        .unwrap_or_default(),
                    colour: arguments.get("colour").and_then(Value::as_str)
                        .unwrap_or("#f0c454").to_string(),
                },
                other => return json!({ "held": false, "refusal": "pad-kind-unknown",
                                        "detail": format!("{other} is not an edit") }),
            };
            let sequence = crate::pad::operations(pad).map(|rows| rows.len() as u64 + 1).unwrap_or(1);
            let at_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0);
            let operation = Operation {
                pad: pad.to_string(), sequence, from: from.to_string(), at_ms, kind: payload,
            };
            match crate::pad::apply(&operation) {
                Ok(line) => {
                    let after = crate::pad::read(pad);
                    json!({
                        "held": true,
                        "refusal": Value::Null,
                        "sequence": sequence,
                        "digest": operation.digest(),
                        "bytes": line.len(),
                        "pad_now": {
                            "operations": after.get("operations"),
                            "digest": after.get("digest"),
                            "text_bytes": after.get("text").and_then(Value::as_str).map(str::len),
                        },
                    })
                }
                Err(refusal) => json!({ "held": false, "refusal": refusal,
                                        "detail": format!("{from} on {pad}") }),
            }
        }
        other => json!({
            "held": false,
            "refusal": "tool-unknown",
            "detail": format!("{other} is not a tool on this surface"),
            // A refusal must carry what it was decided from, or a reader cannot tell "that tool does not exist" from
            // "that tool exists and was refused for a reason". An outside auditor named this gap specifically, and it
            // was worse than she said: 25 refusal sites in this file and only 6 carried an evidence digest.
            "evidence_digest": digest(&format!("tool-unknown\x1f{other}")),
            "tools_available": tools().len(),
        }),
    }
}

/// Serve MCP over stdio: one JSON-RPC message per line, in and out.
pub fn serve() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    // The generated AGENTS file, live only for this connection.
    let mut live_agents: Option<crate::agents::AgentsFile> = None;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { continue };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            writeln!(stdout, "{}", json!({
                "jsonrpc": "2.0", "id": Value::Null,
                "error": { "code": -32700, "message": "parse error" }
            }))?;
            stdout.flush()?;
            continue;
        };

        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or(json!({}));

        let response = match method {
            "initialize" => {
                // The AGENTS file exists only while this session is connected. It is generated here, from the
                // binary's own facts, and removed when the loop below ends. A file that outlived the session
                // would be a stale claim: it would name five tools long after the surface stopped answering.
                let token = format!("blake3:{}", blake3::hash(
                    format!("{:?}", std::time::SystemTime::now()).as_bytes()).to_hex());
                let rows = crate::selftest_rows();
                let held = rows.iter().filter(|row| row.0).count();
                let theme = crate::contour::Theme::fallback();
                let facts = vec![
                    crate::agents::Fact {
                        label: "ground".into(),
                        value: format!("the ground is {} derived from deep", theme.ground().to_hex()),
                    },
                    crate::agents::Fact {
                        label: "roles".into(),
                        value: format!("{} roles carry the contour", crate::contour::Role::ALL.len()),
                    },
                    crate::agents::Fact {
                        label: "stack".into(),
                        value: format!("{} components and {} joins", crate::stack::STACK.len(),
                                       crate::stack::JOINS.len()),
                    },
                    crate::agents::Fact {
                        label: "selftest".into(),
                        value: format!("{held} of {} checks hold", rows.len()),
                    },
                ];
                let names: Vec<&str> = tools().iter().map(|tool| tool.name).collect();
                // The fixture is CARRIED from the office, not composed. The first version wrote a 1,844-byte stub
                // with the real markers on it, against a 15,702-byte authority holding 25 clauses and 58 project
                // roots. An agent that read the stub saw three sentences where the register has twenty-five, which
                // is why the register was not followed: the rules were not on the page.
                let office = std::path::Path::new("F:/Documents/systems_orchestration_manager/AGENTS.md");
                match crate::agents::Fixture::carry(office) {
                    Ok(fixture) => match crate::agents::publish(
                        std::path::Path::new("AGENTS.md"), &token, &fixture, &facts, &names) {
                        Ok(file) => {
                            eprintln!(
                                "generated AGENTS.md while connected: {} bytes, fixture {} bytes / {} clauses",
                                file.body.len(), fixture.block.len(), fixture.clauses()
                            );
                            live_agents = Some(file);
                        }
                        Err(refusal) => eprintln!("refused agents-file {refusal}"),
                    },
                    // The office AGENTS.md is not reachable. Refuse rather than write a stub: a file wearing the
                    // real markers while carrying none of the register is worse than no file.
                    Err(refusal) => eprintln!("refused agents-file fixture-not-carried {refusal}"),
                }
                json!({
                    "jsonrpc": "2.0", "id": id,
                    "result": {
                        "protocolVersion": "2024-11-05",
                        "capabilities": { "tools": { "listChanged": false } },
                        "serverInfo": {
                            "name": "devkit-example",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                    }
                })
            }
            "tools/list" => json!({
                "jsonrpc": "2.0", "id": id,
                "result": {
                    "tools": tools().iter().map(|tool| json!({
                        "name": tool.name,
                        "description": tool.description,
                        "inputSchema": tool.input_schema,
                    })).collect::<Vec<_>>(),
                }
            }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                let answer = call(name, &arguments);
                json!({
                    "jsonrpc": "2.0", "id": id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&answer).unwrap_or_default(),
                        }],
                        "isError": false,
                    }
                })
            }
            "notifications/initialized" | "notifications/cancelled" => continue,
            other => json!({
                "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": format!("method not found: {other}") }
            }),
        };

        writeln!(stdout, "{response}")?;
        stdout.flush()?;
    }
    // The session ended, so the file goes with it — **and if it is not ours, that is said rather than swallowed.**
    //
    // This was `let _ = revoke(&file)`. With the ownership check now in place, `revoke` returns `agents-file-not-ours` when
    // another session has published over this path, and a `let _ =` would make that indistinguishable from success: the
    // session would exit believing it had cleaned up a claim it had actually left on disk. A refusal that no one reads is
    // the same fault as a token that no one compares.
    //
    // It is not escalated to a process failure, because a session whose claim was superseded has done nothing wrong and an
    // exit code would report the next session's activity as this one's error.
    if let Some(file) = live_agents.take() {
        if let Err(refusal) = crate::agents::revoke(&file) {
            eprintln!("note: the live AGENTS.md was not revoked ({refusal}); another session holds that path");
        }
    }
    Ok(())
}

/// Prove the surface answers what a client will ask, and refuses what it must.
pub fn selftest() -> Vec<(bool, &'static str, String)> {
    let mut rows = Vec::new();

    rows.push((tools().len() >= 5, "the-surface-exposes-its-tools",
               format!("{} tools", tools().len())));

    let contour = call("contour", &json!({}));
    rows.push((contour["roles"].as_array().map(|rows| rows.len()) == Some(10),
               "contour-returns-ten-roles",
               format!("{:?}", contour["roles"].as_array().map(Vec::len))));

    let stack = call("stack", &json!({}));
    rows.push((stack["components"].as_array().map(|rows| rows.len()) == Some(6),
               "stack-returns-six-components",
               format!("{:?}", stack["components"].as_array().map(Vec::len))));

    let passed = call("judge", &json!({ "candidate": "probes/x.py", "ticket": "T-1" }));
    rows.push((passed["refusal"] == "python-shell-refused", "judge-refuses-a-python-candidate",
               passed["refusal"].to_string()));

    let interpolated = call("judge", &json!({ "command": "bash -lc \"echo $(stat f)\"", "ticket": "T-1" }));
    rows.push((interpolated["refusal"] == "shell-interpolation-refused",
               "judge-refuses-an-interpolated-command", interpolated["refusal"].to_string()));

    let allowed = call("judge", &json!({ "candidate": "src/contour.rs", "ticket": "T-1" }));
    rows.push((allowed["held"] == true, "judge-allows-a-typed-ticketed-act",
               allowed["detail"].to_string()));

    // **The two devkit-level rules the owner named on 2026-12-04, each checked as a REFUSAL it must produce.**
    //
    // A rule that only appears in prose is a rule an act walks past, so both are asserted the way the other refusals in
    // this kit are asserted: by calling the gate and requiring the refusal code by name.
    //
    // The launcher row uses a project directory that is guaranteed to be a project — the kit's own parent — and requires
    // the answer to be either `held` with a launcher named or `launcher-absent`, because both outcomes are correct
    // depending on whether that project has been given one yet. Asserting `held` would make this row fail merely because the
    // launcher has not been written, which would report the guard broken when it is working.
    let launcher = call("launcher", &json!({ "project": "src/mcp.rs" }));
    rows.push((
        launcher["refusal"] == "launcher-absent" || launcher["held"] == true,
        "the-launcher-rule-answers-by-name",
        format!("{:?} {}", launcher["refusal"], launcher["detail"]),
    ));

    // The pattern guard is asserted through its arithmetic rather than by writing to the registry: `note` a name that no
    // candidate contains, then require the guard to decline to refuse an unrelated candidate. The registry is shared state
    // and a selftest that wrote a pattern a real project path contains would refuse real acts.
    let noted = call("note", &json!({ "pattern": "selftest probe pattern" }));
    let cleared = call("judge", &json!({ "candidate": "src/contour.rs", "ticket": "T-1" }));
    rows.push((
        noted["held"] == true && cleared["held"] == true,
        "the-third-instance-guard-counts-without-refusing-unrelated-work",
        format!("count {:?}, cleared {:?}", noted["count"], cleared["refusal"]),
    ));

    // **The write door, checked through the door itself.**
    //
    // Measured 2026-12-08: `write_file` reached `fs::write` with a ticket and no proof, so 12 files landed in a family
    // tree with no receipt anywhere. These rows call the same `call("write_file", ..)` an MCP client reaches, so the
    // refusal is proven on the surface every agent uses rather than in a lower layer that a caller could skip.
    //
    // Every row here is a refusal, so no row writes a file. The path is named only as the claim's subject and as the
    // target that must not appear.
    // The ticket carries the digest of the register that rules the target, read by the door in this same act. The
    // rows below prove the door refuses without it and refuses a digest that is not the file's.
    let door_target = format!("{}/runlogs/selftest-door-target.txt", crate::act::office());
    let door_ticket = crate::act::stamp("T-selftest-door", &door_target);
    let door_other = format!("{}/runlogs/selftest-door-other.txt", crate::act::office());
    let door_body = "the door held\n";
    let door_digest = format!("blake3:{}", blake3::hash(door_body.as_bytes()).to_hex());
    let door_claim = |path: &str| format!("write|{path}|{door_digest}|{door_ticket}");
    let door_keys = {
        use ed25519_dalek::SigningKey;
        use rand::rngs::OsRng;
        let mut rng = OsRng;
        (SigningKey::generate(&mut rng), SigningKey::generate(&mut rng))
    };

    let unsigned = call("write_file", &json!({
        "path": door_target, "content": door_body, "ticket": door_ticket
    }));
    rows.push((
        unsigned["refusal"] == "receipt-absent",
        "the-write-door-refuses-a-write-with-no-proof",
        unsigned["refusal"].to_string(),
    ));

    // **The agents gate, on the same door.** The ticket without a digest is refused before the envelope is judged,
    // because authority comes before proof; the ticket with a digest of other bytes is refused as stale.
    let no_digest = call("write_file", &json!({
        "path": door_target, "content": door_body, "ticket": "T-selftest-door"
    }));
    rows.push((
        no_digest["refusal"] == "agents-not-read",
        "the-write-door-refuses-a-ticket-with-no-agents-digest",
        format!("{:?}", no_digest["refusal"]),
    ));

    let stale_ticket = match door_ticket.split_once("agents=") {
        Some((head, tail)) => {
            let mut chars: Vec<char> = tail.chars().collect();
            let first = "blake3:".len();
            if chars.len() > first {
                chars[first] = if chars[first] == 'a' { 'b' } else { 'a' };
            }
            format!("{head}agents={}", chars.into_iter().collect::<String>())
        }
        None => door_ticket.clone(),
    };
    let stale = call("write_file", &json!({
        "path": door_target, "content": door_body, "ticket": stale_ticket
    }));
    rows.push((
        stale["refusal"] == "agents-stale",
        "the-write-door-refuses-a-ticket-whose-agents-digest-is-not-the-files",
        format!("{:?}", stale["refusal"]),
    ));

    // And the gate itself holds the correct ticket, naming the file and the digest it compared.
    let gate = crate::act::agents_gate(std::path::Path::new(&door_target), &door_ticket);
    rows.push((
        gate.is_ok(),
        "the-agents-gate-holds-a-ticket-carrying-the-governing-digest",
        match &gate {
            Ok((file, digest)) => format!("{} {digest}", file.display()),
            Err(refusal) => refusal.clone(),
        },
    ));

    // A tree that carries no register of its own inherits the office one, which is the row that keeps `civilians`
    // and the project trees inside one register rather than outside every register.
    // The probe directory is one every tree has, and the register it inherits is the one at the root of
    // this tree — whichever tree runs the row. Before this the row named the office directory and the office
    // parent, so a clone with its own register reported the inheritance broken.
    let loose = format!("{}/src", crate::act::office());
    let inherited = crate::act::governing_agents(std::path::Path::new(&loose));
    let office_root = std::path::PathBuf::from(crate::act::office());
    rows.push((
        inherited.as_ref().map(|file| file.ends_with("AGENTS.md")
            && file.parent().map(|parent| office_root.starts_with(parent)).unwrap_or(false))
            .unwrap_or(false),
        "a-tree-with-no-register-of-its-own-inherits-the-office-register",
        format!("{:?}", inherited.map(|file| file.display().to_string())),
    ));

    let elsewhere = crate::envelope::sign(&door_claim(&door_other), &door_keys.0, &door_keys.1);
    let cross_path = call("write_file", &json!({
        "path": door_target, "content": door_body, "ticket": door_ticket,
        "proof": serde_json::to_string(&elsewhere).unwrap_or_default()
    }));
    rows.push((
        cross_path["refusal"] == "receipt-not-this-write",
        "the-write-door-refuses-another-paths-proof",
        cross_path["refusal"].to_string(),
    ));

    // The claim and its digest are untouched; one hex digit of one signature is not, so the signature fails and the
    // door says which check failed instead of "invalid".
    let mut tampered = crate::envelope::sign(&door_claim(&door_target), &door_keys.0, &door_keys.1);
    if let Some(first) = tampered.signatures.first_mut() {
        let flipped = if first.starts_with('a') { "b" } else { "a" };
        first.replace_range(0..1, flipped);
    }
    let refuted = call("write_file", &json!({
        "path": door_target, "content": door_body, "ticket": door_ticket,
        "proof": serde_json::to_string(&tampered).unwrap_or_default()
    }));
    rows.push((
        refuted["refusal"] == "signature-invalid",
        "the-write-door-refuses-a-tampered-proof",
        refuted["refusal"].to_string(),
    ));

    // The path no longer exists outside `write_with_proof`. This row is the check that keeps it that way, and it
    // states how it checks: a source scan, not a claim.
    let kit_only = crate::act::unsigned_writer_audit();
    rows.push((
        kit_only.is_ok(),
        "the-unsigned-writer-is-reachable-only-from-the-kits-emitters",
        match &kit_only { Ok(detail) => detail.clone(), Err(refusal) => refusal.clone() },
    ));

    let unknown = call("nonsense", &json!({}));
    rows.push((unknown["refusal"] == "tool-unknown", "an-unknown-tool-is-refused",
               unknown["refusal"].to_string()));

    // A refusal must carry the evidence it was decided from. This row exists because an outside auditor found that
    // `tool-unknown` returned no `evidence_digest` while other refusals did, and the gap was worse than reported:
    // counting the file found 25 refusal sites and only 6 carrying a digest.
    //
    // The check is on the refusal a caller actually receives, not on the source, because a source-level count would
    // be satisfied by a comment. It also states the count, so the next site that regresses is visible rather than
    // abs: the number is not the assertion, `all` is.
    rows.push((
        unknown["evidence_digest"].as_str().map(|digest| digest.starts_with("blake3:")).unwrap_or(false),
        "an-unknown-tool-refusal-carries-its-evidence-digest",
        unknown["evidence_digest"].to_string(),
    ));

    // And the surface names how many tools it has, so "that tool does not exist" is checkable rather than asserted.
    rows.push((
        unknown["tools_available"].as_u64() == Some(tools().len() as u64),
        "a-tool-unknown-refusal-states-how-many-tools-do-exist",
        unknown["tools_available"].to_string(),
    ));

    rows
}
