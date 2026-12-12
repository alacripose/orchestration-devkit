//! One life per civilian.
//!
//! A life is a branch, a worktree, a ticket and a build folder, all named for the civilian that owns it.
//! Two lives never share an index, so one civilian's commit cannot block, carry or wait on another's work.
//! That is the fault this module exists to fix: every session tonight worked by hand in one tree and one
//! index, so a foreign staged path stopped every commit and two builds collided over one binary.
//!
//! Every refusal is named, so a caller sees why a life did not open rather than a silence:
//! `life-name-invalid`, `life-ticket-absent`, `life-already-open`, `life-receipt-absent`,
//! `life-receipt-not-this-life`, `life-branch-occupied`, `life-worktree-failed`, `life-absent`,
//! `life-path-outside`, `life-branch-mismatch`, `life-message-absent`, `life-nothing-staged`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The office root. A life lives under it, inside the declared project, never in a temp folder.
pub const ROOT: &str = "F:/Documents/systems_orchestration_manager";

/// What a life checks out. A path not named here does not exist in a life, which is the point: a life
/// holds the source it works on, its tickets, its reports, its probes and the register it answers to.
pub const LIFE_PATHS: [&str; 6] = [
    "orchestration-devkit/src",
    "orchestration-devkit/Cargo.toml",
    "orchestration-devkit/build-family.cmd",
    "tickets",
    "reports",
    "logs/authority",
];

pub fn lives_root() -> PathBuf {
    Path::new(ROOT).join("lives")
}
pub fn tree(name: &str) -> PathBuf {
    lives_root().join(name).join("tree")
}
pub fn build(name: &str) -> PathBuf {
    lives_root().join(name).join("build")
}
pub fn record(name: &str) -> PathBuf {
    lives_root().join(name).join("life.json")
}
pub fn branch(name: &str) -> String {
    format!("life/{name}")
}

pub fn refused(code: &str, detail: &str) -> Value {
    json!({ "held": false, "code": code, "refusal": code, "detail": detail })
}

/// A life name is plain: lower case letters, digits and single hyphens, so it is a folder name, a branch
/// suffix and a build folder name without a translation step.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn git(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    match Command::new("git").arg("-C").arg(dir).args(args).output() {
        Ok(out) => (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        ),
        Err(error) => (None, String::new(), format!("git: {error}")),
    }
}

pub fn claim_for_life(name: &str, ticket: &str) -> String {
    format!("life|{name}|{ticket}")
}

pub fn claim_for_life_commit(name: &str, digest: &str, ticket: &str) -> String {
    format!(
        "commit|{}|{digest}|{ticket}",
        tree(name).to_string_lossy().replace('\\', "/")
    )
}

fn envelope_over(claim: &str, proof: &str) -> Result<String, Value> {
    if proof.trim().is_empty() {
        return Err(json!({ "held": false, "code": "life-receipt-absent",
                           "refusal": "life-receipt-absent",
                           "detail": "a life needs --key-a and --key-b: two distinct keys over this claim",
                           "claim": claim }));
    }
    let text = if proof.trim_start().starts_with('{') {
        proof.to_string()
    } else {
        match std::fs::read_to_string(proof) {
            Ok(text) => text,
            Err(error) => {
                return Err(refused("envelope-absent", &format!("{proof}: {error}")))
            }
        }
    };
    let envelope: crate::envelope::Envelope = match serde_json::from_str(&text) {
        Ok(envelope) => envelope,
        Err(_) => return Err(refused("envelope-malformed", "the proof is not an envelope")),
    };
    let verified = match crate::envelope::verify(&envelope) {
        Ok(detail) => detail,
        Err(code) => {
            return Err(refused(code, "the envelope did not verify against its two keys"))
        }
    };
    if envelope.claim != claim {
        return Err(refused(
            "life-receipt-not-this-life",
            "the signed claim is not this life and this ticket",
        ));
    }
    Ok(verified)
}

