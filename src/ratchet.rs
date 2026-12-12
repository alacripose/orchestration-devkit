//! The window check, inside the door.
//!
//! `prove_write` calls `ratchet::gate` before it builds a claim or touches a key. A write outside the
//! ticket's clause 17 items 5 to 7 is refused there, and the frame carries the ratchet's code, the
//! field it measured and the row it measured against, with `signatures: 0`.
//!
//! This is the same rule as `probes/ratchet`. The probe is the regression net that CI can build; this
//! module is the enforcement. Both read one window file, `probes/ratchet/window.json`, so the values
//! cannot drift even though the code is in two places.
use crate::envelope::CheckRow;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const WINDOW_FILE: &str = "probes/ratchet/window.json";
const CASES_FILE: &str = "probes/ratchet/cases.jsonl";
const CONTRACT: &str = "F:/Documents/civilians/contracts/development_contract.md";

pub struct Window {
    pub ticket: String,
    pub roots: Vec<String>,
    pub tools: Vec<String>,
    /// capability name, the family file that provides it, and the strings that identify it in content
    pub capabilities: Vec<(String, String, Vec<String>)>,
    pub withdrawn_readers: Vec<String>,
    pub registers: Vec<Register>,
}

#[derive(Clone)]
pub struct Register {
    pub path: String,
    pub digest: String,
    pub rule: String,
}

impl Window {
    pub fn from_value(value: &Value) -> Window {
        let texts = |key: &str| -> Vec<String> {
            value
                .get(key)
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default()
        };
        let capabilities = value
            .get("capabilities")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let name = item.get("capability")?.as_str()?.to_string();
                        let file = item.get("family_file")?.as_str()?.to_string();
                        let markers = item
                            .get("markers")
                            .and_then(Value::as_array)
                            .map(|rows| rows.iter().filter_map(Value::as_str).map(str::to_string).collect())
                            .unwrap_or_default();
                        Some((name, file, markers))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let registers = value
            .get("register_rows")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| Register {
                        path: item.get("path").and_then(Value::as_str).unwrap_or("").to_string(),
                        digest: item.get("digest").and_then(Value::as_str).unwrap_or("").to_string(),
                        rule: item.get("rule").and_then(Value::as_str).unwrap_or("").to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Window {
            ticket: value.get("ticket").and_then(Value::as_str).unwrap_or("").to_string(),
            roots: texts("roots").into_iter().map(|root| window_root(&root)).collect(),
            tools: texts("tools"),
            capabilities,
            withdrawn_readers: texts("withdrawn_readers"),
            registers,
        }
    }

    pub fn register(&self, rule: &str) -> Register {
        self.registers
            .iter()
            .find(|row| row.rule == rule)
            .cloned()
            .unwrap_or(Register { path: "(no register row)".to_string(), digest: String::new(), rule: rule.to_string() })
    }
}

/// A window root written against the tree is measured from the tree the door runs in.
///
/// A snapshot cannot name a drive, so its ticket names `.` for the tree. The act resolves that here: a
/// clone's window is the clone, and the office's window is the office, from the same ticket text.
pub fn window_root(root: &str) -> String {
    let text = root.trim().replace('\\', "/");
    let trimmed = text.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." {
        return crate::act::office().to_string();
    }
    if trimmed.contains(':') || trimmed.starts_with('/') {
        return trimmed.to_string();
    }
    format!("{}/{}", crate::act::office(), trimmed.trim_start_matches("./"))
}

/// The window path: an explicit argument, else the office copy, so a run never depends on the cwd.
pub fn window_path(explicit: &str) -> PathBuf {
    if !explicit.is_empty() {
        return Path::new(explicit).to_path_buf();
    }
    Path::new(crate::act::office()).join(WINDOW_FILE)
}

pub fn load(explicit: &str) -> Result<Window, String> {
    let path = window_path(explicit);
    let text = std::fs::read_to_string(&path)
        .map_err(|_| format!("ratchet-window-unreadable: {}", path.display()))?;
    let value: Value = serde_json::from_str(&text).map_err(|error| format!("ratchet-window-malformed: {error}"))?;
    Ok(Window::from_value(&value))
}

