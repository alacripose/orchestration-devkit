//! The world-model sweep: one command that walks a project root and returns its artifacts as rows.
//!
//! The owner named this work on 2026-12-09. A sweep is an act, so it uses the kit's own doors: the
//! declared project scope decides what may be read, `act::write` writes the index, and every write leaves
//! a receipt row with the digest of the file it wrote.
//!
//! The command does five things and no more:
//!
//!   * lists each declared project and each search root, so enumeration comes from the filesystem
//!   * walks a root without following a symlink, and records the symlink itself
//!   * records path, project, remote, revision, size and BLAKE3 for every artifact in the family classes
//!   * classifies each row from one data file, so a new kind is a data change and not a code change
//!   * writes the index and its page pins through `act::write`, each with a receipt row
//!
//! ## Why the class rules are a data file
//!
//! A match arm in Rust is a rule nobody can extend without a rebuild. `scope/artifact-kinds.json` is read
//! on every run, keeps its order, and names its own include set. A project that adds a record kind adds a
//! rule; the sweep does not change.
//!
//! ## Why a Debian row is a refusal and not a gap
//!
//! The physical Debian machine is named in `scope/projects.json` under `debian_projects`. This kit has no
//! Debian transport: `act.rs` records that the machine is unreachable from a session with no key and that
//! no port was made for nothing. So the three Debian roots appear in the index as `debian-transport-absent`
//! rows. They are counted, not dropped, and the refusal names the one thing that would change it.

use crate::act;
use crate::envelope::CheckRow;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The one classification file. Order is meaning: the first rule that matches owns the row.
pub const CLASS_FILE: &str = "orchestration-devkit/scope/artifact-kinds.json";
/// The search roots the owner named: this machine, the family drives and the systems orchestrator folder.
pub const ROOTS_FILE: &str = "orchestration-devkit/scope/world-model-roots.json";
/// The receipt ledger. One row per kit write that produces an artifact.
pub const RECEIPT_FILE: &str = "orchestration-devkit/evidence/act-receipts.jsonl";
const MAX_DEPTH: usize = 5;

#[derive(Clone)]
struct Project {
    name: String,
    root: PathBuf,
    machine: String,
    declared: bool,
}

struct Rule {
    kind: String,
    name_any: Vec<String>,
    path_any: Vec<String>,
    ext: Vec<String>,
    /// A rule that carries both a name and an extension list can require both. Without this, a probe rule
    /// that lists `py` claims every Python file in the family, which is the fault this field corrects.
    require_all: bool,
}

struct Classes {
    include: BTreeSet<String>,
    include_names: BTreeSet<String>,
    secret_suffix: Vec<String>,
    skip_dirs: BTreeSet<String>,
    rules: Vec<Rule>,
}

/// A file the sweep declares, resolved in the tree the door runs in.
///
/// The constant is written from the office root, so it carries the `orchestration-devkit/` trunk. A
/// clone keeps the kit at its own root, so the trunk is dropped when this tree has no such directory.
fn office_file(relative: &str) -> PathBuf {
    let root = PathBuf::from(act::office());
    let trunk = root.join(relative);
    if trunk.exists() {
        return trunk;
    }
    match relative.strip_prefix("orchestration-devkit/") {
        Some(bare) => root.join(bare),
        None => trunk,
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(|row| row.to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

fn load_classes(path: &str) -> Result<Classes, String> {
    let file = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        office_file(path)
    };
    let text = std::fs::read_to_string(&file)
        .map_err(|error| format!("class-file-unreadable: {path} ({error})"))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("class-file-not-json: {path} ({error})"))?;
    if value.get("schema").and_then(Value::as_str) != Some("popit.artifact-kinds/1") {
        return Err(format!("class-file-invalid: {path} does not declare popit.artifact-kinds/1"));
    }
    let mut rules = Vec::new();
    for row in value.get("rules").and_then(Value::as_array).cloned().unwrap_or_default() {
        rules.push(Rule {
            kind: row.get("kind").and_then(Value::as_str).unwrap_or("other").to_string(),
            name_any: strings(row.get("name_any")),
            path_any: strings(row.get("path_any")),
            ext: strings(row.get("ext")),
            require_all: row.get("match").and_then(Value::as_str) == Some("all"),
        });
    }
    if rules.is_empty() {
        return Err(format!("class-file-invalid: {path} holds no rules"));
    }
    Ok(Classes {
        include: strings(value.get("include_ext")).into_iter().collect(),
        include_names: strings(value.get("include_names")).into_iter().collect(),
        secret_suffix: strings(value.get("secret_suffix")),
        skip_dirs: strings(value.get("skip_dirs")).into_iter().collect(),
        rules,
    })
}

fn classify(relative: &str, classes: &Classes) -> String {
    let lower = relative.replace('\\', "/").to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower).to_string();
    // A name matches as a word, not as any substring. Otherwise `star` would claim every `start` and every
    // `restart`, and a class would grow without anybody naming it.
    let words: Vec<&str> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let ext = std::path::Path::new(&lower)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string();
    for rule in &classes.rules {
        let by_name = rule.name_any.iter().any(|value| words.iter().any(|word| word == value));
        let by_ext = rule.ext.iter().any(|value| value.trim_start_matches('.') == ext);
        let by_path = rule.path_any.iter().any(|value| lower.contains(value));
        let hit = if rule.require_all && !rule.name_any.is_empty() && !rule.ext.is_empty() {
            // The name and the extension must both agree. `family_project_audit.py` is a probe;
            // `family_union.py` and `income_core.py` are code, even though they sit under `probes/`.
            by_name && by_ext
        } else {
            by_name || by_ext || by_path
        };
        if hit {
            return rule.kind.clone();
        }
    }
    "other".to_string()
}

/// The family path form. `<home>`, `<legacy-home>` and `<drive-F>` are how every family register writes a
/// root; the exact mapping lives in `scope/projects.json` and `.civilian-check.json`.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let pairs = [
        ("C:/Users/ala", "<home>"),
        ("D:/Users/alacrity", "<legacy-home>"),
        ("F:/", "<drive-F>/"),
    ];
    for (prefix, shown) in pairs {
        if text.eq_ignore_ascii_case(prefix) {
            return shown.trim_end_matches('/').to_string();
        }
        let with_slash = if prefix.ends_with('/') { prefix.to_string() } else { format!("{prefix}/") };
        if text.to_lowercase().starts_with(&with_slash.to_lowercase()) {
            let rest = &text[with_slash.len()..];
            let base = if shown.ends_with('/') { shown.to_string() } else { format!("{shown}/") };
            return format!("{base}{rest}");
        }
    }
    text
}

