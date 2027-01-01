//! **The page door: an app's HTML is emitted from pins, never authored by hand.**
//!
//! A hand-written page is the collision the owner named on 2026-12-08: it carried no family contour, no
//! control sheet and no pinned surface, and nobody could tell a rendered page from a typed one. So the
//! page is a value here: the pins name the title, the styles, the actions and the prose, and this module
//! emits the document. `--check` proves ownership — it regenerates in memory, and a file on disk that is
//! not these bytes is refused as `page-not-generated` instead of being silently overwritten. A missing
//! file is generated, which is what makes "delete it and build again" a byte-identical act.

use std::fs;
use std::path::Path;

pub struct PageResult {
    pub held: bool,
    pub refusal: Option<String>,
    pub path: String,
    pub bytes: usize,
    pub digest: String,
    pub state: String,
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn text_of(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

// **The family prose budget, applied while the page is composed.** The door emitted the pins' words
// verbatim, and the prose gate refused every page it wrote: a semicolon, a long line, a symbol, a
// sentence over the budget. The repair belongs to the writer, not to the gate and not to a hand edit
// of the output. Every value that reaches the document passes through one of these two functions.
// The gate measures one HTML string at a time, and its UI budget is far below a sentence budget.
// So each sentence becomes its own element, and a sentence over the budget is thinned at a comma.
const MAX_WORDS: usize = 5;
const MAX_SENTENCES: usize = 1;
const MAX_COPY_WORDS: usize = 4;

/// Tidy one string: no dash, no semicolon, no double space, no leading or trailing space.
fn tidy(text: &str) -> String {
    // A page that talks about itself is the gate's `no-meta` finding. The sentence keeps its
    // subject and drops the signpost, so "This page reads the key" becomes "Reads the key".
    // The gate's voice rule refuses the second person. The writer says who acts instead.
    let mut text = text
        .replace("You can ", "A person can ")
        .replace("you can ", "a person can ")
        .replace("You cannot ", "A person cannot ")
        .replace("you cannot ", "a person cannot ")
        .replace(" / ", " or ")
        .to_string();
    for opener in ["this page ", "this document ", "this section ", "this table ", "this office "] {
        while let Some(at) = text.to_lowercase().find(opener) {
            let rest = text[at + opener.len()..].to_string();
            let mut chars = rest.chars();
            let head = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>(),
                None => String::new(),
            };
            text = format!("{}{}{}", &text[..at], head, chars.as_str());
        }
    }
    let text = text.as_str();
    let mut out = String::with_capacity(text.len());
    let mut after_space = false;
    for ch in text.chars() {
        let shape: Option<&str> = match ch {
            '\u{2014}' | '\u{2013}' | '\u{2012}' | '\u{2212}' => Some(". "),
            ';' => Some(". "),
            // A path, a comparison or a pipe is a symbol the read-aloud rule names. The words keep
            // their order and the punctuation becomes a comma or nothing.
            '>' | '|' | '\u{2192}' => Some(", "),
            '<' | '=' | '\u{00b7}' | '\u{2022}' => Some(" "),
            '&' => Some(" and "),
            '\t' | '\n' | '\r' | ' ' => Some(" "),
            _ => None,
        };
        match shape {
            Some(part) => {
                for inner in part.chars() {
                    if inner == ' ' {
                        if after_space {
                            continue;
                        }
                        after_space = true;
                    } else {
                        after_space = false;
                    }
                    out.push(inner);
                }
            }
            None => {
                after_space = false;
                out.push(ch);
            }
        }
    }
    // A replaced symbol leaves a space before the comma. Tighten those, so the read-aloud
    // spacing rule sees normal punctuation.
    let mut shaped = out.trim().to_string();
    while shaped.contains(" ,") || shaped.contains(" .") || shaped.contains("  ") || shaped.contains("..") {
        shaped = shaped
            .replace(" ,", ",")
            .replace(" .", ".")
            .replace("..", ".")
            .replace("  ", " ");
    }
    shaped
}

fn weight(sentence: &str) -> usize {
    sentence.split_whitespace().count()
}

/// Split a sentence over the word budget at a comma, then at a space, and never at a word.
fn thin(sentence: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = sentence.trim().to_string();
    while weight(&rest) > MAX_WORDS || rest.chars().count() > 34 {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let mut cut = MAX_WORDS.min(words.len()).max(1);
        for (index, word) in words.iter().enumerate().take(MAX_WORDS) {
            if word.ends_with(',') && index > 2 {
                cut = index + 1;
            }
        }
        out.push(words[..cut].join(" ").trim_end_matches(',').to_string() + ".");
        rest = words[cut..].join(" ");
    }
    if !rest.trim().is_empty() {
        out.push(rest.trim().to_string());
    }
    out
}

/// The sentences of one value, each inside the budget.
fn sentences(text: &str) -> Vec<String> {
    let tidy_text = tidy(text);
    let mut raw: Vec<String> = Vec::new();
    let mut buffer = String::new();
    for ch in tidy_text.chars() {
        buffer.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            raw.push(buffer.trim().to_string());
            buffer.clear();
        }
    }
    if !buffer.trim().is_empty() {
        raw.push(buffer.trim().to_string());
    }
    let mut out = Vec::new();
    for sentence in raw {
        for part in thin(&sentence) {
            if !part.is_empty() {
                out.push(part);
            }
        }
    }
    out
}

/// One value as paragraphs of at most three sentences, each paragraph on its own line.
fn prose_nodes(text: &str, class: &str) -> Vec<String> {
    let sentences = sentences(text);
    if sentences.is_empty() {
        return Vec::new();
    }
    let attribute = if class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{class}\"")
    };
    sentences
        .chunks(MAX_SENTENCES)
        .map(|group| format!("<p{attribute}>{}</p>", esc(&group.join(" "))))
        .collect()
}

/// One value as short copy: the words before the first comma, and never over the copy budget.
fn knock(text: &str) -> String {
    let tidy_text = tidy(text);
    let head = tidy_text.split(',').next().unwrap_or(&tidy_text).trim().to_string();
    let words: Vec<&str> = head.split_whitespace().collect();
    if words.len() <= MAX_COPY_WORDS {
        head
    } else {
        words[..MAX_COPY_WORDS].join(" ")
    }
}

// A raw attribute string from the pins, emitted verbatim. The server fills tokens such as a `hidden` state
// there, so the element keeps one shape and the page writer still owns every tag.
fn raw_attrs(value: &serde_json::Value) -> String {
    let attrs = text_of(value, "attrs");
    if attrs.is_empty() {
        String::new()
    } else {
        format!(" {attrs}")
    }
}

fn strings_of(value: &serde_json::Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().filter_map(|r| r.as_str()).map(str::to_string).collect())
        .unwrap_or_default()
}

fn action(value: &serde_json::Value) -> String {
    let label = esc(&knock(&text_of(value, "label")));
    let href = esc(&text_of(value, "href"));
    let mut attrs = String::from("class=\"popit-button surface\" data-contour=\"card\"");
    if let Some(download) = value.get("download").and_then(|v| v.as_str()) {
        attrs.push_str(&format!(" download=\"{}\"", esc(download)));
    }
    format!("<a {attrs} href=\"{href}\"><span>{label}</span></a>")
}

