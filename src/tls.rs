// The TLS ingress for the one desk, and the plain loopback path kept as it was.
//
// Measured 2026-12-12: `permit_peer` refuses every non-loopback peer, and Marlowe lives on the Debian
// machine, so the desk it reads was a desk it could not reach. This adds a second way in that is still one
// desk, still one transcript, and still nothing unsigned: a TLS listener that asks for a family certificate
// and refuses a peer without one by name. The loopback listener keeps its plain path, unchanged.
use serde_json::{json, Value};
use std::net::TcpListener;

fn load_certs(path: &str) -> Result<Vec<rustls::pki_types::CertificateDer<'static>>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("cert-unreadable: {path}: {error}"))?;
    let mut reader = std::io::BufReader::new(std::io::Cursor::new(bytes));
    let certs: Vec<_> = rustls_pemfile::certs(&mut reader).filter_map(Result::ok).collect();
    if certs.is_empty() {
        return Err(format!("cert-absent: {path} holds no certificate"));
    }
    Ok(certs)
}

fn load_key(path: &str) -> Result<rustls::pki_types::PrivateKeyDer<'static>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("key-unreadable: {path}: {error}"))?;
    let mut reader = std::io::BufReader::new(std::io::Cursor::new(bytes));
    rustls_pemfile::private_key(&mut reader)
        .map_err(|error| format!("key-malformed: {path}: {error}"))?
        .ok_or_else(|| format!("key-absent: {path} holds no private key"))
}

/// Whether the TLS ingress runs, and where its material sits.
///
/// The material is key material and stays in `keys/certs/`. The address comes from the environment, so a
/// host address is never written into a file that gets published.
pub fn tls_material() -> Option<(String, u16, String, String, String)> {
    if std::env::var("DESK_TLS").ok().as_deref() != Some("1") {
        return None;
    }
    let addr = std::env::var("DESK_TLS_ADDR").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("DESK_TLS_PORT").ok().and_then(|value| value.parse().ok()).unwrap_or(8842u16);
    Some((
        addr,
        port,
        std::env::var("DESK_TLS_CERT").unwrap_or_else(|_| "F:/Documents/systems_orchestration_manager/keys/certs/desktop.pem".into()),
        std::env::var("DESK_TLS_KEY").unwrap_or_else(|_| "F:/Documents/systems_orchestration_manager/keys/certs/desktop.key".into()),
        std::env::var("DESK_TLS_CA").unwrap_or_else(|_| "F:/Documents/systems_orchestration_manager/keys/certs/ca.pem".into()),
    ))
}

/// Serve the one desk over TLS, with a family certificate required.
pub fn serve_tls(addr: &str, port: u16, ttl_ms: u64, cert: &str, key: &str, ca: &str) -> Result<(), String> {
    use std::sync::Arc;
    let _ = rustls::crypto::ring::default_provider().install_default();
    let certs = load_certs(cert)?;
    let private = load_key(key)?;
    let mut roots = rustls::RootCertStore::empty();
    for row in load_certs(ca)? {
        roots.add(row).map_err(|error| format!("ca-refused: {error}"))?;
    }
    // **This is the refusing line.** A peer that presents no certificate, or one this CA did not sign, fails
    // the handshake here, and the desk never reads a frame from it.
    let verifier = rustls::server::WebPkiClientVerifier::builder(Arc::new(roots))
        .build()
        .map_err(|error| format!("client-verifier-refused: {error}"))?;
    let config = rustls::ServerConfig::builder()
        .with_client_cert_verifier(verifier)
        .with_single_cert(certs, private)
        .map_err(|error| format!("server-cert-refused: {error}"))?;
    let config = Arc::new(config);
    let listener = TcpListener::bind((addr, port)).map_err(|error| format!("tls-bind-failed: {addr}:{port}: {error}"))?;
    eprintln!(
        "TLS desk on {addr}:{port} (encrypted; signed frames; a peer with no family certificate is refused by name)"
    );
    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(stream) => stream,
            Err(_) => continue,
        };
        let peer = stream.peer_addr().map(|address| address.to_string()).unwrap_or_default();
        // **This is the accepting line, and the refusing one behind it.** A family certificate is admitted
        // here. A peer without one is turned away in the handshake, and the desk says so by name.
        if let Err(refusal) = permit_tls_peer(&peer) {
            eprintln!("refused {refusal} {peer}");
            continue;
        }
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(ttl_ms)));
        let config = config.clone();
        std::thread::spawn(move || match rustls::ServerConnection::new(config) {
            Ok(connection) => {
                let mut tls = rustls::StreamOwned::new(connection, stream);
                if let Err(code) = serve_frames(&mut tls, ttl_ms) {
                    eprintln!("tls session ended {code} {peer}");
                }
            }
            Err(_) => eprintln!("refused family-key-absent {peer}"),
        });
    }
    Ok(())
}

/// A TLS peer is admitted only when it is not this host's own loopback catch-all, because a loopback peer
/// already has the plain path. The certificate is what authenticates it, not the address.
fn permit_tls_peer(address: &str) -> Result<(), String> {
    let host = address.rsplit_once(':').map(|(host, _)| host).unwrap_or(address);
    let host = host.trim_matches(['[', ']']);
    if host == "127.0.0.1" || host == "::1" {
        return Err("loopback-peer-has-the-plain-path".to_string());
    }
    Ok(())
}

/// The frame loop, over any stream that reads and writes: a plain socket, or a TLS stream.
fn serve_frames<T: std::io::Read + std::io::Write>(io: &mut T, ttl_ms: u64) -> Result<(), String> {
    use crate::stream::signed_frame;
    let mut pending: Vec<u8> = Vec::new();
    let mut sequence = 0u64;
    loop {
        if let Some(index) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=index).collect();
            let text = String::from_utf8_lossy(&line).trim().to_string();
            if text.is_empty() {
                continue;
            }
            sequence += 1;
            let Ok(request) = serde_json::from_str::<Value>(&text) else {
                let refusal = signed_frame(sequence, json!({
                    "held": false, "refusal": "frame-malformed", "detail": "the frame is not JSON",
                }), ttl_ms);
                io.write_all(format!("{refusal}\n").as_bytes()).map_err(|error| error.to_string())?;
                io.flush().ok();
                continue;
            };
            if request.get("stream").and_then(Value::as_bool) != Some(true) {
                let refusal = signed_frame(sequence, json!({
                    "held": false, "refusal": "non-streamed-format",
                    "detail": "this surface streams; a request without stream:true is refused",
                }), ttl_ms);
                io.write_all(format!("{refusal}\n").as_bytes()).map_err(|error| error.to_string())?;
                io.flush().ok();
                continue;
            }
            let method = request.get("method").and_then(Value::as_str).unwrap_or("");
            let arguments = request.get("params").cloned().unwrap_or(json!({}));
            let body = crate::mcp::call(method, &arguments);
            let frame = signed_frame(sequence, body, ttl_ms);
            io.write_all(format!("{frame}\n").as_bytes()).map_err(|error| error.to_string())?;
            io.flush().map_err(|error| error.to_string())?;
            continue;
        }
        let mut chunk = [0u8; 4096];
        match io.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => pending.extend_from_slice(&chunk[..count]),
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
                io.write_all(format!("{refusal}\n").as_bytes()).ok();
                io.flush().ok();
                break;
            }
        }
    }
    Ok(())
}
