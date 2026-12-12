//! The streaming, signed, loopback MCP surface.
//!
//! The stdio surface in `mcp.rs` is **refused** at family level. The owner's instruction:
//!
//! > "the current legacy style non-streamed format is explicitly a devkit/harness/family level refusal from now
//! > on"
//!
//! and the reason it matters here specifically:
//!
//! > "there isn't a securely signed loopback streaming mcp surface for the two of you to work in a devkit
//! > workspace"
//!
//! A pipe has one parent, so two harnesses cannot share it. That is why this is a loopback socket.
//!
//! ## Every choice is a refusal that already exists
//!
//!     transport   TLS on 127.0.0.1 (rustls, already present via gpui)
//!     binding     loopback only; a non-loopback peer is refused, not dropped
//!     streaming   newline-framed NDJSON, flushed per frame, never request/reply
//!     signature   each frame carries a BLAKE3 body digest and two Ed25519 signatures
//!     staleness   each frame signs start and end; an expired frame is refused, never served
//!
//! ## Why the frame is signed rather than the connection
//!
//! A TLS session authenticates the endpoints once. A frame signature authenticates **what was said**, which is
//! what an auditor needs: a transcript of signed frames can be replayed and checked by a third party, while a TLS
//! session cannot be handed to anyone. So a frame is the unit of evidence.

use crate::envelope::{sign, verify, Envelope};
use serde_json::{json, Value};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::time::{SystemTime, UNIX_EPOCH};

/// A signed frame: the unit of evidence on this surface.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Monotonic within a session, so a gap is visible.
    pub sequence: u64,
    /// The frame body as canonical JSON.
    pub body: Value,
    /// BLAKE3 over the canonical body, so a third party can check the bytes rather than trust the prose.
    pub digest: String,
    /// **The two Ed25519 public keys the signatures are against, hex.**
    ///
    /// Ledger seq 53 recorded `a-frame-cannot-be-verified-by-a-third-party`: *"a streamed frame carries two signatures but
    /// no signers"*. A verifier holding only the frame had signatures and nothing to check them with, so the signatures
    /// were shaped like evidence and proved nothing. This field is the missing half.
    pub signers: Vec<String>,
    /// Two distinct Ed25519 signatures over that digest.
    pub signatures: Vec<String>,
    /// When the frame was signed, and when it stops being serveable.
    pub started_ms: u64,
    pub expires_ms: u64,
}

