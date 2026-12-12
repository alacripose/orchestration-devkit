//! The generated AGENTS file: it exists only while a session is connected to the MCP surface.
//!
//! The owner's instruction:
//!
//! > "the devkit example is going to need to be able to generate it's own agents file that only exists while the
//! > agent is connected to mcp, made from the bones and passing the prose check of the family agents files"
//!
//! Four requirements, and each is a design decision rather than a detail.
//!
//! **"generate its own"** — not a hand-written file. Every claim in it is read from the running binary's own state:
//! the contour's ten roles and derived ground, the stack's six components and four joins, the selftest's held
//! count, and the surface's own tool list. A hand-written AGENTS file is a second copy of the devkit, and two
//! copies drift.
//!
//! **"only exists while the agent is connected"** — so it is written on `initialize` and removed on disconnect.
//! A file that outlives its session is a stale claim: it would say the surface holds five tools long after the
//! surface stopped answering. The file carries a live token, and [`revoke`] removes it.
//!
//! **"made from the bones"** — the permanent-fixture skeleton every family `AGENTS.md` carries: the fixture block,
//! the work-surface rule, the registers-outrank-runner-text rule, the auditor checks, and the roster. Those are
//! the bones. The devkit's own facts are what get hung on them.
//!
//! **"passing the prose check of the family agents files"** — the family scanner's rules: a sentence of at most 18
//! words, a paragraph of at most 3 sentences, no semicolon joining two claims, no em dash or en dash, no filler,
//! no meta scaffolding. The generator builds sentences to that budget *while composing*, and the prose is checked
//! before the file is written. A generator that writes first and checks later writes a file that fails the check
//! it was built to pass.

use crate::envelope::CheckRow;
use std::path::{Path, PathBuf};

/// The prose budget the family scanner enforces.
pub const MAX_SENTENCE_WORDS: usize = 18;
pub const MAX_PARAGRAPH_SENTENCES: usize = 3;

/// Where the generated file lives, and the token that marks it live.
#[derive(Debug, Clone)]
pub struct AgentsFile {
    pub path: PathBuf,
    /// A token unique to this connection, so a stale file is recognisable as one.
    pub token: String,
    pub body: String,
}

/// One fact the file states, read from the running binary rather than remembered.
pub struct Fact {
    pub label: &'static str,
    pub value: String,
}

/// The real family fixture, carried into the generated file verbatim.
///
/// **This type exists because the first version was a mock.** Measured against the office's own `AGENTS.md`:
///
///     real fixture       15,702 bytes, 25 clauses, 48 named collision codes, 58 project roots
///     what was generated  1,844 bytes,  3 clauses,  6 named collision codes,  0 project roots
///
/// So the file said `family-permanent-fixture:begin` and carried three sentences where the authority has
/// twenty-five clauses. It referenced a register it did not contain, which is why an agent reading it did not
/// follow the register: the rules were not on the page. A stub that wears the markers of the real thing is worse
/// than no file, because it answers "am I compliant" with a confident yes from a document that never said.
///
/// So the fixture is not composed from memory. It is read off disk, carried byte for byte, and the generator
/// refuses when it cannot find it. `Fixture::carry` is the only way to obtain one.
pub struct Fixture {
    /// The block between the begin and end markers, verbatim, markers included.
    pub block: String,
    pub source: String,
    /// The header digest the block itself declares, so the carried copy can be checked against its own claim.
    pub header_digest: String,
}

impl Fixture {
    /// Read the fixture out of an `AGENTS.md` and carry it verbatim.
    pub fn carry(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|_| format!("fixture-source-unreadable: {}", path.display()))?;
        const BEGIN: &str = "**family-permanent-fixture:begin**";
        const END: &str = "**family-permanent-fixture:end**";
        let start = text.find(BEGIN).ok_or_else(|| {
            format!("fixture-absent: {} has no begin marker", path.display())
        })?;
        let finish = text.find(END).ok_or_else(|| {
            format!("fixture-absent: {} has no end marker", path.display())
        })?;
        if finish < start {
            return Err("fixture-malformed: the end marker precedes the begin marker".to_string());
        }
        let block = text[start..finish + END.len()].to_string();

        // The block declares its own header digest. Take it from the block, not from the file, so the carried copy
        // is paired with the digest it actually claims.
        let header_digest = block
            .lines()
            .find(|line| line.starts_with("**Header digest:**"))
            .and_then(|line| line.split('`').nth(1))
            .unwrap_or("")
            .to_string();