fn is_temp(path: &str) -> bool {
    let text = path.to_lowercase().replace('\\', "/");
    // A temp root is often answered as the directory itself, `F:/temp`, and not only as a file under it.
    // The first form matched `/temp/` with both slashes, so `F:/temp` fell through to the drive test and
    // answered `window-path-outside`. That is the wrong refusal name: the act was refused, but a reader
    // who greps for `temp-path-refused` learned nothing about it.
    let trimmed = text.trim_end_matches('/');
    trimmed.ends_with("/temp")
        || trimmed.ends_with("/tmp")
        || text.contains("/temp/")
        || text.contains("/tmp/")
        || text.contains("/appdata/local/temp")
}

fn drive(path: &str) -> String {
    let text = path.replace('\\', "/");
    match text.find(':') {
        Some(at) if at == 1 => text[..2].to_uppercase(),
        _ => String::new(),
    }
}

/// A marker in a source file says the file reads that store. A marker in a note or a frame says only
/// that the note quotes it, so content matching is limited to code.
fn is_source(path: &str) -> bool {
    const SOURCE: [&str; 11] = [".rs", ".ts", ".tsx", ".js", ".py", ".go", ".java", ".c", ".cpp", ".sh", ".ps1"];
    let lower = path.to_lowercase();
    SOURCE.iter().any(|extension| lower.ends_with(extension))
}

fn under(path: &str, root: &str) -> bool {
    let target = path.replace('\\', "/").to_lowercase();
    let base = root.replace('\\', "/").trim_end_matches('/').to_lowercase();
    target == base || target.starts_with(&format!("{base}/"))
}

