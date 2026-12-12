//! The act path: read, write, list, search and run, each an act that needs a ticket.
//!
//! This closes the largest single block of drift from the legacy Python devkit. Measured before this existed:
//! 18 legacy tools against 18 new ones, **zero in common**, and five of the legacy-only ones were the act path
//! itself — `read_file`, `write_file`, `list_dir`, `search`, `run_script`. A kit that cannot read or write cannot
//! do the office's work, so those five are the block that matters rather than one of eighteen equal gaps.
//!
//! ## Why they are acts and not utilities
//!
//! The family rule is that every family read is a signed devkit read with a receipt, and a direct local read is
//! `read-outside-devkit`. So a read is not a convenience here; it is an authorization event. Every act in this
//! module therefore:
//!
//!   * needs a non-empty ticket, or it is `act-not-ticketed`
//!   * returns the **BLAKE3 digest of the bytes**, not a count and not an excerpt
//!   * is recorded, so the receipt can be checked against the file afterwards
//!
//! A count is a summary and a summary is where the drift lives. That is the rule this module is built on.
//!
//! ## Why `run` has no shell
//!
//! The legacy kit's `run_script` took a path and ran it, which is how a Python probe was executed. This refuses a
//! shell outright, refuses a `.py` program, and refuses an interpolating argument. With no command string there is
//! nothing for PowerShell, `wsl.exe` or bash to rewrite, which is the structural fix for the quoting fault this
//! office recorded four times.
//!
//! ## What is not ported, and why that is a decision rather than an omission
//!
//! `debian_probe`, `debian_transport` and `debian_run` are not here. The physical Debian machine is unreachable
//! from a session with no key (`m0/id_ed25519` is absent and the host answers as `wsl`), so a port would be a
//! transport to nothing. `landing_publish`, `store_refresh`, `civilian_learn`, `kit_autology`,
//! `family_bring_forward` and `ledger_chain` are project-specific and belong to the project that owns them, not to
//! every devkit. `done` is a terminator for a turn-based harness and the streaming surface has no turn to end.
//!
//! Those are named in the drift measurement rather than quietly dropped.

use crate::envelope::CheckRow;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The office root, which is the boundary an act may not leave.
///
/// It comes from the tree the door runs in, resolved once, and every route reads this one function.
/// A value baked in at build time resolved every act under the machine that compiled the binary, so a
/// person who cloned this repository could not key a pair, emit a marker or read a file of their own
/// tree: the door answered for `F:/Documents/systems_orchestration_manager` on a machine with no `F:`.
/// First hit wins:
///
///   1. `DEVKIT_ROOT`, when the caller declares one;
///   2. a `devkit-root.txt` in an ancestor of the binary, holding one path;
///   3. the nearest ancestor holding `orchestration-devkit/scope/projects.json`, which is the office;
///   4. the nearest ancestor holding `scope/projects.json`, which is a standalone clone;
///   5. the working directory.
pub fn office() -> &'static str {
    static ROOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        if let Some(declared) = std::env::var_os("DEVKIT_ROOT") {
            let text = tidy(Path::new(&declared));
            if !text.is_empty() {
                return text;
            }
        }
        let here = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        for ancestor in here.ancestors() {
            if let Ok(text) = std::fs::read_to_string(ancestor.join("devkit-root.txt")) {
                if let Some(line) = text.lines().map(str::trim).find(|line| !line.is_empty()) {
                    let declared = tidy(Path::new(line));
                    if !declared.is_empty() {
                        return declared;
                    }
                }
            }
        }
        for ancestor in here.ancestors() {
            if ancestor
                .join("orchestration-devkit")
                .join("scope")
                .join("projects.json")
                .is_file()
            {
                return tidy(ancestor);
            }
        }
        for ancestor in here.ancestors() {
            if ancestor.join("scope").join("projects.json").is_file() {
                return tidy(ancestor);
            }
        }
        tidy(&std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    })
}

/// A path as a person writes it: forward slashes, no trailing slash.
fn tidy(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    text.trim_end_matches('/').to_string()
}

/// The declared scope. The office keeps it under `orchestration-devkit/`; a clone keeps it at its root.
pub fn scope_file() -> PathBuf {
    let trunk = PathBuf::from(office()).join(SCOPE_FILE);
    if trunk.is_file() {
        return trunk;
    }
    let own = PathBuf::from(office()).join("scope").join("projects.json");
    if own.is_file() {
        return own;
    }
    trunk
}

/// The declared scope, inside the office. A project root that is not in this file cannot be reached by any
/// ticket, and a ticket that names a project the file does not hold is refused by name.
pub const SCOPE_FILE: &str = "orchestration-devkit/scope/projects.json";

#[derive(Clone)]
struct Declared {
    name: String,
    root: PathBuf,
}

/// Lexical normalisation. `..` is resolved before any comparison, so `../../x` cannot spell its way in.
fn normalise(path: &Path) -> PathBuf {
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::CurDir => {}
            other => parts.push(other.as_os_str().to_os_string()),
        }
    }
    let mut normalised = PathBuf::new();
    for part in parts {
        normalised.push(part);
    }
    normalised
}

/// The canonical path where the target exists. Windows returns a verbatim prefix; it is stripped so a
/// resolved path compares to a declared root the way a person writes it.
fn canonical(path: &Path) -> PathBuf {
    match std::fs::canonicalize(path) {
        Ok(canonical) => PathBuf::from(
            canonical.to_string_lossy().trim_start_matches(r"\\?\").to_string(),
        ),
        Err(_) => path.to_path_buf(),
    }
}

/// A write target may not exist yet, so the nearest existing parent is resolved and the name reattached.
fn resolved_target(path: &Path) -> PathBuf {
    if path.exists() {
        return canonical(path);
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        let parent = canonical(parent);
        if parent.exists() {
            return parent.join(name);
        }
    }
    path.to_path_buf()
}

/// Read the declaration once per process. A missing file means the office only, which keeps a fresh
/// checkout working.
///
/// The roots are kept as written and normalised **without** canonicalisation. Canonicalising every declared
/// root on every act made one act wait on every project: a root on a drive that is slow or asleep stalled the
/// whole kit at no CPU cost, which is how a read of one family project looked like a hang. Only the row a path
/// actually falls under is resolved, and only to answer whether it is a directory.
fn declared() -> Result<&'static Vec<Declared>, String> {
    static DECLARED: std::sync::OnceLock<Result<Vec<Declared>, String>> = std::sync::OnceLock::new();
    DECLARED.get_or_init(load_declared).as_ref().map_err(Clone::clone)
}

/// The tree the door runs in, as a declared project in its own right, named for its own directory.
///
/// A clone has none of the office's declared roots on its disk, so without this row a clone owner could
/// not key a pair, emit a marker or read a file of the tree they just cloned. The office trunk declares
/// the same root under `systems_orchestration_manager`, and the duplicate is dropped rather than added.
fn office_row() -> Declared {
    let root = PathBuf::from(office());
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "office".to_string());
    Declared {
        name,
        root: normalise(&root),
    }
}

fn load_declared() -> Result<Vec<Declared>, String> {
    let file = scope_file();
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![office_row()]),
        Err(error) => return Err(format!("scope-file-invalid: {SCOPE_FILE} could not be read ({error})")),
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("scope-file-invalid: {SCOPE_FILE} is not JSON ({error})"))?;
    if value.get("schema").and_then(Value::as_str) != Some("popit.devkit-scope/1") {
        return Err(format!("scope-file-invalid: {SCOPE_FILE} does not declare popit.devkit-scope/1"));
    }
    let projects = value.get("projects").and_then(Value::as_object)
        .ok_or_else(|| format!("scope-file-invalid: {SCOPE_FILE} holds no projects object"))?;
    let mut rows = Vec::new();
    for (name, entry) in projects {
        let root = entry.get("root").and_then(Value::as_str)
            .ok_or_else(|| format!("scope-file-invalid: {name} has no root"))?;
        rows.push(Declared {
            name: name.clone(),
            root: normalise(Path::new(root)),
        });
    }
    let own = office_row();
    if !rows.iter().any(|row| same_path(&row.root, &own.root)) {
        rows.push(own);
    }
    Ok(rows)
}

/// True when a path names the declaration itself.
///
/// The declaration is owner-authored. The kit refuses to write it under an ordinary ticket, which stops
/// an accidental widening. It is a string comparison, not a signature, so it does not stop a determined
/// act. The limit is named here rather than implied.
pub(crate) fn is_scope_file(path: &str) -> bool {
    let target = resolved_target(&normalise(&if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        PathBuf::from(office()).join(path)
    }));
    target == canonical(&scope_file())
}

/// The project a ticket reaches, written `T-...@project`.
fn project_from_ticket(ticket: &str) -> Option<String> {
    ticket.rsplit_once('@')
        .map(|(_, project)| project.trim().to_string())
        .filter(|project| !project.is_empty())
}