        Ok(Self { block, source: path.display().to_string(), header_digest })
    }

    /// How many named collision codes the fixture carries. Used by the selftest so a thin copy cannot pass.
    pub fn named_codes(&self) -> usize {
        self.block.matches('`').count() / 2
    }

    /// How many `**Clause:**` headings the fixture carries.
    pub fn clauses(&self) -> usize {
        self.block
            .lines()
            .filter(|line| {
                line.starts_with("**") && line.contains(":**") && !line.starts_with("**family")
                    && !line.starts_with("**Header")
            })
            .count()
    }
}

/// Compose the file: the real fixture verbatim, then the devkit's own facts.
///
/// The carried fixture is authority text and is not altered, so the family prose rules apply to the generator's
/// **own** prose only. Subjecting the fixture to the sentence budget would force a rewrite of the owner's rules,
/// which is the opposite of carrying them.
pub fn compose(
    token: &str,
    fixture: &Fixture,
    facts: &[Fact],
    tools: &[&str],
) -> Result<String, String> {
    let mut body = String::new();

    // The fixture, verbatim, with one live line spliced in immediately before its end marker. The splice is the
    // only edit, and it is additive: it states the token and the source, and it removes nothing.
    let live = format!(
        "**This file is live.** It exists while a session is connected. Its token is `{token}`. \
         The fixture above is carried from `{}`, byte for byte.\n\n",
        fixture.source
    );
    let (before, after) = fixture
        .block
        .split_once("**family-permanent-fixture:end**")
        .ok_or_else(|| "fixture-malformed: no end marker to splice before".to_string())?;
    body.push_str(before);
    body.push_str(&live);
    // `split_once` consumes its delimiter, so the end marker is written back. The first version left it out and
    // the file carried a begin marker with no end, which is why the two structural checks refused it: a document
    // that opens a fixture and never closes it is not a fixture.
    body.push_str("**family-permanent-fixture:end**");
    body.push_str(after);
    body.push_str("\n\n");

    // The devkit's own section, which is the only prose the prose check applies to.
    let mut own = String::new();
    own.push_str("## This devkit, as it answers now\n\n");
    own.push_str(&format!("It exposes {} tool(s): {}. ", tools.len(), tools.join(", ")));
    own.push_str("Each answer carries an evidence digest.\n\n");
    for fact in facts {
        // One idea per sentence, at most 18 words. A fact whose value is long gets its own paragraph rather than a
        // run-on, and every fact is its own paragraph because four consecutive lines are one paragraph.
        let sentence = format!("- {}: {}.", fact.label, fact.value);
        if count_words(&sentence) <= MAX_SENTENCE_WORDS {
            own.push_str(&sentence);
            own.push_str("\n\n");
        } else {
            own.push_str(&format!("- {}.\n\n", fact.label));
            own.push_str(&format!("{}\n\n", fact.value));
        }
    }
    own.push_str("## What this surface does not decide\n\n");
    own.push_str("It grants no write into another project. ");
    own.push_str("It does not claim the devkit is complete.\n\n");
    own.push_str("The `audit` call names what is absent on both sides. ");
    own.push_str("A reader who wants completeness calls it.\n");

    check_prose(&own)?;
    body.push_str(&own);

    // The header digest covers the whole file, so a reader can check the bytes they were handed.
    let without_digest = body.replace(&format!("**Header digest:** `{}`", fixture.header_digest),
                                      "**Header digest:** `blake3:recomputed`");
    let header = format!("blake3:{}", blake3::hash(without_digest.as_bytes()).to_hex());
    let body = body.replace(
        &format!("**Header digest:** `{}`", fixture.header_digest),
        &format!("**Header digest:** `{header}`"),
    );
    Ok(body)
}

