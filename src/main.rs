//! A signed, attested call, built the family way: one Rust binary, a gpui surface, TLS only, and the family
//! contour and CUA halo cursor in code.
//!
//! Run `devkit-example selftest` to see every refusal fire. The window opens only from `devkit-example window
//! --interactive`, and an unknown word refuses `unknown-subcommand` with exit 1 and no window.
mod act;
mod agents;
mod chat;
mod contour;
mod cursor;
mod debian;
mod debian_store;
mod desk;
mod dialog;
mod drift;
mod envelope;
mod gate;
mod cua;
mod life;
mod manifest;
mod marker;
mod mcp;
// The NV bridge readings, off unless the feature asks for them.
#[cfg(feature = "nvbridge")]
mod nvbridge;
mod pad;
mod ratchet;
mod tls;
mod page;
// The window and the movie player, off unless the feature asks for them. A headless door builds
// without a windowing library, which is what lets it build on a machine with no display.
#[cfg(feature = "surface")]
mod player;
mod stack;
mod stream;
mod sweep;
mod suite;
#[cfg(feature = "surface")]
mod surface;
mod tempguard;
mod transport;
mod world;

/// Every selftest row, so the MCP surface reports exactly what the binary's own selftest reports.
///
/// A second collector would let `selftest` and the `selftest` tool disagree, and the disagreement would be
/// invisible because both would look plausible.
/// The window a write is measured against: the ticket's own clause 17 table, read as written.
///
/// A caller's window file is admitted only when it adds nothing the ticket does not name, so a caller
/// cannot render a wider window and pass it. One bootstrap exists and is named: the write of
/// `tickets/<id>.md` itself, where the window is derived from the ticket text being written, because a
/// ticket has to come into existence before it can be read.
fn window_gate(path: &str, content: &str, ticket: &str, capability: &str, explicit: &str, tool: &str)
    -> Result<(), serde_json::Value> {
    let measured = if std::path::Path::new(path).is_absolute() {
        path.to_string()
    } else {
        format!("{}/{}", act::office(), path.trim_start_matches('/'))
    };
    let id = ratchet::ticket_id(ticket);
    let ticket_path = format!("{}/tickets/{id}.md", act::office());
    let archive_path = format!("{}/tickets/archive/{id}.md", act::office());
    let window = if measured == ticket_path && !std::path::Path::new(&ticket_path).exists() {
        ratchet::window_from_ticket_text(content).map_err(|detail| serde_json::json!({
            "held": false, "stage": "ratchet", "refusal": "ticket-window-absent",
            "field": ticket_path, "measured_against": "contract clause 17 items 5, 6 and 7",
            "detail": detail, "signatures": 0,
        }))?
    } else {
        ratchet::window_for(ticket)?
    };
    let window = if explicit.is_empty() {
        window
    } else {
        let file = ratchet::load(explicit).map_err(|code| serde_json::json!({
            "held": false, "stage": "ratchet", "refusal": "ratchet-window-unreadable",
            "detail": code, "signatures": 0,
        }))?;
        let extra = ratchet::widening(&file, &window);
        if !extra.is_empty() {
            return Err(serde_json::json!({
                "held": false, "stage": "ratchet", "refusal": "window-wider-than-ticket",
                "field": format!("tickets/{id}.md"),
                "measured_against": "contract clause 17 items 5, 6 and 7",
                "detail": format!("the window file adds {}, which ticket {id} does not name", extra.join(", ")),
                "signatures": 0,
            }));
        }
        file
    };
    let op = serde_json::json!({
        "case": "door-write", "op": "write_file", "path": measured,
        "tool": tool, "capability": capability, "payload": content,
    });
    match ratchet::measure(&window, &op) {
        None => Ok(()),
        Some(frame) => Err(frame),
    }
}

pub fn selftest_rows() -> Vec<(bool, &'static str, String)> {
    let mut rows: Vec<(bool, &'static str, String)> = Vec::new();
    for row in envelope::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in transport::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    rows.extend(contour::selftest());
    rows.extend(cursor::selftest());
    // The temp guard: every root it must refuse, the two places it must admit, and the message
    // that names the rule.
    for (held, detail) in tempguard::selftest_rows() {
        rows.push((held, "temp-guard", detail));
    }
    // The page door's contour admission rule, its fixture renderer and every pinned page in this repo.
    rows.extend(page::selftest());
    rows.extend(manifest::selftest());
    rows.extend(stack::selftest());
    rows.extend(mcp::selftest());
    #[cfg(feature = "nvbridge")]
    for row in nvbridge::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in act::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The three routes this door gained on 2026-12-11: a read of the Debian host, a removal, and the
    // desk's own render readout. Each has its negative cases here, so a route that stops refusing is a
    // failing row rather than a sentence.
    for row in act::remove_selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in debian::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in desk::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The list-shaped removal and the typed store act, added on delegated instruction: one envelope
    // over a named list, and a store write that is a document change rather than a shell.
    // The drift marker, the route this door gained on 2026-12-12. The collab route was removed the same
    // day on the owner's instruction: it signed with a copy of the bridge key instead of the family PWA.
    for row in drift::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // A life carries its own branch, worktree and build folder, so two civilians never share an index.
    // A screen act is a route with a receipt, so a driver can see the machine without a viewer.
    for row in cua::selftest() {
        let held = row["held"].as_bool().unwrap_or(false);
        let check: &'static str = Box::leak(
            row["check"].as_str().unwrap_or("cua").to_string().into_boxed_str());
        let detail = format!("answered {:?}", row["answered"].as_str().unwrap_or(""));
        rows.push((held, check, detail));
    }
    for row in life::selftest() {
        let held = row["held"].as_bool().unwrap_or(false);
        let check: &'static str = Box::leak(
            row["check"].as_str().unwrap_or("life").to_string().into_boxed_str());
        let detail = format!("answered {:?}", row["answered"].as_str().unwrap_or(""));
        rows.push((held, check, detail));
    }
    for row in act::remove_list_selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in debian_store::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The window check that now runs inside `prove_write`. A case that does not refuse is a failing row.
    for row in ratchet::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in world::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The sweep's own rules: the class data file, the sample classes it must resolve and the family path form.
    for row in sweep::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in pad::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in chat::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    for row in agents::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The streaming surface's refusals. This was missing here and in the orchestration copy, so seven refusals
    // ran nowhere while the total still looked clean at 55/55. Found while bringing this session's changes into
    // the copy; the defect was in the source of truth, not only in what was copied from it.
    for row in stream::selftest() {
        rows.push((row.state == "held", row.check, row.detail));
    }
    // The window door: one source scan and three real runs of this binary. A window on the owner's desktop is a
    // delivery fault, not a nuisance, so the check is the behaviour and not a comment.
    rows.extend(window_door_rows());
    rows
}

/// One Ed25519 seed out of a key file: 64 hex characters, the family's own key form.
///
/// The four older routes build this closure inline. A fifth copy is the third instance the rule of
/// three is about, so the new route reads the seed here and the older copies are left where they are:
/// rewriting four working arms to save three lines is churn, and it is recorded in the ticket instead.
fn signing_key(path: &str) -> Result<ed25519_dalek::SigningKey, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "key-absent".to_string())?;
    let hex = text.trim();
    if hex.len() != 64 {
        return Err("key-malformed".to_string());
    }
    let mut seed = [0u8; 32];
    for index in 0..32 {
        seed[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
            .map_err(|_| "key-malformed".to_string())?;
    }
    Ok(ed25519_dalek::SigningKey::from_bytes(&seed))
}

/// UTC now, as the family records carry it. Computed here so a record does not depend on a shell date.
pub(crate) fn utc_now_iso() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (hour, minute, second) = (rest / 3_600, (rest % 3_600) / 60, rest % 60);
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Every subcommand this binary answers, so a refusal can name the real ones.
///
/// There is no fallback that does anything. Before 2026-12-11 the last arm was `_ => surface::run()`, so
/// `devkit-example blake3 <file>` — a word the binary does not know — painted the gpui window at 1024x768 over
/// the owner's work, printed nothing and exited 0: a silent wrong answer plus a GUI. Ala, verbatim:
/// *"devkit-example's ui should never ever ever open"*. An unknown word is now `unknown-subcommand` with exit
/// 1, and the window has one verb that also needs `--interactive`.
  const VERBS: [&str; 41] = [
    "verify", "selftest", "stream", "mcp", "film", "launcher", "note", "judge", "audit", "hash",
    "envelope", "page", "record", "keygen", "prove-write", "write", "read", "list", "search", "script", "run", "lock-temp",
    "replace", "repo-check", "commit", "contour", "stack", "stills", "player", "sweep", "window", "scan",
    "debian-read", "remove", "desk", "remove-list", "debian-store", "debian-publish",
    "drift", "life", "cua",
];

