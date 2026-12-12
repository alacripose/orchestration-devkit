//! The temp-path guard: a family act never runs in a temp folder.
//!
//! ## Why this is a refusal and not a warning
//!
//! Two registers carry the damage. `logs/authority/2026-12-08-work-in-a-temp-directory-on-c.jsonl`
//! records that acts were written to `C:/Users/ala/AppData/Local/Temp` because the kit had no command
//! for recording, reading or running. `logs/authority/2026-12-12-evidence-kept-in-temp-destroyed.jsonl`
//! records a frame and four helper scripts destroyed under `F:/Temp/basement-0008` when that folder was
//! denied. A temp folder is a place where the work disappears, so an act that starts there is refused
//! before it opens a file.
//!
//! ## Where the guard sits
//!
//! It sits inside `act::inside`, which every act calls before it touches the disk: a read, a write, a
//! listing, a search, a removal, a script and every path-shaped argument of a run. One check covers all
//! of them, so no act can be added later that walks past it. The ratchet's write window carries the same
//! name, so `write` and `prove-write` refuse a temp target with the same code.
//!
//! ## What is not refused
//!
//! Two places are sanctioned and stay usable: `probes/build/tmp` inside this office, which is where the
//! compiler door already points `TMP` and `TEMP`, and any `target/` directory, which is a build output
//! rather than a temp workspace. Refusing those would stop a build, and a guard that breaks the build is
//! a guard that gets removed.
use serde_json::{json, Value};
use std::path::Path;

/// The register the guard enforces, for a refusal to quote.
pub const REGISTER: &str = "logs/authority/2026-12-08-work-in-a-temp-directory-on-c.jsonl";

/// The refusal name, in one place, so the acts and the ratchet cannot drift.
pub const REFUSAL: &str = "temp-path-refused";

/// A root a family process must never write into, and why it is a temp root.
pub const ROOTS: [(&str, &str); 4] = [
    ("f:/temp", "the user's TEMP is redirected here by HKCU\\Environment"),
    ("c:/users/ala/appdata/local/temp", "the Windows default TEMP for this user"),
    ("c:/windows/temp", "the Windows system TEMP shared with every service"),
    ("/tmp", "the WSL carrier's /tmp"),
];

/// A place the family may use, named rather than inferred.
fn sanctioned(text: &str) -> bool {
    text.starts_with("f:/documents/systems_orchestration_manager/probes/build/tmp")
        || text.contains("/target/")
        || text.ends_with("/target")
}

/// The root a path sits in, when it sits in one the family must not use.
///
/// A component test as well as a root test, because a project can hold its own `tmp`, `.tmp`,
/// `scratch`, `cache` or `.pytest_cache` folder and those are temp folders by the same rule.
pub fn root_matched(path: &str) -> Option<&'static str> {
    let text = path.replace('\\', "/").to_lowercase();
    let text = text.trim_end_matches('/');
    if sanctioned(text) {
        return None;
    }
    for (root, _) in ROOTS.iter() {
        let root: &'static str = *root;
        let trimmed = root.trim_end_matches('/');
        if text == trimmed || text.starts_with(&format!("{trimmed}/")) {
            return Some(root);
        }
    }
    // The component names are returned as literals, not as slices of `text`: a refusal outlives the
    // buffer it was measured against, and a slice of it cannot.
    for part in text.split('/') {
        let named: Option<&'static str> = match part {
            "tmp" => Some("tmp"),
            ".tmp" => Some(".tmp"),
            "temp" => Some("temp"),
            "scratch" => Some("scratch"),
            ".pytest_cache" => Some(".pytest_cache"),
            "tmpdir" => Some("tmpdir"),
            _ => None,
        };
        if named.is_some() {
            return named;
        }
    }
    None
}

/// The message an agent sees. It names the rule, the register and the place to write instead.
pub fn message(path: &str) -> String {
    let root = root_matched(path).unwrap_or("a temp folder");
    format!(
        "{path} is in the temp folder {root}. A family act never runs in a temp folder: \
         evidence and scratch go inside the declared project that owns the work, never in a temp \
         folder. Rule no-temp-and-no-c, register {REGISTER}, refusal {REFUSAL}."
    )
}

/// The refusal an act returns, or `None` when the path is not a temp path.
pub fn refusal(path: &str) -> Option<Value> {
    let root = root_matched(path)?;
    Some(json!({
        "held": false,
        "refusal": REFUSAL,
        "path": path,
        "temp_root": root,
        "register": REGISTER,
        "rule": "no-temp-and-no-c",
        "detail": message(path),
        "write_instead": "the declared project that owns the work, for example F:/Documents/systems_orchestration_manager/probes/build/tmp for scratch",
    }))
}

/// The SIDs the deny holds for: Everyone and Authenticated Users.
///
/// SYSTEM and Administrators keep their rights on purpose. `C:/Windows/Temp` is written by services as
/// SYSTEM, and a deny on SYSTEM there stops Windows rather than a family process. The user is a member of
/// Authenticated Users, so the deny holds for the account every family process runs as, and for the
/// elevated context the door is started from.
pub const DENY: [&str; 2] = ["*S-1-1-0", "*S-1-5-11"];