/// Refuse a path outside the office and every declared project.
///
/// The order matters. A ticket naming an undeclared project is refused first, so that refusal is reachable
/// whether or not the path is inside the office. A declared root is then admitted only for a ticket naming
/// that project. Everything else stays `scope-out`, which is the name the owner gave this.
pub fn inside(path: &str, ticket: &str) -> Result<PathBuf, String> {
    let office = canonical(Path::new(office()));
    let joined = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        office.join(path)
    };
    let normalised = resolved_target(&normalise(&joined));
    // A temp folder is not a workspace. The guard sits here, inside the one function every act
    // calls before it opens a file, so no act can be added later that walks past it.
    if crate::tempguard::root_matched(&normalised.to_string_lossy()).is_some() {
        return Err(format!("{}: {}", crate::tempguard::REFUSAL,
                            crate::tempguard::message(&normalised.to_string_lossy())));
    }
    let declared = declared()?;
    let named = project_from_ticket(ticket);

    if let Some(ref project) = named {
        if !declared.iter().any(|row| &row.name == project) {
            return Err(format!(
                "project-not-declared: ticket names {project}, which {SCOPE_FILE} does not hold"
            ));
        }
    }
        if under(&normalised, &office) {
        return Ok(normalised);
    }
    // A declared root can sit inside another declared root (`Reduced_CSDK_10_Staging` is inside
    // `Project8_Staging`). The deepest root is the project the path belongs to; taking the first match
    // made the inner row unreachable and refused its own register by name.
    let mut best: Option<&Declared> = None;
    for row in declared.iter() {
        if under(&normalised, &row.root) {
            let deeper = best
                .map(|held| row.root.to_string_lossy().len() > held.root.to_string_lossy().len())
                .unwrap_or(true);
            if deeper {
                best = Some(row);
            }
        }
    }
    if let Some(row) = best {
        if named.as_deref() != Some(row.name.as_str()) {
            return Err(format!(
                "ticket-does-not-name-the-project: {} is under {}, and the ticket names {:?}",
                normalised.display(),
                row.name,
                named
            ));
        }
        if !row.root.is_dir() {
            return Err(format!(
                "project-root-unreadable: {} for {} is not a directory",
                row.root.display(),
                row.name
            ));
        }
        return Ok(normalised);
    }
    Err(format!(
        "scope-out: {} is outside the office root and every declared project",
        normalised.display()
    ))
}

/// Whether `path` is `root` or below it, compared the way Windows compares: case-insensitively, with either
/// separator. A boundary is a component boundary, so `F:/mods` does not admit `F:/mods-archive`.
fn under(path: &Path, root: &Path) -> bool {
    let clean = |value: &Path| {
        value.to_string_lossy().replace('\\', "/").to_lowercase()
    };
    let path = clean(path);
    let mut root = clean(root);
    while root.ends_with('/') {
        root.pop();
    }
    if root.is_empty() {
        return false;
    }
    path == root || path.starts_with(&(root.clone() + "/"))
}

/// Whether a path is inside the installed MSVC or Windows SDK toolchain.
fn is_toolchain_path(path: &str) -> bool {
    let normal = path.replace('\\', "/").to_lowercase();
    normal.starts_with("c:/program files/microsoft visual studio/")
        || normal.starts_with("c:/program files (x86)/windows kits/")
}

/// The refusal code for a path refusal, in one place so the gate and the door cannot drift.
pub(crate) fn refusal_code(refusal: &str) -> &'static str {
    if refusal.starts_with(crate::tempguard::REFUSAL) {
        crate::tempguard::REFUSAL
    } else if refusal.starts_with("project-not-declared") {
        "project-not-declared"
    } else if refusal.starts_with("ticket-does-not-name-the-project") {
        "ticket-does-not-name-the-project"
    } else if refusal.starts_with("project-root-unreadable") {
        "project-root-unreadable"
    } else if refusal.starts_with("scope-file-invalid") {
        "scope-file-invalid"
    } else if refusal.starts_with("run-script") {
        "run-script-arg-outside-office"
    } else {
        "scope-out"
    }
}

/// The ticket gate. Every act in this module passes through it first.
fn ticketed(ticket: &str) -> Result<(), String> {
    if ticket.trim().is_empty() {
        return Err("act-not-ticketed: a read is an act and needs a ticket".to_string());
    }
    Ok(())
}

fn digest_of(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

/// Whether two paths name the same directory, compared the way Windows compares: case and separator insensitive.
fn same_path(a: &Path, b: &Path) -> bool {
    let clean = |value: &Path| {
        value.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    };
    clean(a) == clean(b)
}

/// The absolute target a path argument names, resolved the way `inside` resolves it.
fn target_for(path: &str) -> PathBuf {
    let joined = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        PathBuf::from(office()).join(path)
    };
    resolved_target(&normalise(&joined))
}

/// The AGENTS.md that rules a target path: the nearest one walking up, stopping at the root that holds it.
///
/// The walk stops at the office root or at the declared project root the path falls under, so no file above the
/// office can rule an office write. When that root carries no register the office register rules, which is the
/// case for `civilians` and for every project tree on this disk.
pub(crate) fn governing_agents(target: &Path) -> Option<PathBuf> {
    let office = PathBuf::from(office());
    let mut stop = office.clone();
    if !under(target, &office) {
        if let Ok(rows) = declared() {
            if let Some(row) = rows.iter().find(|row| under(target, &row.root)) {
                stop = row.root.clone();
            }
        }
    }
    let mut dir = if target.is_dir() {
        Some(target.to_path_buf())
    } else {
        target.parent().map(Path::to_path_buf)
    };
    while let Some(current) = dir {
        let candidate = current.join("AGENTS.md");
        if candidate.is_file() {
            return Some(candidate);
        }
        if same_path(&current, &stop) || !under(&current, &stop) {
            break;
        }
        dir = current.parent().map(Path::to_path_buf);
    }
    let office_register = office.join("AGENTS.md");
    if office_register.is_file() {
        return Some(office_register);
    }
    // A tree with no philosophy file of its own declares its own root. A clone is a whole office, so
    // the door that runs in it is the register, and the root path is what governed the act. A target
    // outside that root still has no register, which keeps the refusal for a stray path.
    if under(target, &office) {
        return Some(office);
    }
    None
}

/// The governing register and the digest of the bytes this door read from it just now.
fn agents_register(target: &Path) -> Result<(PathBuf, String), String> {
    let Some(governing) = governing_agents(target) else {
        return Err(format!("agents-file-absent: no AGENTS.md governs {}", target.display()));
    };
    if governing.is_dir() {
        let declared = format!("devkit-root:{}", tidy(&governing));
        return Ok((governing, digest_of(declared.as_bytes())));
    }
    let bytes = std::fs::read(&governing)
        .map_err(|error| format!("agents-unreadable: {}: {error}", governing.display()))?;
    Ok((governing, digest_of(&bytes)))
}

/// The digest a ticket carries, written `agents=blake3:<hex>`.
///
/// The project is read from the last `@` on a ticket, so the digest sits before it.
fn ticket_agents(ticket: &str) -> Option<String> {
    let head = ticket.rsplit_once('@').map(|(before, _)| before).unwrap_or(ticket);
    let start = head.find("agents=")? + "agents=".len();
    let rest = &head[start..];
    let end = rest.find(|character: char| character.is_whitespace()).unwrap_or(rest.len());
    let carried = rest[..end].trim();
    if carried.is_empty() {
        None
    } else {
        Some(carried.to_string())
    }
}

/// The gate: the ticket must carry the digest of the AGENTS.md that rules the target, read in this same act.
///
/// The door reads that file and hashes it here, so a ticket cannot carry a digest of a remembered copy. Refusals:
/// `agents-file-absent`, `agents-unreadable`, `agents-not-read` (no digest on the ticket) and `agents-stale` (the
/// ticket's digest is not the digest of the file that rules this path now).
pub(crate) fn agents_gate(target: &Path, ticket: &str) -> Result<(PathBuf, String), String> {
    let (governing, digest) = agents_register(target)?;
    let Some(carried) = ticket_agents(ticket) else {
        return Err(format!(
            "agents-not-read: the ticket carries no agents={digest}, which {} holds now",
            governing.display()
        ));
    };
    if carried.to_lowercase() != digest.to_lowercase() {
        return Err(format!(
            "agents-stale: the ticket carries {carried}, {} carries {digest}",
            governing.display()
        ));
    }
    Ok((governing, digest))
}

/// The ticket with the governing digest in it, for the kit's own emitters, which build their own bytes.
pub(crate) fn stamp(ticket: &str, path: &str) -> String {
    if ticket_agents(ticket).is_some() {
        return ticket.to_string();
    }
    let Ok((_, digest)) = agents_register(&target_for(path)) else {
        return ticket.to_string();
    };
    match ticket.rsplit_once('@') {
        Some((head, project)) => format!("{head} agents={digest}@{project}"),
        None => format!("{ticket} agents={digest}"),
    }
}

/// A refusal as the answer shape the door returns, with the code split from its detail.
fn refusal_value(refusal: String) -> Value {
    match refusal.split_once(": ") {
        Some((code, detail)) => json!({ "held": false, "refusal": code, "detail": detail }),
        None => json!({ "held": false, "refusal": refusal }),
    }
}