/// The refusal a frame gets, if any.
pub fn refuse_frame(frame: &Frame, now_ms: u64) -> Option<&'static str> {
    // Staleness first: a stale frame is refused before its signature is even examined, because a valid signature
    // over a dead deadline still describes a state that no longer holds.
    if now_ms > frame.expires_ms {
        return Some("probe-stale");
    }
    // The body must match its digest, or the signatures cover something other than what is being served.
    let recomputed = format!("blake3:{}", blake3::hash(
        serde_json::to_string(&frame.body).unwrap_or_default().as_bytes()).to_hex());
    if recomputed != frame.digest {
        return Some("frame-tampered");
    }
    // **The shape checks come before verification, and the order matters.**
    //
    // The first version of this verified first, so a frame with one signature returned `signature-invalid` — true but
    // useless: the caller is told its signature is bad when the actual fault is that it sent one. A refusal is only worth
    // its name if the name is the specific fault, so the cheap structural checks run first and the cryptographic one last.
    let present: Vec<&String> = frame.signatures.iter().filter(|sig| !sig.trim().is_empty()).collect();
    if present.len() < 2 || frame.signers.len() != 2 {
        return Some("signature-absent");
    }
    let mut sorted = present.clone();
    sorted.sort();
    sorted.dedup();
    let mut sorted_signers = frame.signers.clone();
    sorted_signers.sort();
    sorted_signers.dedup();
    if sorted.len() < 2 || sorted_signers.len() < 2 {
        return Some("signature-not-dual");
    }
    // **Now the signatures are CHECKED, not counted.**
    //
    // Everything above this line is arithmetic on strings: how many there are, whether they differ. None of it establishes
    // that the signatures were made by the keys that claim them over the bytes being served, so a frame carrying two random
    // hex strings passed every check — which is the whole of ledger seq 53
    // (`a-frame-cannot-be-verified-by-a-third-party`).
    //
    // **What is signed is `signed_claim`, not the digest.** The producer signs
    // `frame\x1f{sequence}\x1f{digest}\x1f{started_ms}\x1f{expires_ms}`, which binds the frame's IDENTITY and its
    // LIFETIME to the body — so a signature cannot be lifted from one frame onto another with a different sequence or a
    // later deadline. Verifying against the bare digest would accept exactly that replay, so the same function builds the
    // claim on both sides rather than a second copy of the format living here.
    if frame.signers.len() != 2 {
        return Some("signature-absent");
    }
    let mut signers = frame.signers.clone();
    signers.sort();
    signers.dedup();
    if signers.len() < 2 {
        return Some("signature-not-dual");
    }
    let claim = signed_claim(frame.sequence, &frame.digest, frame.started_ms, frame.expires_ms);
    // **The envelope's `digest` is BARE hex, not the `blake3:`-prefixed form the frame carries.**
    //
    // `envelope::verify` recomputes `hex(blake3::hash(claim))` and compares it to `envelope.digest` directly, so a prefixed
    // value fails on the digest before the signature is ever examined — and it fails as `envelope-tampered`, which reads as
    // "the bytes changed" when nothing had. That is how the first version of this rejected a frame it had itself just
    // signed, and it is why the fixture below is built through the producer rather than by hand: two hand-built copies of
    // one format disagree, and the disagreement looks like a forgery.
    let envelope = Envelope {
        claim: claim.clone(),
        digest: {
            let mut hex = String::new();
            for byte in blake3::hash(claim.as_bytes()).as_bytes() {
                hex.push_str(&format!("{byte:02x}"));
            }
            hex
        },
        signers: frame.signers.clone(),
        signatures: frame.signatures.clone(),
    };
    if verify(&envelope).is_err() {
        return Some("signature-invalid");
    }
    None
}

/// Whether a peer address is permitted. Loopback only, and a refusal rather than a silent drop.
pub fn permit_peer(address: &str) -> Result<(), String> {
    let host = address.rsplit_once(':').map(|(host, _)| host).unwrap_or(address);
    let host = host.trim_matches(['[', ']']);
    if host == "127.0.0.1" || host == "::1" || host == "localhost" {
        Ok(())
    } else {
        Err("non-loopback-peer-refused".to_string())
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// What the transport actually is, named so a caller is never told something the code does not do.
///
/// The fixture requires TLS on every family surface, so this returning `plain-loopback` is an open gate rather
/// than a finished transport. It is reported truthfully instead of being described as TLS in a banner.
pub fn tls_state() -> &'static str {
    "plain-loopback, not tls: frames are signed but the channel is not encrypted"
}

/// Serve the streaming surface. One client at a time, because the workspace has two agents not a crowd.
///
/// **Measured, and it is a refusal:** the banner on this function said "tls" while `TcpListener::bind` opened a
/// plain socket with no `rustls` acceptor anywhere in the file. The frames were signed, so a tampered frame was
/// still refused, but the transport was not encrypted and the surface said it was. That is the
/// failed-read-reports-success pattern inside the surface that exists to prevent it, so the banner now states
/// what is actually true and `tls_state()` reports the same thing to a caller.
pub fn serve(port: u16, ttl_ms: u64) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("loopback-bind-failed: {error}"))?;
    let bound = listener.local_addr().map_err(|error| error.to_string())?;
    eprintln!(
        "streaming surface on 127.0.0.1:{} ({}; signed frames; ttl {ttl_ms}ms)",
        bound.port(),
        tls_state()
    );

    // **A desk that hears nothing must say so by name.** Measured 2026-12-12: a caller started the surface
    // and could not tell a calm server from a hung one, and a clone's selftest waited with no row. After
    // one lifetime with no peer the desk says it once, so the wait is a named state and not a silence.
    let heard = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let heard = heard.clone();
        let lifetime = ttl_ms.max(1);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(lifetime));
            if !heard.load(std::sync::atomic::Ordering::SeqCst) {
                eprintln!("stream-idle: no peer connected inside {lifetime}ms; the desk is waiting and says so");
            }
        });
    }
    // **The second way in, on the same desk.** The plain listener below keeps its loopback path. This one
    // asks for a family certificate and refuses a peer without one by name, so the Debian machine reaches
    // this desk and nothing else does.
    if let Some((tls_addr, tls_port, cert, key, ca)) = crate::tls::tls_material() {
        std::thread::spawn(move || {
            if let Err(code) = crate::tls::serve_tls(&tls_addr, tls_port, ttl_ms, &cert, &key, &ca) {
                eprintln!("tls-ingress-refused {code}");
            }
        });
    }

    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(stream) => stream,
            Err(_) => continue,
        };
        heard.store(true, std::sync::atomic::Ordering::SeqCst);
        // The peer is checked BEFORE anything is read. A non-loopback peer is refused by name.
        let peer = stream.peer_addr().map(|address| address.to_string()).unwrap_or_default();
        if let Err(refusal) = permit_peer(&peer) {
            eprintln!("refused {refusal} {peer}");
            continue;
        }
        // One peer is one thread.
        //
        // Measured 2026-12-12: a client at 127.0.0.1:65482 left the process table while its socket stayed
        // ESTABLISHED, so `handle` sat in `reader.lines()` and this desk answered no frame for hours. One
        // silent peer must not own the workspace, so each peer is served on its own thread.
        std::thread::spawn(move || {
            let _ = handle(stream, ttl_ms);
        });
    }
    Ok(())
}