fn load_roots(path: &str) -> Result<(Vec<(PathBuf, String, usize)>, Vec<Project>), String> {
    let file = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        office_file(path)
    };
    let text = std::fs::read_to_string(&file)
        .map_err(|error| format!("roots-file-unreadable: {path} ({error})"))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("roots-file-not-json: {path} ({error})"))?;
    if value.get("schema").and_then(Value::as_str) != Some("popit.world-model-roots/1") {
        return Err(format!("roots-file-invalid: {path} does not declare popit.world-model-roots/1"));
    }
    let mut roots = Vec::new();
    for row in value.get("roots").and_then(Value::as_array).cloned().unwrap_or_default() {
        let root = row.get("root").and_then(Value::as_str).unwrap_or("");
        if root.is_empty() {
            continue;
        }
        roots.push((
            PathBuf::from(root),
            row.get("machine").and_then(Value::as_str).unwrap_or("windows").to_string(),
            row.get("depth").and_then(Value::as_u64).unwrap_or(2) as usize,
        ));
    }
    let mut forced = Vec::new();
    for row in value.get("forced").and_then(Value::as_array).cloned().unwrap_or_default() {
        let name = row.get("name").and_then(Value::as_str).unwrap_or("");
        let root = row.get("root").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() || root.is_empty() {
            continue;
        }
        forced.push(Project {
            name: name.to_string(),
            root: PathBuf::from(root),
            machine: row.get("machine").and_then(Value::as_str).unwrap_or("windows").to_string(),
            declared: true,
        });
    }
    Ok((roots, forced))
}

/// The declared roster, read from the same file `act` uses. A project that cannot be reached still enters
/// the index, because a roster that drops it is the `debian-projects-ignored` collision.
fn declared_projects() -> (Vec<Project>, Vec<Project>) {
    let mut windows = Vec::new();
    let mut debian = Vec::new();
    let file = office_file(act::SCOPE_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return (windows, debian);
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return (windows, debian);
    };
    for (name, row) in value.get("projects").and_then(Value::as_object).cloned().unwrap_or_default() {
        if let Some(root) = row.get("root").and_then(Value::as_str) {
            windows.push(Project {
                name,
                root: PathBuf::from(root),
                machine: "windows".to_string(),
                declared: true,
            });
        }
    }
    for (name, row) in value.get("debian_projects").and_then(Value::as_object).cloned().unwrap_or_default() {
        if let Some(root) = row.get("root").and_then(Value::as_str) {
            debian.push(Project {
                name,
                root: PathBuf::from(root),
                machine: "debian".to_string(),
                declared: true,
            });
        }
    }
    (windows, debian)
}

fn is_project(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    if path.join(".git").is_dir() || path.join("AGENTS.md").is_file() {
        return true;
    }
    for name in [
        "pyproject.toml", "Cargo.toml", "package.json", "go.mod", "pom.xml",
        "build.gradle", "build.gradle.kts", "CMakeLists.txt", "Makefile",
    ] {
        if path.join(name).is_file() {
            return true;
        }
    }
    path.join("README.md").is_file()
        && ["docs", "src", "tools", "tests", "app"]
            .iter()
            .any(|name| path.join(name).is_dir())
}

/// Discovery carries its own deadline and logs each directory and each entry before it stats it. A cloud
/// mount or a reparse point can block a stat, and the last line then names the exact entry that stopped it.
fn discover(root: &Path, depth: usize, limit: usize, found: &mut Vec<PathBuf>, seen: &mut BTreeSet<String>,
            deadline: std::time::Instant) -> bool {
    if std::time::Instant::now() >= deadline {
        return false;
    }
    if depth > limit {
        return true;
    }
    let key = root.to_string_lossy().replace('\\', "/").to_lowercase();
    if !seen.insert(key) {
        return true;
    }
    if depth > 0 && is_project(root) {
        found.push(root.to_path_buf());
        return true;
    }
    log_line(&format!("scan {}", display_path(root)));
    let Ok(entries) = std::fs::read_dir(root) else { return true };
    let mut children: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    children.sort();
    for child in children {
        if std::time::Instant::now() >= deadline {
            return false;
        }
        let name = child.file_name().and_then(|value| value.to_str()).unwrap_or("");
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        let lower = name.to_lowercase();
        if matches!(lower.as_str(),
            "windows" | "program files" | "program files (x86)" | "programdata" | "appdata"
            | "system volume information" | "recovery" | "perflogs" | "node_modules" | "__pycache__"
            | "target" | ".cache" | ".cargo" | "cargo-home" | "rustup" | "gradle-home"
            | "steamlibrary" | "instances" | "saves" | "onedrivetemp" | "config.msi"
            | "teraboxtmp" | "terabox" | "onedrive" | "dropbox" | "googledrive" | "sharepoint") {
            continue;
        }
        log_line(&format!("scan-entry {}", display_path(&child)));
        let is_link = std::fs::symlink_metadata(&child)
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false);
        if is_link {
            continue;
        }
        if !discover(&child, depth + 1, limit, found, seen, deadline) {
            return false;
        }
    }
    true
}

/// Every wait in this module has a ceiling. A family root can be large, asleep or on a share, and a
/// command that waits on it forever is the fault this module was rewritten for.
const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
const PROJECT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(900);
/// The discovery budget for one search root. The last logged entry names whatever stopped it.
const DISCOVERY_BUDGET: std::time::Duration = std::time::Duration::from_secs(180);
const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

fn log_line(text: &str) {
    use std::io::Write;
    eprintln!("{text}");
    let _ = std::io::stderr().flush();
}

/// Run one git command with a deadline. The stdout pipe is read on its own thread, because a large
/// `ls-files` fills the pipe and the child blocks writing. Waiting for exit first would then be the hang.
fn git_bounded(root: &Path, args: &[&str]) -> Result<Option<String>, String> {
    let mut child = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("git-spawn-failed: {error} at {}", display_path(root)))?;
    let mut stdout = match child.stdout.take() {
        Some(pipe) => pipe,
        None => return Err(format!("git-pipe-absent at {}", display_path(root))),
    };
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut data = Vec::new();
        let _ = stdout.read_to_end(&mut data);
        data
    });
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = reader.join().unwrap_or_default();
                if !status.success() {
                    return Ok(None);
                }
                let text = String::from_utf8_lossy(&output).trim().to_string();
                return Ok(if text.is_empty() { None } else { Some(text) });
            }
            Ok(None) if started.elapsed() >= GIT_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(format!(
                    "git-timeout: git {} after {}ms at {}",
                    args.join(" "),
                    GIT_TIMEOUT.as_millis(),
                    display_path(root)
                ));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(25)),
            Err(error) => return Err(format!("git-wait-failed: {error} at {}", display_path(root))),
        }
    }
}

