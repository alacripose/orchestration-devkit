//! The desk's own render readout, as an act of this door.
//!
//! ## Why this is not `film` or `stills`
//!
//! `film`, `stills`, `player` and `sweep` measure movies: what frame the player window paints and
//! what the movie's own control records decided. The desk is not a movie and has no frame counter.
//! Its readout is the one Popit itself serves: `windowState`, the probe the desk's own page answers —
//! `mode`, `name`, `identity`, `panel`, `toast` (the window's height), `surface` and `trace`.
//!
//! ## The route
//!
//! One typed act: ask the desk to load one app's own window in its measurement view, then read
//! `windowState` from the page that view is showing. It is headless: it never opens the desk's window
//! and it never needs `--interactive`. It talks to the desk's loopback API port (5307), which is the
//! machine talking to itself; there is no surface link in the answer.
//!
//! Refusals by name: `desk-act-not-ticketed`, `desk-app-refused` (the app, or the shell's own code for
//! it), `desk-not-answering` (the measurement port does not answer), `desk-state-absent` (the desk
//! answered no readout inside the wait), `desk-state-unreadable`.
use crate::envelope::CheckRow;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;

pub const PORT: u16 = 5307;
pub const APPS: [&str; 4] = ["dialin", "settings", "store", "springboard"];

fn refusal(code: &str, detail: impl Into<String>) -> Value {
    json!({ "held": false, "refusal": code, "detail": detail.into() })
}

/// An app name the readout may name: one of the shell's apps, and nothing that could be a path.
pub fn app_allowed(app: &str) -> bool {
    APPS.contains(&app) || app == "desk"
}

fn http(port: u16, method: &str, path: &str, body: Option<&str>) -> Result<(String, String), String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .map_err(|error| format!("desk-not-answering: {error}"))?;
    let payload = body.unwrap_or("");
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(request.as_bytes())
        .map_err(|error| format!("desk-not-answering: {error}"))?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)
        .map_err(|error| format!("desk-not-answering: {error}"))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((text.as_str(), ""));
    let status = head.lines().next().unwrap_or("").to_string();
    let body = if head.to_lowercase().contains("transfer-encoding: chunked") {
        let mut out = String::new();
        let mut rest = rest;
        while let Some((size_line, tail)) = rest.split_once("\r\n") {
            let size = usize::from_str_radix(size_line.trim(), 16).unwrap_or(0);
            if size == 0 {
                break;
            }
            if tail.len() < size {
                out.push_str(tail);
                break;
            }
            out.push_str(&tail[..size]);
            rest = tail[size..].trim_start_matches("\r\n");
        }
        out
    } else {
        rest.to_string()
    };
    Ok((status, body))
}

fn value_of(body: &str, key: &str) -> Option<Value> {
    let parsed: Value = serde_json::from_str(body).ok()?;
    parsed.get(key).cloned()
}

/// Read one app's window readout from the desk that is already running.
pub fn state(app: &str, ticket: &str) -> Value {
    state_with(PORT, app, ticket)
}