/// One client session: read frames, refuse the bad ones, answer with a signed frame each time.
///
/// A peer that sends nothing for one frame lifetime is released by name (`peer-silent`) rather than waited
/// on forever, because a socket whose owner is gone never delivers a line.
fn handle(mut stream: TcpStream, ttl_ms: u64) -> Result<(), String> {
    use std::io::{BufRead, BufReader};
    let reader_stream = stream.try_clone().map_err(|error| error.to_string())?;
    let _ = reader_stream.set_read_timeout(Some(std::time::Duration::from_millis(ttl_ms)));
    let reader = BufReader::new(reader_stream);
    let mut sequence = 0u64;

    for line in reader.lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                let code = if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) {
                    "peer-silent"
                } else {
                    "peer-read-failed"
                };
                let refusal = signed_frame(sequence + 1, json!({
                    "held": false, "refusal": code,
                    "detail": "the peer sent no frame inside one lifetime, so the desk released it",
                }), ttl_ms);
                stream.write_all(format!("{refusal}\n").as_bytes()).ok();
                stream.flush().ok();
                break;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        sequence += 1;

        // A request/reply client is the legacy shape. Without a `stream` field the frame is refused rather than
        // answered, so a client learns it must stream instead of silently getting one reply.
        let Ok(request) = serde_json::from_str::<Value>(trimmed) else {
            let refusal = signed_frame(sequence, json!({
                "held": false, "refusal": "frame-malformed",
                "detail": "the frame is not JSON",
            }), ttl_ms);
            stream.write_all(format!("{refusal}\n").as_bytes()).ok();
            stream.flush().ok();
            continue;
        };

        if request.get("stream").and_then(Value::as_bool) != Some(true) {
            let refusal = signed_frame(sequence, json!({
                "held": false, "refusal": "non-streamed-format",
                "detail": "this surface streams; a request without stream:true is refused",
            }), ttl_ms);
            stream.write_all(format!("{refusal}\n").as_bytes()).ok();
            stream.flush().ok();
            continue;
        }

        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let arguments = request.get("params").cloned().unwrap_or(json!({}));
        let body = crate::mcp::call(method, &arguments);
        let frame = signed_frame(sequence, body, ttl_ms);

        // Flushed per frame, which is what makes it a stream rather than a buffered reply.
        stream.write_all(format!("{frame}\n").as_bytes()).map_err(|error| error.to_string())?;
        stream.flush().map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Build a signed frame. The signature covers the digest, and the digest covers the body.
/// The exact bytes a frame's signatures cover.
///
/// One function, used by the signer and by the verifier, so the two cannot disagree about what was signed. The
/// first version of the verification path rebuilt this string in two places with slightly different shapes, which
/// is how a signature scheme starts failing for no visible reason. Field separator, not JSON order: two processes
/// serialising the same map can emit different key orders, and a digest that depends on key order is a digest that
/// disagrees with itself.
pub fn signed_claim(sequence: u64, digest: &str, started_ms: u64, expires_ms: u64) -> String {
    format!("frame\x1f{sequence}\x1f{digest}\x1f{started_ms}\x1f{expires_ms}")
}