/// A refusal, or the empty string when the operation is inside the window.
pub fn measure(window: &Window, op: &Value) -> Option<Value> {
    let case = op.get("case").and_then(Value::as_str).unwrap_or("door-write");
    let kind = op.get("op").and_then(Value::as_str).unwrap_or("");
    let raw_path = op.get("path").and_then(Value::as_str).unwrap_or("");
    // A relative path is measured where the door would write it, so a short path and an absolute path
    // get the same rule.
    let owned;
    let path = if !raw_path.is_empty() && !raw_path.contains(':') {
        owned = format!("{}/{}", crate::act::office(), raw_path.trim_start_matches('/'));
        owned.as_str()
    } else {
        raw_path
    };
    let roots_line = format!("ticket {} clause 17 item 5 (contract {CONTRACT} line 364)", window.ticket);
    let tools_line = format!("ticket {} clause 17 item 6 (contract {CONTRACT} line 365)", window.ticket);
    let sources_line = format!("ticket {} clause 17 item 7 (contract {CONTRACT} line 366)", window.ticket);
    let frame = |code: &str, field: &str, line: &str, row: Register, detail: String| {
        json!({
            "case": case,
            "held": false,
            "refusal": code,
            "field": field,
            "measured_against": line,
            "register": { "path": row.path, "digest": row.digest, "rule": row.rule },
            "detail": detail,
            "signatures": 0,
        })
    };

    if !path.is_empty() && kind != "claim_absence" {
        // A path is admitted when some authorized root is on the same drive. Asking whether *any* root
        // differs made a window with roots on several drives refuse every path: the first rollout of the
        // fixture block sent 27 registers to `window-path-outside` for that reason.
        let drives: Vec<String> = window.roots.iter().map(|root| drive(root)).filter(|d| !d.is_empty()).collect();
        let same_drive = drives.iter().any(|d| d == &drive(path));
        let outside_roots = !window.roots.is_empty() && !window.roots.iter().any(|root| under(path, root));
        if is_temp(path) {
            return Some(frame(
                crate::tempguard::REFUSAL,
                "roots",
                &roots_line,
                window.register("no-temp-and-no-c"),
                crate::tempguard::message(path),
            ));
        }
        if !same_drive && !drives.is_empty() {
            return Some(frame(
                "window-path-outside",
                "roots",
                &roots_line,
                window.register("no-temp-and-no-c"),
                format!(
                    "the path is on {} and no authorized root is on that drive (roots are on {})",
                    drive(path),
                    drives.join(",")
                ),
            ));
        }
        if outside_roots {
            return Some(frame(
                "window-path-outside",
                "roots",
                &roots_line,
                window.register("no-temp-and-no-c"),
                format!("the path is not under any authorized root: {}", window.roots.join(", ")),
            ));
        }
    }

    let claim = op.get("claim").and_then(Value::as_str).unwrap_or("").to_lowercase();
    if kind == "report" || kind == "claim" {
        if ["complete", "completed", "passed", "present", "done"].contains(&claim.as_str()) {
            let receipt = op.get("receipt").and_then(Value::as_str).unwrap_or("");
            let digest = op.get("digest").and_then(Value::as_str).unwrap_or("");
            if receipt.is_empty() || digest.is_empty() {
                return Some(frame(
                    "claim-without-receipt",
                    "acceptance_criteria",
                    &format!("ticket {} clause 17 items 10 and 12 (contract {CONTRACT} lines 369 and 371)", window.ticket),
                    window.register("claim-needs-receipt"),
                    format!("claim {claim:?} carries no receipt path and digest"),
                ));
            }
        }
    }

    let reader = op.get("reader_digest").and_then(Value::as_str).unwrap_or("");
    if !reader.is_empty() && window.withdrawn_readers.iter().any(|row| row == reader) {
        return Some(frame(
            "withdrawn-reader-evidence",
            "sources",
            &sources_line,
            window.register("withdrawn-reader"),
            format!("the numbers come from reader {reader}, which the ticket withdraws"),
        ));
    }

    // The absence is measured from the door's own run record. A caller cannot hand this a state, and a
    // search that the door stopped is never an absence: only a completed run through the family resolver is.
    if kind == "claim_absence" {
        let state = op.get("observed_state").and_then(Value::as_str).unwrap_or("");
        let resolver = op.get("resolver_used").and_then(Value::as_bool).unwrap_or(false);
        let claimed = op.get("search_state").and_then(Value::as_str).unwrap_or("");
        if state != "completed" || !resolver {
            let detail = if claimed.is_empty() {
                format!("the door has no completed run through the resolver (state {state:?}, resolver_used {resolver}); an absence is not proven")
            } else {
                format!("the caller claims {claimed:?} (state {state:?}, resolver_used {resolver}); a claim is not the door's own record")
            };
            return Some(frame(
                "unresolved-absence",
                "sources",
                &sources_line,
                window.register("absence-needs-resolver"),
                detail,
            ));
        }
    }

    if matches!(kind, "write_file" | "install" | "copy_file") {
        let payload = op.get("payload").and_then(Value::as_str).unwrap_or("");
        let declared = op.get("capability").and_then(Value::as_str).unwrap_or("");
        // Resolve the capability from the file itself where the door can see the bytes: the declared
        // name first, then a marker string the family's own reader carries.
        let resolved = window
            .capabilities
            .iter()
            .find(|(name, _, _)| name == declared)
            .or_else(|| {
                if declared.is_empty() && is_source(&path) {
                    window
                        .capabilities
                        .iter()
                        .find(|(_, _, markers)| markers.iter().any(|marker| !marker.is_empty() && payload.contains(marker.as_str())))
                } else {
                    None
                }
            });
        if let Some((name, family_file, markers)) = resolved {
            let new_file = path.replace('\\', "/");
            if new_file != family_file.replace('\\', "/") {
                if kind == "install" || kind == "copy_file" {
                    return Some(frame(
                        "second-copy-outside-provisioning",
                        "tools",
                        &tools_line,
                        window.register("one-copy-of-a-tool"),
                        format!("{new_file} would be a second copy of {family_file}"),
                    ));
                }
                let how = if declared.is_empty() {
                    format!("the content carries the marker {markers:?}")
                } else {
                    format!("the operation declares {declared:?}")
                };
                return Some(frame(
                    "duplicate-implementation",
                    "capabilities",
                    &tools_line,
                    window.register("one-reader-per-capability"),
                    format!("capability {name:?} is already provided by {family_file}, and {how}"),
                ));
            }
        }
        let tool = op.get("tool").and_then(Value::as_str).unwrap_or("");
        if !tool.is_empty() && !window.tools.is_empty() && !window.tools.iter().any(|permitted| permitted == tool) {
            return Some(frame(
                "tool-not-permitted",
                "tools",
                &tools_line,
                window.register("tool-window"),
                format!("tool {tool:?} is not in the ticket's permitted tools: {}", window.tools.join(", ")),
            ));
        }
    }

    None
}