struct GitInfo {
    head: Option<String>,
    remote: Option<String>,
    remote_state: Option<String>,
    dirty: bool,
    tracked: BTreeSet<String>,
    notes: Vec<String>,
}

fn git_info(root: &Path) -> GitInfo {
    let mut notes = Vec::new();
    let head = match git_bounded(root, &["rev-parse", "HEAD"]) {
        Ok(value) => value,
        Err(note) => {
            notes.push(note);
            None
        }
    };
    let mut remote = None;
    let mut remote_state = None;
    match git_bounded(root, &["config", "--get", "remote.origin.url"]) {
        Ok(value) => remote = value,
        Err(note) => {
            // The local revision is still usable. A remote that cannot be read is named, not invented.
            remote = Some("unread".to_string());
            remote_state = Some(note.clone());
            notes.push(note);
        }
    }
    let dirty = match git_bounded(root, &["status", "--porcelain"]) {
        Ok(value) => value.is_some(),
        Err(note) => {
            notes.push(note);
            false
        }
    };
    let mut tracked = BTreeSet::new();
    match git_bounded(root, &["ls-files", "-z"]) {
        Ok(Some(list)) => {
            // `-z` keeps a path with a newline one entry. A shell would split it; this does not.
            for row in list.split('\0') {
                if !row.trim().is_empty() {
                    tracked.insert(row.replace('\\', "/").to_lowercase());
                }
            }
        }
        Ok(None) => {}
        Err(note) => notes.push(note),
    }
    GitInfo { head, remote, remote_state, dirty, tracked, notes }
}

fn blake3_of(path: &Path) -> Result<(u64, String), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("read-failed: {error}"))?;
    Ok((bytes.len() as u64, format!("blake3:{}", blake3::hash(&bytes).to_hex())))
}

struct Sweep<'a> {
    project: &'a Project,
    nested: &'a BTreeSet<String>,
    classes: &'a Classes,
    git: &'a GitInfo,
    rows: Vec<Value>,
    unreadable: Vec<Value>,
    excluded: u64,
    excluded_ext: BTreeMap<String, u64>,
    deadline: std::time::Instant,
    timed_out: bool,
}

impl<'a> Sweep<'a> {
    fn walk(&mut self, path: &Path, depth: usize) {
        if self.timed_out {
            return;
        }
        if std::time::Instant::now() >= self.deadline {
            self.timed_out = true;
            return;
        }
        if depth > 64 {
            return;
        }
        let entries = match std::fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) => {
                self.unreadable.push(json!({
                    "path": display_path(path),
                    "project": self.project.name,
                    "machine": self.project.machine,
                    "reason": format!("directory-unreadable: {error}"),
                }));
                return;
            }
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        children.sort();
        for child in children {
            if std::time::Instant::now() >= self.deadline {
                self.timed_out = true;
                return;
            }
            let meta = match std::fs::symlink_metadata(&child) {
                Ok(meta) => meta,
                Err(error) => {
                    self.unreadable.push(json!({
                        "path": display_path(&child),
                        "project": self.project.name,
                        "machine": self.project.machine,
                        "reason": format!("metadata-failed: {error}"),
                    }));
                    continue;
                }
            };
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&child)
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_default();
                let relative = relative_of(&self.project.root, &child);
                self.rows.push(json!({
                    "path": display_path(&child),
                    "rel": relative,
                    "project": self.project.name,
                    "machine": self.project.machine,
                    "kind": "symlink",
                    "bytes": meta.len(),
                    "digest": Value::Null,
                    "tracked": false,
                    "remote": Value::Null,
                    "revision": Value::Null,
                    "symlink_target": target,
                }));
                continue;
            }
            if meta.is_dir() {
                let name = child.file_name().and_then(|value| value.to_str()).unwrap_or("");
                let lower = name.to_lowercase();
                // A hidden directory is skipped as a cache, except the three the family keeps source in.
                let kept_hidden = matches!(lower.as_str(), ".github" | ".githooks" | ".agents");
                if self.classes.skip_dirs.contains(&lower) || (name.starts_with('.') && !kept_hidden) {
                    continue;
                }
                let key = child.to_string_lossy().replace('\\', "/").to_lowercase();
                if key != self.project.root.to_string_lossy().replace('\\', "/").to_lowercase()
                    && self.nested.contains(&key)
                {
                    // A nested project is swept as itself, once. Counting it twice would make the totals lie.
                    continue;
                }
                self.walk(&child, depth + 1);
                continue;
            }
            // A regular file only. A device, socket or pipe is named, not opened.
            if !meta.file_type().is_file() {
                self.unreadable.push(json!({
                    "path": display_path(&child),
                    "project": self.project.name,
                    "machine": self.project.machine,
                    "reason": "not-a-regular-file: device, socket or pipe is named, not opened",
                }));
                continue;
            }
            self.file(&child, &meta);
        }
    }

    fn file(&mut self, path: &Path, meta: &std::fs::Metadata) {
        let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();
        let included = self.classes.include.contains(&ext)
            || (ext.is_empty() && self.classes.include_names.contains(&name));
        if !included {
            if !ext.is_empty() {
                *self.excluded_ext.entry(ext).or_insert(0) += 1;
            }
            self.excluded += 1;
            return;
        }
        if meta.len() > MAX_FILE_BYTES {
            self.unreadable.push(json!({
                "path": display_path(path),
                "project": self.project.name,
                "machine": self.project.machine,
                "reason": format!("file-too-large: {} bytes over {MAX_FILE_BYTES}", meta.len()),
            }));
            let relative = relative_of(&self.project.root, path);
            self.rows.push(json!({
                "path": display_path(path),
                "rel": relative,
                "project": self.project.name,
                "machine": self.project.machine,
                "kind": classify(&relative, self.classes),
                "bytes": meta.len(),
                "digest": Value::Null,
                "tracked": false,
                "remote": Value::Null,
                "revision": Value::Null,
                "unreadable": true,
                "reason": "file-too-large",
            }));
            return;
        }
        let relative = relative_of(&self.project.root, path);
        let tracked = self.git.tracked.contains(&relative.to_lowercase());
        let revision = if tracked { self.git.head.clone() } else { None };
        let remote = if tracked { self.git.remote.clone() } else { None };
        if self.classes.secret_suffix.iter().any(|suffix| name.ends_with(suffix)) {
            // A key is named rather than read. The index still carries the path and the refusal reason, so
            // public hygiene does not become a silent omission.
            self.unreadable.push(json!({
                "path": display_path(path),
                "project": self.project.name,
                "machine": self.project.machine,
                "reason": "secret-not-read: a key or certificate is named, not opened",
            }));
            return;
        }
        let kind = classify(&relative, self.classes);
        match blake3_of(path) {
            Ok((size, digest)) => self.rows.push(json!({
                "path": display_path(path),
                "rel": relative,
                "project": self.project.name,
                "machine": self.project.machine,
                "kind": kind,
                "bytes": size,
                "digest": digest,
                "tracked": tracked,
                "remote": remote,
                "revision": revision,
            })),
            Err(reason) => {
                let size = meta.len();
                self.unreadable.push(json!({
                    "path": display_path(path),
                    "project": self.project.name,
                    "machine": self.project.machine,
                    "reason": reason,
                }));
                self.rows.push(json!({
                    "path": display_path(path),
                    "rel": relative,
                    "project": self.project.name,
                    "machine": self.project.machine,
                    "kind": kind,
                    "bytes": size,
                    "digest": Value::Null,
                    "tracked": tracked,
                    "remote": remote,
                    "revision": revision,
                    "unreadable": true,
                }));
            }
        }
    }
}