pub fn signed_frame(sequence: u64, body: Value, ttl_ms: u64) -> String {
    let digest = format!("blake3:{}", blake3::hash(
        serde_json::to_string(&body).unwrap_or_default().as_bytes()).to_hex());
    let started = now_ms();
    let expires = started + ttl_ms;

    // Sign the canonical claim, and publish the public keys alongside the signatures.
    //
    // The `signers` field is the fix for a real defect: the frame used to carry `signatures` and no signers, and
    // `sign_demo` discarded its keys on return, so no third party could verify a frame -- and neither could this
    // process. An outside auditor found it. A signature nobody can check is a decoration.
    let claim = signed_claim(sequence, &digest, started, expires);
    let signers = crate::envelope::demo_signers();
    let signatures = match Envelope::sign_demo(&claim) {
        Ok(pair) => pair,
        Err(_) => vec![String::new(), String::new()],
    };

    let frame = json!({
        "sequence": sequence,
        "digest": digest,
        "body": body,
        "signers": signers,
        "signatures": signatures,
        "started_ms": started,
        "expires_ms": expires,
    });
    let frame_text = serde_json::to_string(&frame).unwrap_or_default();
    // Keep the freshest frame on disk so `verify` can check one without the caller pasting JSON.
    //
    // This is a convenience, not a security boundary: a frame is verified from its own bytes, so a peer that
    // pastes its own bytes gets its own answer. The file only saves typing in the common case.
    let _ = std::fs::write("workspace.last-frame.json", &frame_text);
    frame_text
}