/// Read a file as an act. Returns the digest of the bytes and the bytes themselves, because a reader that gets a
/// count cannot check anything.
pub fn read(path: &str, ticket: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    match std::fs::read(&target) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).to_string();
            json!({
                "held": true,
                "refusal": Value::Null,
                "path": target.display().to_string(),
                "bytes": bytes.len(),
                "lines": text.lines().count(),
                "digest": digest_of(&bytes),
                "ticket": ticket,
                // The bytes, not an excerpt. An excerpt is a summary and the digest does not cover it.
                "content": text,
            })
        }
        Err(error) => json!({
            "held": false,
            "refusal": "read-failed",
            "path": target.display().to_string(),
            "detail": format!("{error}"),
        }),
    }
}

/// The byte path: ticket, office boundary, scope guard, then `fs::write`. No signature check.
///
/// Measured 2026-12-08: this was the whole door. A session wrote 12 files and 4 commits into a family tree with
/// no receipt anywhere, because nothing between here and the disk asked for one. Every outside door uses
/// `write_with_proof` below. This stays for the kit's own emitters (`page`, `record`, `replace`, `keygen`), whose
/// bytes the kit builds itself and whose output the pinned-page audits read back.
///
/// **The rule, at the site that enforces it:** `write` takes no proof, so no agent surface may call it. An agent
/// surface is every module that answers a request from outside this process — `mcp.rs` (the `write_file` tool) and
/// `stream.rs` (the streamed frame handler). Those reach the disk only through `write_with_proof`. The kit's own
/// emitters are `main.rs` and `sweep.rs`, plus this module for `write_with_proof` itself.
///
/// The visibility is `pub(crate)`, so nothing outside the crate can call it at all. The rest is checked, not
/// asserted: `unsigned_writer_audit` below scans every other `src/*.rs` for a call to it, and the row
/// `the-unsigned-writer-is-reachable-only-from-the-kits-emitters` fails the suite if one appears.
pub(crate) fn write(path: &str, content: &str, ticket: &str) -> Value {
    write_bytes(path, content.as_bytes(), ticket)
}

/// The same write, over bytes rather than text.
///
/// A frame, an image or any other artifact that is not UTF-8 is evidence like any other, so the door carries it
/// without a byte copy outside the door. `write` is this function with `content.as_bytes()`, so one writer serves
/// both and the two cannot drift.
pub(crate) fn write_bytes(path: &str, bytes: &[u8], ticket: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    if is_scope_file(&target.display().to_string()) {
        return json!({ "held": false, "refusal": "scope-declaration-immutable",
                       "detail": "the declared scope is owner-authored; edit it with the editor and a claim row" });
    }
    // The register that rules this path, read and hashed here, against the digest the ticket carries.
    let (agents_file, agents_digest) = match agents_gate(&target, ticket) {
        Ok(pair) => pair,
        Err(refusal) => return refusal_value(refusal),
    };
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(&target, bytes) {
        Ok(()) => json!({
            "held": true,
            "refusal": Value::Null,
            "path": target.display().to_string(),
            "bytes": bytes.len(),
            "digest": digest_of(bytes),
            "ticket": ticket,
            "agents": { "path": agents_file.display().to_string(), "digest": agents_digest },
        }),
        Err(error) => json!({
            "held": false,
            "refusal": "write-failed",
            "path": target.display().to_string(),
            "detail": format!("{error}"),
        }),
    }
}

/// Write a file as an act, with the family dual signature checked against the bytes before they land.
///
/// The caller presents an envelope signed by two distinct keys whose claim names this path, this ticket and the
/// BLAKE3 of these exact bytes. The envelope is verified here, over the bytes about to be written, so a receipt
/// for other bytes, another path or another ticket is refused rather than filed. Refusals: `receipt-absent`,
/// `envelope-absent`, `envelope-malformed`, any `envelope::verify` code, `receipt-not-this-write`.
pub fn write_with_proof(path: &str, content: &str, ticket: &str, proof: &str) -> Value {
    write_bytes_with_proof(path, content.as_bytes(), ticket, proof)
}

/// The claim a caller signs for a write of any bytes, so a binary write and a text write sign the same shape.
pub fn claim_for_write_bytes(path: &str, bytes: &[u8], ticket: &str) -> Result<String, String> {
    let target = inside(path, ticket)?;
    Ok(claim_for(&target, bytes, ticket))
}

/// `write_with_proof` over bytes. The proof is over these exact bytes, so a receipt for other bytes is refused;
/// this is the arm a PNG reaches, and it keeps every refusal the text arm has.
pub fn write_bytes_with_proof(path: &str, bytes: &[u8], ticket: &str, proof: &str) -> Value {
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    // Authority first: a ticket that does not carry the register's digest is refused before the envelope is judged.
    if let Err(refusal) = agents_gate(&target, ticket) {
        return refusal_value(refusal);
    }
    if proof.trim().is_empty() {
        return json!({
            "held": false,
            "refusal": "receipt-absent",
            "detail": "a write needs --proof <envelope>: two distinct keys over these bytes",
        });
    }
    let claim = claim_for(&target, bytes, ticket);
    // Either a path to the envelope file or the envelope itself: the MCP door passes the JSON string it was
    // handed, the command line passes a file, and both are the same envelope over the same bytes.
    let text = if proof.trim_start().starts_with('{') {
        proof.to_string()
    } else {
        match std::fs::read_to_string(proof) {
            Ok(text) => text,
            Err(error) => {
                return json!({ "held": false, "refusal": "envelope-absent",
                               "detail": format!("{proof}: {error}") })
            }
        }
    };
    let envelope: crate::envelope::Envelope = match serde_json::from_str(&text) {
        Ok(envelope) => envelope,
        Err(_) => return json!({ "held": false, "refusal": "envelope-malformed" }),
    };
    let verified = match crate::envelope::verify(&envelope) {
        Ok(detail) => detail,
        Err(code) => {
            return json!({ "held": false, "refusal": code,
                           "detail": "the envelope did not verify against its two keys" })
        }
    };
    if envelope.claim != claim {
        return json!({ "held": false, "refusal": "receipt-not-this-write",
                       "detail": "the signed claim is not this path, ticket and digest" });
    }
    let mut answer = write_bytes(path, bytes, ticket);
    if answer["held"].as_bool() == Some(true) {
        answer["receipt"] = json!({
            "proof": proof,
            "claim": claim,
            "verified": verified,
            "signers": envelope.signers.len(),
        });
    }
    answer
}

/// The claim a caller signs for a removal: the exact string `remove_with_proof` compares.
///
/// The digest is the BLAKE3 of the bytes about to be removed, so a receipt for another file, other
/// bytes or another ticket is refused rather than filed. A removal that leaves no record is the
/// deletion-shaped version of an unsigned write.
pub fn claim_for_remove(path: &str, digest: &str, ticket: &str) -> String {
    format!("remove|{path}|{digest}|{ticket}")
}

/// The claim a caller signs before a family tool runs: the exact string script compares.
///
/// A script is an act, so it carries a ticket and the same path rule a read has. The digest is over the
/// tool's own bytes, so a receipt for another file, other bytes or another ticket is refused rather than filed.
pub fn claim_for_script(path: &str, digest: &str, ticket: &str) -> String {
    format!("script|{path}|{digest}|{ticket}")
}

/// A family tool runs as an act: ticket-scoped, inside a declared root, behind a dual-signed envelope over
/// its own bytes, with the interpreter, the exit code and both streams in the receipt.
///
/// The bare-program route refuses Python by name, and that stays. This route exists for one shape: a kept
/// tool in a declared project, run headless by the interpreter those tools are written in. The interpreter is
/// reached through WSL because this host has no working python, and a run that does not answer is a refusal,
/// never a caller's claim of absence.
pub fn script(file: &str, args: &[String], ticket: &str, proof: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    let target = match inside(file, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    let is_python = target.extension().and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case("py")).unwrap_or(false);
    if !is_python {
        return json!({ "held": false, "refusal": "script-not-a-python-file",
                       "detail": format!("{} is not a .py family tool", target.display()) });
    }
    let bytes = match std::fs::read(&target) {
        Ok(bytes) => bytes,
        Err(error) => return json!({ "held": false, "refusal": "script-absent",
                                     "detail": format!("{error}") }),
    };
    let digest = digest_of(&bytes);
    let named = target.display().to_string();
    let claim = claim_for_script(&named, &digest, ticket);
    if proof.trim().is_empty() {
        return json!({ "held": false, "refusal": "receipt-absent", "claim": claim,
                       "detail": "a script needs --proof <envelope>: two distinct keys over this tool's bytes" });
    }
    let text = if proof.trim_start().starts_with('{') {
        proof.to_string()
    } else {
        match std::fs::read_to_string(proof) {
            Ok(text) => text,
            Err(error) => return json!({ "held": false, "refusal": "envelope-absent",
                                         "detail": format!("{proof}: {error}") }),
        }
    };
    let envelope: crate::envelope::Envelope = match serde_json::from_str(&text) {
        Ok(envelope) => envelope,
        Err(_) => return json!({ "held": false, "refusal": "envelope-malformed" }),
    };
    let verified = match crate::envelope::verify(&envelope) {
        Ok(detail) => detail,
        Err(code) => return json!({ "held": false, "refusal": code,
                       "detail": "the envelope did not verify against its two keys" }),
    };
    if envelope.claim != claim {
        return json!({ "held": false, "refusal": "receipt-not-this-script",
                       "detail": "the signed claim is not this path, ticket and digest" });
    }
    // WSL is the transport, and the path is translated rather than copied: the tool runs on its own bytes in
    // its own project.
    let mounted = wsl_mount(&named);
    let started = std::time::Instant::now();
    let output = std::process::Command::new("wsl.exe")
        .arg("-d").arg("Debian").arg("-e").arg("python3").arg(&mounted)
        .args(args)
        .output();
    let seconds = (started.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
    let (state, exit, stdout, stderr) = match output {
        Ok(answer) => (
            if answer.status.success() { "completed" } else { "failed" },
            answer.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&answer.stdout).to_string(),
            String::from_utf8_lossy(&answer.stderr).to_string(),
        ),
        Err(error) => ("failed", -1, String::new(), format!("wsl-run-failed: {error}")),
    };
    let held = state == "completed";
    json!({
        "held": held,
        "state": state,
        "refusal": if held { Value::Null } else { json!("script-failed") },
        "exit": exit,
        "seconds": seconds,
        "stdout": stdout,
        "stderr": stderr,
        "stdout_digest": digest_of(stdout.as_bytes()),
        "stderr_digest": digest_of(stderr.as_bytes()),
        "script": named,
        "script_digest": digest,
        "interpreter": "wsl.exe -d Debian -e python3",
        "ticket": ticket,
        "receipt": { "proof": text, "claim": claim, "verified": verified,
                     "signers": envelope.signers.len() },
    })
}