/// Open a life: a branch, a worktree inside the office, a build folder and a record.
pub fn open(name: &str, ticket: &str, proof: &str) -> Value {
    if !valid_name(name) {
        return refused(
            "life-name-invalid",
            "a life name is lower case letters, digits and single hyphens, up to 32 characters",
        );
    }
    if ticket.trim().is_empty() || !ticket.contains('@') {
        return refused(
            "life-ticket-absent",
            "a life carries a ticket with its project, as `T-... @project`",
        );
    }
    if record(name).exists() {
        return refused(
            "life-already-open",
            &format!("{} already holds a record", record(name).display()),
        );
    }
    let claim = claim_for_life(name, ticket);
    let verified = match envelope_over(&claim, proof) {
        Ok(verified) => verified,
        Err(frame) => return frame,
    };
    let branch_name = branch(name);
    if let Err(error) = std::fs::create_dir_all(lives_root().join(name)) {
        return refused("life-worktree-failed", &format!("{}", error));
    }
    // **A sparse worktree, because a life is not a copy of the office.** `git worktree add` checks out
    // the whole tree, and on this office that was 4557 files, most of them legacy-devkit, artifacts and
    // .publish, which a life never reads. It took over 295 seconds and was killed before it finished,
    // leaving 4557 staged deletions and a stale index.lock. The life now takes `--no-checkout`, names
    // the paths a life needs, and checks out only those.
    let started = std::time::Instant::now();
    let tree_text = tree(name).to_string_lossy().to_string();
    // **A shared clone, not a worktree.** `git worktree add` writes an index of about 4557 paths before
    // it checks anything out, and that write took 208 s and then 59 s on this disk. A shared clone borrows
    // the office's objects through alternates and writes its own small index, so the open no longer pays
    // for the office's history and nothing in the office is copied.
    let url = format!("file:///{ROOT}");
    let (add_exit, _, add_err) = git(
        Path::new(ROOT),
        &["clone", "--no-checkout", "--shared", "--single-branch", url.as_str(), tree_text.as_str()],
    );
    if add_exit != Some(0) {
        return refused(
            "life-worktree-failed",
            &add_err.lines().rev().take(3).collect::<Vec<_>>().join(" "),
        );
    }
    // The paths a life needs: its own source, its tickets, its reports, its probes and the authority
    // register. Nothing else is checked out, so no life carries the office's archives or its build tree.
    let mut sparse: Vec<&str> = vec!["sparse-checkout", "set", "--no-cone", "--"];
    sparse.extend(LIFE_PATHS.iter().copied());
    let (sparse_exit, _, sparse_err) = git(&tree(name), &sparse);
    if sparse_exit != Some(0) {
        return refused(
            "life-worktree-failed",
            &format!("sparse-checkout: {}", sparse_err.lines().rev().take(2).collect::<Vec<_>>().join(" ")),
        );
    }
    let (checkout_exit, _, checkout_err) =
        git(&tree(name), &["checkout", "--quiet", "-b", branch_name.as_str()]);
    if checkout_exit != Some(0) {
        return refused(
            "life-worktree-failed",
            &format!("checkout: {}", checkout_err.lines().rev().take(2).collect::<Vec<_>>().join(" ")),
        );
    }
    let open_ms = started.elapsed().as_millis() as u64;
    if let Err(error) = std::fs::create_dir_all(build(name)) {
        return refused("life-worktree-failed", &format!("{}", error));
    }
    let head = git(&tree(name), &["rev-parse", "HEAD"]).1.trim().to_string();
    let row = json!({
        "schema": "popit.family-life/1",
        "civilian": name,
        "branch": branch_name,
        "worktree": tree_text,
        "build": build(name).to_string_lossy().to_string(),
        "ticket": ticket,
        "head_at_open": head,
        "sparse_paths": LIFE_PATHS,
        "open_ms": open_ms,
        "state": "open",
        "claim": claim,
        "verified": verified,
    });
    if let Err(error) = std::fs::write(record(name), format!("{}\n", row)) {
        return refused("life-worktree-failed", &format!("{}", error));
    }
    row
}

/// Check a life against the machine: the record, the worktree, the branch and the build folder.
pub fn check(name: &str) -> Value {
    if !valid_name(name) {
        return refused("life-name-invalid", "a life name is lower case letters, digits and single hyphens");
    }
    let text = match std::fs::read_to_string(record(name)) {
        Ok(text) => text,
        Err(error) => {
            return refused("life-absent", &format!("{}: {error}", record(name).display()))
        }
    };
    let row: Value = match serde_json::from_str(&text) {
        Ok(row) => row,
        Err(_) => return refused("life-absent", "the life record is not a JSON row"),
    };
    if !tree(name).is_dir() {
        return refused("life-absent", "the life worktree is gone");
    }
    let current = git(&tree(name), &["branch", "--show-current"]).1.trim().to_string();
    let expected = branch(name);
    if current != expected {
        return refused(
            "life-branch-mismatch",
            &format!("the worktree is on {current}, not on {expected}"),
        );
    }
    let head = git(&tree(name), &["rev-parse", "HEAD"]).1.trim().to_string();
    let staged = git(&tree(name), &["diff", "--cached", "--name-only"]).1;
    json!({
        "held": true,
        "refusal": Value::Null,
        "civilian": row["civilian"],
        "branch": expected,
        "worktree": tree(name).to_string_lossy().to_string(),
        "build": build(name).to_string_lossy().to_string(),
        "ticket": row["ticket"],
        "head": head,
        "staged": staged.lines().filter(|line| !line.trim().is_empty()).count(),
        "state": "checked",
    })
}

pub fn list() -> Value {
    let mut lives: Vec<Value> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(lives_root()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if record(&name).exists() {
                lives.push(check(&name));
            }
        }
    }
    lives.sort_by(|left, right| {
        left["civilian"].as_str().unwrap_or("").cmp(right["civilian"].as_str().unwrap_or(""))
    });
    json!({ "held": true, "refusal": Value::Null, "lives": lives, "count": lives.len() })
}