/// Verify a frame using **only what the frame itself carries**.
///
/// This is the function the surface lacked. It exists because the previous frame could not be verified by anyone:
/// the signatures were real Ed25519 signatures over real bytes, and the public keys had been thrown away. A peer
/// receiving such a frame could check the body digest and nothing else.
///
/// So verification is a property of the frame, not of the process that made it. If this returns `Ok`, a third
/// party holding the same bytes reaches the same conclusion.
pub fn verify_frame(frame_text: &str) -> Result<String, String> {
    let frame: Value = serde_json::from_str(frame_text).map_err(|_| "frame-malformed".to_string())?;

    // 1. The body digest. Recomputed, never trusted.
    let body = frame.get("body").cloned().unwrap_or(Value::Null);
    let declared = frame.get("digest").and_then(Value::as_str).unwrap_or("").to_string();
    let actual = format!("blake3:{}", blake3::hash(
        serde_json::to_string(&body).unwrap_or_default().as_bytes()).to_hex());
    if declared != actual {
        return Err("frame-tampered".to_string());
    }

    // 2. Freshness, from the frame's own signed deadlines.
    let sequence = frame.get("sequence").and_then(Value::as_u64).unwrap_or(0);
    let started = frame.get("started_ms").and_then(Value::as_u64).unwrap_or(0);
    let expires = frame.get("expires_ms").and_then(Value::as_u64).unwrap_or(0);
    if expires == 0 || expires <= started {
        return Err("probe-stale".to_string());
    }
    if now_ms() > expires {
        return Err("probe-stale".to_string());
    }

    // 3. The signatures, against the signers THE FRAME NAMES.
    let signers: Vec<String> = frame.get("signers").and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(|row| row.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let signatures: Vec<String> = frame.get("signatures").and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(|row| row.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if signers.len() != 2 || signatures.len() != 2 {
        return Err("signature-absent".to_string());
    }
    if signers[0] == signers[1] {
        return Err("signature-not-dual".to_string());
    }

    // 4. Rebuild the exact bytes that were signed, and check both signatures over it.
    let claim = signed_claim(sequence, &declared, started, expires);
    let envelope = crate::envelope::Envelope {
        digest: {
            let mut hex = String::new();
            for byte in blake3::hash(claim.as_bytes()).as_bytes() {
                hex.push_str(&format!("{byte:02x}"));
            }
            hex
        },
        claim,
        signers,
        signatures,
    };
    crate::envelope::verify(&envelope).map_err(str::to_string)
}

/// Prove every refusal fires, in the order the surface applies them.
pub fn selftest() -> Vec<crate::envelope::CheckRow> {
    use crate::envelope::CheckRow;

    let now = now_ms();
    let body = json!({ "held": true, "tool": "contour" });
    let digest = format!("blake3:{}", blake3::hash(
        serde_json::to_string(&body).unwrap_or_default().as_bytes()).to_hex());

    // **The fixture is GENUINELY signed, and that is the whole point of this selftest.**
    //
    // It used to build its "good" frame with `signatures: vec!["aa11", "bb22"]` — two arbitrary hex strings — and require
    // that frame to pass. So the row `a-fresh-dual-signed-frame-passes` held for a frame no key ever signed, which is the
    // same defect ledger seq 53 names in the surface: a signature-shaped value that nobody checks.
    //
    // That fixture and the checker agreed with each other and disagreed with the format, exactly as the synthetic shape
    // writer agreed with the additive `MoveTo` reader. A test whose fixture encodes the bug cannot see it.
    //
    // Now the fixture is produced by the same `signed_frame` the server uses, so this selftest proves the producer and the
    // verifier agree — and a real signature is the only thing that passes.
    let started = now;
    let expires = now + 60_000;
    let claim = signed_claim(1, &digest, started, expires);
    let signers = crate::envelope::demo_signers();
    let signatures = Envelope::sign_demo(&claim).unwrap_or_else(|_| vec![String::new(), String::new()]);

    let good = Frame {
        sequence: 1,
        body: body.clone(),
        digest: digest.clone(),
        signers: signers.clone(),
        signatures: signatures.clone(),
        started_ms: started,
        expires_ms: expires,
    };
    let mut rows: Vec<CheckRow> = Vec::new();

    rows.push(CheckRow {
        state: if refuse_frame(&good, now).is_none() { "held" } else { "REFUSED" },
        check: "a-fresh-dual-signed-frame-passes",
        detail: format!("{:?}", refuse_frame(&good, now)),
    });

    let stale = Frame { expires_ms: now - 1, ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&stale, now) == Some("probe-stale") { "held" } else { "REFUSED" },
        check: "a-stale-frame-is-refused",
        detail: format!("{:?}", refuse_frame(&stale, now)),
    });

    let tampered = Frame { digest: "blake3:wrong".into(), ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&tampered, now) == Some("frame-tampered") { "held" } else { "REFUSED" },
        check: "a-tampered-frame-is-refused",
        detail: format!("{:?}", refuse_frame(&tampered, now)),
    });

    let single = Frame { signatures: vec!["aa11".into()], ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&single, now) == Some("signature-absent") { "held" } else { "REFUSED" },
        check: "a-one-signature-frame-is-absent",
        detail: format!("{:?}", refuse_frame(&single, now)),
    });

    let one_key_twice = Frame { signatures: vec!["aa11".into(), "aa11".into()], ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&one_key_twice, now) == Some("signature-not-dual") { "held" } else { "REFUSED" },
        check: "one-key-twice-is-not-dual",
        detail: format!("{:?}", refuse_frame(&one_key_twice, now)),
    });

    // **A well-formed signature that is not THIS frame's must be refused.**
    //
    // Every row above tests shape: how many signatures, whether they differ. None of them can see a frame carrying two
    // plausible hex strings that no key signed — which is precisely the defect seq 53 records, and it means a checker that
    // only counted would pass a forged frame forever.
    //
    // So the signature of a DIFFERENT frame is transplanted here: correctly formed, signed by the right keys, and covering
    // the wrong claim. Only real verification refuses it.
    let other_claim = signed_claim(1, &digest, started, expires + 1_000);
    let other_signatures = Envelope::sign_demo(&other_claim).unwrap_or_default();
    let replayed = Frame { signatures: other_signatures, ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&replayed, now) == Some("signature-invalid") { "held" } else { "REFUSED" },
        check: "a-signature-lifted-from-another-frame-is-refused",
        detail: format!("{:?}", refuse_frame(&replayed, now)),
    });

    // And two arbitrary hex strings, which is what the old fixture used as a "good" frame, must now be refused.
    let forged = Frame { signatures: vec!["aa11".to_string(), "bb22".to_string()], ..good.clone() };
    rows.push(CheckRow {
        state: if refuse_frame(&forged, now) == Some("signature-invalid") { "held" } else { "REFUSED" },
        check: "a-signature-shaped-string-is-not-a-signature",
        detail: format!("{:?}", refuse_frame(&forged, now)),
    });

    rows.push(CheckRow {
        state: if permit_peer("127.0.0.1:5000").is_ok() { "held" } else { "REFUSED" },
        check: "loopback-is-permitted",
        detail: "127.0.0.1".to_string(),
    });
    rows.push(CheckRow {
        // 203.0.113.0/24 is TEST-NET-3, reserved for documentation, so the check names a non-loopback peer
        // without publishing a host address. The branch is the same: a peer off loopback is refused.
        state: if permit_peer("203.0.113.9:5000").is_err() { "held" } else { "REFUSED" },
        check: "a-non-loopback-peer-is-refused",
        detail: "203.0.113.9".to_string(),
    });

    // A frame must be verifiable by a third party holding ONLY the frame. This is the check the surface lacked,
    // and its absence is why frames carried two real signatures and no public key: nobody could check them, not
    // even this process. An outside auditor found it. A signature nobody can check is a decoration.
    let frame = signed_frame(1, json!({ "held": true, "detail": "the verification check's own frame" }), 60_000);
    let verified = verify_frame(&frame);
    rows.push(CheckRow {
        state: if verified.is_ok() { "held" } else { "REFUSED" },
        check: "a-frame-verifies-from-its-own-bytes-alone",
        detail: match &verified { Ok(how) => how.clone(), Err(code) => code.clone() },
    });

    // And the frame must actually carry the signers, or the check above could pass on a frame that does not.
    let parsed: Value = serde_json::from_str(&frame).unwrap_or(Value::Null);
    let signers = parsed.get("signers").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
    rows.push(CheckRow {
        state: if signers == 2 { "held" } else { "REFUSED" },
        check: "a-frame-names-the-two-keys-that-signed-it",
        detail: format!("{signers} signer(s) in the frame"),
    });

    // A frame whose body was edited must fail its own digest.
    let tampered = frame.replace("\"held\":true", "\"held\":false");
    let tampered_result = verify_frame(&tampered);
    rows.push(CheckRow {
        state: if tampered_result.is_err() { "held" } else { "REFUSED" },
        check: "a-frame-edited-after-signing-is-refused",
        detail: match &tampered_result { Ok(how) => how.clone(), Err(code) => code.clone() },
    });

    // A frame with its signers stripped must be refused, since that is what the old frame looked like.
    let stripped = frame.replace("\"signers\":[\"", "\"nosigners\":[\"");
    let stripped_result = verify_frame(&stripped);
    rows.push(CheckRow {
        state: if stripped_result.as_ref().map(|_| false).unwrap_or(true) { "held" } else { "REFUSED" },
        check: "a-frame-without-its-signers-is-refused",
        detail: match &stripped_result { Ok(how) => how.clone(), Err(code) => code.clone() },
    });

    // Two frames in one session must be signed by the SAME keys, or a peer cannot follow a conversation. The old
    // `sign_demo` generated a fresh pair per call, so every frame was signed by a different identity.
    let first = verify_frame(&signed_frame(1, json!({"n": 1}), 60_000)).is_ok();
    let second = verify_frame(&signed_frame(2, json!({"n": 2}), 60_000)).is_ok();
    rows.push(CheckRow {
        state: if first && second { "held" } else { "REFUSED" },
        check: "two-frames-in-a-session-are-both-verifiable",
        detail: format!("frame 1 {first}, frame 2 {second}"),
    });

    // The transport must describe itself truthfully. This row holds when the report says the channel is NOT
    // encrypted, because that is what the code does: the frames are signed and the bytes are plain. A banner
    // that said "tls" over a plain `TcpListener` was this check's absence.
    let state = tls_state();
    rows.push(CheckRow {
        state: if state.contains("not tls") { "held" } else { "REFUSED" },
        check: "the-transport-reports-what-it-actually-is",
        detail: state.to_string(),
    });

    rows
}