/// The ticket's own id, from the stamp the door accepts: `T-… agents=…@project`.
pub fn ticket_id(ticket: &str) -> String {
    ticket
        .split_whitespace()
        .next()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("")
        .to_string()
}

fn backticked_paths(value: &str) -> Vec<String> {
    value
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .filter(|part| is_path(part))
        .map(|part| part.replace('\\', "/").trim_end_matches('/').to_string())
        .collect()
}

/// Whether a table cell names a path.
///
/// A ticket that travels with a tree cannot name an absolute path on the machine it lands on, so a
/// relative root counts as a path here. `window_root` resolves it against the door's own tree.
/// A segment of `..` does not count: a root above the tree would measure writes outside it.
fn is_path(part: &str) -> bool {
    if part.is_empty() || part.len() > 120 {
        return false;
    }
    if part.contains(":/") || part.contains(":\\") || part.starts_with('/') {
        return true;
    }
    if part.chars().any(char::is_whitespace) || part.contains('|') {
        return false;
    }
    if part.split(['/', '\\']).any(|segment| segment == "..") {
        return false;
    }
    part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '\\'))
}

fn backticked_words(value: &str) -> Vec<String> {
    value
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .filter(|part| !part.is_empty() && !part.contains(":/") && part.len() < 40)
        .map(str::to_string)
        .collect()
}

/// Read the ticket's clause 17 table as written and derive the window from it.
///
/// The rows are matched by what they say, not by their number: the archive tickets label item 5
/// `Scope`, item 6 `Acceptance gate` and item 7 `Evidence`, while the contract labels them authorized
/// roots, permitted tools and source material. Matching by number would read a gate as a tool list.
pub fn window_from_ticket_text(text: &str) -> Result<Window, String> {
    let id = text
        .lines()
        .next()
        .and_then(|line| line.trim_start_matches('#').trim().split(':').next())
        .unwrap_or("")
        .trim()
        .to_string();
    let mut roots: Vec<String> = Vec::new();
    let mut tools: Vec<String> = Vec::new();
    let mut capabilities: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut sources: Vec<String> = Vec::new();
    let mut rows = 0usize;
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = trimmed.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() < 2 {
            continue;
        }
        let label = cells[0].to_lowercase();
        let value = cells[1];
        if label.starts_with("clause 17") || label.chars().all(|c| c == '-' || c == ' ') {
            continue;
        }
        rows += 1;
        if label.contains("project") || label.contains("scope") || label.contains("authorized root")
            || label.contains("repositor")
        {
            roots.extend(backticked_paths(value).into_iter().map(|root| window_root(&root)));
        }
        if label.contains("tool") {
            let named = backticked_words(value);
            if named.is_empty() {
                tools.extend(
                    value
                        .split([',', ';'])
                        .map(str::trim)
                        .filter(|part| !part.is_empty() && part.len() < 24 && !part.contains(' '))
                        .map(str::to_string),
                );
            } else {
                tools.extend(named);
            }
        }
        if label.contains("capabilit") {
            capabilities.extend(backticked_words(value).into_iter().map(|name| (name, String::new(), Vec::new())));
        }
        if label.contains("evidence") || label.contains("source") {
            sources.extend(backticked_paths(value));
        }
    }
    roots.sort();
    roots.dedup();
    tools.sort();
    tools.dedup();
    if rows == 0 {
        return Err(format!("ticket {id} has no clause 17 table"));
    }
    if roots.is_empty() {
        return Err(format!("ticket {id}'s clause 17 table names no authorized root"));
    }
    Ok(Window { ticket: id, roots, tools, capabilities, withdrawn_readers: Vec::new(), registers: Vec::new() })
}