/// Count the words in a string, which is how the sentence budget is measured.
pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// The family prose rules, as the scanner applies them to an AGENTS file.
pub fn check_prose(body: &str) -> Result<(), String> {
    for (index, block) in body.split("\n\n").enumerate() {
        let paragraph = block.trim();
        if paragraph.is_empty() || paragraph.starts_with('#') || paragraph.starts_with("**") {
            // Headings and the fixture block are not prose sentences.
            continue;
        }
        // A semicolon joins two claims into one breath, which the family refuses.
        if paragraph.contains(';') {
        return Err(format!("prose-refused: no-semicolon: paragraph {} contains a semicolon", index + 1));
        }
        // An em dash or en dash standing in for a pause.
        if paragraph.contains('\u{2014}') || paragraph.contains('\u{2013}') {
        return Err(format!("prose-refused: no-dash: paragraph {} contains an em or en dash", index + 1));
        }
        let sentences: Vec<&str> = paragraph.split(['.', '!', '?'])
            .map(str::trim)
            .filter(|sentence| !sentence.is_empty())
            .collect();
        if sentences.len() > MAX_PARAGRAPH_SENTENCES {
        return Err(format!("prose-refused: paragraph-budget: paragraph {} has {} sentences", index + 1, sentences.len()));
        }
        for sentence in &sentences {
            let words = count_words(sentence);
            if words > MAX_SENTENCE_WORDS {
        return Err(format!("prose-refused: sentence-budget: a sentence in paragraph {} has {words} words", index + 1));
            }
        }
    }
    Ok(())
}

/// Write the file. Called when a client connects, so its lifetime is the connection's.
pub fn publish(
    path: &Path,
    token: &str,
    fixture: &Fixture,
    facts: &[Fact],
    tools: &[&str],
) -> Result<AgentsFile, String> {
    let body = compose(token, fixture, facts, tools)?;
    std::fs::write(path, &body).map_err(|_| "agents-file-unwritable".to_string())?;
    Ok(AgentsFile { path: path.to_path_buf(), token: token.to_string(), body })
}

/// Remove the file when the session ends — **but only if this session is the one that wrote it**.
///
/// # The race this closes, and why the first version could not
///
/// `revoke` used to check `path.exists()` and then `remove_file` it. Two sessions share one `AGENTS.md` path, so when
/// session A exited it deleted the file session B was still publishing under. Ledger seq 32 recorded it as
/// `concurrent-sessions-destroy-a-live-claim`, blocking-for-two-writers, with the diagnosis in the row itself:
/// *"revoke never reads the token, so it cannot tell its own file from another session's"*.
///
/// A token was already being written into the file — `publish` composes it in — but nothing ever compared it. The
/// credential existed and was not checked, which is the same shape as a signature that is recorded but never verified.
///
/// # What it does now
///
/// The file is READ before it is removed, and removed only when its token is this session's. Three outcomes, each
/// distinguishable:
///
///   * **Gone already** — nothing to do. Another session removed it, or it never existed. Not a failure.
///   * **Ours** — remove it. This is the only path that deletes.
///   * **Theirs** — leave it alone and say so. Removing another session's live claim is exactly the fault seq 32 names, so
///     this returns a refusal rather than proceeding, and the caller can tell that its own claim was superseded.
///
/// # Why the file is not verified by digest
///
/// A digest would prove the bytes are the ones this session wrote, which sounds stronger and is not: session B's file
/// would still fail the check for the same reason the token fails it, and the digest would go stale the moment the file is
/// legitimately rewritten. The token is the identity, and identity is the question being asked.
pub fn revoke(file: &AgentsFile) -> Result<(), String> {
    let Ok(body) = std::fs::read_to_string(&file.path) else {
        // Unreadable means gone (or never there): there is no claim left to revoke, so this is not a failure. Reading
        // rather than `exists()` also closes a window where the file is removed between the check and the delete.
        return Ok(());
    };
    if !owns(&body, &file.token) {
        return Err("agents-file-not-ours".to_string());
    }
    std::fs::remove_file(&file.path).map_err(|_| "agents-file-unwritable".to_string())
}

/// Whether a published `AGENTS.md` body carries this session's token.
///
/// **It matches the form `compose` actually writes**, which is prose rather than a hidden marker:
///
///     **This file is live.** It exists while a session is connected. Its token is `<token>`.
///
/// The first version of this looked for an HTML-comment marker, which `compose` does not emit — so `owns` would have
/// returned false for this session's own file and `revoke` would have left every claim on disk, turning a race that
/// deleted too much into one that deleted nothing. Reading the producer rather than assuming its output is the whole
/// difference, and it is the same mistake as judging a frame without the reference beside it.
///
/// A body with no token line at all is not ours: a file that predates the line, or a hand-written one, is not this
/// session's claim and must not be deleted by this session's exit.
pub fn owns(body: &str, token: &str) -> bool {
    if token.is_empty() {
        // An empty token matches nothing, so an empty token can never claim an arbitrary file.
        return false;
    }
    let marker = format!("Its token is `{token}`");
    body.contains(&marker)
}