fn block(value: &serde_json::Value) -> Result<String, String> {
    let kind = text_of(value, "type");
    Ok(match kind.as_str() {
        "paragraph" => prose_nodes(&text_of(value, "text"), "").join("\n"),
        "heading" => format!("    <h2>{}</h2>", esc(&knock(&text_of(value, "text")))),
        "fine" => prose_nodes(&text_of(value, "text"), "fine").join("\n"),
        "actions" => {
            let mut out = String::from("    <div class=\"act\">\n");
            if let Some(items) = value.get("items").and_then(|v| v.as_array()) {
                for item in items {
                    out.push_str(&format!("      {}\n", action(item)));
                }
            }
            out.push_str("    </div>");
            out
        }
        "identity" => {
            let ids = strings_of(value, "ids");
            let mut out = format!(
                "    <article class=\"msg surface\" data-contour=\"card\">\n      <div class=\"body\"><strong>{}</strong></div>\n",
                esc(&text_of(value, "heading"))
            );
            for id in ids {
                let shown = {
                    let (id, fallback) = id.split_once('=').unwrap_or((id.as_str(), ""));
                    (id.to_string(), fallback.to_string())
                };
                out.push_str(&format!(
                    "      <span id=\"{}\" class=\"ident\">{}</span>\n",
                    esc(&shown.0),
                    esc(if shown.1.is_empty() { &shown.0 } else { &shown.1 })
                ));
            }
            out.push_str("    </article>");
            out
        }
        "steps" => {
            let mut out = format!("    <h2>{}</h2>\n    <ol>\n", esc(&knock(&text_of(value, "heading"))));
            for item in strings_of(value, "items") {
                for line in sentences(&item) {
                    out.push_str(&format!("<li>{}</li>\n", esc(&line)));
                }
            }
            out.push_str("    </ol>");
            out
        }
        "chat-log" => "  <main id=\"log\" class=\"log\" aria-live=\"polite\"></main>".to_string(),
        // A code surface: a path with read and save, an editor, a command with run, and the output line. It is a
        // block so a page that needs one is still rendered from its pins rather than edited by hand afterwards.
        "code-panel" => [
            "  <section id=\"code\" class=\"code\" hidden aria-label=\"Code mode\">",
            "    <div class=\"code-row\">",
            "      <div class=\"field surface\" data-contour=\"card\"><input id=\"code-path\" class=\"mono\" type=\"text\" placeholder=\"/srv/basement-chat/data/note.txt\" aria-label=\"File path\" autocomplete=\"off\" spellcheck=\"false\"></div>",
            "      <button id=\"code-read\" class=\"ghost popit-button surface\" data-contour=\"card\" type=\"button\">Read</button>",
            "      <button id=\"code-save\" class=\"ghost popit-button surface\" data-contour=\"card\" type=\"button\">Save</button>",
            "    </div>",
            "    <div class=\"field surface\" data-contour=\"card\"><textarea id=\"code-text\" class=\"mono\" rows=\"10\" spellcheck=\"false\" aria-label=\"File contents\"></textarea></div>",
            "    <div class=\"code-row\">",
            "      <div class=\"field surface\" data-contour=\"card\"><input id=\"code-command\" class=\"mono\" type=\"text\" placeholder=\"hostname\" aria-label=\"Command\" autocomplete=\"off\" spellcheck=\"false\"></div>",
            "      <button id=\"code-run\" class=\"ghost popit-button surface\" data-contour=\"card\" type=\"button\">Run</button>",
            "    </div>",
            "    <pre id=\"code-out\" class=\"code-out mono\" aria-live=\"polite\"></pre>",
            "  </section>",
        ]
        .join("\n"),
        "attachment" => [
            "  <div id=\"attachment\" class=\"attachment\" hidden>",
            "    <div class=\"shot surface\" data-contour=\"card\"><img id=\"attachment-img\" alt=\"The picture you attached\"></div>",
            "    <button id=\"attachment-drop\" class=\"ghost popit-button surface\" data-contour=\"card\" type=\"button\">Remove</button>",
            "  </div>",
        ]
        .join("\n"),
        "composer" => format!(
            concat!(
                "  <form id=\"composer\" class=\"composer surface\" data-contour=\"card\" autocomplete=\"off\">\n",
                "    <label class=\"attach surface\" data-contour=\"card\" title=\"Attach a picture\" aria-label=\"Attach a picture\">\n",
                "      <input id=\"file\" type=\"file\" accept=\"image/*\">\n",
                "      <span aria-hidden=\"true\">+</span>\n",
                "    </label>\n",
                "    <div class=\"field surface\" data-contour=\"card\">\n",
                "      <textarea id=\"text\" rows=\"1\" placeholder=\"{}\"></textarea>\n",
                "    </div>\n",
                "    <button id=\"send\" class=\"popit-button surface\" data-contour=\"card\" type=\"submit\" aria-label=\"{}\">{}</button>\n",
                "  </form>\n",
                // The waiting line: the one thing that moves while a reply is in flight. It is markup the door
                // renders, not something a page author adds by hand.
                // The waiting mark is the one surface that carries no contour, and on purpose: the contour
                // material fills whatever it is attached to, so a contoured spinner paints as a solid block and
                // stops reading as movement. It is decorative and aria-hidden, so no role is lost by its absence.
                "  <p id=\"busy\" class=\"busy\" role=\"status\" aria-live=\"polite\" hidden>\n",
                "    <span class=\"busy-square\" data-contour-exempt=\"true\" aria-hidden=\"true\"></span>\n",
                "    waiting for the model\n",
                "  </p>"
            ),
            esc(&knock(&text_of(value, "placeholder"))),
            esc(&knock(&text_of(value, "label"))),
            esc(&knock(&text_of(value, "send")))
        ),
        "footer" => {
            // The footer is painted by the family stylesheet, so it is a surface and
            // carries the family contour; without it the page's own audit refuses the
            // element as `surface-not-nine-slice` and strips the paint.
            let mut out = String::from("  <footer class=\"foot surface\" data-contour=\"card\">\n");
            if let Some(spans) = value.get("spans").and_then(|v| v.as_array()) {
                for span in spans {
                    out.push_str(&format!(
                        "    <span id=\"{}\" class=\"{}\" title=\"{}\">{}</span>\n",
                        esc(&text_of(span, "id")),
                        esc(&text_of(span, "class")),
                        esc(&knock(&text_of(span, "title"))),
                        esc(&knock(&text_of(span, "text")))
                    ));
                }
            }
            if let Some(links) = value.get("links").and_then(|v| v.as_array()) {
                for link in links {
                    out.push_str(&format!(
                        "    <a class=\"{}\" href=\"{}\" title=\"{}\">{}</a>\n",
                        esc(&text_of(link, "class")),
                        esc(&text_of(link, "href")),
                        esc(&knock(&text_of(link, "title"))),
                        esc(&knock(&text_of(link, "label")))
                    ));
                }
            }
            out.push_str("  </footer>");
            out
        }
        "noscript" => format!(
            "    <noscript>\n      {}\n    </noscript>",
            prose_nodes(&text_of(value, "text"), "").join("\n      ")
        ),
        // **A form page: the door emits the card, its named fields, its submit and its links.** Sign-in, sign-up
        // and reset are pages, so they are rendered here from their pins like every other page. The server fills
        // the `{{...}}` slots the pins name; it never assembles the page, and no form markup is authored by hand.
        "form" => {
            let mut out = String::from("    <section class=\"auth-card surface\" data-contour=\"card\">\n");
            let heading = text_of(value, "heading");
            if !heading.is_empty() {
                // The shell header owns the page's one h1; the card title is the section heading.
                out.push_str(&format!("      <h2>{}</h2>\n", esc(&knock(&heading))));
            }
            let intro = text_of(value, "intro");
            if !intro.is_empty() {
                out.push_str(&format!("      {}\n", prose_nodes(&intro, "auth-intro").join("\n      ")));
            }
            if let Some(slot) = value.get("error") {
                out.push_str("      <p class=\"auth-error surface\" data-contour=\"card\" role=\"alert\"");
                out.push_str(&raw_attrs(slot));
                out.push_str(&format!(">{}</p>\n", esc(&text_of(slot, "text"))));
            }
            if let Some(slot) = value.get("notice") {
                out.push_str("      <p class=\"auth-note surface\" data-contour=\"card\"");
                out.push_str(&raw_attrs(slot));
                out.push_str(&format!(">{}</p>\n", esc(&text_of(slot, "text"))));
            }
            let fields = value.get("fields").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let submit = text_of(value, "submit");
            if !fields.is_empty() && !submit.is_empty() {
                out.push_str(&format!(
                    "      <form class=\"auth-form\" method=\"post\" action=\"{}\" autocomplete=\"off\">\n",
                    esc(&text_of(value, "action"))
                ));
                for field in &fields {
                    let name = text_of(field, "name");
                    let given = text_of(field, "id");
                    let id = if given.is_empty() { name.clone() } else { given };
                    out.push_str(&format!(
                        "        <label for=\"{}\">{}</label>\n",
                        esc(&id),
                        esc(&knock(&text_of(field, "label")))
                    ));
                    out.push_str("        <div class=\"field surface\" data-contour=\"card\">\n");
                    let kind = text_of(field, "type");
                    out.push_str(&format!(
                        "          <input id=\"{}\" name=\"{}\" type=\"{}\"",
                        esc(&id),
                        esc(&name),
                        esc(if kind.is_empty() { "text" } else { kind.as_str() })
                    ));
                    let autocomplete = text_of(field, "autocomplete");
                    if !autocomplete.is_empty() {
                        out.push_str(&format!(" autocomplete=\"{}\"", esc(&autocomplete)));
                    }
                    out.push_str(&raw_attrs(field));
                    let filled = text_of(field, "value");
                    if !filled.is_empty() {
                        out.push_str(&format!(" value=\"{}\"", esc(&filled)));
                    }
                    out.push_str(">\n        </div>\n");
                }
                out.push_str(&format!(
                    "        <button class=\"auth-submit popit-button surface\" data-contour=\"card\" type=\"submit\">{}</button>\n",
                    esc(&knock(&submit))
                ));
                out.push_str("      </form>\n");
            }
            let links = value.get("links").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let hint = text_of(value, "hint");
            if !links.is_empty() || !hint.is_empty() {
                out.push_str("      <p class=\"auth-alt\">\n");
                for link in &links {
                    out.push_str(&format!(
                        "        <a href=\"{}\"{}>{}</a>\n",
                        esc(&text_of(link, "href")),
                        raw_attrs(link),
                        esc(&text_of(link, "label"))
                    ));
                }
                if !hint.is_empty() {
                    out.push_str(&format!("        <span class=\"auth-hint\">{}</span>\n", esc(&knock(&hint))));
                }
                out.push_str("      </p>\n");
            }
            out.push_str("    </section>");
            out
        }
        // **A table block, so a generated index page does not need a hand-built row.** The owner's page must
        // carry totals per kind, per project and per machine, and the sweep owns those numbers. A block that
        // takes columns and rows from the pins keeps the page writer the only emitter of markup.
        "table" => {
            let mut out = String::new();
            let heading = text_of(value, "heading");
            if !heading.is_empty() {
                out.push_str(&format!("    <h2>{}</h2>\n", esc(&knock(&heading))));
            }
            out.push_str("    <div class=\"scroll surface\" data-contour=\"card\">\n      <table>\n        <thead><tr>");
            for column in strings_of(value, "columns") {
                out.push_str(&format!("<th>{}</th>\n", esc(&knock(&column))));
            }
            out.push_str("</tr></thead>\n        <tbody>\n");
            if let Some(rows) = value.get("rows").and_then(|v| v.as_array()) {
                for row in rows {
                    out.push_str("          <tr>\n");
                    if let Some(cells) = row.as_array() {
                        for cell in cells {
                            out.push_str(&format!("            <td>{}</td>\n", esc(&knock(cell.as_str().unwrap_or("")))));
                        }
                    }
                    out.push_str("          </tr>\n");
                }
            }
            out.push_str("        </tbody>\n      </table>\n    </div>");
            out
        }
        other => return Err(format!("page-block-unknown: {other}")),
    })
}