/// Refuse a word this binary does not answer, by name, with the real ones, and exit non-zero.
///
/// `None` is the bare invocation. It refused to do nothing before (it opened the window); it refuses by name now.
fn refuse_unknown_subcommand(word: Option<&str>) -> ! {
    let said = match word {
        Some(word) => format!("`{word}` is not a subcommand"),
        None => "no subcommand was named".to_string(),
    };
    eprintln!("REFUSED unknown-subcommand: {said}; the subcommands are: {}", VERBS.join(", "));
    eprintln!("  the window is `devkit-example window --interactive`, and nothing else opens it");
    std::process::exit(1);
}

/// The window-door rows for `selftest`: one source scan and three real runs of this binary.
///
/// The source with comments and literals removed, so a scan reads code and not the words about the code.
///
/// It strips line and block comments (doc comments are line comments), string literals and character
/// literals. It is not a parser: a lifetime `'a` is kept, and `'x'` is only read as a character when the
/// quote closes as one, so no code is swallowed between two lifetimes.
fn code_only(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0usize;
    let at = |offset: usize| chars.get(offset).copied();
    while index < chars.len() {
        let here = chars[index];
        let next = at(index + 1);
        if here == '/' && next == Some('/') {
            while index < chars.len() && chars[index] != '\n' {
                out.push(' ');
                index += 1;
            }
        } else if here == '/' && next == Some('*') {
            let mut depth = 0usize;
            while index < chars.len() {
                if chars[index] == '/' && at(index + 1) == Some('*') {
                    depth += 1;
                    out.push_str("  ");
                    index += 2;
                } else if chars[index] == '*' && at(index + 1) == Some('/') {
                    depth = depth.saturating_sub(1);
                    out.push_str("  ");
                    index += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(if chars[index] == '\n' { '\n' } else { ' ' });
                    index += 1;
                }
            }
        } else if here == '"' {
            out.push(' ');
            index += 1;
            while index < chars.len() {
                let inside = chars[index];
                if inside == '\\' {
                    out.push_str("  ");
                    index += 2;
                    continue;
                }
                if inside == '"' || inside == '\n' {
                    out.push(if inside == '\n' { '\n' } else { ' ' });
                    index += 1;
                    break;
                }
                out.push(' ');
                index += 1;
            }
        } else if here == '\'' {
            // A character literal closes within five characters; anything else is a lifetime, kept.
            let width = (1..6)
                .take_while(|offset| at(index + offset).is_some() && at(index + offset) != Some('\n'))
                .find(|offset| at(index + offset) == Some('\''))
                .map(|offset| offset + 1);
            match width {
                Some(width) => {
                    out.extend(std::iter::repeat(' ').take(width));
                    index += width;
                }
                None => {
                    out.push(here);
                    index += 1;
                }
            }
        } else {
            out.push(here);
            index += 1;
        }
    }
    out
}

/// Every real call of `surface::run(` in the `.rs` files of one directory, in code only.
fn scan_surface_calls(root: &std::path::Path) -> (usize, Vec<String>) {
    let needle = concat!("surface::", "run(");
    let mut hits: Vec<String> = Vec::new();
    let mut scanned = 0usize;
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("rs") {
                continue;
            }
            let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("").to_string();
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            scanned += 1;
            let code = code_only(&text);
            for (index, line) in code.lines().enumerate() {
                if line.contains(needle) {
                    hits.push(format!("{name}:{}", index + 1));
                }
            }
        }
    }
    (scanned, hits)
}

/// A comment saying "the window never opens" is a rule an act walks past, so each row runs the door: an unknown
/// word, the bare invocation, and the window verb without its flag.
fn window_door_rows() -> Vec<(bool, &'static str, String)> {
    let mut rows: Vec<(bool, &'static str, String)> = Vec::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (scanned, hits) = scan_surface_calls(&root);
    rows.push((
        hits.len() == 1 && hits[0].starts_with("main.rs:"),
        "the-window-is-reached-from-one-arm-in-one-file",
        format!("{scanned} source files read; the call is at {}",
                if hits.is_empty() { "nowhere".to_string() } else { hits.join(", ") }),
    ));
    // Both directions of the scan, without touching the source: a needle in text is ignored, and a
    // second call in code is counted as two.
    let sample = concat!(
        "// surface::", "run( in a comment\n",
        "let note = \"surface::", "run( in a string\";\n",
        "fn one() { surface::", "run( }\n",
        "fn two() { surface::", "run( }\n"
    );
    let counted = code_only(sample).lines().filter(|line| line.contains(concat!("surface::", "run("))).count();
    rows.push((
        counted == 2,
        "the-window-scan-reads-code-only",
        format!("a comment and a string carrying the call are ignored; two calls in code count as {counted}"),
    ));
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            rows.push((false, "an-unknown-subcommand-is-refused-by-name", format!("self-absent: {error}")));
            return rows;
        }
    };
    let child = |args: &[&str]| -> std::process::Output {
        std::process::Command::new(&exe).args(args).output().unwrap_or_else(|error| {
            panic!("the selftest could not run its own binary: {error}")
        })
    };
    // The refusal is read from both streams. A build that moves the message from stderr to stdout
    // is still a refusal, and the row that read one stream reported an empty string as a failure of
    // the door. The exit code and the words are the contract, not the stream.
    let both = |output: &std::process::Output| -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    };
    let unknown = child(&["blake3", "README.md"]);
    let said = both(&unknown);
    rows.push((
        matches!(unknown.status.code(), Some(1) | Some(2)) && said.contains("unknown-subcommand") && said.contains("blake3"),
        "an-unknown-subcommand-is-refused-by-name",
        format!("exit {:?}, said {}", unknown.status.code(), said.lines().next().unwrap_or("")),
    ));
    let bare = child(&[]);
    let bare_said = both(&bare);
    rows.push((
        matches!(bare.status.code(), Some(1) | Some(2)) && bare_said.contains("unknown-subcommand"),
        "a-bare-invocation-is-refused-and-opens-nothing",
        format!("exit {:?}, said {}", bare.status.code(), bare_said.lines().next().unwrap_or("")),
    ));
    let window = child(&["window"]);
    let window_said = String::from_utf8_lossy(&window.stderr).to_string();
    rows.push((
        window.status.code() == Some(2) && window_said.contains("window-needs-interactive"),
        "the-window-verb-refuses-without-the-interactive-flag",
        format!("exit {:?}, stderr {}", window.status.code(), window_said.lines().next().unwrap_or("")),
    ));
    rows
}

/// Read one payload from stdin. `utf8` keeps the bytes-as-text arm and its own refusal name; `base64` decodes to
/// bytes, so a frame or any other artifact reaches the door instead of being refused and copied in beside it.
fn read_payload(encoding: &str, raw: Vec<u8>) -> Result<(String, Vec<u8>), String> {
    match encoding {
        "" | "utf8" => match String::from_utf8(raw) {
            Ok(text) => {
                let bytes = text.clone().into_bytes();
                Ok((text, bytes))
            }
            Err(_) => Err("stdin-read-failed: stream did not contain valid UTF-8".to_string()),
        },
        "base64" => {
            if raw.iter().any(|byte| *byte > 0x7f) {
                return Err("stdin-read-failed: base64 input is not ASCII".to_string());
            }
            let text = String::from_utf8_lossy(&raw).to_string();
            Ok((String::new(), decode_base64(&text)?))
        }
        other => Err(format!("encoding-unknown: {other}")),
    }
}

