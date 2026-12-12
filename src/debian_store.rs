//! The Debian store, as a typed act of this door.
//!
//! The store on that machine is two documents: `docs/app-store.json` (what is published) and
//! `apps.json` (what is installed), with an optional `store-subscriptions.json` naming what this
//! desk has taken. There is no service and no shell here: each action reads those bytes, changes the
//! one field the action names, writes them back through `/usr/bin/tee`, and reads them again so the
//! answer carries the digest before and after.
//!
//! Refusals, each by name: `debian-store-act-refused` (not list, install, remove or subscribe),
//! `debian-store-app-refused` (not a lowercase app name), `debian-store-revision-refused` (not a
//! positive integer), `debian-store-absent` (the store does not publish that app),
//! `debian-store-unreadable`, `debian-store-write-refused`, `debian-store-digest-mismatch` (the
//! bytes read back are not the bytes written).
use crate::debian;
use crate::envelope::CheckRow;
use serde_json::{json, Map, Value};

const STORE: &str = "/srv/popit-shell/docs/app-store.json";
const REGISTRY: &str = "/srv/popit-shell/apps.json";
const SUBSCRIBED: &str = "/srv/popit-shell/store-subscriptions.json";

fn refusal(code: &str, detail: impl Into<String>) -> Value {
    json!({ "held": false, "refusal": code, "detail": detail.into() })
}

pub fn app_allowed(app: &str) -> bool {
    !app.is_empty()
        && app.len() < 40
        && app.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
}

/// Read one document on the machine, or the refusal that stopped it.
fn read_document(path: &str, ticket: &str) -> Result<Vec<u8>, Value> {
    let answer = debian::read(path, ticket);
    if answer["held"].as_bool() != Some(true) {
        return Err(answer);
    }
    match answer["content"].as_str() {
        Some(text) => Ok(text.as_bytes().to_vec()),
        None => Err(refusal("debian-store-unreadable", format!("{path} answered no bytes"))),
    }
}

/// Write one document on the machine through `tee`, then read it back and compare the digest.
fn write_document(path: &str, bytes: &[u8], ticket: &str) -> Result<String, Value> {
    let before = format!("blake3:{}", blake3::hash(bytes).to_hex());
    match debian::write_bytes(path, bytes, ticket) {
        Ok(()) => {}
        Err(answer) => return Err(answer),
    }
    let again = read_document(path, ticket)?;
    let after = format!("blake3:{}", blake3::hash(&again).to_hex());
    if after != before {
        return Err(json!({ "held": false, "refusal": "debian-store-digest-mismatch",
                           "path": path, "written": before, "read_back": after,
                           "detail": "the bytes on the machine are not the bytes that were written" }));
    }
    Ok(after)
}

fn parse(bytes: &[u8], path: &str) -> Result<Value, Value> {
    serde_json::from_slice(bytes)
        .map_err(|error| refusal("debian-store-unreadable", format!("{path}: {error}")))
}

