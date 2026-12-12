//! Ask the Basement Chat civilian one question, as an act of this door.
//!
//! ## Why this is a door route and not a script
//!
//! The family already sent collab messages, and every one of them was a shell script run on the
//! Debian host, because the bridge key lived there under `/srv/basement-chat/secret`. A script is not
//! a route: it leaves no ticket, no receipt and no refusal, and a session that cannot reach the host
//! has nothing to run. The desktop now holds a copy of the same bridge key, so the send can be an act
//! of this door: it takes a ticket, it signs in Rust, and it answers with the id, the reply and the
//! digests of both.
//!
//! ## The canonical string the bridge expects
//!
//! `method`, `path`, an empty query line and the exact body, joined by newlines. The four
//! `X-Basement-*` headers carry the base64 signature, the epoch seconds, a nonce and the key
//! fingerprint. This module signs that string and nothing else, so a body that was edited after
//! signing is refused by the server rather than accepted.
//!
//! ## What this does not decide
//!
//! A reply is Marlowe's word and nobody else's. This route carries a question and returns an answer;
//! it grants no authority and it makes no decision. A message is not a ticket.
use crate::envelope::CheckRow;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The curl the door drives. A program with arguments, never a shell string.
pub const CURL: &str = "C:/Windows/System32/curl.exe";
/// The desktop copy of the bridge key, so a send needs no act on the host.
pub const KEY: &str = "F:/Documents/systems_orchestration_manager/projects/basement-chat/secret/bridge-private-key.pem";
/// The host file the desk already writes, so the address has one source.
pub const HOST_FILE: &str = "F:/Documents/popit-shell/runlogs/toast/debian-host.txt";
/// How long one send waits for Marlowe's answer before it reports an absence.
pub const POLLS: u32 = 25;

fn refusal(code: &str, detail: impl Into<String>) -> Value {
    json!({ "held": false, "refusal": code, "detail": detail.into() })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (a << 16) | (b << 8) | c;
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ALPHABET[(triple >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ALPHABET[triple as usize & 63] as char } else { '=' });
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for ch in text.chars().filter(|ch| !ch.is_whitespace()) {
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => return None,
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// The 32-byte seed inside a PEM PKCS#8 Ed25519 key, or inside a bare 32-byte key.
///
/// `openssl genpkey -algorithm ed25519` writes a 48-byte DER structure whose last 32 bytes are the
/// seed; the four-byte prefix is the OID for Ed25519. A raw seed file also works, because the family
/// keeps `keys/*.key` that way.
fn seed_of(text: &str) -> Option<[u8; 32]> {
    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect::<Vec<_>>()
        .join("");
    let bytes = unbase64(&body)?;
    if bytes.len() == 32 {
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&bytes);
        return Some(seed);
    }
    if bytes.len() >= 32 {
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&bytes[bytes.len() - 32..]);
        return Some(seed);
    }
    None
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|gone| gone.as_secs()).unwrap_or(0)
}

/// One signed request, answered as (http status, body).
fn signed(
    key: &SigningKey,
    fingerprint: &str,
    host: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> Result<(String, String), String> {
    let payload = body.unwrap_or("");
    let canonical = format!("{method}\n{path}\n\n{payload}");
    let signature = base64(&key.sign(canonical.as_bytes()).to_bytes());
    let nonce: u64 = rand::random();
    let mut command = Command::new(CURL);
    command
        .args(["-sk", "-X", method])
        .arg("-H").arg("Content-Type: application/json")
        .arg("-H").arg(format!("X-Basement-Signature: {signature}"))
        .arg("-H").arg(format!("X-Basement-Time: {}", seconds()))
        .arg("-H").arg(format!("X-Basement-Nonce: {nonce:016x}"))
        .arg("-H").arg(format!("X-Basement-Key: {fingerprint}"))
        .arg("-w").arg("\n%{http_code}")
        .arg(format!("https://{host}:8443{path}"));
    if body.is_some() {
        command.args(["--data-binary", "@-"]);
    }
    let mut child = command
        .stdin(if body.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("collab-request-failed: {CURL}: {error}"))?;
    if let Some(text) = body {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())
                .map_err(|error| format!("collab-request-failed: stdin: {error}"))?;
        }
    }
    let done = child.wait_with_output()
        .map_err(|error| format!("collab-request-failed: wait: {error}"))?;
    let stdout = String::from_utf8_lossy(&done.stdout).to_string();
    if !done.status.success() && stdout.trim().is_empty() {
        let said = String::from_utf8_lossy(&done.stderr).trim().chars().take(300).collect::<String>();
        return Err(format!("collab-request-failed: exit {:?}: {said}", done.status.code()));
    }
    let (body_text, code) = match stdout.rsplit_once('\n') {
        Some((body_text, code)) => (body_text.to_string(), code.trim().to_string()),
        None => (stdout.clone(), String::new()),
    };
    Ok((code, body_text))
}

fn host_of(host_file: &str) -> Result<String, Value> {
    let text = std::fs::read_to_string(host_file)
        .map_err(|error| refusal("collab-host-absent", format!("{host_file}: {error}")))?;
    let host = text.trim().to_string();
    if host.is_empty() || !host.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        return Err(refusal("collab-host-unreadable", format!("{host_file} holds {host:?}")));
    }
    Ok(host)
}

/// Send one question to the Basement Chat civilian and read the answer back.
pub fn send(text: &str, evidence: &str, key_path: &str, ticket: &str) -> Value {
    send_with(HOST_FILE, text, evidence, key_path, ticket)
}