/// Standard base64. Whitespace is ignored, a bad character is refused by name, and a short final block is only
/// accepted when the padding says so.
fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(text.len() / 4 * 3);
    let mut block: [u8; 4] = [0; 4];
    let mut count = 0usize;
    let mut padding = 0usize;
    for character in text.bytes() {
        let value = match character {
            b'A'..=b'Z' => character - b'A',
            b'a'..=b'z' => character - b'a' + 26,
            b'0'..=b'9' => character - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err("base64-character-invalid".to_string()),
        };
        if padding > 0 {
            return Err("base64-padding-not-final".to_string());
        }
        block[count] = value;
        count += 1;
        if count == 4 {
            out.push((block[0] << 2) | (block[1] >> 4));
            out.push((block[1] << 4) | (block[2] >> 2));
            out.push((block[2] << 6) | block[3]);
            count = 0;
        }
    }
    match (count, padding) {
        (0, 0) => Ok(out),
        (2, 2) => {
            out.push((block[0] << 2) | (block[1] >> 4));
            Ok(out)
        }
        (3, 1) => {
            out.push((block[0] << 2) | (block[1] >> 4));
            out.push((block[1] << 4) | (block[2] >> 2));
            Ok(out)
        }
        _ => Err("base64-length-invalid".to_string()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // **Which devkit this is, before any act is dispatched.** A marker whose fixture digest, source
    // commit or door-binary digest does not match refuses by name, so a copy that carries these file
    // names and a changed rule cannot pass for the same devkit. The verbs that inspect a marker are
    // exempt, so a stale marker is readable rather than a lockout.
    // **An unknown word is not an act.** The marker gate refuses a stale door before any act is dispatched.
    // A word this binary does not answer is not an act, so its refusal is `unknown-subcommand` and it comes
    // before the gate. Otherwise a stale marker renames the refusal and the unknown word goes unmeasured.
    match args.first().map(String::as_str) {
        Some(word) if !VERBS.contains(&word) => refuse_unknown_subcommand(Some(word)),
        None => refuse_unknown_subcommand(None),
        _ => {}
    }

    if let Some(frame) = marker::startup_gate(&args) {
        // **A refusal says REFUSED in its own word, whatever else it carries.** The JSON frame stays, so a
        // caller keeps the code and its evidence. The first line is the word, so a reader and a selftest
        // row see the same refusal the other routes print, and a gate that fires first cannot hide it.
        eprintln!(
            "REFUSED {}: {}",
            frame["refusal"].as_str().unwrap_or("refusal-absent"),
            frame["detail"].as_str().unwrap_or("")
        );
        println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
        std::process::exit(1);
    }
    match args.first().map(String::as_str) {
        // **The verification entry point that runs where the work runs.** `build.cmd` needs MSVC and a family
        // copy step, so on this origin the invariant would otherwise depend on someone remembering to type
        // `selftest`. `verify` runs the door's pinned-page checks and every selftest row together and fails the
        // whole thing on one refusal.
        Some("verify") => {
            // A named file first. Before this, `verify` always ran the whole suite and ignored any argument, so
            // `envelope::verify_file` sat behind this arm as unreachable code and no tree receipt could be checked.
            if let Some(path) = args.get(1) {
                match envelope::verify_file(path) {
                    Ok(detail) => {
                        println!("held      envelope  {detail}");
                        std::process::exit(0);
                    }
                    Err(code) => {
                        println!("REFUSED   envelope  {code} ({path})");
                        std::process::exit(1);
                    }
                }
            }
            let pages = page::pinned_pages();
            let refused_pages = pages.iter().filter(|row| !row.0).count();
            for (held, detail) in &pages {
                println!("{:<9} page {}", if *held { "held" } else { "REFUSED" }, detail);
            }
            let rows = selftest_rows();
            // The pinned pages are printed above as pages rather than twice as rows.
            for (held, check, detail) in rows.iter().filter(|(_, check, _)| !check.contains("pinned-page")) {
                println!(
                    "{:<9} {:<34} {}",
                    if *held { "held" } else { "REFUSED" },
                    check,
                    detail
                );
            }
            let refused = rows.iter().filter(|row| !row.0).count();
            println!(
                "\n{} page(s), {refused_pages} refused; {}/{} selftest rows held{}",
                pages.len(),
                rows.len() - refused,
                rows.len(),
                if refused == 0 && refused_pages == 0 {
                    String::new()
                } else {
                    format!(", {refused} refused")
                }
            );
            std::process::exit(if refused == 0 && refused_pages == 0 { 0 } else { 1 });
        }
        Some("selftest") => {
            let rows = selftest_rows();

            for (held, check, detail) in &rows {
                println!(
                    "{:<9} {:<34} {}",
                    if *held { "held" } else { "REFUSED" },
                    check,
                    detail
                );
            }
            let refused = rows.iter().filter(|row| !row.0).count();
            println!("\n{}/{} held{}", rows.len() - refused, rows.len(),
                if refused == 0 { String::new() } else { format!(", {refused} refused") });
            std::process::exit(if refused == 0 { 0 } else { 1 });
        }
        Some("stream") => {
            // The streaming, signed, loopback surface. Port and frame TTL from the arguments, so a caller
            // chooses a free port rather than discovering a conflict.
            let port: u16 = args.get(1).and_then(|value| value.parse().ok()).unwrap_or(8741);
            let ttl: u64 = args.get(2).and_then(|value| value.parse().ok()).unwrap_or(30_000);
            if let Err(refusal) = stream::serve(port, ttl) {
                eprintln!("refused {refusal}");
                std::process::exit(2);
            }
        }
        Some("mcp") => {
            // The surface a second harness connects to. stdio, one JSON-RPC message per line, no network port:
            // no listener means nothing to reach with a bare http client and nothing to expose.
            if let Err(error) = mcp::serve() {
                eprintln!("refused mcp-stdio-failed {error}");
                std::process::exit(2);
            }
        }
        // **`film` without a server, for a corpus sweep.**
        //
        // The tool is served over the signed stream, but a sweep of every file through that stream is not measurement: the
        // first attempt used a 60-second frame TTL and took nineteen minutes, so most requests hit an expired frame and the
        // run reported "5 of 41 files show a picture" — an artefact of my own timeout, not a finding about the corpus.
        // Calling the same function directly removes the TTL from the loop rather than adding a second copy of the logic.
        Some("film") => match args.get(1) {
            Some(path) => {
                let answer = mcp::call("film", &serde_json::json!({ "file": path }));
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            None => {
                eprintln!("REFUSED swf-file-absent: `film` needs a path to a .swf");
                std::process::exit(2);
            }
        },
        // **The two devkit-level rules the owner named on 2026-12-04, reachable from the command line as well as the surface.**
        //
        // A rule that can only be asked over the signed stream is a rule an operator cannot check while working, and both of
        // these are questions a person asks in passing: "does this project have a launcher" and "how many times has this
        // pattern been seen". They call the same `mcp::call` the surface calls, so there is one implementation of each.
        Some("launcher") => match args.get(1) {
            Some(path) => {
                let answer = mcp::call("launcher", &serde_json::json!({ "project": path }));
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            None => {
                eprintln!("REFUSED project-absent: `launcher` needs a project path or a file inside one");
                std::process::exit(2);
            }
        },
        Some("note") => match args.get(1) {
            Some(pattern) => {
                let answer = mcp::call("note", &serde_json::json!({ "pattern": pattern }));
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            None => {
                eprintln!("REFUSED pattern-unnamed: `note` needs the pattern to record");
                std::process::exit(2);
            }
        },
        // **`judge` from the command line, because a gate a person cannot ask is a gate they work around.**
        //
        // The gate has lived only on the signed surface, so an operator wanting to know whether an act is allowed had to
        // open a stream. It takes the same three fields the surface takes — candidate, command, ticket — and calls the same
        // `mcp::call`, so there is exactly one implementation of the refusals and no second copy to drift.
        //
        // Usage: `devkit-example judge --candidate <path> --ticket <id>`, both optional because a bare `judge` with no
        // candidate and no ticket should refuse as `act-not-ticketed` rather than print nothing.
        Some("judge") => {
            let mut candidate = String::new();
            let mut command = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--candidate" => candidate = rest.next().cloned().unwrap_or_default(),
                    "--command" => command = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            let answer = mcp::call(
                "judge",
                &serde_json::json!({
                    "candidate": candidate,
                    "command": command,
                    "ticket": ticket,
                }),
            );
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
        }
        Some("audit") => {            // The feature-by-feature comparison, runnable without an MCP client so a reader can see it first.
            let root = args.get(1).cloned()
                .unwrap_or_else(|| act::office().into());
            let answer = mcp::call("audit", &serde_json::json!({ "orchestrator": root }));
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
        }
        // **BLAKE3, as a command, so a project can carry the family digest without reimplementing it.**
        //
        // Reads a file, or stdin when the path is `-` or absent, and prints `blake3:<64 hex>`. The basement app hashes
        // every ledger row with this, so its chain is the same digest the family records carry rather than a second
        // hash with a familiar name.
        Some("hash") => {
            let bytes = match args.get(1).map(String::as_str) {
                Some("-") | None => {
                    use std::io::Read;
                    let mut buffer = Vec::new();
                    if std::io::stdin().read_to_end(&mut buffer).is_err() {
                        eprintln!("REFUSED hash-stdin-unreadable");
                        std::process::exit(2);
                    }
                    buffer
                }
                Some(path) => match std::fs::read(path) {
                    Ok(bytes) => bytes,
                    Err(_) => {
                        eprintln!("REFUSED hash-unreadable: {path}");
                        std::process::exit(2);
                    }
                },
            };
            println!("blake3:{}", blake3::hash(&bytes).to_hex());
        }
        // **Sign a release claim twice, from two distinct key files.**
        //
        // A key file is one 64-character hex seed. Signing lives here rather than in the app so the dual signature is
        // the devkit's `envelope` code and not a second implementation that can drift.
        Some("envelope") => {
            let usage = "usage: devkit-example envelope sign <claim-file> <key-a> <key-b>";
            if args.get(1).map(String::as_str) != Some("sign") {
                eprintln!("{usage}");
                std::process::exit(2);
            }
            let claim_path = args.get(2).cloned().unwrap_or_default();
            let key_a_path = args.get(3).cloned().unwrap_or_default();
            let key_b_path = args.get(4).cloned().unwrap_or_default();
            let claim = match std::fs::read_to_string(&claim_path) {
                Ok(text) => text,
                Err(_) => {
                    eprintln!("REFUSED envelope-claim-absent: {claim_path}");
                    std::process::exit(2);
                }
            };
            let parse = |path: &str| -> Result<ed25519_dalek::SigningKey, String> {
                let text = std::fs::read_to_string(path).map_err(|_| "key-absent".to_string())?;
                let hex = text.trim();
                if hex.len() != 64 {
                    return Err("key-malformed".to_string());
                }
                let mut seed = [0u8; 32];
                for index in 0..32 {
                    seed[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                        .map_err(|_| "key-malformed".to_string())?;
                }
                Ok(ed25519_dalek::SigningKey::from_bytes(&seed))
            };
            let key_a = match parse(&key_a_path) {
                Ok(key) => key,
                Err(code) => {
                    eprintln!("REFUSED {code}: key-a");
                    std::process::exit(2);
                }
            };
            let key_b = match parse(&key_b_path) {
                Ok(key) => key,
                Err(code) => {
                    eprintln!("REFUSED {code}: key-b");
                    std::process::exit(2);
                }
            };
            let envelope = envelope::sign(&claim, &key_a, &key_b);
            println!("{}", serde_json::to_string_pretty(&envelope).unwrap_or_default());
        }
        // **A collision record, written by the kit itself.**
        //
        // Building the JSON in a shell and piping it corrupts on the first backslash, and a request file in a temp
        // directory is itself a workspace outside the office. The kit constructs the row and writes it through
        // `act::write`, so the record is an act with a digest like every other.
        // **A page rendered from pins, so a page is generated rather than authored.**
        //
        // `--check` is the ownership proof the family rule asks for: a missing output is generated, an output that
        // is not what the pins render is refused `page-not-generated`, and an output that matches is held.
        Some("page") => {
            let mut pins = String::new();
            let mut out = String::new();
            let mut page_name = String::new();
            let mut check = false;
            let mut fixture = String::new();
            // `--audit` applies the same contract to a page another writer rendered, so the rule covers family
            // pages the door did not emit.
            let mut audit = String::new();
            // With a ticket the page bytes go through `act::write`, so the page write leaves a receipt.
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--pins" => pins = rest.next().cloned().unwrap_or_default(),
                    "--out" => out = rest.next().cloned().unwrap_or_default(),
                    // A named page from a pins set: `--page sign-in` selects one entry of `pages`.
                    "--page" => page_name = rest.next().cloned().unwrap_or_default(),
                    "--check" => check = true,
                    "--audit" => audit = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    // A named fixture renders the failure the door must refuse, so the refusal can be run
                    // against real markup instead of being trusted as a branch.
                    "--fixture" => fixture = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if (pins.is_empty() || out.is_empty()) && audit.is_empty() {
                eprintln!(
                    "usage: devkit-example page --pins <json> [--page <name>] --out <html> [--check] [--fixture surface-without-contour]\n       devkit-example page --audit <html>"
                );
                std::process::exit(2);
            }
            let result = if !audit.is_empty() {
                page::audit(&audit)
            } else if !ticket.is_empty() {
                // Render through the page writer, then write the bytes through the act door. The write
                // returns the digest, and the receipt row records it.
                match page::render_from_file(&pins, &page_name, &fixture) {
                    Ok(text) => {
                        let written = act::write(&out, &text, &act::stamp(&ticket, &out));
                        let held = written["held"].as_bool() == Some(true);
                        let bytes = written["bytes"].as_u64().unwrap_or(0) as usize;
                        let digest = written["digest"].as_str().unwrap_or("").to_string();
                        if held {
                            let receipt = sweep::receipt(
                                &ticket,
                                "page",
                                serde_json::json!({ "pins": pins, "page": page_name }),
                                &out,
                                &digest,
                                bytes,
                            );
                            eprintln!("receipt {}", receipt["digest"].as_str().unwrap_or("absent"));
                        }
                        page::PageResult {
                            held,
                            refusal: if held { None } else {
                                Some(written["refusal"].as_str().unwrap_or("write-failed").to_string())
                            },
                            path: out.clone(),
                            bytes,
                            digest,
                            state: if held { "page-written-through-the-door".into() } else { "refused".into() },
                        }
                    }
                    Err(refusal) => page::PageResult {
                        held: false,
                        refusal: Some(refusal),
                        path: out.clone(),
                        bytes: 0,
                        digest: String::new(),
                        state: "refused".into(),
                    },
                }
            } else {
                page::run_with(&pins, &out, check, &fixture, &page_name)
            };
            let answer = serde_json::json!({
                "held": result.held,
                "refusal": result.refusal,
                "path": result.path,
                "bytes": result.bytes,
                "digest": result.digest,
                "state": result.state,
            });
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if !result.held {
                std::process::exit(1);
            }
        }
        Some("record") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut code = String::new();
            let mut owner = String::new();
            let mut details: Vec<String> = Vec::new();
            let mut instruction = String::new();
            let mut key_a_path = String::new();
            let mut key_b_path = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--code" => code = rest.next().cloned().unwrap_or_default(),
                    "--owner-verbatim" => owner = rest.next().cloned().unwrap_or_default(),
                    "--detail" => details.push(rest.next().cloned().unwrap_or_default()),
                    "--instruction" => instruction = rest.next().cloned().unwrap_or_default(),
                    "--key-a" => key_a_path = rest.next().cloned().unwrap_or_default(),
                    "--key-b" => key_b_path = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() || code.is_empty() {
                eprintln!("usage: devkit-example record --path <jsonl> --ticket <id> --code <code> --detail <text> --instruction <text> [--owner-verbatim <text>]");
                std::process::exit(2);
            }
            if key_a_path.is_empty() || key_b_path.is_empty() {
                eprintln!("REFUSED signature-absent: a record needs two key files");
                std::process::exit(2);
            }
            let mut row = serde_json::json!({
                "schema": "popit.family-collision/1",
                "at": utc_now_iso(),
                "kind": "collision",
                "code": code,
                "authority": "owner",
                "owner_verbatim": owner,
                "what_the_session_did": details,
                "the_instruction_the_fixture_repeats": instruction,
                "state": "recorded",
                "record": path,
            });
            // **The fixture requires the work record to carry two distinct Ed25519 signatures.** The claim is the
            // row above, serialized with sorted keys, before the signature fields are added. `signed_claim_digest`
            // is BLAKE3 over that claim, so a verifier rebuilds the row without signers, signatures and this digest.
            if !key_a_path.is_empty() && !key_b_path.is_empty() {
                let parse = |key_path: &str| -> Result<ed25519_dalek::SigningKey, String> {
                    let text = std::fs::read_to_string(key_path).map_err(|_| "key-absent".to_string())?;
                    let hex = text.trim();
                    if hex.len() != 64 {
                        return Err("key-malformed".to_string());
                    }
                    let mut seed = [0u8; 32];
                    for index in 0..32 {
                        seed[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                            .map_err(|_| "key-malformed".to_string())?;
                    }
                    Ok(ed25519_dalek::SigningKey::from_bytes(&seed))
                };
                let key_a = parse(&key_a_path).unwrap_or_else(|code| {
                    eprintln!("REFUSED {code}: key-a");
                    std::process::exit(2);
                });
                let key_b = parse(&key_b_path).unwrap_or_else(|code| {
                    eprintln!("REFUSED {code}: key-b");
                    std::process::exit(2);
                });
                let claim = serde_json::to_string(&row).unwrap_or_default();
                let signed = envelope::sign(&claim, &key_a, &key_b);
                let signed_value = serde_json::to_value(&signed).unwrap_or_default();
                row["signers"] = signed_value["signers"].clone();
                row["signatures"] = signed_value["signatures"].clone();
                row["signed_claim_digest"] = signed_value["digest"].clone();
            }
            let text = serde_json::to_string(&row).unwrap_or_default() + "\n";
            let answer = act::write(&path, &text, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **Two release key seeds, generated by the kit and written through it.**
        Some("keygen") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example keygen --path <key-file> --ticket <id>");
                std::process::exit(2);
            }
            let resolved = if std::path::Path::new(&path).is_absolute() {
                std::path::PathBuf::from(&path)
            } else {
                std::path::PathBuf::from(act::office()).join(&path)
            };
            if resolved.exists() {
                eprintln!("REFUSED key-file-exists: {path}");
                std::process::exit(2);
            }
            let key = ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng);
            let hex: String = key.to_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
            let answer = act::write(&path, &hex, &act::stamp(&ticket, &path));
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **Content on stdin written through the kit, so a signed envelope is not a shell redirect.**
        // **One signed write, from the command line.** The content arrives on stdin, the door builds the
        // claim, signs it with both family keys, verifies it and writes. The envelope is printed with the
        // receipt, so the digest and both signatures are on the record instead of in a session log.
        Some("prove-write") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut key_a_path = String::new();
            let mut key_b_path = String::new();
            let mut window_path = String::new();
            let mut capability = String::new();
            let mut life = String::new();
            // **`utf8` (the default) or `base64`.** A frame is evidence too, so the door carries bytes rather than
            // refusing them and leaving a byte copy outside the door as the only way in.
            let mut encoding = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--key-a" => key_a_path = rest.next().cloned().unwrap_or_default(),
                    "--key-b" => key_b_path = rest.next().cloned().unwrap_or_default(),
                    "--window" => window_path = rest.next().cloned().unwrap_or_default(),
                    "--capability" => capability = rest.next().cloned().unwrap_or_default(),
                    "--encoding" => encoding = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() || key_a_path.is_empty() || key_b_path.is_empty() {
                eprintln!("usage: devkit-example prove-write --path <file> --ticket <id> --key-a <seed> --key-b <seed> [--encoding utf8|base64] < content");
                std::process::exit(2);
            }
            let mut raw: Vec<u8> = Vec::new();
            if let Err(error) = std::io::Read::read_to_end(&mut std::io::stdin(), &mut raw) {
                eprintln!("REFUSED stdin-read-failed: {error}");
                std::process::exit(2);
            }
            let (text, bytes) = match read_payload(&encoding, raw) {
                Ok(pair) => pair,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    std::process::exit(2);
                }
            };
            let gate_text = match encoding.as_str() {
                "base64" => "",
                _ => text.as_str(),
            };
            // **The window check, before a claim is built and before a key is touched.** The window is the
            // ticket's own clause 17 table. A write the ratchet refuses is never signed: the frame says which
            // field was exceeded and what measured it, and `signatures` is 0 rather than absent, so an
            // unsigned write cannot look like a signed one.
            let measured = if std::path::Path::new(&path).is_absolute() {
                path.clone()
            } else {
                format!("{}/{}", act::office(), path)
            };
            if !life.is_empty() {
                if let Some(frame) = life::guard(&life, &path) {
                    println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
                    std::process::exit(1);
                }
            }
            if let Err(frame) = window_gate(&path, gate_text, &ticket, &capability, &window_path, "prove-write") {
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                    "held": false, "stage": "ratchet", "path": measured,
                    "refusal": frame["refusal"], "field": frame["field"],
                    "measured_against": frame["measured_against"], "register": frame["register"],
                    "detail": frame["detail"], "signatures": 0,
                })).unwrap_or_default());
                std::process::exit(1);
            }
            let claim_result = match encoding.as_str() {
                "base64" => act::claim_for_write_bytes(&path, &bytes, &ticket),
                _ => act::claim_for_write(&path, &text, &ticket),
            };
            let claim = match claim_result {
                Ok(claim) => claim,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    std::process::exit(1);
                }
            };
            let parse = |path: &str| -> Result<ed25519_dalek::SigningKey, String> {
                let text = std::fs::read_to_string(path).map_err(|_| "key-absent".to_string())?;
                let hex = text.trim();
                if hex.len() != 64 {
                    return Err("key-malformed".to_string());
                }
                let mut seed = [0u8; 32];
                for index in 0..32 {
                    seed[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                        .map_err(|_| "key-malformed".to_string())?;
                }
                Ok(ed25519_dalek::SigningKey::from_bytes(&seed))
            };
            let key_a = match parse(&key_a_path) {
                Ok(key) => key,
                Err(code) => {
                    eprintln!("REFUSED {code}: key-a");
                    std::process::exit(2);
                }
            };
            let key_b = match parse(&key_b_path) {
                Ok(key) => key,
                Err(code) => {
                    eprintln!("REFUSED {code}: key-b");
                    std::process::exit(2);
                }
            };
            let envelope = envelope::sign(&claim, &key_a, &key_b);
            let proof = serde_json::to_string(&envelope).unwrap_or_default();
            let answer = act::write_bytes_with_proof(&path, &bytes, &ticket, &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            println!("{}", serde_json::to_string_pretty(&envelope).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("write") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut encoding = String::new();
            let mut life = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    // The dual-signed envelope over these exact bytes. Without it the door refuses.
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    "--encoding" => encoding = rest.next().cloned().unwrap_or_default(),
                    "--life" => life = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if !life.is_empty() {
                if let Some(frame) = life::guard(&life, &path) {
                    println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
                    std::process::exit(1);
                }
            }
            if path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example write --path <file> --ticket <id> [--encoding utf8|base64] --proof <envelope> < content");
                std::process::exit(2);
            }
            let mut raw: Vec<u8> = Vec::new();
            if let Err(error) = std::io::Read::read_to_end(&mut std::io::stdin(), &mut raw) {
                eprintln!("REFUSED stdin-read-failed: {error}");
                std::process::exit(2);
            }
            let (text, bytes) = match read_payload(&encoding, raw) {
                Ok(pair) => pair,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    std::process::exit(2);
                }
            };
            let gate_text = match encoding.as_str() {
                "base64" => "",
                _ => text.as_str(),
            };
            // **`write` measures its own target.** A proof for one path does not carry a window for another.
            if let Err(frame) = window_gate(&path, gate_text, &ticket, "", "", "write") {
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                    "held": false, "stage": "ratchet", "path": path,
                    "refusal": frame["refusal"], "field": frame["field"],
                    "measured_against": frame["measured_against"], "register": frame["register"],
                    "detail": frame["detail"], "signatures": 0,
                })).unwrap_or_default());
                std::process::exit(1);
            }
            let answer = act::write_bytes_with_proof(&path, &bytes, &ticket, &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A read from the command line, so verifying a kit write does not need a surface.**
        // **A family repository may not be private.** Ala's permanent fixture forbids it, so the door reads the
        // project's own remote and refuses by name instead of trusting a report to notice.
        Some("repo-check") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut remote = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--remote" => remote = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            let answer = gate::repo_check(&path, &ticket, &remote);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A family commit, carried by the door.** `run` refuses `git add` and `git commit`, which is right for
        // a caller; this route is the authorised one, and it needs the two keys over the exact message.
        // **A life: one branch, one worktree, one ticket and one build folder per civilian.**
        //
        // The fault under tonight's collisions: every session worked by hand in one tree and one index, so
        // a foreign staged path blocked every commit and two builds fought over one binary. A life gives a
        // civilian its own index and branch, so neither waits on the other and neither sees the other's
        // files. `--open` needs a claim signed by two distinct keys; `--check` reads the machine back.
        // **A screen act, headless, with a receipt.**
        //
        // Nine `cua` hits in this source were comments and there was no route, so a CUA driver could not
        // take work over: it had no way to see the machine and no receipt to show that it had. `cua --act
        // shot` reads the visible desktop once through the desktop device context, writes one image into
        // the declared project, and answers with its digest, its size and the ticket. The door opens no
        // window: the image is read, not a window.
        Some("cua") => {
            let mut act_kind = String::new();
            let mut out = String::new();
            let mut ticket = String::new();
            let mut life = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--act" => act_kind = rest.next().cloned().unwrap_or_default(),
                    "--out" => out = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--life" => life = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if act_kind.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example cua --act shot --out <image.bmp> --ticket <id> [--life <civilian>]");
                std::process::exit(2);
            }
            if !life.is_empty() {
                if let Some(frame) = life::guard(&life, &out) {
                    println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
                    std::process::exit(1);
                }
            }
            let answer = cua::act(&act_kind, &out, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("life") => {
            let mut name = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut open = false;
            let mut check = false;
            let mut list = false;
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--name" => name = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    "--open" => open = true,
                    "--check" => check = true,
                    "--list" => list = true,
                    _ => {}
                }
            }
            if list {
                let answer = life::list();
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
                return;
            }
            if name.is_empty() {
                eprintln!("usage: devkit-example life --open --name <civilian> --ticket <id> --proof <envelope> | --check --name <civilian> | --list");
                std::process::exit(2);
            }
            let answer = if open || !check {
                life::open(&name, &ticket, &proof)
            } else {
                life::check(&name)
            };
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("commit") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut message = String::new();
            let mut message_file = String::new();
            let mut name = String::from("Buffy");
            let mut email = String::from("buffy@family");
            let mut stage: Vec<String> = Vec::new();
            let mut life = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    "--message" => message = rest.next().cloned().unwrap_or_default(),
                    "--message-file" => message_file = rest.next().cloned().unwrap_or_default(),
                    "--stage" => stage.push(rest.next().cloned().unwrap_or_default()),
                    "--name" => name = rest.next().cloned().unwrap_or_default(),
                    "--email" => email = rest.next().cloned().unwrap_or_default(),
                    "--life" => life = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if !message_file.is_empty() {
                // The message file is a family path, so it is read as an act too.
                let frame = act::read(&message_file, &ticket);
                message = frame["content"].as_str().unwrap_or("").to_string();
            }
            // **A commit inside a life lands on that life's branch and nothing else.** The claim's root is
            // the life worktree, so a receipt signed for the office is refused rather than reused, and the
            // life's index is its own, so no other session's staged path can block or join this commit.
            let answer = if life.is_empty() {
                gate::commit(&path, &message, &ticket, &proof, &name, &email, &stage)
            } else {
                life::commit(&life, &message, &ticket, &proof, &name, &email, &stage)
            };
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("read") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut raw = false;
            let mut life = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--raw" => raw = true,
                    "--life" => life = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            // **Every act carries its life.** A life act may only name a path inside that life's worktree,
            // so one civilian cannot read another's branch or the office tree by accident.
            if !life.is_empty() {
                if let Some(frame) = life::guard(&life, &path) {
                    println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
                    std::process::exit(1);
                }
            }
            let answer = act::read(&path, &ticket);
            if raw && answer["held"].as_bool() == Some(true) {
                print!("{}", answer["content"].as_str().unwrap_or(""));
            } else {
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A directory listing as an act, so discovery is not a shell `ls`.**
        Some("list") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut raw = false;
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--raw" => raw = true,
                    _ => {}
                }
            }
            let answer = act::list(&path, &ticket);
            if raw && answer["held"].as_bool() == Some(true) {
                for entry in answer["entries"].as_array().cloned().unwrap_or_default() {
                    let name = entry["name"].as_str().unwrap_or("");
                    let dir = entry["dir"].as_bool().unwrap_or(false);
                    println!("{name}{}", if dir { "/" } else { "" });
                }
            } else {
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A search inside a declared project, so a family read is one act with a digest.**
        //
        // This arm was missing: `act::search` existed and no subcommand reached it, so `search` fell through to
        // the interactive path and waited on stdin. A door nobody can open is the same as no door, and the kit
        // looked like it could not read a family project when it was only unable to be asked.
        Some("search") => {
            let mut path = String::new();
            let mut query = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--query" => query = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            let answer = act::search(&query, &path, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A program run from the command line, so a compile is not driven by a request file.**
        //
        // The args after `--` belong to the program. Everything before it configures the act.
        // **A kept family tool, run as an act.** Ticket-scoped, inside a declared root, behind a dual-signed
        // envelope over the tool's own bytes, with the interpreter, exit code and both streams in the receipt.
        Some("script") => {
            let mut file = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut program_args: Vec<String> = Vec::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--file" => file = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    "--" => { program_args.extend(rest.cloned()); break; }
                    other => program_args.push(other.to_string()),
                }
            }
            if file.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example script --file <tool.py> --ticket <id> --proof <envelope> [-- args...]");
                std::process::exit(2);
            }
            let answer = act::script(&file, &program_args, &ticket, &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("run") => {
            let mut program = String::new();
            let mut ticket = String::new();
            let mut capture = String::new();
            let mut timeout_ms: Option<u64> = None;
            let mut program_args: Vec<String> = Vec::new();
            let mut life = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--program" => program = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--capture-to" => capture = rest.next().cloned().unwrap_or_default(),
                    "--life" => life = rest.next().cloned().unwrap_or_default(),
                    // The door's own clock. A run that exceeds it is recorded as `timed-out` by the door,
                    // so an unfinished search cannot become a caller's claim of absence.
                    "--timeout-ms" => timeout_ms = rest.next().and_then(|value| value.parse().ok()),
                    "--" => {
                        program_args.extend(rest.cloned());
                        break;
                    }
                    other => program_args.push(other.to_string()),
                }
            }
            if !life.is_empty() {
                if let Some(frame) = life::guard(&life, &program) {
                    println!("{}", serde_json::to_string_pretty(&frame).unwrap_or_default());
                    std::process::exit(1);
                }
            }
            if program.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example run --program <program> --ticket <id> [--life <civilian>] [--capture-to <file>] [-- args...]");
                std::process::exit(2);
            }
            let answer = act::run_with_timeout(&program, &program_args, &ticket, timeout_ms);
            // A writer's evidence is its stdout, and a capture path writes it through `act::write` so the
            // ledger is a kit write rather than a shell redirect or a Python file write. A refusing check
            // still captures its rows, because the refusal is the evidence.
            if !capture.is_empty() {
                let text = answer["stdout"].as_str().unwrap_or("");
                let written = act::write(&capture, text, &act::stamp(&ticket, &capture));
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                    "held": answer["held"],
                    "exit": answer["exit"],
                    "refusal": answer["refusal"],
                    "capture": capture,
                    "bytes": written["bytes"],
                    "digest": written["digest"],
                })).unwrap_or_default());
                if written["held"].as_bool() != Some(true) {
                    std::process::exit(1);
                }
            } else {
                println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            }
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **The three routes added 2026-12-11: the machine, a removal, and the desk's readout.**
        Some("debian-read") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example debian-read --path <absolute path on the host> --ticket <id>");
                std::process::exit(2);
            }
            let answer = debian::read(&path, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("remove") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    // The dual-signed envelope over path, digest and ticket. Without it the door refuses.
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example remove --path <file> --ticket <id> --proof <envelope>");
                std::process::exit(2);
            }
            let answer = act::remove_with_proof(&path, &ticket, &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("desk") => {
            let mut app = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--app" => app = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if app.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example desk --app <store|settings|dialin|springboard|desk> --ticket <id>");
                std::process::exit(2);
            }
            let answer = desk::state(&app, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **The drift marker.**
        //
        // `--emit` records the parent commit, the door's own bytes and the digest of its source, signed
        // by two distinct keys. `--check` recomputes all three from the door that is running and refuses
        // by name when they differ, the same shape as `agents-stale` one level up.
        Some("drift") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut key_a_path = String::new();
            let mut key_b_path = String::new();
            let mut emit = false;
            let mut check = false;
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--emit" => emit = true,
                    "--check" => check = true,
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--key-a" => key_a_path = rest.next().cloned().unwrap_or_default(),
                    "--key-b" => key_b_path = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if (!emit && !check) || path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example drift --emit --path <marker.json> --ticket <id> --key-a <seed> --key-b <seed>\n       devkit-example drift --check --path <marker.json> --ticket <id>");
                std::process::exit(2);
            }
            // The door that is running now: its own bytes, its own source and its own parent commit. All
            // three are measured here and none of them is taken from the caller.
            let exe = std::env::current_exe().map(|path| path.to_string_lossy().to_string()).unwrap_or_default();
            let door_now = match std::fs::read(&exe) {
                Ok(bytes) => format!("blake3:{}", blake3::hash(&bytes).to_hex()),
                Err(error) => format!("drift-door-unreadable: {exe}: {error}"),
            };
            let source_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
            let source_now = drift::source_digest(&source_root)
                .unwrap_or_else(|code| code.as_str().to_string());
            let repo_now = match drift::repo_root(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))) {
                Some(root) => drift::head_commit(&root).unwrap_or_else(|code| code),
                None => "drift-git-unreadable: no .git above the source".to_string(),
            };
            if emit {
                if key_a_path.is_empty() || key_b_path.is_empty() {
                    eprintln!("REFUSED signature-absent: a marker needs two key files");
                    std::process::exit(2);
                }
                let key_a = signing_key(&key_a_path).unwrap_or_else(|code| {
                    eprintln!("REFUSED {code}: key-a");
                    std::process::exit(2);
                });
                let key_b = signing_key(&key_b_path).unwrap_or_else(|code| {
                    eprintln!("REFUSED {code}: key-b");
                    std::process::exit(2);
                });
                let text = drift::build(&repo_now, &door_now, &source_now, &utc_now_iso(), &key_a, &key_b);
                let written = act::write(&path, &text, &act::stamp(&ticket, &path));
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                    "held": written["held"],
                    "refusal": written["refusal"],
                    "path": written["path"],
                    "bytes": written["bytes"],
                    "digest": written["digest"],
                    "parent_commit": repo_now,
                    "door_digest": door_now,
                    "source_digest": source_now,
                })).unwrap_or_default());
                if written["held"].as_bool() != Some(true) {
                    std::process::exit(1);
                }
            }
            let answer = drift::check(&path, &repo_now, &door_now, &source_now);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("remove-list") => {
            let mut list = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut claim_only = false;
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--list" => list = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    // The claim as one line, not as a JSON string, so a signer cannot mistype an escape.
                    "--claim" => claim_only = true,
                    _ => {}
                }
            }
            if list.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example remove-list --list <file of paths> --ticket <id> [--proof <envelope>] [--claim]");
                eprintln!("  without --proof it prints the claim to sign; a wildcard and a directory are refused");
                std::process::exit(2);
            }
            if claim_only {
                match act::remove_list_claim(&list, &ticket) {
                    // No trailing newline: the door compares the signed bytes with the claim it builds.
                    Ok(claim) => print!("{claim}"),
                    Err(refusal) => {
                        eprintln!("REFUSED {refusal}");
                        std::process::exit(1);
                    }
                }
                return;
            }
            let answer = act::remove_list_with_proof(&list, &ticket, &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                if answer["refusal"].as_str() != Some("receipt-absent") {
                    std::process::exit(1);
                }
            }
        }
        Some("debian-store") => {
            let mut action = String::new();
            let mut app = String::new();
            let mut revision = 0u64;
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--act" => action = rest.next().cloned().unwrap_or_default(),
                    "--app" => app = rest.next().cloned().unwrap_or_default(),
                    "--revision" => revision = rest.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if action.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example debian-store --act <list|install|remove|subscribe> [--app <name> --revision <n>] --ticket <id>");
                std::process::exit(2);
            }
            let answer = debian_store::act(&action, &app, revision, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("debian-publish") => {
            let mut app = String::new();
            let mut revision = 0u64;
            let mut identity = String::new();
            let mut kind = String::new();
            let mut driver = String::new();
            let mut audit = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--app" => app = rest.next().cloned().unwrap_or_default(),
                    "--revision" => revision = rest.next().and_then(|value| value.parse().ok()).unwrap_or(0),
                    "--identity" => identity = rest.next().cloned().unwrap_or_default(),
                    "--kind" => kind = rest.next().cloned().unwrap_or_default(),
                    "--driver" => driver = rest.next().cloned().unwrap_or_default(),
                    "--audit" => audit = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if app.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example debian-publish --app <name> --revision <n> --identity <app-name@n+blake3:hex> --kind <window|phone> --driver <name> --audit <passed|pending|refused> --ticket <id>");
                std::process::exit(2);
            }
            let answer = debian_store::publish(&app, revision, &identity, &kind, &driver, &audit, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        // **A one-line correction through the kit, so fixing a record does not need a shell-built file.**
        // **A temp folder is locked by a typed act, not by a shell.**
        //
        // The permission change is an act of this door: it needs a ticket, it names the temp root
        // it may touch and nothing else, it reads the ACL before and after, and it proves the lock
        // by attempting the write itself and printing the error the write gives.
        Some("lock-temp") => {
            let mut path = String::new();
            let mut ticket = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example lock-temp --path <temp root> --ticket <id>");
                std::process::exit(2);
            }
            let answer = tempguard::lock(&path, &ticket);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("replace") => {
            let mut path = String::new();
            let mut find = String::new();
            let mut replacement = String::new();
            let mut ticket = String::new();
            let mut proof = String::new();
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--path" => path = rest.next().cloned().unwrap_or_default(),
                    "--find" => find = rest.next().cloned().unwrap_or_default(),
                    "--replace" => replacement = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    // The dual-signed envelope over the **updated** bytes. Without it the door refuses.
                    "--proof" => proof = rest.next().cloned().unwrap_or_default(),
                    _ => {}
                }
            }
            if path.is_empty() || find.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example replace --path <file> --ticket <id> --find <text> --replace <text> --proof <envelope>");
                std::process::exit(2);
            }
            let current = act::read(&path, &ticket);
            if current["held"].as_bool() != Some(true) {
                println!("{}", serde_json::to_string_pretty(&current).unwrap_or_default());
                std::process::exit(1);
            }
            let text = current["content"].as_str().unwrap_or("");
            // A family file may be CRLF while a command carries LF. Try the exact bytes first, then the
            // same text with the other line ending, so a correction does not depend on how the file was saved.
            let (find, replacement) = if text.contains(&find) {
                (find, replacement)
            } else {
                let crlf_find = find.replace("\r\n", "\n").replace('\n', "\r\n");
                let crlf_replace = replacement.replace("\r\n", "\n").replace('\n', "\r\n");
                if text.contains(&crlf_find) {
                    (crlf_find, crlf_replace)
                } else {
                    eprintln!("REFUSED replace-find-absent: {find}");
                    std::process::exit(3);
                }
            };
            let updated = text.replacen(&find, &replacement, 1);
            // **`replace` measures the bytes it is about to sign, at its own path.** This was the gap: a
            // caller could hold a proof for one file and aim a replace at another.
            if let Err(frame) = window_gate(&path, &updated, &ticket, "", "", "replace") {
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                    "held": false, "stage": "ratchet", "path": path,
                    "refusal": frame["refusal"], "field": frame["field"],
                    "measured_against": frame["measured_against"], "register": frame["register"],
                    "detail": frame["detail"], "signatures": 0,
                })).unwrap_or_default());
                std::process::exit(1);
            }
            // **The proof is over the result, not the input.** A replace changes the bytes, so the
            // claim names the updated file: `write|<abs path>|<blake3>|<ticket>`. This path called the
            // unsigned writer, which is how a session landed 12 files with no receipt (act.rs:425).
            let answer = act::write_with_proof(&path, &updated, &act::stamp(&ticket, &path), &proof);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                std::process::exit(1);
            }
        }
        Some("verify") => {
            let path = args.get(1).cloned().unwrap_or_else(|| "envelope.json".into());
            match envelope::verify_file(&path) {
                Ok(summary) => println!("held  {summary}"),
                Err(refusal) => {
                    println!("refused  {refusal}");
                    std::process::exit(1);
                }
            }
        }
        Some("contour") => {
            // Print the ground the contour derives, so the surface's own arithmetic is inspectable outside a
            // window. This is the family ground with the family palette, not a hard-coded colour.
            let theme = contour::Theme::fallback();
            println!("roles:");
            for role in contour::Role::ALL {
                println!("  {:<22} {}", role.variable(), theme.get(role).to_hex());
            }
            println!("ground  {}  (derived from deep, not copied)",
                     theme.ground().to_hex());
            println!("frame   {}  stroke {} at {}px",
                     theme.frame.name(), theme.frame.stroke().0, theme.frame.stroke().1);
            println!("material {}  opacity {} rim {}",
                     theme.material.name(), theme.material.layer().0, theme.material.layer().1);
            println!("motion  {}  {}ms", theme.motion.name(), theme.motion_millis());
        }
        Some("stack") => {
            println!("the family stack, and which joins are measured:\n");
            for component in stack::STACK {
                println!("  {:<14} {}", component.name, component.role);
                println!("  {:<14} {}", "", component.measured);
            }
            println!("\n  the shader path:");
            for step in stack::PATH {
                println!("    {step}");
            }
            println!("\n  joins:");
            for (name, join) in stack::JOINS {
                println!("    {:<18} {name}", match join {
                    stack::Join::Verified => "verified",
                    // The middle state, printed as what it is. An outside audit measured this join as
                    // "draws, does not return the frame", and a two-valued print had nowhere to put it.
                    stack::Join::JoinedForDraw => "joined-for-draw",
                    stack::Join::NotJoined => "NOT JOINED",
                });
            }
        }
        // A drawable window on a movie: the owner asked for one so a person can click and see a swf run.
        //
        // **Every frame of a movie written as a PNG, with no screen capture anywhere.**
        //
        // The owner named the fault in the existing instrument: *"swf1 when you capture it you are too slow and don't
        // capture the starting frames, you need to stop using crude frame grabbers"*. A screen grab costs a process
        // launch, a window settle and a `CopyFromScreen`, and by the time it fires the movie has left the frame that was
        // wanted — so a comparison against Ruffle's start was comparing Ruffle's frame 0 with some later frame of mine.
        // Measured: `probes/frame_match.rs` found **no frame of mine within a plausible distance of Ruffle's profile**, and
        // the cause was the comparison moments, not the renderer.
        //
        // This mode renders each frame through the same `Stage::paint` the window uses and writes it directly, so frame N
        // is frame N. It is deterministic, it needs no window, and it can be diffed against a reference without racing it.
        #[cfg(feature = "surface")]
        Some("stills") => match args.get(1) {
            Some(path) => {
                let out = args.get(2).cloned().unwrap_or_else(|| "reports/stills".to_string());
                let limit: usize = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(usize::MAX);
                match player::stills(std::path::PathBuf::from(path), std::path::PathBuf::from(out), limit) {
                    Ok(count) => println!("wrote {count} frame(s)"),
                    Err(refusal) => {
                        eprintln!("REFUSED stills-refused: {refusal}");
                        std::process::exit(2);
                    }
                }
            }
            None => {
                eprintln!("REFUSED swf-file-absent: `stills` needs a path to a .swf");
                eprintln!("  usage: devkit-example stills <file.swf> [out-dir] [frame-limit]");
                std::process::exit(2);
            }
        },
        // The file is required rather than defaulted. A player that opens on whatever it finds first is the same
        // failure as a probe that reports a pass for a file it never opened: the window would show SOME movie and the
        // person would reasonably think it was the one they named.
        #[cfg(feature = "surface")]
        Some("player") => match args.get(1) {
            Some(path) => match player::run(Some(std::path::PathBuf::from(path))) {
                Ok(()) => {}
                Err(refusal) => {
                    eprintln!("REFUSED player-window-refused: {refusal}");
                    std::process::exit(2);
                }
            },
            None => {
                eprintln!("REFUSED swf-file-absent: `player` needs a path to a .swf");
                eprintln!("  usage: devkit-example player <file.swf>");
                std::process::exit(2);
            }
        },
        // **The world-model sweep.** It lists the declared roster and the owner's search roots, walks every
        // project, and writes the index and its page pins through `act::write`. Each write leaves a receipt.
        Some("sweep") => {
            let mut roots = sweep::ROOTS_FILE.to_string();
            let mut classes = sweep::CLASS_FILE.to_string();
            let mut out = String::new();
            let mut pins = String::new();
            let mut ticket = String::new();
            let mut resume = false;
            let mut redo_partial = false;
            let mut limit = 0usize;
            let mut rest = args.iter().skip(1);
            while let Some(argument) = rest.next() {
                match argument.as_str() {
                    "--manifest" | "--roots" => roots = rest.next().cloned().unwrap_or_default(),
                    "--classes" => classes = rest.next().cloned().unwrap_or_default(),
                    "--out" => out = rest.next().cloned().unwrap_or_default(),
                    "--pins" => pins = rest.next().cloned().unwrap_or_default(),
                    "--ticket" => ticket = rest.next().cloned().unwrap_or_default(),
                    "--resume" => resume = true,
                    "--redo-partial" => redo_partial = true,
                    "--limit" => limit = rest.next().and_then(|value| value.parse().ok()).unwrap_or(0),
                    _ => {}
                }
            }
            if out.is_empty() || pins.is_empty() || ticket.is_empty() {
                eprintln!("usage: devkit-example sweep --out <index.json> --pins <pins.json> --ticket <id> [--manifest <roots.json>] [--classes <kinds.json>] [--resume] [--redo-partial] [--limit <n>]");
                std::process::exit(2);
            }
            let answer = sweep::run(&roots, &out, &pins, &classes, &ticket, resume, limit, redo_partial);
            println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());
            if answer["held"].as_bool() != Some(true) {
                // A refusal names the project or root that caused it, so exit 1 never ends without a cause.
                let cause = ["project", "root", "path"]
                    .iter()
                    .find_map(|key| answer.get(*key).and_then(|value| value.as_str()))
                    .unwrap_or("unknown");
                eprintln!("REFUSED sweep: {} at {}", answer["refusal"].as_str().unwrap_or("no-refusal"), cause);
                std::process::exit(1);
            }
        }
        // The scan row's own instrument, over another tree, so a second arm can be shown to fail it
        // without editing this source: `devkit-example scan --dir <tree>`.
        Some("scan") => {
            let dir = args
                .iter()
                .position(|argument| argument == "--dir")
                .and_then(|at| args.get(at + 1))
                .cloned()
                .unwrap_or_else(|| format!("{}/src", env!("CARGO_MANIFEST_DIR")));
            let (scanned, hits) = scan_surface_calls(std::path::Path::new(&dir));
            println!(
                "{} source files read; the call is at {}",
                scanned,
                if hits.is_empty() { "nowhere".to_string() } else { hits.join(", ") }
            );
            if hits.len() != 1 {
                std::process::exit(1);
            }
        }
        // **The window has one verb, and that verb needs `--interactive`.**
        //
        // Ala, verbatim: "devkit-example's ui should never ever ever open". The fallback arm that used to sit here
        // painted the window for any word at all. No automated path reaches this arm: `read`, `write`, `hash`,
        // `prove-write`, `run`, `replace`, the stream and the MCP door each match their own name, and `mcp::call`
        // has no verb that paints. A person who wants the window says so twice — the verb and the flag.
        Some("window") => {
            if !args.iter().any(|argument| argument == "--interactive") {
                eprintln!("REFUSED window-needs-interactive: `window` opens the gpui surface only when the caller also passes --interactive; nothing opened");
                std::process::exit(2);
            }
            // The one call that paints. A headless build carries the verb, the flag rule and the
            // refusal, so a caller learns which build answered instead of seeing nothing.
            #[cfg(feature = "surface")]
            {
                surface::run()
            }
            #[cfg(not(feature = "surface"))]
            {
                eprintln!("REFUSED surface-not-built: this door was built without the surface feature; nothing opened");
                std::process::exit(2);
            }
        }
        // An unknown word is refused by name and never falls through to the window. The match has no `_` arm.
        other => refuse_unknown_subcommand(other),
    }
}