fn relative_of(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|value| value.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

fn digest(text: &str) -> String {
    format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex())
}

/// Append one receipt row through the write door and return the row.
pub fn receipt(ticket: &str, command: &str, detail: Value, output: &str, output_digest: &str, bytes: usize) -> Value {
    let path = office_file(RECEIPT_FILE);
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let mut row = json!({
        "schema": "popit.act-receipt/1",
        "at": crate::utc_now_iso(),
        "command": command,
        "ticket": ticket,
        "detail": detail,
        "output": output,
        "output_digest": output_digest,
        "output_bytes": bytes,
    });
    row["digest"] = json!(digest(&row.to_string()));
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&serde_json::to_string(&row).unwrap_or_default());
    text.push('\n');
    let written = act::write(RECEIPT_FILE, &text, &act::stamp(ticket, RECEIPT_FILE));
    if written["held"].as_bool() != Some(true) {
        return json!({ "held": false, "refusal": written["refusal"], "digest": row["digest"] });
    }
    row
}

fn table(heading: &str, columns: &[&str], rows: Vec<Vec<String>>) -> Value {
    json!({
        "type": "table",
        "heading": heading,
        "columns": columns,
        "rows": rows,
    })
}

/// The parts file is the durable half of the sweep: one JSON line per project, flushed before the next
/// project starts. A run that stops leaves a file the next run can read, and the rollup below turns the
/// file into the index. The index itself is written through the write door; the parts file is working
/// state beside it.
pub fn parts_path(out_path: &str) -> String {
    if let Some(stem) = out_path.strip_suffix(".json") {
        format!("{stem}.parts.jsonl")
    } else {
        format!("{out_path}.parts.jsonl")
    }
}

fn part_key(root: &str, name: &str) -> String {
    format!("{root}|{name}")
}

/// Read the parts file. A line that does not parse is named and skipped; it never stops the run.
fn load_parts(path: &Path) -> BTreeMap<String, Value> {
    let mut parts = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return parts;
    };
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(line) {
            Ok(part) => {
                let root = part["project"]["root"].as_str().unwrap_or("");
                let name = part["project"]["name"].as_str().unwrap_or("");
                parts.insert(part_key(root, name), part);
            }
            Err(error) => {
                log_line(&format!("part-line-unreadable: {} line {} ({error})", path.display(), number + 1));
            }
        }
    }
    parts
}

/// Append one project part and make it durable before the next project.
fn append_part(path: &Path, part: &Value) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("parts-dir-failed: {error}"))?;
    }
    let line = serde_json::to_string(part).map_err(|error| format!("part-not-json: {error}"))?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("parts-open-failed: {} ({error})", path.display()))?;
    file.write_all(line.as_bytes())
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .map_err(|error| format!("parts-write-failed: {} ({error})", path.display()))
}

type Totals = BTreeMap<String, (u64, u64)>;

/// Turn the parts into the index body. Two passes: the first counts, the second copies row text. The rows
/// of a part are copied as text, so the whole index never has to exist as parsed values at once.
/// The inverse of `display_path`, for a part that already names its project by the family form.
fn undisplay_path(text: &str) -> PathBuf {
    for (shown, real) in [
        ("<home>/", "C:/Users/ala/"),
        ("<legacy-home>/", "D:/Users/alacrity/"),
        ("<drive-F>/", "F:/"),
    ] {
        if let Some(rest) = text.strip_prefix(shown) {
            return PathBuf::from(format!("{real}{rest}"));
        }
    }
    PathBuf::from(text)
}

/// Reclassify a row from its relative path, so a class-file correction applies without a re-walk.
fn reclassify(row: &mut Value, classes: &Classes) {
    let kind = row["kind"].as_str().unwrap_or("other").to_string();
    if kind == "symlink" {
        return;
    }
    let rel = row["rel"].as_str().unwrap_or("").to_string();
    if !rel.is_empty() {
        row["kind"] = json!(classify(&rel, classes));
    }
}