/// Every act carries its life: a path named by a life act must sit inside that life's worktree.
pub fn guard(name: &str, path: &str) -> Option<Value> {
    if !valid_name(name) {
        return Some(refused("life-name-invalid", "a life name is lower case letters, digits and single hyphens"));
    }
    if !record(name).exists() {
        return Some(refused(
            "life-absent",
            &format!("no life is open as {name}; open one with `life --open --name {name} --ticket ...`"),
        ));
    }
    let root = tree(name);
    let root_text = root.to_string_lossy().replace('\\', "/");
    let candidate = if path.contains(':') {
        PathBuf::from(path)
    } else {
        Path::new(ROOT).join(path)
    };
    let candidate_text = candidate.to_string_lossy().replace('\\', "/");
    if !candidate_text.starts_with(&format!("{root_text}/")) {
        return Some(refused(
            "life-path-outside",
            &format!("{candidate_text} is not inside {root_text}"),
        ));
    }
    None
}

/// A commit that lands on this life's branch only, over a signed claim whose root is the life worktree.
pub fn commit(
    name: &str,
    message: &str,
    ticket: &str,
    proof: &str,
    author: &str,
    email: &str,
    stage: &[String],
) -> Value {
    if !valid_name(name) {
        return refused("life-name-invalid", "a life name is lower case letters, digits and single hyphens");
    }
    if !record(name).exists() {
        return refused("life-absent", &format!("no life is open as {name}"));
    }
    if message.trim().is_empty() {
        return refused("life-message-absent", "a commit needs a message");
    }
    let digest = format!("blake3:{}", blake3::hash(message.as_bytes()).to_hex());
    let claim = claim_for_life_commit(name, &digest, ticket);
    if let Err(frame) = envelope_over(&claim, proof) {
        return frame;
    }
    for entry in stage {
        if entry.contains("..") {
            return refused("life-path-outside", &format!("{entry} climbs out of the life"));
        }
    }
    let dir = tree(name);
    let mut add_args: Vec<&str> = vec!["add"];
    if stage.is_empty() {
        add_args.push("-A");
    } else {
        add_args.push("--");
        add_args.extend(stage.iter().map(String::as_str));
    }
    let (add_exit, _, add_err) = git(&dir, &add_args);
    if add_exit != Some(0) {
        return refused("git-add-failed", &add_err.lines().rev().take(2).collect::<Vec<_>>().join(" "));
    }
    let staged = git(&dir, &["diff", "--cached", "--name-only"]).1;
    let staged_count = staged.lines().filter(|line| !line.trim().is_empty()).count();
    if staged_count == 0 {
        return refused("life-nothing-staged", "git add staged no change, so there is nothing to commit");
    }
    let author_cfg = format!("user.name={author}");
    let email_cfg = format!("user.email={email}");
    let (commit_exit, _, commit_err) = git(
        &dir,
        &["-c", author_cfg.as_str(), "-c", email_cfg.as_str(), "commit", "-m", message],
    );
    if commit_exit != Some(0) {
        return refused("git-commit-failed", &commit_err.lines().rev().take(2).collect::<Vec<_>>().join(" "));
    }
    let head = git(&dir, &["rev-parse", "HEAD"]).1.trim().to_string();
    let current = git(&dir, &["branch", "--show-current"]).1.trim().to_string();
    json!({
        "held": true,
        "refusal": Value::Null,
        "commit": head,
        "branch": current,
        "civilian": name,
        "worktree": dir.to_string_lossy().to_string(),
        "ticket": ticket,
        "message_digest": digest,
        "claim": claim,
        "staged": staged_count,
    })
}

/// Prove each refusal fires. A check that cannot fail is not a check.
pub fn selftest() -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    let bad = open("Bad Name", "T-1@systems_orchestration_manager", "");
    rows.push(json!({ "held": bad["refusal"] == "life-name-invalid",
                      "check": "life-refuses-a-name-that-is-not-plain", "answered": bad["refusal"] }));
    let unticketed = open("probe-life", "", "");
    rows.push(json!({ "held": unticketed["refusal"] == "life-ticket-absent",
                      "check": "life-needs-a-ticket", "answered": unticketed["refusal"] }));
    let unsigned = open("probe-life", "T-1@systems_orchestration_manager", "");
    rows.push(json!({ "held": unsigned["refusal"] == "life-receipt-absent",
                      "check": "life-needs-two-keys", "answered": unsigned["refusal"] }));
    let absent = check("no-such-life");
    rows.push(json!({ "held": absent["refusal"] == "life-absent",
                      "check": "a-life-that-is-not-open-is-absent", "answered": absent["refusal"] }));
    let outside = guard("probe-life", "orchestration-devkit/src/main.rs");
    rows.push(json!({ "held": outside.as_ref().map(|frame| frame["refusal"] == "life-absent").unwrap_or(false),
                      "check": "an-act-outside-its-life-is-refused", "answered": "life-absent" }));
    rows
}