/// One action on the Debian store.
pub fn act(action: &str, app: &str, revision: u64, ticket: &str) -> Value {
    if ticket.trim().is_empty() {
        return refusal("debian-act-not-ticketed", "a store act on the machine needs a ticket");
    }
    if !matches!(action, "list" | "install" | "remove" | "subscribe") {
        return refusal("debian-store-act-refused", format!("{action} is not a store action"));
    }
    let public = debian::read(STORE, ticket);
    if public["held"].as_bool() != Some(true) {
        return public;
    }
    let store: Value = match serde_json::from_str(public["content"].as_str().unwrap_or("{}")) {
        Ok(store) => store,
        Err(error) => return refusal("debian-store-unreadable", format!("{STORE}: {error}")),
    };
    let store_digest = public["digest"].as_str().unwrap_or("").to_string();
    if action == "list" {
        let rows: Vec<Value> = (store["apps"].as_array().cloned().unwrap_or_default())
            .into_iter()
            .map(|row| json!({ "name": row["name"], "kind": row["kind"],
                               "revision": row["revision"], "ui_audit": row["ui_audit"],
                               "verified": row["verified"], "identity": row["identity"] }))
            .collect();
        return json!({ "held": true, "refusal": Value::Null, "action": "list",
                       "store": STORE, "store_digest": store_digest, "apps": rows,
                       "count": rows.len(), "ticket": ticket });
    }
    if !app_allowed(app) {
        return refusal("debian-store-app-refused", format!("{app:?} is not an app name"));
    }
    if revision == 0 {
        return refusal("debian-store-revision-refused", "a store act names a positive revision");
    }
    let published = (store["apps"].as_array().cloned().unwrap_or_default())
        .into_iter()
        .find(|row| row["name"].as_str() == Some(app));
    let Some(published) = published else {
        return refusal("debian-store-absent", format!("{STORE} does not publish {app}"));
    };
    let published_revision = published["revision"].as_u64().unwrap_or(0);
    // The act names the revision it expects. A revision the store does not publish is refused by name,
    // because installing "some version" would write a claim the store never made.
    if revision != published_revision {
        return refusal("debian-store-revision-refused",
                       format!("{STORE} publishes {app} at {published_revision}, not {revision}"));
    }

    let registry_bytes = match read_document(REGISTRY, ticket) {
        Ok(bytes) => bytes,
        Err(answer) => return answer,
    };
    let mut registry = match parse(&registry_bytes, REGISTRY) {
        Ok(document) => document,
        Err(answer) => return answer,
    };
    let before = format!("blake3:{}", blake3::hash(&registry_bytes).to_hex());
    if !registry.get("apps").map(Value::is_object).unwrap_or(false) {
        registry["apps"] = json!({});
    }
    let installed = registry["apps"].as_object().map(|map| map.contains_key(app)).unwrap_or(false);

    let mut wrote = Vec::new();
    match action {
        "install" => {
            let entry = json!({
                "digest": published["identity"].as_str().unwrap_or("")
                    .split('+').nth(1).unwrap_or("").to_string(),
                "driver": published["driver"].as_str().unwrap_or(""),
                "identity": published["identity"].as_str().unwrap_or(""),
                "package": format!("packages\\\\app-{app}@{published_revision}"),
                "payload_digest": published["identity"].as_str().unwrap_or("")
                    .split('+').nth(1).unwrap_or("").to_string(),
                "published_at": published["published_at"].as_str().unwrap_or(""),
                "revision": published_revision,
                "ui_audit": published["ui_audit"].as_str().unwrap_or("pending"),
            });
            if let Some(map) = registry["apps"].as_object_mut() {
                map.insert(app.to_string(), entry);
            }
            wrote.push((REGISTRY, registry));
            let mut subscribed = match subscriptions(ticket) {
                Ok(names) => names,
                Err(answer) => return answer,
            };
            if !subscribed.iter().any(|name| name == app) {
                subscribed.push(app.to_string());
            }
            wrote.push((SUBSCRIBED, subscriptions_document(&subscribed)));
        }
        "remove" => {
            if !installed {
                return refusal("debian-store-absent", format!("{REGISTRY} does not hold {app}"));
            }
            // Taking an app off takes everything the desk recorded about it off: the package entry,
            // its subscription row and its name in the list. A subscription left behind would say
            // the desk still holds an app it just gave back.
            if let Some(map) = registry["apps"].as_object_mut() {
                map.remove(app);
            }
            if let Some(map) = registry["subscribed"].as_object_mut() {
                map.remove(app);
            }
            wrote.push((REGISTRY, registry));
            let mut subscribed = match subscriptions(ticket) {
                Ok(names) => names,
                Err(answer) => return answer,
            };
            let kept: Vec<String> = subscribed.iter().filter(|name| *name != app).cloned().collect();
            if kept.len() != subscribed.len() {
                subscribed = kept;
                wrote.push((SUBSCRIBED, subscriptions_document(&subscribed)));
            }
        }
        "subscribe" => {
            let mut subscribed = match subscriptions(ticket) {
                Ok(names) => names,
                Err(answer) => return answer,
            };
            if !subscribed.iter().any(|name| name == app) {
                subscribed.push(app.to_string());
            }
            // A subscription is a change to the registry as well as to the list: the registry entry
            // says which revision this desk subscribed to and when, so reading `apps.json` alone
            // answers what the desk took from the store.
            if let Some(map) = registry["subscribed"].as_object_mut() {
                map.insert(app.to_string(), json!({ "revision": published_revision,
                                                    "at": crate::utc_now_iso(),
                                                    "identity": published["identity"] }));
            } else {
                registry["subscribed"] = json!({ app: { "revision": published_revision,
                                                        "at": crate::utc_now_iso(),
                                                        "identity": published["identity"] } });
            }
            wrote.push((REGISTRY, registry));
            wrote.push((SUBSCRIBED, subscriptions_document(&subscribed)));
        }
        _ => {}
    }

    let mut receipts = Vec::new();
    for (path, document) in wrote {
        let bytes = serde_json::to_vec_pretty(&document).unwrap_or_default();
        match write_document(path, &bytes, ticket) {
            Ok(after) => receipts.push(json!({ "path": path, "digest": after,
                                               "bytes": bytes.len() })),
            Err(answer) => return answer,
        }
    }
    json!({
        "held": true,
        "refusal": Value::Null,
        "action": action,
        "app": app,
        "revision": published_revision,
        "before": { "store": store_digest, "registry": before },
        "after": receipts,
        "installed": installed,
        "ticket": ticket,
    })
}