/// The WSL path for a Windows path: F:/x is /mnt/f/x. Only the drive letter is translated.
fn wsl_mount(path: &str) -> String {
    let cleaned = path.replace('\\', "/");
    let bytes: Vec<char> = cleaned.chars().collect();
    if bytes.len() > 2 && bytes[1] == ':' && bytes[2] == '/' {
        format!("/mnt/{}{}", bytes[0].to_ascii_lowercase(), &cleaned[2..])
    } else {
        cleaned
    }
}

/// The claim for removing the file at `path`, read through the door's own boundary first.
pub fn claim_for_delete(path: &str, ticket: &str) -> Result<String, String> {
    let target = inside(path, ticket)?;
    let bytes = std::fs::read(&target).map_err(|error| format!("remove-absent: {error}"))?;
    Ok(claim_for_remove(&target.display().to_string(), &digest_of(&bytes), ticket))
}

/// Remove one file as an act, with the ticket and a dual-signed envelope over what is removed.
///
/// Refusals, each by name: `act-not-ticketed`, the scope codes from `inside`, `remove-wildcard-refused`,
/// `remove-tree-refused`, `scope-declaration-immutable`, `remove-absent`, `receipt-absent`, every
/// `envelope::verify` code, `receipt-not-this-delete`, `remove-failed`.
///
/// One path per act. There is no wildcard and no tree: a directory has to be named file by file, so
/// no single act can take a subtree nobody listed.
pub fn remove_with_proof(path: &str, ticket: &str, proof: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return refusal_value(refusal);
    }
    if path.contains('*') || path.contains('?') {
        return json!({ "held": false, "refusal": "remove-wildcard-refused",
                       "detail": format!("{path} names a pattern; a removal names one path") });
    }
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return refusal_value(refusal),
    };
    if target.is_dir() {
        return json!({ "held": false, "refusal": "remove-tree-refused",
                       "path": target.display().to_string(),
                       "detail": "a directory is a tree; its files are named one act each" });
    }
    if is_scope_file(&target.display().to_string()) {
        return json!({ "held": false, "refusal": "scope-declaration-immutable",
                       "detail": "the declared scope is owner-authored; it is not removed by an act" });
    }
    let bytes = match std::fs::read(&target) {
        Ok(bytes) => bytes,
        Err(error) => {
            return json!({ "held": false, "refusal": "remove-absent",
                           "path": target.display().to_string(), "detail": format!("{error}") })
        }
    };
    let digest = digest_of(&bytes);
    let claim = claim_for_remove(&target.display().to_string(), &digest, ticket);
    if proof.trim().is_empty() {
        return json!({ "held": false, "refusal": "receipt-absent",
                       "detail": "a removal needs --proof <envelope>: two distinct keys over path, digest and ticket" });
    }
    let text = if proof.trim_start().starts_with('{') {
        proof.to_string()
    } else {
        match std::fs::read_to_string(proof) {
            Ok(text) => text,
            Err(error) => {
                return json!({ "held": false, "refusal": "envelope-absent",
                               "detail": format!("{proof}: {error}") })
            }
        }
    };
    let envelope: crate::envelope::Envelope = match serde_json::from_str(&text) {
        Ok(envelope) => envelope,
        Err(_) => return json!({ "held": false, "refusal": "envelope-malformed" }),
    };
    let verified = match crate::envelope::verify(&envelope) {
        Ok(detail) => detail,
        Err(code) => {
            return json!({ "held": false, "refusal": code,
                           "detail": "the envelope did not verify against its two keys" })
        }
    };
    if envelope.claim != claim {
        return json!({ "held": false, "refusal": "receipt-not-this-delete",
                       "detail": "the signed claim is not this path, this digest and this ticket" });
    }
    match std::fs::remove_file(&target) {
        Ok(()) => json!({
            "held": true,
            "refusal": Value::Null,
            "path": target.display().to_string(),
            "bytes": bytes.len(),
            "digest": digest,
            "ticket": ticket,
            "receipt": { "claim": claim, "verified": verified, "signers": envelope.signers.len() },
        }),
        Err(error) => json!({ "held": false, "refusal": "remove-failed",
                              "path": target.display().to_string(), "detail": format!("{error}") }),
    }
}

/// Prove each removal refusal fires. A check that cannot fail is not a check.
pub fn remove_selftest() -> Vec<crate::envelope::CheckRow> {
    let row = |state: &'static str, check: &'static str, detail: String| crate::envelope::CheckRow {
        state, check, detail,
    };
    let mut rows = Vec::new();
    let unticketed = remove_with_proof("README.md", "", "");
    rows.push(match unticketed["refusal"].as_str() {
        Some("act-not-ticketed") => row("held", "remove-needs-a-ticket", "refused act-not-ticketed".into()),
        other => row("refused", "remove-needs-a-ticket", format!("answered {:?}", other)),
    });
    let wildcard = remove_with_proof("probes/*.md", "T-SELFTEST@systems_orchestration_manager", "");
    rows.push(match wildcard["refusal"].as_str() {
        Some("remove-wildcard-refused") => {
            row("held", "remove-wildcard-refused", "a pattern is refused by name".into())
        }
        other => row("refused", "remove-wildcard-refused", format!("answered {:?}", other)),
    });
    // A directory every tree has, named by the resolved root rather than the office trunk, so a clone
    // reports the tree refusal instead of "nothing there".
    let tree_path = format!("{}/src", office());
    let tree = remove_with_proof(&tree_path, "T-SELFTEST@systems_orchestration_manager", "");
    rows.push(match tree["refusal"].as_str() {
        Some("remove-tree-refused") => {
            row("held", "remove-tree-refused", "a directory is refused by name".into())
        }
        other => row("refused", "remove-tree-refused", format!("answered {:?}", other)),
    });
    // The declaration at the path this tree resolves, which is the trunk in the office and the root in a clone.
    let scope_path = scope_file().display().to_string();
    let scope = remove_with_proof(&scope_path, "T-SELFTEST@systems_orchestration_manager", "");
    rows.push(match scope["refusal"].as_str() {
        Some("scope-declaration-immutable") => row("held", "remove-scope-immutable",
                                                   "the declared scope is not removable".into()),
        other => row("refused", "remove-scope-immutable", format!("answered {:?}", other)),
    });
    let missing = remove_with_proof("orchestration-devkit/does-not-exist.md",
                                   "T-SELFTEST@systems_orchestration_manager", "");
    rows.push(match missing["refusal"].as_str() {
        Some("remove-absent") => row("held", "remove-absent", "a missing file is refused by name".into()),
        other => row("refused", "remove-absent", format!("answered {:?}", other)),
    });
    rows
}

/// One named path's digest, as a removal list carries it.
pub struct ListedPath {
    pub path: String,
    pub digest: String,
    pub bytes: usize,
}

/// The claim a caller signs for a list-shaped removal: every named path with its own digest.
pub fn claim_for_remove_list(list_digest: &str, entries: &[ListedPath], ticket: &str) -> String {
    let mut named: Vec<String> = entries
        .iter()
        .map(|entry| format!("{}={}", entry.path, entry.digest))
        .collect();
    named.sort();
    format!("remove-list|{list_digest}|{}|{ticket}", named.join(";"))
}

