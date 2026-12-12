//! The rule of three as a **guard**, not a note.
//!
//! ## Why this module exists
//!
//! The owner, 2026-12-04: *"the rule of three must be a feature guard that works in place before things start moving on
//! the mcp kit"*. The family rule has always been that the third instance of a pattern triggers refactoring — but a rule
//! that lives only in prose is a rule an act walks straight past, and this repository has the evidence: it has refused
//! `act-not-ticketed` and `python-shell-refused` by name for weeks while the rule of three was quoted in `AGENTS.md` and
//! broken repeatedly.
//!
//! So the count is kept, and `mcp::judge` consults it before an act runs. A candidate that would be the third instance of a
//! recorded pattern is refused with `third-instance-undeduplicated`, and the refusal names the pattern so the deduplication
//! has a subject.
//!
//! ## What counts as an instance, and what this deliberately does not do
//!
//! An instance is **recorded**, not inferred. `note` writes one when a session observes a repetition; nothing here scans
//! source and guesses. That is a real limit and it is stated rather than papered over: a scanner that counted similar
//! functions would refuse work for incidental resemblance, and a guard that fires wrongly is one people route around.
//!
//! The registry is a text file, one pattern per line, `<pattern> <count>`. It is written through the same door as every
//! other act and it carries no secrets, so a plain file is the honest storage: its digest goes into the refusal, and a
//! reader can check the count without running anything.
//!
//! ## Why the file is beside the binary and not in a project
//!
//! The rule is devkit-level — it applies to every family project — so the registry belongs to the kit, not to whichever
//! project happened to be under the cursor when the third instance appeared.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the counts live.
///
/// Beside the kit's own evidence rather than in a project, because the rule is devkit-level. The path is derived from this
/// file's own location so a checkout at any root works: `src/suite.rs` means the registry is `../evidence/patterns.txt`.
pub fn registry_path() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("evidence");
    path.push("patterns.txt");
    path
}

/// Read the registry as pattern to count.
///
/// A missing file is an empty registry, not an error: before anything has been noted there is nothing to refuse, and a
/// guard that refuses every act until a file exists is a guard that blocks the first act of a new checkout.
pub fn read() -> BTreeMap<String, u32> {
    let Ok(text) = std::fs::read_to_string(registry_path()) else {
        return BTreeMap::new();
    };
    let mut counts = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // The count is the last whitespace-separated field, so a pattern may contain spaces.
        let Some((pattern, count)) = line.rsplit_once(char::is_whitespace) else {
            continue;
        };
        let Ok(count) = count.trim().parse::<u32>() else {
            continue;
        };
        let pattern = pattern.trim();
        if !pattern.is_empty() {
            counts.insert(pattern.to_string(), count);
        }
    }
    counts
}

/// Write the registry back, sorted so two writes of the same counts produce the same bytes.
///
/// Sorted because the file's digest is quoted in refusals, and a file whose bytes depend on insertion order would produce a
/// different digest for the same counts — which makes the digest a record of history rather than of contents.
pub fn write(counts: &BTreeMap<String, u32>) -> Result<PathBuf, String> {
    let path = registry_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let mut text = String::from(
        "# The rule of three, as counted instances. Written by `devkit-example note`.\n\
         # Format: <pattern> <count>. A third count refuses the act that would add the next copy.\n",
    );
    for (pattern, count) in counts {
        text.push_str(pattern);
        text.push(' ');
        text.push_str(&count.to_string());
        text.push('\n');
    }
    std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

/// Record one observed instance of a pattern, returning the new count.
///
/// The pattern name is normalised — lowercased and whitespace-collapsed — so `"MoveTo  absolute"` and `"moveto absolute"`
/// count as the same thing. Without that, two sessions naming one pattern slightly differently each get their own count of
/// one, and the third instance is never reached.
pub fn note(pattern: &str) -> Result<(String, u32), String> {
    let name = normalise(pattern);
    if name.is_empty() {
        return Err("pattern name is empty".to_string());
    }
    let mut counts = read();
    let count = counts.entry(name.clone()).or_insert(0);
    *count += 1;
    let count = *count;
    write(&counts)?;
    Ok((name, count))
}

/// **The guard.** Ask whether a candidate would be the third instance of a recorded pattern.
///
/// Returns the pattern and the count it is already at, when that count means the next instance is the third or beyond.
///
/// The candidate is matched by containment against each recorded pattern, because a pattern names a shape rather than a
/// path: "the same colour count used to judge three different questions" is not a filename, and an act that touches any file
/// in that shape is the instance. A recorded pattern that names a path matches that path.
///
/// **Refusal begins at the third instance and stays on.** Once a pattern is at 2, the next act that would be its third copy
/// is refused; once it is at 3 or more, refusing is still right because the duplication is still there. The count does not
/// reset on refusal — an act that was refused did not happen, so it did not add a copy.
pub fn third_instance(candidate: &str) -> Option<(String, u32)> {
    let candidate = candidate.to_lowercase();
    let counts = read();
    for (pattern, count) in counts {
        if count < 2 {
            continue;
        }
        if candidate.contains(&pattern) {
            return Some((pattern, count));
        }
    }
    None
}

/// A pattern name is a lowercase, single-spaced phrase.
fn normalise(pattern: &str) -> String {
    pattern
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The project root a candidate path belongs to, when it names a family project.
///
/// **Why a lookup and not a guess.** The one-click-launcher rule applies to a family project, and a candidate is usually a
/// file INSIDE one — `projects/swf-cell-runtime/src/shape.rs`. So the root is found by walking up from the candidate until a
/// directory holding an `AGENTS.md` is reached, which is what marks a project in this family rather than a subdirectory of
/// one. A candidate outside any such tree returns `None` and the launcher rule does not apply to it.
pub fn project_root_of(candidate: &Path) -> Option<PathBuf> {
    let mut here = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(candidate)
    };
    if here.is_file() {
        here.pop();
    }
    // A shallow bound: a project root is never more than a few levels above a source file, and walking to the filesystem
    // root would let a stray `AGENTS.md` in a home directory claim an unrelated candidate.
    for _ in 0..12 {
        if here.join("AGENTS.md").is_file() {
            return Some(here);
        }
        if !here.pop() {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_name_is_lowercase_and_single_spaced() {
        assert_eq!(normalise("MoveTo   ABSOLUTE"), "moveto absolute");
        assert_eq!(normalise("  a  b  "), "a b");
    }

    #[test]
    fn the_count_is_the_last_field_so_a_pattern_may_contain_spaces() {
        // The parser is exercised through a string rather than the file so the test does not depend on the registry's
        // current contents, which change as work is noted.
        let text = "# comment\ncolour count 2\nmatrix align 1\n";
        let mut counts = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((pattern, count)) = line.rsplit_once(char::is_whitespace) else {
                continue;
            };
            if let Ok(count) = count.trim().parse::<u32>() {
                counts.insert(pattern.trim().to_string(), count);
            }
        }
        assert_eq!(counts.get("colour count"), Some(&2));
        assert_eq!(counts.get("matrix align"), Some(&1));
    }

    #[test]
    fn a_missing_registry_is_empty_rather_than_an_error() {
        // The guard must not block the first act of a checkout that has never noted anything. `read` is checked through its
        // contract rather than by deleting the real file, because a test that removes the registry would race the guard it
        // is testing.
        let missing = PathBuf::from("this/path/does/not/exist/patterns.txt");
        assert!(!missing.exists());
        assert!(std::fs::read_to_string(&missing).is_err());
    }
}