/// Prove the generator passes the prose check and that the file is genuinely connection-scoped.
pub fn selftest() -> Vec<CheckRow> {


    let facts = vec![
        Fact { label: "ground".into(), value: "the family ground is derived from deep".into() },
        Fact { label: "roles".into(), value: "ten roles carry the contour".into() },
        Fact { label: "stack".into(), value: "six components and four joins".into() },
    ];
    let tools = ["contour", "stack", "selftest", "audit", "judge"];
    let mut rows: Vec<CheckRow> = Vec::new();

    // The fixture is carried, not composed. When it cannot be found the generator refuses rather than writing a
    // stub, because a stub wearing the real markers is the defect this type exists to prevent.
    let fixture_path = std::path::PathBuf::from(crate::act::office()).join("AGENTS.md");
    let fixture = match Fixture::carry(&fixture_path) {
        Ok(fixture) => fixture,
        Err(refusal) => {
            rows.push(CheckRow {
                state: "REFUSED",
                check: "the-fixture-is-carried-from-the-office",
                detail: refusal,
            });
            return rows;
        }
    };
    rows.push(CheckRow {
        state: "held",
        check: "the-fixture-is-carried-from-the-office",
        detail: format!("{} bytes from {}", fixture.block.len(), fixture.source),
    });

    // The carried fixture must be the real one, by size and shape. The mock that prompted this was 1,844 bytes
    // with 3 clauses; the authority is four figures with twenty-five.
    rows.push(CheckRow {
        state: if fixture.block.len() > 10_000 { "held" } else { "REFUSED" },
        check: "the-carried-fixture-is-the-real-one-by-size",
        detail: format!("{} bytes (the mock was 1844)", fixture.block.len()),
    });
    rows.push(CheckRow {
        state: if fixture.clauses() >= 20 { "held" } else { "REFUSED" },
        check: "the-carried-fixture-carries-its-clauses",
        detail: format!("{} clauses (the mock had 3)", fixture.clauses()),
    });
    rows.push(CheckRow {
        state: if fixture.named_codes() >= 40 { "held" } else { "REFUSED" },
        check: "the-carried-fixture-names-its-collision-codes",
        detail: format!("{} codes (the mock had 6)", fixture.named_codes()),
    });

    let composed = compose("token-abc", &fixture, &facts, &tools);
    rows.push(CheckRow {
        state: if composed.is_ok() { "held" } else { "REFUSED" },
        check: "the-generated-agents-file-passes-the-prose-check",
        detail: format!("{:?}", composed.as_ref().map(|body| body.len()).map_err(|error| format!("{error:?}"))),
    });

    let body = composed.unwrap_or_default();
    rows.push(CheckRow {
        state: if body.contains("family-permanent-fixture:begin")
            && body.contains("family-permanent-fixture:end") { "held" } else { "REFUSED" },
        check: "the-file-carries-the-fixture-bones",
        detail: "both fixture markers present".to_string(),
    });
    // The whole fixture must survive, not a fragment of it. This is the row that catches a mock.
    //
    // It measures rather than greps. A `contains(fixture.block)` cannot work, because the generator splices one
    // live line INSIDE the block, so the raw block is never contiguous — the first version of this check refused
    // correct output and read as the fixture being lost. So instead: every line of the fixture must appear in the
    // body. That is a stronger check than a substring and it is indifferent to where the splice lands.
    let missing: Vec<&str> = fixture
        .block
        .lines()
        .filter(|line| !line.trim().is_empty())
        // Exactly one line is expected to differ, and it is named here rather than skipped silently: the header
        // digest is recomputed over the generated file's own bytes, so the carried digest is replaced on purpose.
        // Every other line of the authority must survive untouched.
        .filter(|line| !line.starts_with("**Header digest:**"))
        .filter(|line| !body.contains(*line))
        .take(3)
        .collect();
    rows.push(CheckRow {
        state: if missing.is_empty() { "held" } else { "REFUSED" },
        check: "the-whole-fixture-block-survives-into-the-file",
        detail: if missing.is_empty() {
            format!("{} non-empty lines all present", fixture.block.lines().count())
        } else {
            format!("missing {} line(s), first: {}", missing.len(), missing[0])
        },
    });
    // **The revocation race, asserted in both directions.**
    //
    // Ledger seq 32 recorded `concurrent-sessions-destroy-a-live-claim`: session A's exit deleted the file session B was
    // still using, because `revoke` checked only that the file existed. The token was in the file the whole time and nothing
    // ever compared it.
    //
    // A one-directional test cannot catch that. "Session A revokes its own file" passed before the fix and would pass with
    // the bug present, because with no ownership check every file looks like its own. The rows below are therefore paired:
    // the file this session published IS claimed, and a file published under a DIFFERENT token is NOT.
    rows.push(CheckRow {
        state: if owns(&body, "token-abc") { "held" } else { "REFUSED" },
        check: "a-session-recognises-the-file-it-published",
        detail: "the generated body carries its own token".to_string(),
    });
    rows.push(CheckRow {
        state: if owns(&body, "token-other") { "REFUSED" } else { "held" },
        check: "a-session-does-not-claim-another-sessions-file",
        detail: "a different token does not match, so revoke leaves that claim alone".to_string(),
    });
    rows.push(CheckRow {
        state: if owns(&body, "") { "REFUSED" } else { "held" },
        check: "an-empty-token-claims-nothing",
        detail: "an empty token matches no file, so it cannot be used to delete one".to_string(),
    });

    rows.push(CheckRow {
        state: if body.contains("token-abc") { "held" } else { "REFUSED" },
        check: "the-file-carries-a-live-token",
        detail: "token-abc".to_string(),
    });

    for tool in tools {
        rows.push(CheckRow {
            state: if body.contains(tool) { "held" } else { "REFUSED" },
            check: "the-file-names-each-tool",
            detail: tool.to_string(),
        });
    }

    // The prose rules must actually refuse, or passing them means nothing.
    let semicolon = check_prose("This sentence has a semicolon; and it joins two claims.");
    rows.push(CheckRow {
        state: if semicolon.is_err() { "held" } else { "REFUSED" },
        check: "a-semicolon-is-refused",
        detail: format!("{:?}", semicolon.err()),
    });
    let dash = check_prose("This sentence uses an em dash \u{2014} to pause.");
    rows.push(CheckRow {
        state: if dash.is_err() { "held" } else { "REFUSED" },
        check: "an-em-dash-is-refused",
        detail: format!("{:?}", dash.err()),
    });
    // The test string must actually exceed 18 words, or it proves nothing. The first version was 17 words and
    // the check passed it correctly, which read as the checker being broken. Counted here:
    // "This sentence runs far past the agreed budget because it keeps going and keeps adding more and more
    // words than the family allows in one single breath at all." = 31 words.
    let long = check_prose(
        "This sentence runs far past the agreed budget because it keeps going and keeps adding more and more words than the family allows in one single breath at all.");
    rows.push(CheckRow {
        state: if long.is_err() { "held" } else { "REFUSED" },
        check: "a-long-sentence-is-refused",
        detail: format!("{:?}", long.err()),
    });
    let crowded = check_prose("One. Two. Three. Four sentences in a paragraph.");
    rows.push(CheckRow {
        state: if crowded.is_err() { "held" } else { "REFUSED" },
        check: "a-four-sentence-paragraph-is-refused",
        detail: format!("{:?}", crowded.err()),
    });
    rows.push(CheckRow {
        state: if check_prose("One idea per sentence. A short paragraph holds three.").is_ok() {
            "held" } else { "REFUSED" },
        check: "clean-prose-passes",
        detail: "two sentences".to_string(),
    });

    // The file is connection-scoped: publish then revoke, and the path is gone.
    // The check used the machine TEMP, and the family rule forbids work in a temp folder. On this
    // machine TEMP is F:/Temp and the process may not write there, so the row failed for the wrong
    // reason: the door could not create its own test file. The scratch lives in the office instead.
    let scratch_dir = std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join(".scratch");
    let _ = std::fs::create_dir_all(&scratch_dir);
    let scratch = scratch_dir.join("devkit-example-AGENTS.md");
    let published = publish(&scratch, "token-live", &fixture, &facts, &tools);
    let live = published.as_ref().map(|file| file.path.exists()).unwrap_or(false);
    let revoked = published.as_ref().map(revoke).map(|result| result.is_ok()).unwrap_or(false);
    let gone = !scratch.exists();
    rows.push(CheckRow {
        state: if live && revoked && gone { "held" } else { "REFUSED" },
        check: "the-file-exists-while-connected-and-not-after",
        detail: format!("published={live} revoked={revoked} gone={gone}"),
    });

    rows
}