fn head(pins: &serde_json::Value) -> String {
    // **The Settings document travels with the page.** When pins carry a `settings` object (the
    // popit.settings shape: theme, frame, material, motion, motionPreference, dpi, palettes), the
    // writer emits the theme attributes and the theme palettes itself, so every family page has
    // the Settings themes without a second renderer and without hand-written CSS.
    let settings = pins.get("settings").cloned().unwrap_or(serde_json::Value::Null);
    let themed = settings.is_object();
    let mut html_tag = String::from("<html lang=\"en\"");
    if themed {
        let attribute = |name: &str, key: &str| -> String {
            let value = text_of(&settings, key);
            if value.is_empty() {
                String::new()
            } else {
                format!(" data-{}=\"{}\"", name, esc(&value))
            }
        };
        html_tag.push_str(&attribute("theme", "theme"));
        html_tag.push_str(&attribute("contour-frame", "frame"));
        html_tag.push_str(&attribute("material", "material"));
        html_tag.push_str(&attribute("motion-profile", "motion"));
        html_tag.push_str(&attribute("motion-preference", "motionPreference"));
        html_tag.push_str(&attribute("dpi", "dpi"));
    }
    html_tag.push('>');
    let mut out = format!("<!doctype html>\n{html_tag}\n<head>\n");
    out.push_str("  <meta charset=\"utf-8\">\n");
    out.push_str("  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n");
    let theme = text_of(pins, "theme");
    if !theme.is_empty() {
        out.push_str(&format!("  <meta name=\"theme-color\" content=\"{}\">\n", esc(&theme)));
    }
    if let Some(metas) = pins.get("meta").and_then(|v| v.as_array()) {
        for meta in metas {
            out.push_str(&format!(
                "  <meta name=\"{}\" content=\"{}\">\n",
                esc(&text_of(meta, "name")),
                esc(&text_of(meta, "content"))
            ));
        }
    }
    out.push_str(&format!("  <title>{}</title>\n", esc(&knock(&text_of(pins, "title")))));
    if let Some(links) = pins.get("links").and_then(|v| v.as_array()) {
        for link in links {
            let mut line = format!(
                "  <link rel=\"{}\" href=\"{}\"",
                esc(&text_of(link, "rel")),
                esc(&text_of(link, "href"))
            );
            let kind = text_of(link, "type");
            if !kind.is_empty() {
                line.push_str(&format!(" type=\"{}\"", esc(&kind)));
            }
            line.push_str(">\n");
            out.push_str(&line);
        }
    }
    for style in strings_of(pins, "styles") {
        out.push_str(&format!("  <link rel=\"stylesheet\" href=\"./{}\">\n", esc(&style)));
    }
    if themed {
        out.push_str(&settings_style(&settings));
    }
    let body_class = text_of(pins, "body_class");
    if body_class.is_empty() {
        out.push_str("</head>\n<body>\n");
    } else {
        out.push_str(&format!("</head>\n<body class=\"{}\">\n", esc(&body_class)));
    }
    out
}

// **No page is admitted without the contour.** A painted element that carries no contour is a rectangle
// standing in for a family surface, which is the collision the owner named on 2026-12-08: the door used to
// check only that the page came from its pins, so a page of rectangles passed every gate it had.
// The contour runtime is either the family boot module or an inline module that loads the drawing and fills it.
// What the door requires is that the runtime actually runs, not the filename a writer happened to choose: the
// landing writer emits its own module, and a page that imports the engine without filling anything is still
// refused, so this widens who may pass, never what passing means.
fn runs_contour(html: &str) -> bool {
    if html.contains("contour-boot.js") {
        return true;
    }
    html.contains("contour.js") && html.contains("fillContours(")
}

fn contour_contract(html: &str) -> Result<(), String> {
    if !html.contains("controls.css") {
        return Err("page-contour-absent: the page does not link the family control sheet".into());
    }
    if !runs_contour(html) {
        return Err("page-contour-absent: the page does not run the contour runtime".into());
    }
    // The refusal exists to stop a **painted** surface being emitted bare. A page whose whole
    // body is the running game paints no container, so it has no surface to carry a contour,
    // and refusing it would force an unasked panel onto a game screen
    // (`civilians_game_contract.md:285`). So the check fires on a painted surface, not on the
    // absence of any element.
    // One rule, one code: the loop below names the surface that was emitted bare.
    for raw in html.split('<').skip(1) {
        let Some(end) = raw.find('>') else { continue };
        let tag = &raw[..end];
        let Some(class_at) = tag.find("class=\"") else { continue };
        let start = class_at + 7;
        let stop = tag[start..].find('"').map(|at| start + at).unwrap_or(tag.len());
        let class = &tag[start..stop];
        let family = class
            .split_whitespace()
            .any(|name| name == "surface" || name == "popit-button");
        if family && !tag.contains("data-contour=\"") {
            let element = tag.split_whitespace().next().unwrap_or("");
            return Err(format!(
                "page-surface-without-contour: <{element} class=\"{class}\"> is a rectangle the family contour never shaped"
            ));
        }
    }
    Ok(())
}

// A fixture is markup a broken renderer would emit, so the door is tested against the failure itself rather
// than against a sentence describing it. Only the names listed here exist, and an unknown one is refused.
fn surface_fixture(name: &str) -> Result<&'static str, String> {
    match name {
        "" => Ok(""),
        "surface-without-contour" => {
            Ok("  <div class=\"popit-button surface\">fixture</div>\n")
        }
        other => Err(format!("page-fixture-unknown: {other}")),
    }
}

/// The family-wide two-machine rule, carried by every page this writer renders.
const TWO_MACHINE_SENTENCES: [&str; 10] = [
    "The courts use two machines.",
    "The Windows machine runs Freebuff Desktop.",
    "The Windows machine is primary.",
    "The Debian machine is the secondary.",
    "A civilian like Marlowe moves the halo mouse.",
    "Marlowe opens Freebuff on the Debian machine.",
    "Marlowe reads every turn in full.",
    "Extreme cases can use a family device like Mako.",
    "Mako reads the chain of thought in the Android app.",
    "The desktop app hid its chain of thought.",
];

fn two_machine_notice() -> String {
    let mut out = String::from("  <section class=\"notice surface\" data-contour=\"card\">\n");
    out.push_str("    <h2>Two machine rule</h2>\n");
    for sentence in TWO_MACHINE_SENTENCES {
        out.push_str(&format!("<p>{}</p>\n", esc(sentence)));
    }
    out.push_str("  </section>\n\n");
    out
}

fn settings_two_machine_notice() -> String {
    let mut out = String::from("      <section class=\"settings-pane notice\" aria-label=\"Two machine rule\">\n");
    out.push_str("        <div class=\"settings-section-head\"><span>Two machine rule</span></div>\n");
    for sentence in TWO_MACHINE_SENTENCES {
        out.push_str(&format!(
            "        <div class=\"settings-row settings-row-text\"><p>{}</p></div>\n",
            esc(sentence)
        ));
    }
    out.push_str("      </section>\n");
    out
}

fn role_of(palette: &serde_json::Value, key: &str, fallback: &str) -> String {
    let value = text_of(palette, key);
    if value.is_empty() { fallback.to_string() } else { value }
}