/// An identity is only published when it names the app at the revision it is published at: an
/// identity for a different app, or for a different revision, would be a store row that claims
/// something the package never said.
fn identity_matches(app: &str, revision: u64, identity: &str) -> bool {
    let wanted = format!("app-{app}@{revision}+blake3:");
    if !identity.starts_with(&wanted) {
        return false;
    }
    let digest = &identity[wanted.len()..];
    digest.len() == 64 && digest.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Publish one app on the Debian store: add or replace its row in `docs/app-store.json`.
///
/// This is the typed form of the store document's own change. It writes the file it read, so the
/// digest before and after is the receipt, and it refuses a row whose identity does not name the
/// app at the revision being published.
pub fn publish(app: &str, revision: u64, identity: &str, kind: &str, driver: &str, audit: &str,
               ticket: &str) -> Value {
    if ticket.trim().is_empty() {
        return refusal("debian-act-not-ticketed", "a publish on the machine needs a ticket");
    }
    if !app_allowed(app) {
        return refusal("debian-store-app-refused", format!("{app:?} is not an app name"));
    }
    if revision == 0 {
        return refusal("debian-store-revision-refused", "a publish names a positive revision");
    }
    if !matches!(kind, "window" | "phone") {
        return refusal("debian-store-kind-refused", format!("{kind:?} is not a store kind"));
    }
    if !matches!(audit, "passed" | "pending" | "refused") {
        return refusal("debian-store-audit-refused", format!("{audit:?} is not an audit state"));
    }
    if !identity_matches(app, revision, identity) {
        return refusal("debian-store-identity-refused",
                       format!("{identity} does not name {app} at revision {revision}"));
    }
    let bytes = match read_document(STORE, ticket) {
        Ok(bytes) => bytes,
        Err(answer) => return answer,
    };
    let before = format!("blake3:{}", blake3::hash(&bytes).to_hex());
    let mut store = match parse(&bytes, STORE) {
        Ok(document) => document,
        Err(answer) => return answer,
    };
    if !store.get("apps").map(Value::is_array).unwrap_or(false) {
        store["apps"] = json!([]);
    }
    let mut rows: Vec<Value> = store["apps"].as_array().cloned().unwrap_or_default();
    let row = json!({
        "name": app,
        "kind": kind,
        "identity": identity,
        "revision": revision,
        "ui_audit": audit,
        // Verified is what the publisher asserts here: the identity names this app at this revision.
        // The audit is a separate word and stays a separate word.
        "verified": true,
        "driver": driver,
        "summary": "",
        "published_at": crate::utc_now_iso(),
    });
    let replaced = rows.iter().position(|item| item["name"].as_str() == Some(app));
    let action = if replaced.is_some() { "replaced" } else { "added" };
    match replaced {
        Some(index) => rows[index] = row,
        None => rows.push(row),
    }
    store["apps"] = json!(rows);
    let written = serde_json::to_vec_pretty(&store).unwrap_or_default();
    let after = match write_document(STORE, &written, ticket) {
        Ok(digest) => digest,
        Err(answer) => return answer,
    };
    json!({
        "held": true,
        "refusal": Value::Null,
        "action": "publish",
        "change": action,
        "app": app,
        "revision": revision,
        "identity": identity,
        "before": before,
        "after": after,
        "bytes": written.len(),
        "ticket": ticket,
    })
}

fn subscriptions(ticket: &str) -> Result<Vec<String>, Value> {
    let answer = debian::read(SUBSCRIBED, ticket);
    if answer["held"].as_bool() != Some(true) {
        // A file that is not there yet is an empty subscription list, and the first install creates it.
        return Ok(Vec::new());
    }
    let bytes = answer["content"].as_str().unwrap_or("{}").as_bytes().to_vec();
    let document = parse(&bytes, SUBSCRIBED)?;
    Ok((document["apps"].as_array().cloned().unwrap_or_default())
        .into_iter()
        .filter_map(|row| row.as_str().map(str::to_string))
        .collect())
}

fn subscriptions_document(names: &[String]) -> Value {
    let mut sorted = names.to_vec();
    sorted.sort();
    let mut map = Map::new();
    map.insert("schema".to_string(), json!("popit.store-subscriptions/1"));
    map.insert("source".to_string(), json!("debian"));
    map.insert("apps".to_string(), json!(sorted));
    Value::Object(map)
}

/// Prove each store refusal fires without writing anything.
pub fn selftest() -> Vec<CheckRow> {
    let row = |state: &'static str, check: &'static str, detail: String| CheckRow { state, check, detail };
    let mut rows = Vec::new();
    let unticketed = act("install", "store", 1, "");
    rows.push(match unticketed["refusal"].as_str() {
        Some("debian-act-not-ticketed") => row("held", "debian-store-needs-a-ticket",
                                               "refused debian-act-not-ticketed".into()),
        other => row("refused", "debian-store-needs-a-ticket", format!("answered {other:?}")),
    });
    let unknown = act("delete", "store", 1, "T-SELFTEST@systems_orchestration_manager");
    rows.push(match unknown["refusal"].as_str() {
        Some("debian-store-act-refused") => row("held", "debian-store-act-refused",
                                                "an unknown action is refused by name".into()),
        other => row("refused", "debian-store-act-refused", format!("answered {other:?}")),
    });
    let bad_name = act("install", "../../etc/passwd", 1, "T-SELFTEST@systems_orchestration_manager");
    rows.push(match bad_name["refusal"].as_str() {
        Some("debian-store-app-refused") => row("held", "debian-store-app-refused",
                                                "a path-shaped name is refused by name".into()),
        other => row("refused", "debian-store-app-refused", format!("answered {other:?}")),
    });
    let forged = publish("store", 9, "app-settings@9+blake3:480fc1cc613f19c0f0251678d1ac2cb9213d684a16dfac00ccf7e1a5d8c91a76",
                         "window", "cua-chat", "pending", "T-SELFTEST@systems_orchestration_manager");
    rows.push(match forged["refusal"].as_str() {
        Some("debian-store-identity-refused") => row("held", "debian-store-identity-refused",
                                                    "an identity for another app is refused by name".into()),
        other => row("refused", "debian-store-identity-refused", format!("answered {other:?}")),
    });
    let bad_kind = publish("store", 9, "app-store@9+blake3:480fc1cc613f19c0f0251678d1ac2cb9213d684a16dfac00ccf7e1a5d8c91a76",
                           "tile", "cua-chat", "pending", "T-SELFTEST@systems_orchestration_manager");
    rows.push(match bad_kind["refusal"].as_str() {
        Some("debian-store-kind-refused") => row("held", "debian-store-kind-refused",
                                                 "an unknown kind is refused by name".into()),
        other => row("refused", "debian-store-kind-refused", format!("answered {other:?}")),
    });
    let bad_audit = publish("store", 9, "app-store@9+blake3:480fc1cc613f19c0f0251678d1ac2cb9213d684a16dfac00ccf7e1a5d8c91a76",
                            "window", "cua-chat", "great", "T-SELFTEST@systems_orchestration_manager");
    rows.push(match bad_audit["refusal"].as_str() {
        Some("debian-store-audit-refused") => row("held", "debian-store-audit-refused",
                                                  "an unknown audit state is refused by name".into()),
        other => row("refused", "debian-store-audit-refused", format!("answered {other:?}")),
    });
    let bad_revision = act("install", "store", 0, "T-SELFTEST@systems_orchestration_manager");
    rows.push(match bad_revision["refusal"].as_str() {
        Some("debian-store-revision-refused") => row("held", "debian-store-revision-refused",
                                                     "revision zero is refused by name".into()),
        other => row("refused", "debian-store-revision-refused", format!("answered {other:?}")),
    });
    rows
}