/// Read one removal list: one path per line, `#` comments, nothing else. A line that names a
/// pattern, a directory or a path outside the ticket's scope is refused before any file is read.
pub fn list_paths(list: &str, ticket: &str) -> Result<(String, Vec<ListedPath>), String> {
    let text = std::fs::read_to_string(list)
        .map_err(|error| format!("remove-list-unreadable: {list}: {error}"))?;
    let mut entries = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.contains('*') || trimmed.contains('?') {
            return Err(format!("remove-list-path-refused: line {} names a pattern", number + 1));
        }
        let target = inside(trimmed, ticket)
            .map_err(|refusal| format!("remove-list-path-refused: line {} {refusal}", number + 1))?;
        if target.is_dir() {
            return Err(format!("remove-list-path-refused: line {} names a directory", number + 1));
        }
        if is_scope_file(&target.display().to_string()) {
            return Err(format!("remove-list-path-refused: line {} names the declared scope",
                                number + 1));
        }
        let bytes = std::fs::read(&target)
            .map_err(|_| format!("remove-list-missing: line {} names {} which is absent",
                                 number + 1, target.display()))?;
        entries.push(ListedPath {
            path: target.display().to_string(),
            digest: digest_of(&bytes),
            bytes: bytes.len(),
        });
    }
    if entries.is_empty() {
        return Err("remove-list-empty: no path was named".to_string());
    }
    Ok((digest_of(text.as_bytes()), entries))
}

/// Remove an explicit list of files as one act, with one envelope over every path and its digest.
///
/// All or nothing: every path is checked before the first file goes, so a list with one absent path
/// removes nothing and says which line failed. Refusals: `remove-list-unreadable`,
/// `remove-list-path-refused`, `remove-list-missing`, `remove-list-empty`, `act-not-ticketed`,
/// `receipt-absent` (which also returns the claim to sign), the `envelope::verify` codes,
/// `receipt-not-this-list`, `remove-list-partial`.
/// The claim for one list, unescaped, so a signer takes the exact bytes the door will compare.
pub fn remove_list_claim(list: &str, ticket: &str) -> Result<String, String> {
    ticketed(ticket)?;
    let (list_digest, entries) = list_paths(list, ticket)?;
    Ok(claim_for_remove_list(&list_digest, &entries, ticket))
}

pub fn remove_list_with_proof(list: &str, ticket: &str, proof: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return refusal_value(refusal);
    }
    let (list_digest, entries) = match list_paths(list, ticket) {
        Ok(pair) => pair,
        Err(refusal) => return refusal_value(refusal),
    };
    let claim = claim_for_remove_list(&list_digest, &entries, ticket);
    let counted = entries.len();
    if proof.trim().is_empty() {
        return json!({ "held": false, "refusal": "receipt-absent",
                       "detail": "sign this claim with two distinct keys and pass it as --proof",
                       "claim": claim, "paths": counted });
    }
    let text = if proof.trim_start().starts_with('{') {
        proof.to_string()
    } else {
        match std::fs::read_to_string(proof) {
            Ok(text) => text,
            Err(error) => {
                return json!({ "held": false, "refusal": "envelope-absent",
                               "detail": format!("{proof}: {error}") })
            }
        }
    };
    let envelope: crate::envelope::Envelope = match serde_json::from_str(&text) {
        Ok(envelope) => envelope,
        Err(_) => return json!({ "held": false, "refusal": "envelope-malformed" }),
    };
    let verified = match crate::envelope::verify(&envelope) {
        Ok(detail) => detail,
        Err(code) => {
            return json!({ "held": false, "refusal": code,
                           "detail": "the envelope did not verify against its two keys" })
        }
    };
    if envelope.claim != claim {
        return json!({ "held": false, "refusal": "receipt-not-this-list",
                       "detail": "the signed claim is not this list, these digests and this ticket" });
    }
    let mut removed = Vec::new();
    for entry in &entries {
        match std::fs::remove_file(&entry.path) {
            Ok(()) => removed.push(json!({ "path": entry.path, "digest": entry.digest,
                                           "bytes": entry.bytes })),
            Err(error) => {
                return json!({ "held": false, "refusal": "remove-list-partial",
                               "detail": format!("{}: {error}", entry.path),
                               "removed": removed, "of": counted });
            }
        }
    }
    json!({
        "held": true,
        "refusal": Value::Null,
        "list": list,
        "list_digest": list_digest,
        "removed": removed,
        "count": counted,
        "ticket": ticket,
        "receipt": { "claim": claim, "verified": verified, "signers": envelope.signers.len() },
    })
}

/// Prove the list-shaped removal refusals fire.
pub fn remove_list_selftest() -> Vec<crate::envelope::CheckRow> {
    let row = |state: &'static str, check: &'static str, detail: String| crate::envelope::CheckRow {
        state, check, detail,
    };
    let mut rows = Vec::new();
    let absent = remove_list_with_proof("F:/Documents/systems_orchestration_manager/no-such-list.txt",
                                        "T-SELFTEST@systems_orchestration_manager", "");
    rows.push(match absent["refusal"].as_str() {
        Some("remove-list-unreadable") => row("held", "remove-list-unreadable",
                                              "a missing list is refused by name".into()),
        other => row("refused", "remove-list-unreadable", format!("answered {other:?}")),
    });
    let unticketed = remove_list_with_proof("probes/list.txt", "", "");
    rows.push(match unticketed["refusal"].as_str() {
        Some("act-not-ticketed") => row("held", "remove-list-needs-a-ticket",
                                        "refused act-not-ticketed".into()),
        other => row("refused", "remove-list-needs-a-ticket", format!("answered {other:?}")),
    });
    rows
}

/// The files allowed to call the unsigned writer, each because the bytes are the kit's own.
const KIT_EMITTERS: [&str; 3] = ["main.rs", "sweep.rs", "act.rs"];

/// Check that the unsigned writer is reachable only from the kit's emitters.
///
/// A comment saying "agent surfaces must not call `write`" is a rule an act walks past. This is the check: it reads
/// every `src/*.rs` other than `KIT_EMITTERS` and refuses, by name and line, if any of them calls `act::write(`, and
/// it reports how many files it read so the next file that is added without being scanned is visible too. Refusals:
/// `source-absent` (the sources are not beside this binary, so no check could run) and
/// `unsigned-writer-outside-the-kit`.
pub fn unsigned_writer_audit() -> Result<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let entries = std::fs::read_dir(&root).map_err(|error| format!("source-absent: {}: {error}", root.display()))?;
    let mut offenders: Vec<String> = Vec::new();
    let mut scanned = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("").to_string();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => return Err(format!("source-absent: {}: {error}", path.display())),
        };
        scanned += 1;
        if KIT_EMITTERS.contains(&name.as_str()) {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            // Comments cannot call anything, and this module's own prose names the function.
            let code = line.split("//").next().unwrap_or("");
            if code.contains("act::write(") {
                offenders.push(format!("{name}:{}", index + 1));
            }
        }
    }
    if offenders.is_empty() {
        Ok(format!("{scanned} source files read, act::write reached only from main.rs, sweep.rs and act.rs"))
    } else {
        Err(format!("unsigned-writer-outside-the-kit: {}", offenders.join(", ")))
    }
}

/// The exact string a receipt signs: the act, the absolute path, the BLAKE3 of the bytes, and the ticket.
fn claim_for(target: &Path, bytes: &[u8], ticket: &str) -> String {
    format!("write|{}|{}|{}", target.display(), digest_of(bytes), ticket)
}

/// The claim a caller signs for a write: the exact string `write_with_proof` compares.
///
/// The path is resolved first, so the claim names the file the door will write and not the
/// spelling the caller used. A caller that cannot reach this function has to rebuild the
/// format by hand, which is how a claim drifts from the check it is meant to satisfy.
pub fn claim_for_write(path: &str, content: &str, ticket: &str) -> Result<String, String> {
    let target = inside(path, ticket)?;
    Ok(claim_for(&target, content.as_bytes(), ticket))
}

/// List a directory as an act: names, sizes and a digest over the sorted listing.
pub fn list(path: &str, ticket: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    let Ok(entries) = std::fs::read_dir(&target) else {
        return json!({ "held": false, "refusal": "list-failed",
                       "path": target.display().to_string() });
    };
    let mut rows: Vec<(String, u64, bool)> = Vec::new();
    for entry in entries.flatten() {
        let child = entry.path();
        let name = child.file_name().and_then(|value| value.to_str()).unwrap_or("").to_string();
        let is_dir = child.is_dir();
        let size = if is_dir { 0 } else { std::fs::metadata(&child).map(|meta| meta.len()).unwrap_or(0) };
        rows.push((name, size, is_dir));
    }
    rows.sort();
    // The digest covers the listing itself, so a listing nobody recorded can be compared to one that was.
    let canonical = rows.iter()
        .map(|(name, size, is_dir)| format!("{name}\x1f{size}\x1f{is_dir}"))
        .collect::<Vec<_>>()
        .join("\n");
    json!({
        "held": true,
        "refusal": Value::Null,
        "path": target.display().to_string(),
        "entries": rows.iter().map(|(name, size, is_dir)| json!({
            "name": name, "bytes": size, "dir": is_dir,
        })).collect::<Vec<_>>(),
        "count": rows.len(),
        "digest": digest_of(canonical.as_bytes()),
        "ticket": ticket,
    })
}