fn rollup(parts: &[Value], classes: &Classes, ticket: &str, roots_path: &str, class_path: &str, parts_file: &str,
          complete: bool, remaining: usize) -> Value {
    let mut project_rows: Vec<Value> = Vec::new();
    let mut by_kind: Totals = BTreeMap::new();
    let mut by_project: Totals = BTreeMap::new();
    let mut by_machine: Totals = BTreeMap::new();
    let mut unreadable: Vec<Value> = Vec::new();
    let mut findings: Vec<Value> = Vec::new();
    let mut excluded = 0u64;
    let mut excluded_ext: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_bytes = 0u64;
    let mut artifacts = 0u64;
    for part in parts {
        let project = part["project"].clone();
        let name = project["name"].as_str().unwrap_or("").to_string();
        let machine = project["machine"].as_str().unwrap_or("").to_string();
        let mut count = 0u64;
        let mut bytes = 0u64;
        for mut row in part["rows"].as_array().cloned().unwrap_or_default() {
            reclassify(&mut row, classes);
            let kind = row["kind"].as_str().unwrap_or("other").to_string();
            let row_bytes = row["bytes"].as_u64().unwrap_or(0);
            count += 1;
            bytes += row_bytes;
            let kind_row = by_kind.entry(kind).or_insert((0, 0));
            kind_row.0 += 1;
            kind_row.1 += row_bytes;
            let project_row = by_project.entry(name.clone()).or_insert((0, 0));
            project_row.0 += 1;
            project_row.1 += row_bytes;
            let machine_row = by_machine.entry(machine.clone()).or_insert((0, 0));
            machine_row.0 += 1;
            machine_row.1 += row_bytes;
        }
        artifacts += count;
        total_bytes += bytes;
        excluded += project["excluded_by_kind"].as_u64().unwrap_or(0);
        if let Some(rows) = part["excluded_ext"].as_object() {
            for (ext, number) in rows {
                *excluded_ext.entry(ext.clone()).or_insert(0) += number.as_u64().unwrap_or(0);
            }
        }
        for row in part["unreadable"].as_array().cloned().unwrap_or_default() {
            unreadable.push(row);
        }
        for row in part["findings"].as_array().cloned().unwrap_or_default() {
            findings.push(row);
        }
        project_rows.push(project);
    }
    project_rows.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
    unreadable.sort_by(|a, b| a["path"].as_str().unwrap_or("").cmp(b["path"].as_str().unwrap_or("")));
    let projects = project_rows.len();
    let projects_swept = project_rows.iter().filter(|row| row["state"] == "swept").count();
    let mut body = json!({
        "schema": "popit.world-model-index/1",
        "at": crate::utc_now_iso(),
        "ticket": ticket,
        "roots_file": roots_path,
        "class_file": class_path,
        "parts_file": parts_file,
        "row_order": "project, then walk order",
        "complete": complete,
        "remaining": remaining,
        "projects_declared": projects,
        "projects": project_rows,
        "totals": {
            "projects": projects,
            "projects_swept": projects_swept,
            "projects_remaining": remaining,
            "artifacts": artifacts,
            "bytes": total_bytes,
            "unreadable": unreadable.len(),
            "excluded_by_kind": excluded,
        },
        "by_kind": by_kind.iter().map(|(kind, (count, bytes))| json!({"kind": kind, "artifacts": count, "bytes": bytes})).collect::<Vec<_>>(),
        "by_project": by_project.iter().map(|(project, (count, bytes))| json!({"project": project, "artifacts": count, "bytes": bytes})).collect::<Vec<_>>(),
        "by_machine": by_machine.iter().map(|(machine, (count, bytes))| json!({"machine": machine, "artifacts": count, "bytes": bytes})).collect::<Vec<_>>(),
        "excluded_extensions": excluded_ext.iter().take(40).map(|(ext, count)| json!({"ext": ext, "files": count})).collect::<Vec<_>>(),
        "findings": findings,
        "unreadable": unreadable,
    });
    // The rows are appended as text, one part at a time, so the page can show every artifact row without
    // a second parsed copy of the whole index in memory.
    let mut rows_text = String::new();
    for part in parts {
        for mut row in part["rows"].as_array().cloned().unwrap_or_default() {
            reclassify(&mut row, classes);
            if !rows_text.is_empty() {
                rows_text.push(',');
            }
            rows_text.push_str(&serde_json::to_string(&row).unwrap_or_default());
        }
    }
    body["rows"] = json!([]);
    let mut body_text = serde_json::to_string(&body).unwrap_or_default();
    body_text.pop(); // the closing brace of the object
    body_text.push_str(",\"rows\":[");
    body_text.push_str(&rows_text);
    body_text.push_str("]}");
    let rope: Value = serde_json::from_str(&body_text).unwrap_or_else(|_| body.clone());
    let mut body = rope;
    body["digest"] = json!(digest(&body.to_string()));
    body["digest_basis"] = json!("blake3 of this object serialized before the digest field was added");
    body
}