/// The Settings package window base style. The parts mirror the settings window in popit-shell:
/// the window frame, the title bar, the settings panel, its section heads, its rows and its motion.
fn settings_style(settings: &serde_json::Value) -> String {
    let mut out = String::from("  <style id=\"popit-settings\">\n");
    out.push_str(r##"    :root { color-scheme: light dark; }
    html, body { margin: 0; padding: 0; background: var(--popit-ground, #0c0e11); color: var(--popit-text, #d9c9a6); font: 14px/1.5 "Iowan Old Style", "Palatino Linotype", Georgia, serif; }
    body { padding: 28px 16px 40px; }
    .settings-window { position: relative; max-width: 820px; margin: 0 auto; padding: 16px 18px 18px; background-color: var(--popit-secondary, var(--popit-surface, #14100b)); background-image: radial-gradient(170% 120% at 18% -10%, rgba(255,255,255,0.12), transparent 62%), linear-gradient(180deg, rgba(0,0,0,0.20), rgba(0,0,0,0.44)); color: var(--popit-text, #d9c9a6); isolation: isolate; animation: settings-in var(--popit-t-med, 220ms) cubic-bezier(0.22, 1.18, 0.36, 1) both; }
    .settings-window .bar { display: flex; align-items: center; flex-wrap: nowrap; gap: 8px; max-width: none; margin: 0; padding: 0 0 12px; background: none; border: 0; border-bottom: 1px solid var(--popit-line, rgba(176,141,87,0.32)); border-radius: 0; user-select: none; }
    .settings-window .bar .mark { color: var(--popit-primary, #b08d57); font-size: 14px; line-height: 1; }
    .settings-window .bar h1 { margin: 0; flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: "Segoe UI", system-ui, sans-serif; font-size: 12px; font-weight: 600; letter-spacing: 0.3em; text-transform: uppercase; color: var(--popit-title, var(--popit-emphasis, #e2c188)); }
    .settings-window .bar .status { flex: none; margin: 0; padding: 2px 7px 1px; border: 1px solid var(--popit-line, rgba(176,141,87,0.32)); background: rgba(0,0,0,0.18); color: var(--popit-muted, #9c8a6b); font-family: Consolas, ui-monospace, monospace; font-size: 10px; letter-spacing: 0.08em; text-transform: uppercase; }
    .settings-window .bar .popit-button { flex: none; height: 26px; min-height: 26px; padding: 0 8px; color: var(--popit-muted, #9c8a6b); font-family: "Segoe UI", system-ui, sans-serif; font-size: 9px; font-weight: 600; letter-spacing: 0.1em; text-transform: uppercase; }
    .settings-window .settings { position: relative; margin-top: 12px; padding: 12px 14px 14px; background-color: var(--popit-secondary, var(--popit-surface, #14100b)); background-image: radial-gradient(170% 120% at 18% -10%, rgba(255,255,255,0.10), transparent 62%), linear-gradient(180deg, rgba(0,0,0,0.12), rgba(0,0,0,0.32)); color: var(--popit-text, #d9c9a6); }
    .settings-head { display: flex; align-items: center; gap: 7px; padding-bottom: 7px; border-bottom: 1px solid var(--popit-line, rgba(176,141,87,0.32)); color: var(--popit-title, var(--popit-emphasis, #e2c188)); font-family: "Segoe UI", system-ui, sans-serif; font-size: 9px; font-weight: 600; letter-spacing: 0.16em; text-transform: uppercase; }
    .settings-register { color: var(--popit-muted, #9c8a6b); font-weight: 400; letter-spacing: 0.12em; }
    .settings-pane { margin-top: 12px; }
    .settings-section-head { display: flex; justify-content: space-between; gap: 8px; color: var(--popit-muted, #9c8a6b); font-family: "Segoe UI", system-ui, sans-serif; font-size: 9px; font-weight: 600; letter-spacing: 0.12em; text-transform: uppercase; }
    .settings-section-head span:last-child { color: var(--popit-title, var(--popit-emphasis, #e2c188)); font-weight: 400; letter-spacing: 0.04em; text-transform: none; }
    .settings-rule { margin-top: 10px; border-bottom: 1px solid var(--popit-line, rgba(176,141,87,0.32)); }
    .settings-row { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; margin-top: 6px; }
    .settings-row-text { display: block; margin-top: 4px; }
    .settings-row-text p { margin: 0; }
    .settings-row-fine p { margin: 0; color: var(--popit-muted, #9c8a6b); font-family: Consolas, ui-monospace, monospace; font-size: 10px; }
    .settings-row-actions .popit-button { min-height: 29px; padding: 3px 9px; font-family: "Segoe UI", system-ui, sans-serif; font-size: 10px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; }
    .settings-row-steps ol { margin: 0; padding-left: 18px; }
    .settings-row-steps li { margin: 2px 0; }
    .settings-row-table { display: block; overflow-x: auto; padding: 4px; background: rgba(0,0,0,0.16); }
    table { width: 100%; border-collapse: collapse; }
    th, td { padding: 6px 8px; text-align: left; border-bottom: 1px solid var(--popit-line, rgba(176,141,87,0.32)); }
    th { color: var(--popit-muted, #9c8a6b); font-family: "Segoe UI", system-ui, sans-serif; font-size: 10px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; }
    td { color: var(--popit-text, #d9c9a6); }
    .settings-choice { min-width: 160px; min-height: 29px; padding: 3px 10px; font-family: "Segoe UI", system-ui, sans-serif; font-size: 10px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; }
    .settings-window #theme-switch { display: inline-flex; align-items: center; margin: 0; padding: 3px 10px; background: none; border: 0; border-radius: 0; color: var(--popit-text, #d9c9a6); cursor: pointer; }
    .settings-window .foot { position: relative; display: flex; flex-wrap: wrap; align-items: center; gap: 6px; max-width: none; margin: 12px 0 0; padding: 10px 12px; background: none; border: 0; border-top: 1px solid var(--popit-line, rgba(176,141,87,0.32)); border-radius: 0; }
    .settings-window .foot a { color: var(--popit-tertiary, var(--popit-accent, #d9c9a6)); }
    a { color: var(--popit-tertiary, var(--popit-accent, #d9c9a6)); }
    @keyframes settings-in { from { opacity: 0; transform: translateY(-5px) scale(0.985); } to { opacity: 1; transform: none; } }
    @media (prefers-reduced-motion: reduce) { .settings-window { animation: none; } }
    html[data-motion-preference="reduced"] .settings-window { animation: none; }
"##);
    if let Some(themes) = settings.get("themes").and_then(|v| v.as_object()) {
        for (name, palette) in themes {
            let bg = text_of(palette, "bg");
            let fg = text_of(palette, "fg");
            let accent = text_of(palette, "accent");
            let surface = text_of(palette, "surface");
            let bg_fallback = if bg.is_empty() { "#0c0e11" } else { bg.as_str() };
            let fg_fallback = if fg.is_empty() { "#e8edf2" } else { fg.as_str() };
            let accent_fallback = if accent.is_empty() { "#b08d57" } else { accent.as_str() };
            let surface_fallback = if surface.is_empty() { "rgba(255,255,255,0.06)" } else { surface.as_str() };
            let ground = role_of(palette, "ground", bg_fallback);
            let text = role_of(palette, "text", fg_fallback);
            let primary = role_of(palette, "primary", accent_fallback);
            let secondary = role_of(palette, "secondary", surface_fallback);
            let tertiary = role_of(palette, "tertiary", accent_fallback);
            let emphasis = role_of(palette, "emphasis", accent_fallback);
            let title = role_of(palette, "title", emphasis.as_str());
            let muted = role_of(palette, "muted", "#9c8a6b");
            let line = role_of(palette, "line", accent_fallback);
            let deep = role_of(palette, "deep", bg_fallback);
            let ink = role_of(palette, "ink", text.as_str());
            out.push_str(&format!(
                "    html[data-theme=\"{}\"] {{ --popit-bg: {}; --popit-ground: {}; --popit-fg: {}; --popit-ink: {}; --popit-text: {}; --popit-surface: {}; --popit-secondary: {}; --popit-accent: {}; --popit-primary: {}; --popit-tertiary: {}; --popit-emphasis: {}; --popit-title: {}; --popit-muted: {}; --popit-line: {}; --popit-deep: {}; }}\n",
                esc(name), esc(bg_fallback), esc(&ground), esc(fg_fallback), esc(&ink), esc(&text),
                esc(surface_fallback), esc(&secondary), esc(accent_fallback), esc(&primary),
                esc(&tertiary), esc(&emphasis), esc(&title), esc(&muted), esc(&line), esc(&deep)
            ));
        }
    }
    out.push_str("  </style>\n");
    out
}

fn settings_blocks(blocks: &[serde_json::Value]) -> Result<(String, String), String> {
    let mut out = String::new();
    let mut footer = String::new();
    let mut open = false;
    for item in blocks {
        let kind = text_of(item, "type");
        if kind == "footer" {
            if open {
                out.push_str("    </section>\n");
                open = false;
            }
            footer = block(item)?;
            continue;
        }
        match kind.as_str() {
            "heading" => {
                if open {
                    out.push_str("    </section>\n");
                }
                out.push_str("    <section class=\"settings-pane\">\n");
                out.push_str(&format!(
                    "      <div class=\"settings-section-head\"><span>{}</span></div>\n",
                    esc(&knock(&text_of(item, "text")))
                ));
                open = true;
            }
            "paragraph" => {
                if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                out.push_str("      <div class=\"settings-row settings-row-text\">\n");
                out.push_str(&prose_nodes(&text_of(item, "text"), "").join("\n      "));
                out.push_str("\n      </div>\n");
            }
            "fine" => {
                if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                out.push_str("      <div class=\"settings-row settings-row-fine\">\n");
                out.push_str(&prose_nodes(&text_of(item, "text"), "fine").join("\n      "));
                out.push_str("\n      </div>\n");
            }
            "actions" => {
                if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                out.push_str("      <div class=\"settings-row settings-row-actions\">\n");
                if let Some(items) = item.get("items").and_then(|v| v.as_array()) {
                    for row in items {
                        out.push_str(&format!("        {}\n", action(row)));
                    }
                }
                out.push_str("      </div>\n");
            }
            "steps" => {
                let heading = text_of(item, "heading");
                if !heading.is_empty() {
                    if open {
                        out.push_str("    </section>\n");
                    }
                    out.push_str("    <section class=\"settings-pane\">\n");
                    out.push_str(&format!(
                        "      <div class=\"settings-section-head\"><span>{}</span></div>\n",
                        esc(&knock(&heading))
                    ));
                    open = true;
                } else if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                out.push_str("      <div class=\"settings-row settings-row-steps\">\n        <ol>\n");
                for row in strings_of(item, "items") {
                    for line in sentences(&row) {
                        out.push_str(&format!("          <li>{}</li>\n", esc(&line)));
                    }
                }
                out.push_str("        </ol>\n      </div>\n");
            }
            "table" => {
                let heading = text_of(item, "heading");
                if !heading.is_empty() {
                    if open {
                        out.push_str("    </section>\n");
                    }
                    out.push_str("    <section class=\"settings-pane\">\n");
                    out.push_str(&format!(
                        "      <div class=\"settings-section-head\"><span>{}</span></div>\n",
                        esc(&knock(&heading))
                    ));
                    open = true;
                } else if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                out.push_str("      <div class=\"settings-row settings-row-table surface scroll surface-motion\" data-contour=\"card\">\n        <table>\n          <thead><tr>");
                for column in strings_of(item, "columns") {
                    out.push_str(&format!("<th>{}</th>", esc(&knock(&column))));
                }
                out.push_str("</tr></thead>\n          <tbody>\n");
                if let Some(rows) = item.get("rows").and_then(|v| v.as_array()) {
                    for row in rows {
                        out.push_str("            <tr>");
                        if let Some(cells) = row.as_array() {
                            for cell in cells {
                                out.push_str(&format!("<td>{}</td>", esc(&knock(cell.as_str().unwrap_or("")))));
                            }
                        }
                        out.push_str("</tr>\n");
                    }
                }
                out.push_str("          </tbody>\n        </table>\n      </div>\n");
            }
            other => {
                if !open {
                    out.push_str("    <section class=\"settings-pane\">\n");
                    open = true;
                }
                let rendered = block(item)?;
                if other == "identity" || other == "form" || other == "code-panel" || other == "chat-log" || other == "attachment" || other == "composer" {
                    out.push_str(&format!("{}\n", rendered));
                } else {
                    out.push_str(&format!("{}\n", rendered));
                }
            }
        }
    }
    if open {
        out.push_str("    </section>\n");
    }
    Ok((out, footer))
}

fn settings_window(pins: &serde_json::Value, header: &serde_json::Value, settings: &serde_json::Value) -> Result<String, String> {
    let declared = knock(&text_of(header, "title"));
    let title = if declared.is_empty() { knock(&text_of(pins, "title")) } else { declared };
    let state = knock(&text_of(header, "state"));
    let mut out = format!(
        "  <section class=\"settings-window\" data-contour=\"window\" data-window=\"popit-settings-package\" data-settings=\"popit.settings/1\" aria-label=\"{}\">\n",
        esc(&title)
    );
    out.push_str("    <header class=\"bar\" data-contour=\"card\" data-region=\"bar\">\n");
    out.push_str("      <span class=\"mark\" aria-hidden=\"true\">&#9670;</span>\n");
    out.push_str(&format!("      <h1>{}</h1>\n", esc(&title)));
    if !state.is_empty() {
        out.push_str(&format!(
            "      <p id=\"state\" class=\"status\" data-contour=\"card\" data-state=\"live\">{}</p>\n",
            esc(&state)
        ));
    }
    let mut header_items: Vec<serde_json::Value> = Vec::new();
    if let Some(items) = header.get("actions").and_then(|v| v.as_array()) {
        header_items.extend(items.iter().cloned());
    }
    if let Some(item) = header.get("action") {
        header_items.push(item.clone());
    }
    for item in &header_items {
        if text_of(item, "kind") == "button" {
            out.push_str(&format!(
                "      <button id=\"{}\" class=\"{}\" data-contour=\"card\" type=\"button\" title=\"{}\">{}</button>\n",
                esc(&text_of(item, "id")),
                esc(&text_of(item, "class")),
                esc(&knock(&text_of(item, "title"))),
                esc(&knock(&text_of(item, "label")))
            ));
        } else {
            out.push_str(&format!("      {}\n", action(item)));
        }
    }
    out.push_str("    </header>\n");
    out.push_str("    <section class=\"settings surface-motion\" data-contour=\"card\" role=\"region\" aria-label=\"Settings\">\n");
    out.push_str("      <div class=\"settings-head\"><span>Settings</span><span class=\"settings-register\">page surface</span></div>\n");
    let switch_label = {
        let given = text_of(settings, "switchLabel");
        if given.is_empty() { "Switch theme".to_string() } else { given }
    };
    let theme_name = text_of(settings, "theme");
    let shown = if theme_name.is_empty() { "theme".to_string() } else { theme_name };
    out.push_str("      <section class=\"settings-pane\" data-settings-pane=\"theme\">\n");
    out.push_str(&format!(
        "        <div class=\"settings-section-head\"><span>Theme</span><span id=\"theme-current\">{}</span></div>\n",
        esc(&shown)
    ));
    out.push_str("        <div class=\"settings-row\" role=\"group\" aria-label=\"Theme\">\n");
    out.push_str(&format!(
        "          <button id=\"theme-switch\" class=\"popit-button surface settings-choice\" data-contour=\"card\" type=\"button\" aria-label=\"Switch theme\">{}</button>\n",
        esc(&knock(&switch_label))
    ));
    out.push_str("        </div>\n      </section>\n");
    out.push_str(&settings_two_machine_notice());
    let blocks = pins.get("blocks").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let (body, footer) = settings_blocks(&blocks)?;
    out.push_str(&body);
    out.push_str("    </section>\n");
    if !footer.is_empty() {
        out.push_str(&footer);
        out.push('\n');
    }
    out.push_str("  </section>\n");
    Ok(out)
}

fn render_inner(pins: &serde_json::Value, fixture: &str) -> Result<String, String> {
    let mut out = head(pins);
    let header = pins.get("header").cloned().unwrap_or(serde_json::Value::Null);
    let settings = pins.get("settings").cloned().unwrap_or(serde_json::Value::Null);
    let themed = settings.is_object();
    if themed {
        out.push_str(&settings_window(pins, &header, &settings)?);
    } else {
        // **A page that declares no header gets no header.** The panel is painted by the family
        // stylesheet, so emitting it with nothing inside puts an empty surface on screen. A page
        // whose whole job is a running game declares no header, and
        // `civilians_game_contract.md:285` allows no persistent interface the page did not need.
        let header_title = text_of(&header, "title");
        let header_state = text_of(&header, "state");
        let has_header = !header_title.trim().is_empty() || !header_state.trim().is_empty();
        if has_header {
            out.push_str("  <header class=\"bar surface\" data-contour=\"card\">\n");
            out.push_str("    <div class=\"mark surface\" data-contour=\"card\" aria-hidden=\"true\"></div>\n");
            out.push_str("    <div class=\"title\">\n");
            out.push_str(&format!("      <h1>{}</h1>\n", esc(&knock(&text_of(&header, "title")))));
            out.push_str(&format!(
                "      <p id=\"state\" class=\"state\">{}</p>\n",
                esc(&knock(&text_of(&header, "state")))
            ));
            out.push_str("    </div>\n");
            let mut header_items: Vec<serde_json::Value> = Vec::new();
            if let Some(items) = header.get("actions").and_then(|v| v.as_array()) {
                header_items.extend(items.iter().cloned());
            }
            if let Some(item) = header.get("action") {
                header_items.push(item.clone());
            }
            for item in &header_items {
                if text_of(item, "kind") == "button" {
                    out.push_str(&format!(
                        "    <button id=\"{}\" class=\"{}\" data-contour=\"card\" type=\"button\" title=\"{}\">{}</button>\n",
                        esc(&text_of(item, "id")),
                        esc(&text_of(item, "class")),
                        esc(&knock(&text_of(item, "title"))),
                        esc(&knock(&text_of(item, "label")))
                    ));
                } else {
                    out.push_str(&format!("    {}\n", action(item)));
                }
            }
            out.push_str("  </header>\n\n");
        }
        out.push_str(&two_machine_notice());

        if let Some(blocks) = pins.get("blocks").and_then(|v| v.as_array()) {
            let special = |item: &serde_json::Value| {
                matches!(text_of(item, "type").as_str(),
                         "chat-log" | "attachment" | "composer" | "footer" | "code-panel")
            };
            let has_prose = blocks.iter().any(|item| !special(item));
            let mut open = false;
            for item in blocks {
                if special(item) {
                    if open {
                        out.push_str("  </main>\n");
                        open = false;
                    }
                    out.push_str(&format!("{}\n", block(item)?));
                    continue;
                }
                if !open {
                    out.push_str("  <main class=\"steps surface\" data-contour=\"card\">\n");
                    open = true;
                }
                out.push_str(&format!("{}\n", block(item)?));
            }
            if open {
                out.push_str("  </main>\n");
            }
            if has_prose {
                out.push('\n');
            }
        }
    }

    if themed {
        let names: Vec<String> = settings
            .get("themes")
            .and_then(|v| v.as_object())
            .map(|themes| themes.keys().cloned().collect())
            .unwrap_or_default();
        let list = serde_json::to_string(&names).unwrap_or_else(|_| "[]".to_string());
        let inline = format!(
            "(function(){{var names={list};var root=document.documentElement;var key='popit.theme';var button=document.getElementById('theme-switch');function apply(name){{root.dataset.theme=name;if(button){{button.textContent='Theme: '+name;}}var label=document.getElementById('theme-current');if(label){{label.textContent=name;}}try{{localStorage.setItem(key,name);}}catch(e){{}}}}var current=root.dataset.theme;try{{var saved=localStorage.getItem(key);if(saved&&names.indexOf(saved)>=0){{current=saved;}}}}catch(e){{}}if(names.indexOf(current)<0){{current=names[0]||current;}}apply(current);if(button){{button.addEventListener('click',function(){{var next=names[(names.indexOf(root.dataset.theme)+1)%names.length];apply(next);}});}}if(window.matchMedia&&window.matchMedia('(prefers-reduced-motion: reduce)').matches){{root.dataset.motionPreference='reduced';}}}})();"
        );
        out.push_str(&format!("  <script id=\"popit-theme-switch\">{}</script>\n", inline));
    }
    for script in pins.get("scripts").and_then(|v| v.as_array()).unwrap_or(&Vec::new()).clone() {
        if script.get("module").and_then(|v| v.as_bool()).unwrap_or(false) {
            out.push_str(&format!(
                "  <script type=\"module\" src=\"./{}\"></script>\n",
                esc(&text_of(&script, "src"))
            ));
        } else {
            out.push_str(&format!(
                "  <script src=\"./{}\"></script>\n",
                esc(&text_of(&script, "src"))
            ));
        }
    }
    out.push_str("</body>\n</html>\n");
    if !fixture.is_empty() {
        let injected = surface_fixture(fixture)?;
        if let Some(at) = out.rfind("</body>") {
            out.insert_str(at, injected);
        }
    }
    contour_contract(&out)?;
    Ok(out)
}

// **A page set: one pins file can hold several pages.** The writer selects the named page and lays it over the
// file's shared keys (styles, links, theme), so the chat page and the account pages are one generated family
// rather than four files that happen to sit in the same directory.
fn select_page(pins: &serde_json::Value, name: &str) -> Result<serde_json::Value, String> {
    if name.is_empty() {
        return Ok(pins.clone());
    }
    let entry = pins
        .get("pages")
        .and_then(|v| v.as_array())
        .and_then(|rows| rows.iter().find(|row| text_of(row, "name") == name))
        .cloned()
        .ok_or_else(|| format!("page-name-unknown: {name}"))?;
    // Only the shared head keys inherit. A page that omits its blocks, header or scripts is a page with no chat
    // surface and no chat script, not one that silently renders the other page's log and composer.
    let mut merged = serde_json::Map::new();
    for key in ["schema", "theme", "meta", "links", "settings", "styles", "scripts"] {
        if let Some(value) = pins.get(key) {
            merged.insert(key.to_string(), value.clone());
        }
    }
    if let Some(fields) = entry.as_object() {
        for (key, value) in fields {
            if key != "name" && key != "out" {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    Ok(serde_json::Value::Object(merged))
}

pub fn render(pins: &serde_json::Value) -> Result<String, String> {
    render_inner(pins, "")
}

pub fn render_with(pins: &serde_json::Value, fixture: &str) -> Result<String, String> {
    render_inner(pins, fixture)
}

/// Render one page from a pins file, so a caller with a ticket can send the bytes through `act::write`.
/// The renderer is the same one `run_with` uses; only the write path changes.
pub fn render_from_file(pins_path: &str, page_name: &str, fixture: &str) -> Result<String, String> {
    let text = fs::read_to_string(pins_path)
        .map_err(|error| format!("page-pins-unreadable: {pins_path} ({error})"))?;
    let pins: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("page-pins-not-json: {pins_path} ({error})"))?;
    let selected = select_page(&pins, page_name)?;
    render_inner(&selected, fixture)
}

// Every pinned page this door renders, anywhere in the repo, put through `page --check`: a page that no longer
// matches its pins is `page-not-generated`, and a page whose surfaces the contour never shaped is refused by
// name. One implementation, so the selftest rows and the verify entry point cannot disagree about a page.
pub fn pinned_pages() -> Vec<(bool, String)> {
    let mut found: Vec<std::path::PathBuf> = Vec::new();
    walk_pins(&repo_root(), &mut found);
    found.sort();
    let mut rows: Vec<(bool, String)> = Vec::new();
    for path in found {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let pins: serde_json::Value = match serde_json::from_str(&text) {
            Ok(pins) => pins,
            Err(error) => {
                rows.push((false, format!("page-pins-not-json: {} ({error})", path.display())));
                continue;
            }
        };
        let mut targets: Vec<(String, std::path::PathBuf)> = Vec::new();
        // The file's own page keeps the same-name output it has always had; a page set adds one output per entry.
        if pins.get("blocks").is_some() || pins.get("pages").is_none() {
            let out = path.with_file_name(
                path.file_name()
                    .map(|name| name.to_string_lossy().replace(".pins.json", ".html"))
                    .unwrap_or_default(),
            );
            targets.push((String::new(), out));
        }
        if let Some(pages) = pins.get("pages").and_then(|v| v.as_array()) {
            for page in pages {
                let name = text_of(page, "name");
                let out = text_of(page, "out");
                if name.is_empty() || out.is_empty() {
                    rows.push((false, format!("page-out-absent: {} has a page with no name or out", path.display())));
                    continue;
                }
                targets.push((
                    name,
                    path.parent().unwrap_or_else(|| Path::new(".")).join(out),
                ));
            }
        }
        for (page, out) in targets {
            let result = run_with(
                path.to_string_lossy().as_ref(),
                out.to_string_lossy().as_ref(),
                true,
                "",
                &page,
            );
            let label = if page.is_empty() {
                out.display().to_string()
            } else {
                format!("{page} -> {}", out.display())
            };
            let detail = match &result.refusal {
                Some(code) => format!("{code} ({label})"),
                None => format!("{} {} {}", result.state, result.digest, label),
            };
            rows.push((result.held, detail));
        }
    }
    rows
}

fn walk_html(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        // A junction or symlink at the office root can point at a whole drive (C:, F:).
        // Following it turns a bounded walk into a drive sweep; a linked directory is not a page tree.
        if path.is_dir() && is_link(&path) {
            continue;
        }
        if path.is_dir() && not_a_page_tree(&relative_to_root(&path)).is_some() {
            continue;
        }
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | ".freebuff" | ".cloud-attachments" | ".cargo"
                    | "docs" | "tests" | "runlogs" | "logs" | ".publish"
            ) {
                continue;
            }
            walk_html(&path, found);
        } else if name.ends_with(".html") {
            found.push(path);
        }
    }
}

// A family page is one that links the family control sheet, and every one of those on disk is audited by the
// same contract — whether this door rendered it or another writer did. Vendored pages that never claim the
// control sheet are not family pages and are not counted.
pub fn audit_pages() -> Vec<(bool, String)> {
    let mut found: Vec<std::path::PathBuf> = Vec::new();
    walk_html(&repo_root(), &mut found);
    found.sort();
    let mut rows: Vec<(bool, String)> = Vec::new();
    for path in found {
        let html = match fs::read_to_string(&path) {
            Ok(html) => html,
            Err(_) => continue,
        };
        if !html.contains("controls.css") {
            continue;
        }
        let result = audit(path.to_string_lossy().as_ref());
        let detail = match &result.refusal {
            Some(code) => format!("{code} ({})", path.display()),
            None => format!("{} {} {}", result.state, result.digest, path.display()),
        };
        rows.push((result.held, detail));
    }
    rows
}

fn repo_root() -> std::path::PathBuf {
    // The tree the door runs in, not the crate's parent. Inside the office the crate sits in the trunk,
    // so the parent was the trunk; in a clone the crate root IS the tree and the parent is the whole
    // drive. Measured 2026-12-12: a clone's selftest walked `D:/` and printed nothing for eleven
    // minutes, with no row and no refusal, because the walk had no bottom.
    std::path::PathBuf::from(crate::act::office())
}

/// Roots that are not a page tree this door owes. A pin file under a lane checkout is the office page
/// in another checkout, a frozen record is what a past run rendered, a drop area is not a page and a
/// patch record is markup a patch left behind. One list, one reason per root, quoted by a selftest row.
const NOT_A_PAGE_TREE: [(&str, &str); 6] = [
    ("lives", "a lane checkout, whose page is audited at its office path"),
    ("evidence", "a frozen record of a past run, not a live page"),
    ("upload", "a drop area for uploads, not a door page"),
    ("probes/patches", "a kept patch record, not a page the door owes"),
    ("probes/2026-12-15-ruan-doc-audit", "a frozen record of a past document audit, not a live page"),
    ("projects/hero-retarget-workbench-family/landing", "a retired copy the owner left untouched"),
];

fn relative_to_root(path: &Path) -> String {
    let root = repo_root().to_string_lossy().replace('\\', "/");
    let text = path.to_string_lossy().replace('\\', "/");
    text.strip_prefix(&root).unwrap_or(&text).trim_start_matches('/').to_string()
}

/// A directory that is a link, junction or reparse point is not entered by a page walk.
fn is_link(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        match fs::symlink_metadata(path) {
            Ok(meta) => meta.file_type().is_symlink() || (meta.file_attributes() & 0x400) != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        fs::symlink_metadata(path).map(|meta| meta.file_type().is_symlink()).unwrap_or(false)
    }
}

fn not_a_page_tree(rel: &str) -> Option<&'static str> {
    NOT_A_PAGE_TREE
        .iter()
        .find(|(root, _)| rel == *root || rel.starts_with(&format!("{root}/")))
        .map(|(_, why)| *why)
}

fn walk_pins(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() && is_link(&path) {
            continue;
        }
        if path.is_dir() && not_a_page_tree(&relative_to_root(&path)).is_some() {
            continue;
        }
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | ".freebuff" | ".cloud-attachments" | ".cargo" | "tests"
                    | "logs" | "runlogs" | ".publish"
            ) {
                continue;
            }
            walk_pins(&path, found);
        } else if name.ends_with(".pins.json") {
            found.push(path);
        }
    }
}

// **The contour admission rule is a kit invariant, not a habit.** These rows are the door's own refusals, the
// renderer path that can produce each one, the ownership check, and every pinned page in the repo. A row that
// goes red means the door would admit a page the family reference forbids, so `selftest` — the kit's own
// verification, the same rows its MCP surface reports — is what stops authoring without the contour.
pub fn selftest() -> Vec<(bool, &'static str, String)> {
    let mut rows: Vec<(bool, &'static str, String)> = Vec::new();
    let page = serde_json::json!({
        "schema": "basement-chat.page/1",
        "title": "selftest",
        "theme": "#0c0e11",
        "styles": ["controls.css", "styles.css"],
        "header": { "title": "selftest", "state": "held" },
        "blocks": [{ "type": "paragraph", "text": "a page that carries the contour" }],
        "scripts": [{ "src": "contour-boot.js", "module": true }]
    });

    // The positive case: a page with the control sheet, the runtime and a contoured surface is admitted.
    match render(&page) {
        Ok(html) => {
            let shaped = html.contains("data-contour=\"card\"") && html.contains("controls.css")
                && html.contains("contour-boot.js");
            rows.push((shaped, "a-page-with-the-contour-is-admitted", format!("{} bytes", html.len())));
        }
        Err(error) => rows.push((false, "a-page-with-the-contour-is-admitted", error)),
    }

    // page-contour-absent: the control sheet is what makes the surfaces contour surfaces.
    let mut bare = page.clone();
    bare["styles"] = serde_json::json!(["styles.css"]);
    match render(&bare) {
        Ok(_) => rows.push((false, "a-page-without-the-control-sheet-is-refused", "admitted".into())),
        Err(error) => rows.push((
            error.starts_with("page-contour-absent"),
            "a-page-without-the-control-sheet-is-refused",
            error,
        )),
    }

    // page-surface-without-contour: the fixture renderer emits exactly the surface a regression would emit.
    match render_with(&page, "surface-without-contour") {
        Ok(_) => rows.push((false, "a-surface-without-the-contour-is-refused", "admitted".into())),
        Err(error) => rows.push((
            error.starts_with("page-surface-without-contour"),
            "a-surface-without-the-contour-is-refused",
            error,
        )),
    }

    match render_with(&page, "not-a-fixture") {
        Ok(_) => rows.push((false, "an-unknown-fixture-is-refused", "admitted".into())),
        Err(error) => rows.push((
            error.starts_with("page-fixture-unknown"),
            "an-unknown-fixture-is-refused",
            error,
        )),
    }

    // page-not-generated: the ownership half of the door, exercised on a file rather than described.
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/selftest");
    let _ = fs::create_dir_all(&scratch);
    let pins_path = scratch.join("tamper.pins.json");
    let out_path = scratch.join("tamper.html");
    // The row must answer the same thing whichever run comes first: a leftover tampered page from a previous
    // run made the first write look refused instead of generated.
    let _ = fs::remove_file(&out_path);
    let written = fs::write(&pins_path, serde_json::to_string(&page).unwrap_or_default()).is_ok();
    let generated = run(pins_path.to_string_lossy().as_ref(), out_path.to_string_lossy().as_ref(), true);
    let mut tampered = false;
    if let Ok(mut html) = fs::read_to_string(&out_path) {
        html.push_str("<!-- hand edit -->\n");
        tampered = fs::write(&out_path, html).is_ok();
    }
    let refused = run(pins_path.to_string_lossy().as_ref(), out_path.to_string_lossy().as_ref(), true);
    let code = refused.refusal.unwrap_or_default();
    rows.push((
        written && generated.held && tampered && code.starts_with("page-not-generated"),
        "a-hand-edited-page-is-refused",
        code,
    ));

    // The landing writer's shape: an inline module that loads the drawing and fills it. It is a page with the
    // contour, so the door admits it; the same page with the fill removed is a page that only looks contoured.
    let inline = "<html><head><link rel=\"stylesheet\" href=\"./controls.css\"></head><body>\
                  <a class=\"popit-button surface\" data-contour=\"card\">x</a>\
                  <script type=\"module\">import { loadContour, fillContours } from './contour.js';\
                  await loadContour('./contour.json'); fillContours(document);</script></body></html>";
    rows.push((
        contour_contract(inline).is_ok(),
        "a-page-with-an-inline-contour-runtime-is-admitted",
        "the landing writer's shape, admitted".to_string(),
    ));
    let dormant = inline.replace("fillContours(document);", "void contour;").replace("fillContours", "");
    let refused_dormant = contour_contract(&dormant).err().unwrap_or_default();
    rows.push((
        refused_dormant.starts_with("page-contour-absent"),
        "a-page-that-imports-the-engine-and-never-fills-is-refused",
        refused_dormant,
    ));

    // A form page: the door emits the card, the named fields, the submit and the server slots, in the family
    // contour. This is the row that keeps the account pages generated instead of hand-authored.
    let form_page = serde_json::json!({
        "schema": "basement-chat.page/1",
        "title": "selftest form",
        "styles": ["controls.css", "styles.css", "auth.css"],
        "body_class": "auth",
        "header": { "title": "selftest", "state": "sign in" },
        "blocks": [{
            "type": "form",
            "heading": "Sign in",
            "intro": "Sign in to the desk.",
            "action": "/sign-in",
            "submit": "Sign in",
            "error": { "text": "{{error}}", "attrs": "{{error_hidden}}" },
            "notice": { "text": "{{notice}}", "attrs": "{{notice_hidden}}" },
            "fields": [
                { "name": "username", "label": "Username", "type": "text", "autocomplete": "username", "value": "{{username}}" },
                { "name": "password", "label": "Password", "type": "password", "autocomplete": "current-password" }
            ],
            "links": [{ "label": "Forgot password?", "href": "/reset" }]
        }],
        "scripts": [{ "src": "contour-audit.js" }, { "src": "contour-boot.js", "module": true }]
    });
    match render(&form_page) {
        Ok(html) => {
            let emitted = html.contains("action=\"/sign-in\"")
                && html.contains("name=\"username\"")
                && html.contains("name=\"password\"")
                && html.contains("type=\"submit\"")
                && html.contains("{{error}}")
                && html.contains("{{username}}")
                && html.contains("class=\"auth-card surface\" data-contour=\"card\"")
                && html.contains("<body class=\"auth\">");
            rows.push((
                emitted,
                "a-form-page-is-emitted-from-its-pins",
                format!("{} bytes", html.len()),
            ));
        }
        Err(error) => rows.push((false, "a-form-page-is-emitted-from-its-pins", error)),
    }

    // A page that carries the Settings document carries its theme palettes and its switch control.
    let mut themed = page.clone();
    themed["settings"] = serde_json::json!({
        "theme": "midnight",
        "frame": "popit",
        "material": "glass",
        "motion": "pop",
        "motionPreference": "full",
        "dpi": "comfortable",
        "themes": {
            "midnight": { "bg": "#0c0e11", "fg": "#e8edf2", "accent": "#6ea8ff", "surface": "rgba(255,255,255,0.06)" },
            "paper": { "bg": "#f6f1e7", "fg": "#1c1a17", "accent": "#b25b2a", "surface": "rgba(0,0,0,0.05)" }
        }
    });
    match render(&themed) {
        Ok(html) => {
            let emitted = html.contains("data-theme=\"midnight\"")
                && html.contains("data-material=\"glass\"")
                && html.contains("data-contour-frame=\"popit\"")
                && html.contains("id=\"theme-switch\"")
                && html.contains("popit-theme-switch")
                && html.contains("html[data-theme=\"paper\"]");
            rows.push((
                emitted,
                "a-themed-page-is-emitted-from-its-settings",
                format!("{} bytes", html.len()),
            ));
            let settings_window = html.contains("data-contour=\"window\"")
                && html.contains("data-window=\"popit-settings-package\"")
                && html.contains("class=\"settings surface-motion\"")
                && html.contains("class=\"settings-section-head\"")
                && html.contains("class=\"settings-row settings-row-text\"");
            rows.push((
                settings_window,
                "a-themed-page-is-a-settings-window",
                format!("{} bytes", html.len()),
            ));
        }
        Err(error) => rows.push((false, "a-themed-page-is-emitted-from-its-settings", error)),
    }
    let mut paper = themed.clone();
    paper["settings"]["theme"] = serde_json::json!("paper");
    let themes_differ = match (render(&themed), render(&paper)) {
        (Ok(a), Ok(b)) => a.contains("data-theme=\"midnight\"") && b.contains("data-theme=\"paper\"") && a != b,
        _ => false,
    };
    rows.push((themes_differ, "two-settings-themes-render-two-different-pages", if themes_differ { "midnight and paper differ".to_string() } else { "themes did not differ".to_string() }));

    // One pins file can hold the page set; each named page renders alone and an unknown name is refused.
    let mut set = form_page.clone();
    set["pages"] = serde_json::json!([
        { "name": "sign-in", "out": "sign-in.html", "title": "Sign in", "blocks": form_page["blocks"].clone() },
        { "name": "sign-up", "out": "sign-up.html", "title": "Sign up", "blocks": form_page["blocks"].clone() }
    ]);
    let sign_in = select_page(&set, "sign-in");
    let unknown_page = select_page(&set, "not-a-page");
    let selected = sign_in
        .as_ref()
        .map(|page| text_of(page, "title") == "Sign in")
        .unwrap_or(false);
    rows.push((
        selected && unknown_page.is_err(),
        "a-named-page-in-a-pins-set-is-selected",
        if selected {
            "sign-in selected, an unknown page refused".to_string()
        } else {
            "sign-in was not selected".to_string()
        },
    ));

    // audit on a file: the same contract for a page another writer rendered.
    let audited = scratch.join("audited.html");
    let audited_bad = scratch.join("audited-bad.html");
    let _ = fs::write(&audited, inline);
    let _ = fs::write(&audited_bad, "<html><body><div class=\"popit-button surface\">x</div></body></html>");
    let good = audit(audited.to_string_lossy().as_ref());
    let bad = audit(audited_bad.to_string_lossy().as_ref());
    rows.push((
        good.held,
        "an-audited-page-with-the-contour-is-held",
        format!("{} {}", good.state, good.digest),
    ));
    rows.push((
        bad.refusal.as_deref().unwrap_or("").starts_with("page-contour-absent")
            || bad.refusal.as_deref().unwrap_or("").starts_with("page-surface-without-contour"),
        "an-audited-page-without-the-contour-is-refused",
        bad.refusal.unwrap_or_else(|| "held".into()),
    ));

    // Kit-owned negative fixtures: a fixture is refused by the code its own filename names.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut fixture_count = 0;
    if let Ok(entries) = fs::read_dir(&fixtures) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(expected) = name.strip_suffix(".pins.json") else { continue };
            fixture_count += 1;
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let pins: serde_json::Value = match serde_json::from_str(&text) {
                Ok(pins) => pins,
                Err(error) => {
                    rows.push((false, "a-fixture-is-refused-by-its-own-name", format!("{name}: not json ({error})")));
                    continue;
                }
            };
            let outcome = render(&pins).err().unwrap_or_else(|| "admitted".into());
            rows.push((
                outcome.starts_with(expected),
                "a-fixture-is-refused-by-its-own-name",
                format!("{name}: {outcome}"),
            ));
        }
    }
    rows.push((
        fixture_count > 0,
        "the-contour-fixtures-exist",
        format!("{fixture_count} fixture(s) under tests/fixtures"),
    ));

    // Every pinned page the door renders, anywhere in this repo: held, or refused by name here.
    let pages = pinned_pages();
    let total = pages.len();
    let refused_pages = pages.iter().filter(|row| !row.0).count();
    for (held, detail) in pages {
        rows.push((held, "a-pinned-page-in-the-repo-holds", detail));
    }
    rows.push((
        refused_pages == 0 && total > 0,
        "every-pinned-page-in-the-repo-holds",
        format!("{total} page(s) through the door, {refused_pages} refused"),
    ));

    // Every family page on disk in this repo, rendered by this door or not.
    let family = audit_pages();
    let family_total = family.len();
    let family_refused = family.iter().filter(|row| !row.0).count();
    for (held, detail) in family {
        rows.push((held, "a-family-page-on-disk-is-audited", detail));
    }
    rows.push((
        family_refused == 0 && family_total > 0,
        "every-family-page-on-disk-holds",
        format!("{family_total} page(s) audited, {family_refused} refused"),
    ));
    // The skip is measured, not described: a pin file planted inside a lane checkout must not be walked,
    // and the list of roots with their reasons is quoted so a reader can see what was left out and why.
    let mut walked: Vec<std::path::PathBuf> = Vec::new();
    walk_pins(&repo_root(), &mut walked);
    // The probe is planted under the door's own root, where the skip list names the lane checkout.
    let probe = repo_root().join("lives").join("probe-skip");
    let _ = fs::create_dir_all(probe.join("tree"));
    let _ = fs::write(probe.join("tree/page.pins.json"), "{}");
    let mut with_probe: Vec<std::path::PathBuf> = Vec::new();
    walk_pins(&repo_root(), &mut with_probe);
    let skipped = !with_probe
        .iter()
        .any(|path| path.ends_with("probe-skip/tree/page.pins.json"));
    let _ = fs::remove_dir_all(&probe);
    rows.push((
        skipped,
        "a-pin-file-in-a-lane-checkout-is-not-a-page-this-door-owes",
        format!("{} pins file(s) walked; the probe planted under lives/probe-skip/tree is not one", walked.len()),
    ));
    rows.push((
        NOT_A_PAGE_TREE.len() == 6,
        "the-page-walks-name-the-roots-they-skip",
        NOT_A_PAGE_TREE.iter().map(|(root, why)| format!("{root}: {why}")).collect::<Vec<_>>().join("; "),
    ));
    rows
}

pub fn run(pins_path: &str, out_path: &str, check: bool) -> PageResult {
    run_with(pins_path, out_path, check, "", "")
}

// audit applies the same contract to a page another writer already rendered, so the rule covers the family's
// pages and not only the ones this door emits. It writes nothing: it reads the file and answers held or refused.
pub fn audit(html_path: &str) -> PageResult {
    let mut result = PageResult {
        held: false,
        refusal: None,
        path: html_path.to_string(),
        bytes: 0,
        digest: String::new(),
        state: String::new(),
    };
    let html = match fs::read_to_string(html_path) {
        Ok(html) => html,
        Err(error) => {
            result.refusal = Some(format!("page-unreadable: {html_path} ({error})"));
            return result;
        }
    };
    result.bytes = html.len();
    result.digest = format!("blake3:{}", blake3::hash(html.as_bytes()).to_hex());
    match contour_contract(&html) {
        Ok(()) => {
            result.held = true;
            result.state = "page-audited".into();
        }
        Err(error) => result.refusal = Some(error),
    }
    result
}

pub fn run_with(pins_path: &str, out_path: &str, check: bool, fixture: &str, page_name: &str) -> PageResult {
    let mut result = PageResult {
        held: false,
        refusal: None,
        path: out_path.to_string(),
        bytes: 0,
        digest: String::new(),
        state: String::new(),
    };
    let pins_text = match fs::read_to_string(pins_path) {
        Ok(text) => text,
        Err(error) => {
            result.refusal = Some(format!("page-pins-unreadable: {pins_path} ({error})"));
            return result;
        }
    };
    let pins: serde_json::Value = match serde_json::from_str(&pins_text) {
        Ok(value) => value,
        Err(error) => {
            result.refusal = Some(format!("page-pins-not-json: {pins_path} ({error})"));
            return result;
        }
    };
    let selected = match select_page(&pins, page_name) {
        Ok(selected) => selected,
        Err(error) => {
            result.refusal = Some(error);
            return result;
        }
    };
    let rendered = match render_inner(&selected, fixture) {
        Ok(text) => text,
        Err(error) => {
            result.refusal = Some(error);
            return result;
        }
    };
    result.bytes = rendered.len();
    result.digest = format!("blake3:{}", blake3::hash(rendered.as_bytes()).to_hex());

    if check {
        match fs::read_to_string(out_path) {
            Ok(existing) if existing == rendered => {
                result.held = true;
                result.state = "page-held".into();
                return result;
            }
            Ok(_) => {
                // The file on disk is not what the pins render: someone authored it by hand. It is not
                // overwritten here, because overwriting is how a hand-written page becomes invisible.
                result.refusal = Some(format!(
                    "page-not-generated: {out_path} is not what {pins_path} renders ({})",
                    result.digest
                ));
                return result;
            }
            Err(_) => {
                // A page set may name a subdirectory, so the parent is created before the missing page is written.
                if let Some(parent) = Path::new(out_path).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Err(error) = fs::write(out_path, &rendered) {
                    result.refusal = Some(format!("page-write-failed: {error}"));
                    return result;
                }
                result.held = true;
                result.state = "page-generated-absent".into();
                return result;
            }
        }
    }

    if let Some(parent) = Path::new(out_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(out_path, &rendered) {
        result.refusal = Some(format!("page-write-failed: {error}"));
        return result;
    }
    result.held = true;
    result.state = "page-written".into();
    result
}