/// Search file contents as an act. A search is a read, so it needs the same ticket.
pub fn search(pattern: &str, path: &str, ticket: &str) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    if pattern.trim().is_empty() {
        return json!({ "held": false, "refusal": "search-needs-a-pattern" });
    }
    let target = match inside(path, ticket) {
        Ok(target) => target,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    let mut hits: Vec<Value> = Vec::new();
    let mut visited = 0usize;
    // The read is budgeted, not just the file: a family tree carries a dist and a runlogs that are mostly
    // assets, and reading them all is what made a search take half a minute to answer with nothing.
    let mut budget = 48usize * 1024 * 1024;
    // A ceiling in time as well as bytes. A tree with a large runlogs answers in seconds or says it was cut;
    // it never sits there at no CPU while a person waits for a prompt that already looks broken.
    let started = std::time::Instant::now();
    let deadline = started + std::time::Duration::from_secs(8);
    let mut capped = false;
    collect_hits(&target, pattern, &mut hits, 0, &mut visited, &mut budget, deadline, &mut capped);
    let digest = digest_of(
        hits.iter().map(|hit| hit.to_string()).collect::<Vec<_>>().join("\n").as_bytes(),
    );
    json!({
        "held": true,
        "refusal": Value::Null,
        "pattern": pattern,
        "root": target.display().to_string(),
        "hits": hits.iter().take(200).cloned().collect::<Vec<_>>(),
        "count": hits.len(),
        "truncated": capped,
        "seconds": (started.elapsed().as_secs_f64() * 1000.0).round() / 1000.0,
        "digest": digest,
        "ticket": ticket,
    })
}

fn collect_hits(path: &Path, pattern: &str, out: &mut Vec<Value>, depth: usize, visited: &mut usize,
                budget: &mut usize, deadline: std::time::Instant, capped: &mut bool) {
    if depth > 6 || out.len() >= 200 {
        return;
    }
    if *visited >= 20000 || *budget == 0 || std::time::Instant::now() > deadline {
        *capped = true;
        return;
    }
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        for entry in entries.flatten() {
            let child = entry.path();
            let name = child.file_name().and_then(|value| value.to_str()).unwrap_or("");
            if matches!(name, "target" | "__pycache__" | ".git" | "node_modules") {
                continue;
            }
            // A link is not walked: it is how a tree reaches a share that can block, or reaches itself.
            if entry.file_type().map(|kind| kind.is_symlink()).unwrap_or(false) {
                continue;
            }
            collect_hits(&child, pattern, out, depth + 1, visited, budget, deadline, capped);
        }
        return;
    }
    *visited += 1;
    // Only a regular file is text. A family tree carries pictures and archives by the hundred, and it also
    // carries things that are not files at all: a FIFO under `runlogs` opens and blocks with no CPU spent, which
    // is what made a search over a real project look like a hang. A link is not followed either, so a loop
    // cannot be walked and a share that is asleep cannot be reached through one.
    let Ok(meta) = std::fs::symlink_metadata(path) else { return };
    if !meta.file_type().is_file() {
        return;
    }
    if meta.len() > 2 * 1024 * 1024 {
        return;
    }
    // Only text is read, and only the kinds a person would grep. A family tree carries pictures, archives,
    // compiled assets and cloud placeholders; opening one costs a download and can stall, which is why a
    // search that read everything answered in half a minute with nothing. A file with no extension is kept,
    // because that is how AGENTS, Dockerfile and a family's own named files arrive.
    const TEXT: [&str; 26] = ["rs", "py", "js", "mjs", "ts", "jsx", "tsx", "json", "jsonl", "md", "txt",
                              "html", "htm", "css", "toml", "yml", "yaml", "cs", "c", "h", "hpp", "cpp",
                              "ps1", "sh", "lua", "go"];
    let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
    if !extension.is_empty() && !TEXT.contains(&extension.as_str()) {
        return;
    }
    let length = meta.len() as usize;
    if length > *budget {
        *capped = true;
        return;
    }
    *budget -= length;
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for (index, line) in text.lines().enumerate() {
        if line.contains(pattern) {
            out.push(json!({
                "path": path.display().to_string(),
                "line": index + 1,
                "text": line.trim().chars().take(200).collect::<String>(),
            }));
            if out.len() >= 200 {
                return;
            }
        }
    }
}

/// Run a program as an act. No shell, no Python, no interpolating argument.
pub fn run(program: &str, args: &[String], ticket: &str) -> Value {
    run_with_timeout(program, args, ticket, None)
}

