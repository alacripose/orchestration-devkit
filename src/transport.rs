//! HTTPS only. An `http://` transport is refused by name, never silently upgraded or downgraded.
//!
//! The family rule is that every surface is TLS. An unauthorised plain-HTTP listener is `bare-http-surface`,
//! not a result. This module makes that executable: there is no code path that accepts `http://`.

pub struct CheckRow {
    pub state: &'static str,
    pub check: &'static str,
    pub detail: String,
}

pub const REFUSAL_PLAIN_HTTP: &str = "plain-http-refused";

/// Parse a transport URL, refusing anything that is not `https://`.
pub fn parse(url: &str) -> Result<&str, &'static str> {
    let scheme = url.split("://").next().unwrap_or("");
    match scheme {
        "https" => Ok(url),
        "http" => Err(REFUSAL_PLAIN_HTTP),
        _ => Err("transport-not-https"),
    }
}

/// Fetch over TLS.
///
/// The example deliberately does **not** ship an HTTP client. Every Rust TLS stack worth using pulls a C or
/// assembly crypto backend, and on the machine this example was built on that backend failed to compile. A
/// public example that was never compiled is worse than none, so shipping one was refused rather than hidden.
///
/// What IS shipped is the part that carries the rule: `parse` refuses `http://` with no fallback branch. A
/// reader wires their own client through `fetch_with`, and the rule holds. The README says this plainly instead
/// of implying a fetch that was never built.
pub fn fetch_with<F>(url: &str, client: F) -> Result<String, &'static str>
where
    F: FnOnce(&str) -> Result<String, &'static str>,
{
    let parsed = parse(url)?;
    client(parsed)
}

pub fn selftest() -> Vec<CheckRow> {
    let mut rows = Vec::new();

    rows.push(match parse("https://example.com/report.json") {
        Ok(_) => CheckRow { state: "held", check: "https-accepted", detail: "https:// parses".into() },
        Err(code) => CheckRow { state: "refused", check: "https-accepted", detail: code.into() },
    });

    rows.push(match parse("http://example.com/report.json") {
        Ok(_) => CheckRow {
            state: "refused",
            check: "plain-http-refused",
            detail: "an http:// transport was ACCEPTED".into(),
        },
        Err(code) => CheckRow {
            state: "held",
            check: "plain-http-refused",
            detail: format!("{code}: no plain-HTTP path exists"),
        },
    });

    rows.push(match parse("ftp://example.com") {
        Ok(_) => CheckRow {
            state: "refused",
            check: "transport-not-https",
            detail: "a non-https scheme was ACCEPTED".into(),
        },
        Err(code) => CheckRow { state: "held", check: "transport-not-https", detail: code.into() },
    });

    rows
}