/// The same act against a named port, so a selftest can point at a port with nothing behind it.
pub fn state_with(port: u16, app: &str, ticket: &str) -> Value {
    if ticket.trim().is_empty() {
        return refusal("desk-act-not-ticketed", "a measurement of the desk is an act and needs a ticket");
    }
    if !app_allowed(app) {
        return refusal("desk-app-refused", format!("{app} is not an app the shell serves"));
    }
    let asked = json!({ "app": app }).to_string();
    let (status, body) = match http(port, "POST", "/api/toast/window/audit", Some(&asked)) {
        Ok(pair) => pair,
        Err(code) => {
            let named = code.split_once(':').map(|(head, _)| head.to_string())
                .unwrap_or_else(|| "desk-not-answering".to_string());
            return refusal(&named, code);
        }
    };
    let routed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if !status.contains("200") || routed.get("ok").and_then(Value::as_bool) != Some(true) {
        let code = routed.get("refused").and_then(Value::as_str).unwrap_or("desk-route-refused");
        return json!({ "held": false, "refusal": "desk-app-refused", "app": app,
                       "detail": code, "route": routed.get("route").cloned().unwrap_or(Value::Null) });
    }
    let route = routed.get("route").and_then(Value::as_str).unwrap_or("").to_string();
    // A fresh `windowState` per poll: the desk keeps the value a probe id produced, so re-reading one
    // id would answer with the page as it was and never with the page the route loaded.
    let probe = json!({ "name": "windowState" }).to_string();
    // Poll until the page the view is showing is the app that was asked for. A readout that arrives
    // before the route finishes loading is the page the view was on before, and reporting it as this
    // app's window would be the same class of wrong answer the door exists to refuse.
    let expected = app;
    let mut waited = 0u32;
    let mut last = Value::Null;
    while waited < 60 {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        waited += 1;
        let (_, asked_body) = match http(port, "POST", "/api/toast/window/eval", Some(&probe)) {
            Ok(pair) => pair,
            Err(code) => return refusal("desk-not-answering", code),
        };
        let Some(key) = value_of(&asked_body, "id").and_then(|id| id.as_str().map(str::to_string)) else {
            continue;
        };
        let mut text = String::new();
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let path = format!("/api/toast/window/eval?id={key}");
            let (_, body) = match http(port, "GET", &path, None) {
                Ok(pair) => pair,
                Err(_) => continue,
            };
            if let Some(value) = value_of(&body, "value").and_then(|v| v.as_str().map(str::to_string)) {
                text = value;
                break;
            }
        }
        if text.is_empty() {
            continue;
        }
        let Ok(readout) = serde_json::from_str::<Value>(&text) else {
            return refusal("desk-state-unreadable", text.chars().take(200).collect::<String>());
        };
        let mode = readout.get("mode").and_then(Value::as_str).unwrap_or("").to_string();
        // The page writes its mode from the query string before its body boots, so a matching mode
        // with no name is a window that has not drawn the app yet. Waiting for the name is what makes
        // this readout the app's window and not the page it was on.
        let named = readout.get("name").and_then(Value::as_str).unwrap_or("").trim();
        let showing = if expected == "desk" {
            mode.is_empty()
        } else {
            mode == expected && !named.is_empty()
        };
        last = readout.clone();
        if !showing {
            continue;
        }
        let digest = format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex());
        return json!({
            "held": true,
            "refusal": Value::Null,
            "app": app,
            "route": route,
            "window": "measurement",
            "polls": waited,
            "mode": readout.get("mode").cloned().unwrap_or(Value::Null),
            "name": readout.get("name").cloned().unwrap_or(Value::Null),
            "identity": readout.get("identity").cloned().unwrap_or(Value::Null),
            "panel": readout.get("panel").cloned().unwrap_or(Value::Null),
            "toast": readout.get("toast").cloned().unwrap_or(Value::Null),
            "surface": readout.get("surface").cloned().unwrap_or(Value::Null),
            "readout": readout,
            "readout_digest": digest,
            "ticket": ticket,
        });
    }
    if last.is_null() {
        refusal("desk-state-absent", format!("no windowState readout in {waited} polls"))
    } else {
        json!({ "held": false, "refusal": "desk-wrong-window", "app": app,
                "detail": format!("after {waited} polls the view still showed {}",
                                  last.get("name").and_then(Value::as_str).unwrap_or("?")),
                "readout": last })
    }
}

/// Prove each measurement refusal fires.
pub fn selftest() -> Vec<CheckRow> {
    let row = |state: &'static str, check: &'static str, detail: String| CheckRow { state, check, detail };
    let mut rows = Vec::new();
    let unticketed = state_with(PORT, "store", "");
    rows.push(match unticketed["refusal"].as_str() {
        Some("desk-act-not-ticketed") => row("held", "desk-act-needs-a-ticket",
                                             "refused desk-act-not-ticketed".into()),
        other => row("refused", "desk-act-needs-a-ticket", format!("answered {other:?}")),
    });
    let unknown = state_with(PORT, "evil\"} injection", "T-SELFTEST@systems_orchestration_manager");
    rows.push(match unknown["refusal"].as_str() {
        Some("desk-app-refused") => row("held", "desk-app-refused",
                                        "a name the shell does not serve is refused by name".into()),
        other => row("refused", "desk-app-refused", format!("answered {other:?}")),
    });
    // Port 1 has nothing behind it, so the refusal is measured rather than assumed.
    let closed = state_with(1, "store", "T-SELFTEST@systems_orchestration_manager");
    rows.push(match closed["refusal"].as_str() {
        Some("desk-not-answering") => row("held", "desk-not-answering",
                                          "a port with nothing behind it is refused by name".into()),
        other => row("refused", "desk-not-answering", format!("answered {other:?}")),
    });
    rows
}