/// The run, with the door's own clock. When the limit is passed the child is killed and the answer says
/// `state: timed-out`. That state is measured here, never taken from the caller, so an unfinished search
/// cannot be reported as an absence.
pub fn run_with_timeout(program: &str, args: &[String], ticket: &str, timeout_ms: Option<u64>) -> Value {
    if let Err(refusal) = ticketed(ticket) {
        return json!({ "held": false, "refusal": refusal });
    }
    let lowered = program.to_lowercase();
    // A Python program is refused by name, not filtered. There is no exception and no named project door: a
    // door that admitted one writer's modes would be a Python execution surface with fewer conditions than the
    // register carries, which the owner refused. A snippet package is read, not run.
    let is_python = lowered.ends_with(".py") || lowered.contains("python");
    if is_python {
        return json!({ "held": false, "refusal": "python-execution-surface-refused",
                       "detail": format!("{program} would be an execution surface") });
    }
    // A shell is refused outright, so there is no command string for a layer to rewrite.
    if matches!(lowered.as_str(), "sh" | "bash" | "cmd" | "cmd.exe" | "powershell"
        | "powershell.exe" | "pwsh" | "pwsh.exe") {
        return json!({ "held": false, "refusal": "python-shell-refused",
                       "detail": format!("{program} is a shell; this runner runs programs") });
    }
    // A declared scope for four tools with an open program door is not a boundary, and a deny list of
    // interpreters was still a list of guesses. The kit now runs a small read-only allowlist: an
    // inspector can be reasoned about, while an interpreter or a launcher can carry a path inside its own
    // text where no path check can see it. A program not on this list is refused by name.
    let base = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program)
        .to_lowercase();
    const INSPECTORS: [&str; 6] = ["git", "git.exe", "sha256sum", "sha256sum.exe", "where", "where.exe"];
    // A program a project declares in `orchestration-devkit/scope/programs.json` is runnable for that project only,
    // and only while its bytes still hash to the digest the declaration names.
    fn declared_program(program: &str, ticket: &str) -> bool {
        let text = std::fs::read_to_string("orchestration-devkit/scope/programs.json").unwrap_or_default();
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
        let project = ticket.split(0x40 as char).nth(1).unwrap_or("").trim().to_string();
        let Ok(bytes) = std::fs::read(program) else { return false };
        let digest = format!("blake3:{}", blake3::hash(&bytes).to_hex());
        let Some(rows) = value.get("programs").and_then(|rows| rows.as_array()) else { return false };
        rows.iter().any(|row| {
            row.get("project").and_then(|value| value.as_str()) == Some(project.as_str())
                && row.get("path").and_then(|value| value.as_str()) == Some(program)
                && row.get("digest").and_then(|value| value.as_str()) == Some(digest.as_str())
        })
    }
    // The kit runs the compiler and the artifacts it produces, because a kit that can write a project but not build
    // or test it cannot tell a working project from a plausible one. That is a wider door than an inspector, and it
    // is named as a guardrail rather than a sandbox: a build artifact executes project code, so the path boundary
    // stops an accidental reach, not a hostile program.
    let is_compiler = matches!(base.as_str(), "cl" | "cl.exe");
    let is_build_artifact = if base.ends_with(".exe") && (program.contains('/') || program.contains('\\')) {
        match inside(program, ticket) {
            Ok(target) => target.to_string_lossy().replace('\\', "/").contains("/build/"),
            Err(_) => false,
        }
    } else {
        false
    };
    if !INSPECTORS.contains(&base.as_str()) && !is_compiler && !is_build_artifact && !declared_program(program, ticket) {
        return json!({ "held": false, "refusal": "run-script-program-refused",
                       "detail": format!("{program} is neither an inspector nor a compiler nor a build artifact under the office") });
    }
    // `git` is on the allowlist, but git is dual-use: the subcommand decides whether it writes. The door
    // runs the read-only subcommands only, and skips the flags that take a value so the subcommand is the
    // first argument that is neither a flag nor a flag value.
    if base.starts_with("git") {
        // `ls-remote` is here because it only reads: it asks a remote for its refs and writes nothing, local or
        // remote. `repo-check` needs it to prove that a family repository answers without credentials.
        const READ_ONLY: [&str; 10] = ["rev-parse", "status", "log", "show", "diff", "ls-files",
            "cat-file", "describe", "for-each-ref", "ls-remote"];
        let mut index = 0;
        let mut subcommand: Option<&str> = None;
        while index < args.len() {
            let argument = args[index].as_str();
            if matches!(argument, "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path") {
                index += 2;
                continue;
            }
            if argument.starts_with('-') {
                index += 1;
                continue;
            }
            subcommand = Some(argument);
            break;
        }
        if let Some(subcommand) = subcommand {
            if !READ_ONLY.contains(&subcommand) {
                return json!({ "held": false, "refusal": "run-script-subcommand-refused",
                               "detail": format!("git {subcommand} can write; the door runs read-only git subcommands") });
            }
        }
        for argument in args {
            if argument == "--output" || argument.starts_with("--output=") {
                return json!({ "held": false, "refusal": "run-script-flag-refused",
                               "detail": format!("{argument} writes a file; the door runs read-only git") });
            }
        }
    }

    // A relative program path is resolved against the office here, because the process that launches this kit
    // has its own working directory and `Command` resolves the program against that, not against `current_dir`.
    // Measured: a built artifact at `probes/build/x.exe` failed with os error 3 until this was resolved.
    let mut resolved_program = program.to_string();
    if (program.contains('/') || program.contains('\\')) && !is_compiler {
        match inside(program, ticket) {
            Ok(target) => resolved_program = target.to_string_lossy().to_string(),
            Err(refusal) => {
                let code = if refusal.starts_with("project-not-declared") {
                    "project-not-declared"
                } else {
                    "run-script-program-outside-office"
                };
                return json!({ "held": false, "refusal": code, "detail": refusal });
            }
        }
    }
    for argument in args {
        // A path can ride inside an argument. `--git-dir=F:/...` is not a path as a whole, and git
        // resolves the value itself, so every fragment after `=` is resolved too. A drive-relative form
        // such as `F:foo` is refused because its meaning depends on a working directory nobody set.
        let bytes = argument.as_bytes();
        let drive_relative = bytes.len() > 1
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && !(bytes.len() > 2 && (bytes[2] == b'/' || bytes[2] == b'\\'));
        if drive_relative {
            return json!({ "held": false, "refusal": "run-script-arg-outside-office",
                           "detail": format!("{argument} is drive-relative and resolves against a directory the kit does not set") });
        }
        let mut fragments: Vec<&str> = Vec::new();
        if let Some((_, value)) = argument.split_once('=') {
            fragments.push(value);
        }
        // A compiler flag can carry a path with no separator before it, such as `-I../elsewhere`.
        for flag in ["-I", "-Fo", "-Fe", "-Fd", "-libpath:", "-LIBPATH:"] {
            if let Some(tail) = argument.strip_prefix(flag) {
                if !tail.is_empty() {
                    fragments.push(tail);
                }
            }
        }
        if argument.contains('/') || argument.contains('\\')
            || argument.starts_with('.') || Path::new(argument).is_absolute() {
            fragments.push(argument);
        }
        for fragment in fragments {
            if fragment.is_empty() {
                continue;
            }
            // A compiler has its headers and import libraries in the installed toolchain, outside the office.
            // Those two roots are named rather than every absolute path being admitted, so the exception cannot
            // be widened by spelling a different drive.
            if is_compiler && is_toolchain_path(fragment) {
                continue;
            }
            if let Err(refusal) = inside(fragment, ticket) {
                let code = if refusal.starts_with("project-not-declared") {
                    "project-not-declared"
                } else {
                    "run-script-arg-outside-office"
                };
                return json!({ "held": false, "refusal": code, "detail": refusal });
            }
        }
    }

    for arg in args {
        for marker in ["$(", "`", "${", "&&", "||"] {
            if arg.contains(marker) {
                return json!({ "held": false, "refusal": "shell-interpolation-refused",
                               "detail": format!("{arg} contains {marker:?}") });
            }
        }
    }
    // A child gets the project root of the program it is, not the office root. Measured: the bridge ran
    // `--steps` under the office, so its relative `chain/*.py` and `reports/steps/*.json` paths resolved
    // under the office and the Blender child wrote its facts nowhere. The root of the program is the
    // directory its own toolchain, scripts and reports are written against.
    let working_dir = crate::suite::project_root_of(std::path::Path::new(&resolved_program))
        .unwrap_or_else(|| std::path::PathBuf::from(office()));
    let mut command = std::process::Command::new(&resolved_program);
    command.args(args).current_dir(&working_dir)
        .env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_CONFIG_GLOBAL").env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_OBJECT_DIRECTORY").env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES");
    if is_compiler {
        // The compiler writes its intermediates to TMP, and the system default is the drive with no room on it.
        // The kit points the compiler at the office instead, so a build does not consume C:.
        let temporary = format!("{}/probes/build/tmp", office());
        command.env("TMP", &temporary).env("TEMP", &temporary);
    }
    let started = std::time::Instant::now();
    let outcome = match timeout_ms {
        None => command.output().map_err(|error| format!("{program}: {error}")),
        Some(limit) => {
            command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            match command.spawn() {
                Ok(mut child) => {
                    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(limit);
                    loop {
                        match child.try_wait() {
                            Ok(Some(_)) => break child.wait_with_output().map_err(|error| error.to_string()),
                            Ok(None) if std::time::Instant::now() >= deadline => {
                                let _ = child.kill();
                                let _ = child.wait();
                                return json!({
                                    "held": false,
                                    "state": "timed-out",
                                    "refusal": "run-timed-out",
                                    "detail": format!("{program} ran past {limit}ms and was stopped by the door"),
                                    "milliseconds": started.elapsed().as_millis() as u64,
                                    "ticket": ticket,
                                });
                            }
                            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                            Err(error) => { let _ = child.kill(); break Err(error.to_string()); }
                        }
                    }
                }
                Err(error) => Err(format!("{program}: {error}")),
            }
        }
    };
    match outcome {
        Ok(done) => {
            let stdout = String::from_utf8_lossy(&done.stdout).to_string();
            let stderr = String::from_utf8_lossy(&done.stderr).to_string();
            json!({
                "held": done.status.success(),
                "state": if done.status.success() { "completed" } else { "failed" },
                "refusal": if done.status.success() { Value::Null }
                           else { json!("run-failed") },
                "exit": done.status.code(),
                "stdout_digest": digest_of(stdout.as_bytes()),
                "stderr_digest": digest_of(stderr.as_bytes()),
                "stdout": stdout.chars().take(100_000).collect::<String>(),
                "stderr": stderr.chars().take(2000).collect::<String>(),
                "ticket": ticket,
            })
        }
        Err(error) => json!({ "held": false, "state": "failed", "refusal": "run-failed",
                              "detail": format!("{error}") }),
    }
}