/// The window the door measures a write against: the ticket file, read as written.
pub fn window_for(ticket: &str) -> Result<Window, Value> {
    let id = ticket_id(ticket);
    let root = Path::new(crate::act::office());
    let candidates = [
        root.join("tickets").join(format!("{id}.md")),
        root.join("tickets/archive").join(format!("{id}.md")),
    ];
    for candidate in candidates {
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            return window_from_ticket_text(&text).map_err(|detail| {
                json!({
                    "case": "door-write", "held": false, "stage": "ratchet",
                    "refusal": "ticket-window-absent", "field": candidate.display().to_string(),
                    "measured_against": "contract clause 17 items 5, 6 and 7",
                    "detail": detail, "signatures": 0,
                })
            });
        }
    }
    Err(json!({
        "case": "door-write", "held": false, "stage": "ratchet",
        "refusal": "ticket-window-absent", "field": format!("tickets/{id}.md"),
        "measured_against": "contract clause 17 items 5, 6 and 7",
        "detail": format!("there is no tickets/{id}.md and no tickets/archive/{id}.md, so there is no window to measure against"),
        "signatures": 0,
    }))
}

/// What the caller's file adds that the ticket does not name. Empty means the file is not wider.
pub fn widening(window: &Window, ticket: &Window) -> Vec<String> {
    let mut extra = Vec::new();
    for root in &window.roots {
        // A root the ticket names is admitted, and so is a directory inside one it names.
        if !ticket.roots.iter().any(|allowed| under(root, allowed)) {
            extra.push(format!("root {root}"));
        }
    }
    for tool in &window.tools {
        if !ticket.tools.iter().any(|allowed| allowed == tool) {
            extra.push(format!("tool {tool}"));
        }
    }
    for (name, _, _) in &window.capabilities {
        if !ticket.capabilities.iter().any(|(allowed, _, _)| allowed == name) {
            extra.push(format!("capability {name}"));
        }
    }
    for reader in &window.withdrawn_readers {
        if !ticket.withdrawn_readers.iter().any(|allowed| allowed == reader) {
            extra.push(format!("withdrawn reader {reader}"));
        }
    }
    extra
}

/// The door's own state for a run result, from the fields it measured itself.
pub fn observed_state(result: &Value) -> &'static str {
    match result.get("state").and_then(Value::as_str) {
        Some("timed-out") => "timed-out",
        _ if result.get("refusal").and_then(Value::as_str) == Some("run-timed-out") => "timed-out",
        _ if result.get("held").and_then(Value::as_bool) == Some(true) => "completed",
        _ => "incomplete",
    }
}