/// The rights a deny takes away: create a file, append to one, and create a subfolder.
pub const RIGHTS: &str = "(OI)(CI)(WD,AD)";

/// One `icacls` argument list, built here rather than typed into a shell, so the act is a typed act and
/// there is no command string for another layer to rewrite.
pub fn deny_args(path: &str) -> Vec<String> {
    let mut args: Vec<String> = vec![path.to_string()];
    for sid in DENY.iter() {
        args.push("/deny".to_string());
        args.push(format!("{sid}:{RIGHTS}"));
    }
    args
}

/// Read one folder's ACL, as its own act, so a lock is proved by reading it back.
pub fn acl(path: &str) -> (i32, String, String) {
    match std::process::Command::new("icacls").arg(path).output() {
        Ok(done) => (
            done.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&done.stdout).to_string(),
            String::from_utf8_lossy(&done.stderr).to_string(),
        ),
        Err(error) => (-1, String::new(), format!("icacls-failed: {error}")),
    }
}

/// Set the deny, then read the ACL back, and answer with both.
pub fn lock(path: &str, ticket: &str) -> Value {
    if ticket.trim().is_empty() {
        return json!({ "held": false, "refusal": "temp-lock-not-ticketed",
                       "detail": "a permission change is an act and needs a ticket" });
    }
    if root_matched(path).is_none() {
        return json!({ "held": false, "refusal": "temp-lock-not-a-temp-root",
                       "path": path,
                       "detail": "this route locks a temp root only; it will not touch any other folder" });
    }
    let before = acl(path);
    let args = deny_args(path);
    let command = std::process::Command::new("icacls").args(&args).output();
    let (exit, stdout, stderr) = match command {
        Ok(done) => (
            done.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&done.stdout).to_string(),
            String::from_utf8_lossy(&done.stderr).to_string(),
        ),
        Err(error) => (-1, String::new(), format!("icacls-failed: {error}")),
    };
    let after = acl(path);
    let probe = Path::new(path).join("merrow-lock-probe.txt");
    let write_attempt = std::fs::write(&probe, b"x");
    let (write_refused, write_detail) = match write_attempt {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            (false, "the write succeeded, so the deny did not hold".to_string())
        }
        Err(error) => (true, format!("{error}")),
    };
    let held = exit == 0 && write_refused;
    let digest = |text: &str| format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex());
    json!({
        "held": held,
        "refusal": if held { Value::Null } else { json!("temp-lock-did-not-hold") },
        "path": path,
        "command": std::iter::once("icacls".to_string()).chain(args.iter().cloned()).collect::<Vec<String>>(),
        "exit": exit,
        "stdout": stdout,
        "stderr": stderr,
        "stdout_digest": digest(&stdout),
        "acl_before": before.1,
        "acl_before_digest": digest(&before.1),
        "acl_after_digest": digest(&after.1),
        "write_refused": write_refused,
        "write_error": write_detail,
        "register": REGISTER,
        "ticket": ticket,
    })
}

/// Prove the guard refuses and admits the right paths. A check that cannot fail is not a check.
pub fn selftest_rows() -> Vec<(bool, String)> {
    let mut rows: Vec<(bool, String)> = Vec::new();
    let refuses = |path: &str| refusal(path).map(|frame| {
        frame["refusal"].as_str().unwrap_or("") == REFUSAL
    }).unwrap_or(false);
    rows.push((refuses("F:/Temp/baseline.tmp"), format!("F:/Temp is refused as {REFUSAL}")));
    rows.push((refuses("C:/Users/ala/AppData/Local/Temp/x.txt"), "the Windows TEMP is refused".into()));
    rows.push((refuses("C:/Windows/Temp/x.txt"), "the system TEMP is refused".into()));
    rows.push((refuses("F:/Documents/systems_orchestration_manager/probes/civ/tmp/x.json"),
               "a per-project tmp is refused".into()));
    rows.push((refusal("F:/Documents/systems_orchestration_manager/probes/build/tmp/x.json").is_none(),
               "probes/build/tmp, the sanctioned scratch, is admitted".into()));
    rows.push((refusal("F:/Documents/systems_orchestration_manager/orchestration-devkit/target/release/x.dll").is_none(),
               "a target directory is admitted".into()));
    rows.push((refusal("F:/Documents/systems_orchestration_manager/probes/temp-lock/report.json").is_none(),
               "a file whose name contains temp but is not a temp folder is admitted".into()));
    rows.push((message("F:/Temp/x").contains("never runs in a temp folder")
               && message("F:/Temp/x").contains("no-temp-and-no-c"),
               "the message names the rule and the register".into()));
    rows.push((deny_args("C:/Windows/Temp").contains(&"*S-1-5-11:(OI)(CI)(WD,AD)".to_string()),
               "the deny names Authenticated Users and the create rights".into()));
    rows
}