/// Prove every act refuses what it must and returns a digest when it performs.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows: Vec<CheckRow> = Vec::new();

    // A read with no ticket is refused. A read is an act.
    let unticketed = read("AGENTS.md", "");
    rows.push(CheckRow {
        state: if unticketed["refusal"].as_str().map(|r| r.starts_with("act-not-ticketed")).unwrap_or(false) { "held" } else { "REFUSED" },
        check: "an-unticketed-read-is-refused",
        detail: unticketed["refusal"].to_string(),
    });

    // A path outside the office is refused before it is opened.
    let outside = read("../some-other-project/x", "T-1");
    rows.push(CheckRow {
        state: if outside["refusal"].as_str().map(|r| r.starts_with("scope-out")).unwrap_or(false) {
            "held" } else { "REFUSED" },
        check: "a-path-outside-the-office-is-work-outside-devkit",
        detail: outside["refusal"].to_string(),
    });

    // A real read returns the digest of the bytes, not a count.
    // The row proves the read route returns bytes and a digest, so it reads a file every tree declares.
    // Before this it read the office fixture, and a clone without that file reported the route broken.
    let real = read("README.md", "T-1");
    rows.push(CheckRow {
        state: if real["held"].as_bool() == Some(true)
            && real["digest"].as_str().map(|d| d.starts_with("blake3:")).unwrap_or(false) { "held" }
            else { "REFUSED" },
        check: "a-ticketed-read-returns-the-digest-of-the-bytes",
        detail: format!("{} bytes, {:?}", real["bytes"], real["digest"].as_str().map(|d| &d[..20])),
    });

    // The read returned content, not an excerpt.
    rows.push(CheckRow {
        state: if real["content"].as_str().map(str::len).unwrap_or(0) > 1000 { "held" } else { "REFUSED" },
        check: "the-read-returns-the-bytes-rather-than-a-summary",
        detail: format!("{} chars of content", real["content"].as_str().map(str::len).unwrap_or(0)),
    });

    // A listing carries a digest over the listing itself.
    // A listing row lists a directory every tree declares, for the same reason.
    let listed = list("src", "T-1");
    rows.push(CheckRow {
        state: if listed["held"].as_bool() == Some(true)
            && listed["digest"].as_str().map(|d| d.starts_with("blake3:")).unwrap_or(false) { "held" }
            else { "REFUSED" },
        check: "a-listing-carries-a-digest-over-the-listing",
        detail: format!("{} entries", listed["count"]),
    });

    // A search is a read and needs its ticket, then actually finds something.
    // The search row looks in the same declared file for a word that file carries.
    let found = search("devkit", "README.md", "T-1");
    rows.push(CheckRow {
        state: if found["count"].as_u64().unwrap_or(0) >= 1 { "held" } else { "REFUSED" },
        check: "a-search-is-an-act-and-finds-what-is-there",
        detail: format!("{} hit(s)", found["count"]),
    });
    let unsearched = search("x", "AGENTS.md", "");
    rows.push(CheckRow {
        state: if unsearched["refusal"].as_str().map(|r| r.starts_with("act-not-ticketed")).unwrap_or(false) { "held" } else { "REFUSED" },
        check: "an-unticketed-search-is-refused",
        detail: unsearched["refusal"].to_string(),
    });

    // A shell is refused outright, and so is a Python program.
    let shell = run("bash", &["-lc".to_string(), "echo hi".to_string()], "T-1");
    rows.push(CheckRow {
        state: if shell["refusal"].as_str() == Some("python-shell-refused") { "held" } else { "REFUSED" },
        check: "a-shell-is-refused-outright",
        detail: shell["refusal"].to_string(),
    });
    let python = run("probes/legacy_drift.py", &[], "T-1");
    rows.push(CheckRow {
        state: if python["refusal"].as_str() == Some("python-execution-surface-refused") {
            "held" } else { "REFUSED" },
        check: "a-python-program-is-refused",
        detail: python["refusal"].to_string(),
    });
    let interpolated = run("git", &["log".to_string(), "$(stat f)".to_string()], "T-1");
    rows.push(CheckRow {
        state: if interpolated["refusal"].as_str() == Some("shell-interpolation-refused") {
            "held" } else { "REFUSED" },
        check: "an-interpolating-argument-is-refused",
        detail: interpolated["refusal"].to_string(),
    });

    // A real program runs and returns digests rather than a bare pass.
    let ran = run("git", &["--version".to_string()], "T-1");
    rows.push(CheckRow {
        state: if ran["held"].as_bool() == Some(true) { "held" } else { "REFUSED" },
        check: "a-ticketed-program-runs-and-digests-its-output",
        detail: ran["stdout"].as_str().unwrap_or("").trim().to_string(),
    });

    // The declared scope. A ticket that names a project the file does not hold is refused by name, so the
    // refusal is reachable and not a comment.
    let undeclared = read("AGENTS.md", "T-1@not-a-declared-project");
    rows.push(CheckRow {
        state: if undeclared["refusal"].as_str()
            .map(|refusal| refusal.starts_with("project-not-declared")).unwrap_or(false) {
            "held" } else { "REFUSED" },
        check: "a-ticket-naming-an-undeclared-project-is-refused",
        detail: undeclared["refusal"].to_string(),
    });

    // A declared root is refused for a ticket that does not name it, and admitted for one that does. The
    // probe has to be a root outside the office: an ordinary ticket is admitted anywhere inside the office,
    // so a root declared here would be admitted for the wrong reason and prove nothing.
    let office_root = office().replace('\\', "/").trim_end_matches('/').to_ascii_lowercase();
    let declared_rows = std::fs::read_to_string(scope_file()).ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value["projects"].as_object().and_then(|projects| {
            projects.iter()
                .find(|(_, entry)| {
                    let root = entry["root"].as_str().unwrap_or("").replace('\\', "/").to_ascii_lowercase();
                    !root.is_empty() && !root.starts_with(&office_root)
                })
                .map(|(name, entry)| {
                    (name.clone(), entry["root"].as_str().unwrap_or("").to_string())
                })
        }));
    if let Some((project, root)) = declared_rows {
        let probe = format!("{}/AGENTS.md", root.trim_end_matches('/'));
        let unnamed = read(&probe, "T-1");
        rows.push(CheckRow {
            state: if unnamed["refusal"].as_str()
                .map(|refusal| refusal.starts_with("ticket-does-not-name-the-project")).unwrap_or(false) {
                "held" } else { "REFUSED" },
            check: "a-declared-root-without-its-project-in-the-ticket-is-refused",
            detail: unnamed["refusal"].to_string(),
        });
        let named = read(&probe, &format!("T-1@{project}"));
        rows.push(CheckRow {
            state: if named["held"].as_bool() == Some(true) || named["refusal"].as_str() == Some("read-failed") {
                "held" } else { "REFUSED" },
            check: "a-declared-root-with-its-project-in-the-ticket-is-admitted",
            detail: format!("{} {:?}", project, named["refusal"].as_str()),
        });
    }

    // The declaration cannot be rewritten under an ordinary ticket, so a ticket cannot widen its own reach.
    // The declaration this tree carries, resolved rather than assumed, so the refusal is the scope rule
    // in a clone as well as in the office.
    let widened = write(&scope_file().display().to_string(), "{}", "T-1");
    rows.push(CheckRow {
        state: if widened["refusal"].as_str() == Some("scope-declaration-immutable") {
            "held" } else { "REFUSED" },
        check: "an-ordinary-ticket-cannot-rewrite-the-declared-scope",
        detail: widened["refusal"].to_string(),
    });

    // A path inside an argument is resolved, and a launcher is refused, so the program door does not
    // reach what the path acts refuse.
    let fragment = run("git", &["--git-dir=F:/Documents/deadlock-classic/.git".to_string(),
                                 "rev-parse".to_string(), "--short".to_string(), "HEAD".to_string()], "T-1");
    rows.push(CheckRow {
        state: if fragment["refusal"].as_str() == Some("run-script-arg-outside-office") {
            "held" } else { "REFUSED" },
        check: "a-path-inside-an-argument-is-resolved",
        detail: fragment["refusal"].to_string(),
    });
    let commit = run("git", &["commit".to_string(), "--dry-run".to_string(),
                                 "-m".to_string(), "probe".to_string()], "T-1");
    rows.push(CheckRow {
        state: if commit["refusal"].as_str() == Some("run-script-subcommand-refused") {
            "held" } else { "REFUSED" },
        check: "a-git-subcommand-that-writes-is-refused",
        detail: commit["refusal"].to_string(),
    });
    let config_write = run("git", &["config".to_string(), "user.name".to_string(), "probe".to_string()], "T-1");
    rows.push(CheckRow {
        state: if config_write["refusal"].as_str() == Some("run-script-subcommand-refused") {
            "held" } else { "REFUSED" },
        check: "a-git-config-write-is-refused",
        detail: config_write["refusal"].to_string(),
    });
    let branch_write = run("git", &["branch".to_string(), "probe".to_string()], "T-1");
    rows.push(CheckRow {
        state: if branch_write["refusal"].as_str() == Some("run-script-subcommand-refused") {
            "held" } else { "REFUSED" },
        check: "a-git-branch-write-is-refused",
        detail: branch_write["refusal"].to_string(),
    });
    let compiler_escape = run("cl", &["-IF:/Documents/deadlock-classic".to_string()], "T-1");
    rows.push(CheckRow {
        state: if compiler_escape["refusal"].as_str() == Some("run-script-arg-outside-office") {
            "held" } else { "REFUSED" },
        check: "a-compiler-flag-outside-the-office-is-refused",
        detail: compiler_escape["refusal"].to_string(),
    });
    let foreign_artifact = run("F:/Documents/not-declared/build/x.exe", &[], "T-1");
    rows.push(CheckRow {
        state: if foreign_artifact["refusal"].as_str() == Some("run-script-program-refused") {
            "held" } else { "REFUSED" },
        check: "a-build-artifact-outside-the-office-is-refused",
        detail: foreign_artifact["refusal"].to_string(),
    });
    let launcher = run("npm", &["run".to_string(), "build".to_string()], "T-1");
    rows.push(CheckRow {
        state: if launcher["refusal"].as_str() == Some("run-script-program-refused") {
            "held" } else { "REFUSED" },
        check: "a-launcher-is-refused-by-the-allowlist",
        detail: launcher["refusal"].to_string(),
    });

    // The program door: an interpreter is refused, and an argument that resolves outside is refused.
    let interpreter = run("node", &["-e".to_string(), "1".to_string()], "T-1");
    rows.push(CheckRow {
        state: if interpreter["refusal"].as_str() == Some("run-script-program-refused") {
            "held" } else { "REFUSED" },
        check: "an-interpreter-is-refused-by-name",
        detail: interpreter["refusal"].to_string(),
    });
    let escape = run("git", &["-C".to_string(), "../../Documents/deadlock-classic".to_string(),
                                "status".to_string()], "T-1");
    rows.push(CheckRow {
        state: if escape["refusal"].as_str() == Some("run-script-arg-outside-office") {
            "held" } else { "REFUSED" },
        check: "an-argument-that-resolves-outside-is-refused",
        detail: escape["refusal"].to_string(),
    });

    // A project's own Python writer is refused here like any other Python program: the kit has no lowered
    // execution environment for one project, so the refusal is the same one every `.py` receives.
    let landing_path = "F:/Documents/deadlock-classic/tools/landing.py";
    let landing_check = run("python", &[landing_path.to_string(), "--check".to_string()],
                            "T-CLASSIC-0001@deadlock-classic");
    rows.push(CheckRow {
        state: if landing_check["refusal"].as_str() == Some("python-execution-surface-refused") {
            "held" } else { "REFUSED" },
        check: "a-project-python-writer-is-refused-like-any-other-python-program",
        detail: landing_check["refusal"].to_string(),
    });

    rows

}