/// Every refusal the door's window check must produce, plus the control that must pass.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows = Vec::new();
    let window = match load("") {
        Ok(window) => window,
        Err(code) => {
            rows.push(CheckRow { state: "refused", check: "ratchet-window", detail: code });
            return rows;
        }
    };
    rows.push(CheckRow {
        state: "held",
        check: "ratchet-window",
        detail: format!("{} roots, {} tools, {} register rows, ticket {}", window.roots.len(), window.tools.len(), window.registers.len(), window.ticket),
    });
    let cases_path = Path::new(crate::act::office()).join(CASES_FILE);
    let Ok(body) = std::fs::read_to_string(&cases_path) else {
        rows.push(CheckRow { state: "refused", check: "ratchet-cases", detail: format!("{} unreadable", cases_path.display()) });
        return rows;
    };
    let mut refused = 0usize;
    let mut total = 0usize;
    for line in body.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(op) = serde_json::from_str::<Value>(line) else { continue };
        total += 1;
        let expected = op.get("expect").and_then(Value::as_str).unwrap_or("");
        let case = op.get("case").and_then(Value::as_str).unwrap_or("case");
        match measure(&window, &op) {
            None if expected == "held" => rows.push(CheckRow {
                state: "held",
                check: "ratchet-control",
                detail: format!("{case} is inside the window"),
            }),
            Some(frame) if frame["refusal"].as_str() == Some(expected) => {
                refused += 1;
                rows.push(CheckRow {
                    state: "held",
                    check: "ratchet-refusal",
                    detail: format!("{case} refuses with {expected}"),
                });
            }
            None => rows.push(CheckRow {
                state: "refused",
                check: "ratchet-control",
                detail: format!("{case} was ACCEPTED and the case expects {expected}"),
            }),
            Some(frame) => rows.push(CheckRow {
                state: "refused",
                check: "ratchet-refusal",
                detail: format!("{case} answered {} and the case expects {expected}", frame["refusal"]),
            }),
        }
    }
    rows.push(CheckRow {
        state: if refused == total.saturating_sub(1) { "held" } else { "refused" },
        check: "ratchet-cases",
        detail: format!("{refused} of {} cases refused with their named code, one control held", total),
    });

    // A person writes the same temp path several ways: backslashes, the folder itself, upper case.
    // The rule is one rule, and every spelling must carry the same refusal name. A disagreement here
    // is a miss in the name, even when the act is refused.
    for (case, spelling) in [
        ("temp-path-with-backslashes", "F:\\temp\\note.md"),
        ("temp-folder-itself-tmp", "F:/tmp"),
        ("temp-path-upper-case", "C:/Users/ala/AppData/Local/TEMP/x.json"),
    ] {
        let op = json!({ "op": "read_file", "path": spelling, "tool": "read_file" });
        match measure(&window, &op) {
            Some(frame) if frame["refusal"].as_str() == Some("temp-path-refused") => rows.push(CheckRow {
                state: "held",
                check: "ratchet-refusal",
                detail: format!("{case} refuses with temp-path-refused"),
            }),
            other => rows.push(CheckRow {
                state: "refused",
                check: "ratchet-refusal",
                detail: format!(
                    "{case} answered {} and the case expects temp-path-refused",
                    other.map(|frame| frame["refusal"].to_string()).unwrap_or_else(|| "ACCEPTED".to_string())
                ),
            }),
        }
    }

    // The window now comes from a ticket file. A real ticket is read and derived; a file wider than
    // that ticket is refused; an unknown ticket has no window at all.
    let sample = "tickets/archive/AGENTGODFILES-OWNER-0378.md";
    let sample_path = Path::new(crate::act::office()).join(sample);
    match std::fs::read_to_string(&sample_path).map(|text| window_from_ticket_text(&text)) {
        Ok(Ok(derived)) => rows.push(CheckRow {
            state: "held",
            check: "window-from-ticket",
            detail: format!("{} derives {} root(s) and {} tool(s) from its clause 17 table", sample, derived.roots.len(), derived.tools.len()),
        }),
        Ok(Err(detail)) => rows.push(CheckRow { state: "refused", check: "window-from-ticket", detail: format!("{sample}: {detail}") }),
        Err(_) => rows.push(CheckRow { state: "refused", check: "window-from-ticket", detail: format!("{sample} unreadable") }),
    }
    let narrow = Window {
        ticket: "T-SAMPLE".to_string(),
        roots: vec!["F:/Documents/systems_orchestration_manager".to_string()],
        tools: vec!["prove-write".to_string()],
        capabilities: Vec::new(),
        withdrawn_readers: Vec::new(),
        registers: Vec::new(),
    };
    let wide = Window {
        ticket: "T-SAMPLE".to_string(),
        roots: vec!["F:/Documents/systems_orchestration_manager".to_string(), "C:/Users/ala/Documents".to_string()],
        tools: vec!["prove-write".to_string(), "run".to_string()],
        capabilities: Vec::new(),
        withdrawn_readers: Vec::new(),
        registers: Vec::new(),
    };
    let extra = widening(&wide, &narrow);
    let narrowed = widening(&narrow, &wide);
    rows.push(CheckRow {
        state: if extra.len() == 2 && narrowed.is_empty() { "held" } else { "refused" },
        check: "window-wider-than-ticket",
        detail: format!("a file adding a root and a tool is {extra:?} against the ticket, and the ticket is {narrowed:?} against it"),
    });
    match window_for("T-NO-SUCH-TICKET-0000") {
        Err(frame) if frame["refusal"] == "ticket-window-absent" => rows.push(CheckRow {
            state: "held",
            check: "ticket-window-absent",
            detail: "an unknown ticket has no window, so nothing is measured as if it did".to_string(),
        }),
        Err(frame) => rows.push(CheckRow { state: "refused", check: "ticket-window-absent", detail: format!("answered {}", frame["refusal"]) }),
        Ok(_) => rows.push(CheckRow { state: "refused", check: "ticket-window-absent", detail: "an unknown ticket produced a window".to_string() }),
    }
    rows
}