/// The whole command: discover, walk, classify, append one part per project, then roll the parts up into
/// the index and the page pins. Every project is flushed before the next starts, so a stopped run leaves a
/// file `--resume` can continue from.
pub fn run(roots_path: &str, out_path: &str, pins_path: &str, class_path: &str, ticket: &str,
           resume: bool, limit: usize, redo_partial: bool) -> Value {
    if ticket.trim().is_empty() {
        return json!({ "held": false, "refusal": "act-not-ticketed: a sweep is an act and needs a ticket" });
    }
    let classes = match load_classes(class_path) {
        Ok(classes) => classes,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    let (roots, forced) = match load_roots(roots_path) {
        Ok(rows) => rows,
        Err(refusal) => return json!({ "held": false, "refusal": refusal }),
    };
    let parts_file = parts_path(out_path);
    let parts_file_path = PathBuf::from(&parts_file);
    if !resume {
        let _ = std::fs::remove_file(&parts_file_path);
    }
    let mut parts = load_parts(&parts_file_path);
    let recorded_at_start = parts.len();
    let (declared, debian) = declared_projects();
    let mut projects: BTreeMap<String, Project> = BTreeMap::new();
    let mut found_by_listing: Vec<String> = Vec::new();
    let mut discovery_notes: Vec<Value> = Vec::new();
    for (root, machine, depth) in roots.iter().filter(|_| !redo_partial) {
        log_line(&format!("root {} machine {machine} budget {}s", display_path(root), DISCOVERY_BUDGET.as_secs()));
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let complete = if root.is_dir() {
            discover(root, 0, *depth, &mut found, &mut seen, std::time::Instant::now() + DISCOVERY_BUDGET)
        } else {
            true
        };
        if !complete {
            let note = format!("discovery-timeout: root {} stopped after {}s; last line names the entry",
                               display_path(root), DISCOVERY_BUDGET.as_secs());
            log_line(&note);
            discovery_notes.push(json!({
                "path": display_path(root),
                "project": Value::Null,
                "machine": machine,
                "reason": note,
            }));
        }
        let mut already = 0usize;
        for path in &found {
            let key = path.to_string_lossy().replace('\\', "/").to_lowercase();
            let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("project").to_string();
            found_by_listing.push(display_path(path));
            if parts.contains_key(&part_key(&display_path(path), &name)) {
                already += 1;
            }
            projects.entry(key).or_insert(Project {
                name,
                root: path.clone(),
                machine: machine.clone(),
                declared: false,
            });
        }
        log_line(&format!(
            "root {} end: {} projects found, {} already recorded, {} remaining",
            display_path(root), found.len(), already, found.len().saturating_sub(already)
        ));
    }
    for project in forced.iter().chain(declared.iter()) {
        let key = project.root.to_string_lossy().replace('\\', "/").to_lowercase();
        projects.entry(key).or_insert_with(|| project.clone());
    }
    let mut projects: Vec<Project> = if redo_partial {
        // Only the projects whose last walk stopped. Their rows are already in the parts file.
        parts
            .values()
            // One retry per project. A project that still stops after the raised deadline keeps its rows
            // and does not block the projects behind it.
            .filter(|part| part["project"]["state"] == "timed-out"
                && part["project"]["attempts"].as_u64().unwrap_or(0) < 1)
            .map(|part| Project {
                name: part["project"]["name"].as_str().unwrap_or("project").to_string(),
                root: undisplay_path(part["project"]["root"].as_str().unwrap_or("")),
                machine: part["project"]["machine"].as_str().unwrap_or("windows").to_string(),
                declared: true,
            })
            .collect()
    } else {
        projects.into_values().collect()
    };
    projects.extend(debian.iter().cloned());
    let nested: BTreeSet<String> = projects
        .iter()
        .map(|project| project.root.to_string_lossy().replace('\\', "/").to_lowercase())
        .collect();

    let mut done_this_run = 0usize;
    let mut skipped = 0usize;
    let mut stopped_by = String::new();
    for project in &projects {
        let shown_root = if project.machine == "debian" {
            format!("<debian>{}", project.root.to_string_lossy())
        } else {
            display_path(&project.root)
        };
        let key = part_key(&shown_root, &project.name);
        // A redo run exists to walk a recorded project again, so the record is not a reason to skip it.
        if !redo_partial && parts.contains_key(&key) {
            if project.machine != "debian" {
                let revision = parts[&key]["project"]["revision"].as_str().unwrap_or("no-revision");
                let part_digest = parts[&key]["digest"].as_str().unwrap_or("no-digest");
                log_line(&format!("skip {} already recorded revision {revision} part {part_digest}", project.name));
                skipped += 1;
            }
            continue;
        }
        if limit > 0 && done_this_run >= limit {
            stopped_by = format!("limit {limit} reached");
            log_line(&format!("stop: {stopped_by}; remaining projects are recorded by --resume"));
            break;
        }
        log_line(&format!("project {} root {}", project.name, shown_root));
        let mut findings: Vec<Value> = Vec::new();
        if project.machine == "debian" {
            let mut part = json!({
                "schema": "popit.world-model-sweep-part/1",
                "at": crate::utc_now_iso(),
                "project": {
                    "name": project.name,
                    "root": shown_root,
                    "machine": project.machine,
                    "state": "unreached",
                    "declared": true,
                    "revision": Value::Null,
                    "remote": Value::Null,
                    "remote_state": Value::Null,
                    "dirty": false,
                    "git_notes": [],
                    "artifacts": 0,
                    "bytes": 0,
                    "unreadable": 1,
                    "excluded_by_kind": 0,
                    "tracked_files": 0,
                    "refusal": "debian-transport-absent",
                },
                "rows": [],
                "unreadable": [{
                    "path": format!("<debian>{}", project.root.to_string_lossy()),
                    "project": project.name,
                    "machine": project.machine,
                    "reason": "debian-transport-absent: this devkit has no Debian carrier; act.rs names the missing key and the absent port",
                }],
                "findings": [],
                "excluded_ext": {},
            });
            part["digest"] = json!(digest(&part.to_string()));
            if let Err(refusal) = append_part(&parts_file_path, &part) {
                log_line(&format!("error: project {}: {refusal}", project.name));
                return json!({ "held": false, "refusal": refusal, "project": project.name });
            }
            parts.insert(key, part);
            done_this_run += 1;
            continue;
        }
        if !project.root.is_dir() {
            let mut part = json!({
                "schema": "popit.world-model-sweep-part/1",
                "at": crate::utc_now_iso(),
                "project": {
                    "name": project.name,
                    "root": shown_root,
                    "machine": project.machine,
                    "state": "unreached",
                    "declared": project.declared,
                    "revision": Value::Null,
                    "remote": Value::Null,
                    "remote_state": Value::Null,
                    "dirty": false,
                    "git_notes": [],
                    "artifacts": 0,
                    "bytes": 0,
                    "unreadable": 1,
                    "excluded_by_kind": 0,
                    "tracked_files": 0,
                    "refusal": "project-root-unreadable",
                },
                "rows": [],
                "unreadable": [{
                    "path": shown_root,
                    "project": project.name,
                    "machine": project.machine,
                    "reason": "project-root-unreadable: the declared root is not a directory",
                }],
                "findings": [],
                "excluded_ext": {},
            });
            part["digest"] = json!(digest(&part.to_string()));
            if let Err(refusal) = append_part(&parts_file_path, &part) {
                log_line(&format!("error: project {}: {refusal}", project.name));
                return json!({ "held": false, "refusal": refusal, "project": project.name });
            }
            parts.insert(key, part);
            done_this_run += 1;
            continue;
        }
        // A crate folder with no manifest is a finding, not a hole the sweep should fill.
        let crate_dir = project.root.join("crates").join("swf-import");
        if crate_dir.is_dir() && !crate_dir.join("Cargo.toml").is_file() {
            findings.push(json!({
                "code": "cargo-manifest-absent",
                "path": display_path(&crate_dir.join("Cargo.toml")),
                "project": project.name,
                "machine": project.machine,
                "detail": "the folder holds only target; the crate is resolved from the pinned git tag legacy-swf-cell-runtime-final",
            }));
        }
        let git = git_info(&project.root);
        let mut unreadable: Vec<Value> = Vec::new();
        for note in &git.notes {
            unreadable.push(json!({
                "path": shown_root,
                "project": project.name,
                "machine": project.machine,
                "reason": note,
            }));
        }
        let mut sweep = Sweep {
            project,
            nested: &nested,
            classes: &classes,
            git: &git,
            rows: Vec::new(),
            unreadable: Vec::new(),
            excluded: 0,
            excluded_ext: BTreeMap::new(),
            deadline: std::time::Instant::now() + PROJECT_DEADLINE,
            timed_out: false,
        };
        sweep.walk(&project.root, 0);
        let timed_out = sweep.timed_out;
        if timed_out {
            sweep.unreadable.push(json!({
                "path": shown_root,
                "project": project.name,
                "machine": project.machine,
                "reason": format!("project-timeout: walk stopped after {}s", PROJECT_DEADLINE.as_secs()),
            }));
        }
        let count = sweep.rows.len();
        let bytes: u64 = sweep.rows.iter().filter_map(|row| row["bytes"].as_u64()).sum();
        unreadable.extend(sweep.unreadable.iter().cloned());
        let attempts = parts.get(&key).and_then(|part| part["project"]["attempts"].as_u64()).unwrap_or(0) + 1;
        let mut part = json!({
            "schema": "popit.world-model-sweep-part/1",
            "at": crate::utc_now_iso(),
            "project": {
                "name": project.name,
                "root": shown_root,
                "machine": project.machine,
                "state": if timed_out { "timed-out" } else { "swept" },
                "attempts": attempts,
                "declared": project.declared,
                "revision": git.head,
                "remote": git.remote,
                "remote_state": git.remote_state,
                "dirty": git.dirty,
                "git_notes": git.notes,
                "artifacts": count,
                "bytes": bytes,
                "unreadable": unreadable.len(),
                "excluded_by_kind": sweep.excluded,
                "tracked_files": git.tracked.len(),
            },
            "rows": sweep.rows,
            "unreadable": unreadable,
            "findings": findings,
            "excluded_ext": sweep.excluded_ext.iter().map(|(ext, number)| (ext.clone(), json!(number))).collect::<Map<String, Value>>(),
        });
        part["digest"] = json!(digest(&part.to_string()));
        if let Err(refusal) = append_part(&parts_file_path, &part) {
            log_line(&format!("error: project {}: {refusal}", project.name));
            return json!({ "held": false, "refusal": refusal, "project": project.name });
        }
        parts.insert(key, part);
        done_this_run += 1;
    }

    // Discovery notes and any project the run has not reached are counted, not hidden.
    if !discovery_notes.is_empty() {
        let mut notes = json!({
            "schema": "popit.world-model-sweep-part/1",
            "at": crate::utc_now_iso(),
            "project": {
                "name": "<discovery>", "root": "<roots>", "machine": "windows", "state": "swept",
                "declared": false, "revision": Value::Null, "remote": Value::Null, "remote_state": Value::Null,
                "dirty": false, "git_notes": [], "artifacts": 0, "bytes": 0,
                "unreadable": discovery_notes.len(), "excluded_by_kind": 0, "tracked_files": 0,
            },
            "rows": [], "unreadable": discovery_notes, "findings": [], "excluded_ext": {},
        });
        notes["digest"] = json!(digest(&notes.to_string()));
        let key = part_key("<roots>", "<discovery>");
        if !parts.contains_key(&key) {
            if let Err(refusal) = append_part(&parts_file_path, &notes) {
                log_line(&format!("error: discovery notes: {refusal}"));
                return json!({ "held": false, "refusal": refusal, "root": "<roots>" });
            }
            parts.insert(key, notes);
        }
    }
    // Remaining means two things: a project never reached, and a project whose last walk stopped.
    let unrecorded = projects
        .iter()
        .filter(|project| {
            let shown_root = if project.machine == "debian" {
                format!("<debian>{}", project.root.to_string_lossy())
            } else {
                display_path(&project.root)
            };
            !parts.contains_key(&part_key(&shown_root, &project.name))
        })
        .count();
    let partial = parts.values().filter(|part| part["project"]["state"] == "timed-out").count();
    let remaining = unrecorded + partial;
    let complete = remaining == 0;
    if !complete {
        let listed = projects
            .iter()
            .filter(|project| {
                let shown_root = if project.machine == "debian" {
                    format!("<debian>{}", project.root.to_string_lossy())
                } else {
                    display_path(&project.root)
                };
                !parts.contains_key(&part_key(&shown_root, &project.name))
            })
            .map(|project| project.name.clone())
            .collect::<Vec<_>>();
        log_line(&format!("remaining {}: {}", remaining, listed.join(", ")));
    }
    let all_parts: Vec<Value> = parts.into_values().collect();
    let body = rollup(&all_parts, &classes, ticket, roots_path, class_path, &parts_file, complete, remaining);
    let index_text = serde_json::to_string_pretty(&body).unwrap_or_default();
    let index_digest = digest(&index_text);
    let written = act::write(out_path, &index_text, &act::stamp(ticket, out_path));
    if written["held"].as_bool() != Some(true) {
        log_line(&format!("error: write refused for {out_path}: {}", written["refusal"]));
        return json!({ "held": false, "refusal": written["refusal"], "path": out_path });
    }
    let index_receipt = receipt(ticket, "sweep-index", json!({
        "roots": roots_path, "classes": class_path, "parts": parts_file,
        "complete": complete, "remaining": remaining,
        "projects": body["totals"]["projects"], "artifacts": body["totals"]["artifacts"],
    }), out_path, &index_digest, index_text.len());

    let mut machine_rows: Vec<Vec<String>> = Vec::new();
    for row in body["by_machine"].as_array().cloned().unwrap_or_default() {
        machine_rows.push(vec![
            row["machine"].as_str().unwrap_or("").to_string(),
            row["artifacts"].as_u64().unwrap_or(0).to_string(),
            row["bytes"].as_u64().unwrap_or(0).to_string(),
        ]);
    }
    let mut kind_rows: Vec<Vec<String>> = Vec::new();
    for row in body["by_kind"].as_array().cloned().unwrap_or_default() {
        kind_rows.push(vec![
            row["kind"].as_str().unwrap_or("").to_string(),
            row["artifacts"].as_u64().unwrap_or(0).to_string(),
            row["bytes"].as_u64().unwrap_or(0).to_string(),
        ]);
    }
    let mut project_table: Vec<Vec<String>> = Vec::new();
    for row in body["by_project"].as_array().cloned().unwrap_or_default() {
        let name = row["project"].as_str().unwrap_or("").to_string();
        let machine = body["projects"].as_array().cloned().unwrap_or_default()
            .iter()
            .find(|project| project["name"].as_str() == Some(name.as_str()))
            .and_then(|project| project["machine"].as_str())
            .unwrap_or("")
            .to_string();
        project_table.push(vec![
            name,
            machine,
            row["artifacts"].as_u64().unwrap_or(0).to_string(),
            row["bytes"].as_u64().unwrap_or(0).to_string(),
        ]);
    }
    let mut unreadable_table: Vec<Vec<String>> = Vec::new();
    for row in body["unreadable"].as_array().cloned().unwrap_or_default() {
        unreadable_table.push(vec![
            row["path"].as_str().unwrap_or("").to_string(),
            row["project"].as_str().unwrap_or("").to_string(),
            row["reason"].as_str().unwrap_or("").to_string(),
        ]);
    }
    let mut finding_table: Vec<Vec<String>> = Vec::new();
    for row in body["findings"].as_array().cloned().unwrap_or_default() {
        finding_table.push(vec![
            row["code"].as_str().unwrap_or("").to_string(),
            row["path"].as_str().unwrap_or("").to_string(),
            row["detail"].as_str().unwrap_or("").to_string(),
        ]);
    }
    let pins = json!({
        "schema": "basement-chat.page/1",
        "title": "Civilians World Model",
        "theme": "#0c0e11",
        "styles": ["controls.css", "world-model.css"],
        "header": {
            "title": "Civilians World Model",
            "state": format!("index {} | file {} | {} artifacts | {} projects | remaining {}",
                             body["digest"].as_str().unwrap_or("no-digest"), index_digest,
                             body["totals"]["artifacts"], body["totals"]["projects"], remaining),
        },
        "blocks": [
            { "type": "paragraph", "text": format!(
                "This page is emitted by the devkit page writer from the sweep of {}. The index carries every artifact row with its path, project, machine, git pin, size and BLAKE3 digest. The sweep reports {} artifacts in {} projects, {} paths it could not read, and {} projects still to sweep. The digests are BLAKE3 from the sweep. No Ed25519 signature was made or checked for this index.",
                crate::utc_now_iso(), body["totals"]["artifacts"], body["totals"]["projects"],
                body["totals"]["unreadable"], remaining) },
            table("Totals by machine", &["machine", "artifacts", "bytes"], machine_rows),
            table("Totals by kind", &["kind", "artifacts", "bytes"], kind_rows),
            table("Totals by project", &["project", "machine", "artifacts", "bytes"], project_table),
            table("Findings", &["code", "path", "detail"], finding_table),
            table("Paths that could not be read", &["path", "project", "reason"], unreadable_table),
            { "type": "fine", "text": format!("Index {} | file {} | receipt {} | parts {} | family path form", body["digest"].as_str().unwrap_or("no-digest"), index_digest, index_receipt["digest"].as_str().unwrap_or("absent"), parts_file) },
        ],
        "scripts": [{ "src": "contour-boot.js", "module": true }],
    });
    let pins_text = serde_json::to_string_pretty(&pins).unwrap_or_default();
    let pins_digest = digest(&pins_text);
    let pins_written = act::write(pins_path, &pins_text, &act::stamp(ticket, pins_path));
    if pins_written["held"].as_bool() != Some(true) {
        log_line(&format!("error: write refused for {pins_path}: {}", pins_written["refusal"]));
        return json!({
            "held": false,
            "refusal": pins_written["refusal"],
            "index": { "path": out_path, "digest": index_digest, "bytes": index_text.len() },
        });
    }
    let pins_receipt = receipt(ticket, "sweep-page-pins", json!({
        "index": out_path, "index_digest": index_digest,
    }), pins_path, &pins_digest, pins_text.len());

    log_line(&format!("totals: {} projects, {} artifacts, {} bytes, {} unreadable, {} remaining",
                      body["totals"]["projects"], body["totals"]["artifacts"], body["totals"]["bytes"],
                      body["totals"]["unreadable"], remaining));
    json!({
        "held": true,
        "refusal": Value::Null,
        "complete": complete,
        "remaining": remaining,
        "stopped_by": if stopped_by.is_empty() { Value::Null } else { json!(stopped_by) },
        "recorded_before": recorded_at_start,
        "skipped_already_recorded": skipped,
        "swept_this_run": done_this_run,
        "parts_file": parts_file,
        "index": { "path": out_path, "digest": index_digest, "bytes": index_text.len(), "receipt": index_receipt["digest"] },
        "pins": { "path": pins_path, "digest": pins_digest, "bytes": pins_text.len(), "receipt": pins_receipt["digest"] },
        "totals": body["totals"],
        "by_machine": body["by_machine"],
        "by_kind": body["by_kind"],
        "projects": body["totals"]["projects"],
        "artifacts": body["totals"]["artifacts"],
        "unreadable": body["totals"]["unreadable"],
        "findings": body["findings"],
    })
}

/// The rows that make the command's own rules reachable in `selftest`.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows = Vec::new();
    let classes = load_classes(CLASS_FILE).ok();
    rows.push(CheckRow {
        state: if classes.as_ref().map(|value| value.rules.len() >= 8).unwrap_or(false) { "held" } else { "REFUSED" },
        check: "the-artifact-classes-are-one-data-file",
        detail: classes.as_ref().map(|value| format!("{} rules, {} extensions", value.rules.len(), value.include.len()))
            .unwrap_or_else(|| "class file unreadable".into()),
    });
    if let Some(classes) = classes.as_ref() {
        let samples = [
            ("docs/contract-colorado.md", "contract"),
            ("probes/dictionary_audit.py", "dictionary-probe"),
            ("probes/axis-implementation-sweep.json", "axis"),
            ("docs/star-union.md", "star"),
            ("probes/family_project_audit.py", "audit-probe"),
            ("artifacts/witness/witness.json", "witness"),
            ("logs/authority/row.jsonl", "evidence"),
            ("docs/x.pdf", "document"),
            // A probe rule that lists a code extension must not claim a plain code file.
            ("probes/family_union.py", "code"),
            ("income-engine/income_core.py", "code"),
            ("probes/family_project_audit.py", "audit-probe"),
        ];
        let misses: Vec<&str> = samples.iter()
            .filter(|(path, kind)| classify(path, classes) != *kind)
            .map(|(path, _)| *path)
            .collect();
        rows.push(CheckRow {
            state: if misses.is_empty() { "held" } else { "REFUSED" },
            check: "a-named-artifact-class-resolves-from-the-data-file",
            detail: if misses.is_empty() { format!("{} sample paths", samples.len()) }
                else { format!("unresolved: {}", misses.join(", ")) },
        });
    }
    let home = display_path(Path::new("C:/Users/ala/Documents/example.md"));
    let drive = display_path(Path::new("F:/Documents/example.md"));
    rows.push(CheckRow {
        state: if home == "<home>/Documents/example.md" && drive == "<drive-F>/Documents/example.md" { "held" } else { "REFUSED" },
        check: "a-path-is-written-in-family-form",
        detail: format!("{home} {drive}"),
    });
    rows
}

// Keep the Map import used in one place, so a future field addition does not need a new import.
#[allow(dead_code)]
fn _map() -> Map<String, Value> {
    Map::new()
}