/// The same act against a named host file, so a selftest can point at a file that does not exist.
pub fn send_with(host_file: &str, text: &str, evidence: &str, key_path: &str, ticket: &str) -> Value {
    if ticket.trim().is_empty() {
        return refusal("collab-act-not-ticketed", "a message to a civilian is an act and needs a ticket");
    }
    if text.trim().is_empty() {
        return refusal("collab-text-empty", "a message with no text authorizes nothing and says nothing");
    }
    let key_file = if key_path.is_empty() { KEY } else { key_path };
    let pem = match std::fs::read_to_string(key_file) {
        Ok(text) => text,
        Err(error) => return refusal("collab-key-absent", format!("{key_file}: {error}")),
    };
    let seed = match seed_of(&pem) {
        Some(seed) => seed,
        None => return refusal("collab-key-malformed", format!("{key_file} holds no 32-byte Ed25519 seed")),
    };
    let key = SigningKey::from_bytes(&seed);
    let fingerprint = hex(&key.verifying_key().to_bytes());
    let host = match host_of(host_file) {
        Ok(host) => host,
        Err(answer) => return answer,
    };
    let body = json!({
        "from": "freebuff",
        "text": text,
        "origin": { "body": text, "controller": "bridge", "evidence": evidence },
    })
    .to_string();
    let posted = match signed(&key, &fingerprint, &host, "POST", "/api/collab", Some(&body)) {
        Ok(pair) => pair,
        Err(code) => {
            // The head names the refusal and the whole string is the detail, so the head is copied before
            // the detail moves into `refusal`.
            let head = code.split_once(':').map(|(head, _)| head).unwrap_or("collab-request-failed").to_string();
            return refusal(&head, code);
        }
    };
    let (status, answer) = posted;
    let parsed: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
    let id = parsed.get("collab").and_then(Value::as_str).unwrap_or("").to_string();
    if id.is_empty() {
        return json!({
            "held": false,
            "refusal": "collab-id-absent",
            "host": host,
            "http": status,
            "answer": answer.chars().take(600).collect::<String>(),
            "detail": "the server answered no collab id, so there is no reply to wait for",
        });
    }
    let path = format!("/api/collab/{id}");
    for poll in 1..=POLLS {
        std::thread::sleep(Duration::from_secs(3));
        let (status, answer) = match signed(&key, &fingerprint, &host, "GET", &path, None) {
            Ok(pair) => pair,
            Err(code) => return refusal("collab-request-failed", code),
        };
        let parsed: Value = match serde_json::from_str(&answer) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let reply = parsed.get("reply").and_then(Value::as_str).unwrap_or("").to_string();
        if reply.trim().is_empty() {
            continue;
        }
        return json!({
            "held": true,
            "refusal": Value::Null,
            "host": host,
            "collab": id,
            "poll": poll,
            "http": status,
            "reply": reply,
            "reply_digest": format!("blake3:{}", blake3::hash(reply.as_bytes()).to_hex()),
            "asked_digest": format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex()),
            "answer": parsed,
            "ticket": ticket,
        });
    }
    json!({
        "held": false,
        "refusal": "collab-reply-absent",
        "host": host,
        "collab": id,
        "polls": POLLS,
        "detail": format!("the message was accepted and no reply arrived in {POLLS} polls of 3 seconds"),
        "asked_digest": format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex()),
        "ticket": ticket,
    })
}

/// Prove each refusal fires. Every row measures a different one.
pub fn selftest() -> Vec<CheckRow> {
    let row = |state: &'static str, check: &'static str, detail: String| CheckRow { state, check, detail };
    let mut rows = Vec::new();
    let unticketed = send_with(HOST_FILE, "a message", "T-SELFTEST", KEY, "");
    rows.push(match unticketed["refusal"].as_str() {
        Some("collab-act-not-ticketed") => row("held", "collab-act-needs-a-ticket",
                                               "refused collab-act-not-ticketed".into()),
        other => row("refused", "collab-act-needs-a-ticket", format!("answered {other:?}")),
    });
    let empty = send_with(HOST_FILE, "   ", "T-SELFTEST", KEY, "T-SELFTEST@systems_orchestration_manager");
    rows.push(match empty["refusal"].as_str() {
        Some("collab-text-empty") => row("held", "collab-refuses-an-empty-message",
                                         "refused collab-text-empty".into()),
        other => row("refused", "collab-refuses-an-empty-message", format!("answered {other:?}")),
    });
    let absent = send_with(HOST_FILE, "a message", "T-SELFTEST",
                           "F:/Documents/systems_orchestration_manager/no-such-key.pem",
                           "T-SELFTEST@systems_orchestration_manager");
    rows.push(match absent["refusal"].as_str() {
        Some("collab-key-absent") => row("held", "collab-key-absent",
                                         "a missing bridge key is refused by name".into()),
        other => row("refused", "collab-key-absent", format!("answered {other:?}")),
    });
    // A family seed file is 64 hex characters, not a PEM. It must be refused rather than guessed at.
    let malformed = send_with(HOST_FILE, "a message", "T-SELFTEST",
                              "F:/Documents/systems_orchestration_manager/keys/release-a.key",
                              "T-SELFTEST@systems_orchestration_manager");
    rows.push(match malformed["refusal"].as_str() {
        Some("collab-key-malformed") => row("held", "collab-key-malformed",
                                            "a key file with no Ed25519 seed is refused by name".into()),
        other => row("refused", "collab-key-malformed", format!("answered {other:?}")),
    });
    let no_host = send_with("F:/Documents/systems_orchestration_manager/no-such-host.txt", "a message",
                            "T-SELFTEST", KEY, "T-SELFTEST@systems_orchestration_manager");
    rows.push(match no_host["refusal"].as_str() {
        Some("collab-host-absent") => row("held", "collab-host-absent",
                                          "a missing host file is refused by name".into()),
        other => row("refused", "collab-host-absent", format!("answered {other:?}")),
    });
    rows
}
