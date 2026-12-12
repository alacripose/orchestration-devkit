//! A gpui window that paints the workspace world: the three panels the panorama pass placed.
//!
//! The owner asked for the world painted on the family's own surface rather than a canvas page:
//!
//!     the openlock panorama system    for the layout pass in `world.rs`
//!     the popit-shell 9-slice         for the contour in `contour.rs`
//!
//! So this module does one thing: it asks `world.rs` where each panel goes, and paints it there with the contour's
//! roles. It holds no layout arithmetic of its own. Every rectangle comes from the pass, which is why the window
//! cannot disagree with the headless check about where a panel belongs.
//!
//! ## Why the window is the same size as the layout's screen
//!
//! A pass computed for 1024x768 and painted into a 760x520 window would place panels by numbers that do not
//! describe the window. The first version of this file used the old 760x520 bounds while `world.rs` computed at
//! 1024x768, so every panel would have been drawn at coordinates from a different screen. The window is now sized
//! to the pass, and the pass is told the window's size, so there is one screen and not two.
//!
//! ## What is painted and what is not
//!
//! Painted: the ground, the three panels in their placed rectangles, each panel's title row in its own role, and
//! the halo cursor's bands. Not painted: the pad's text and the conversation's messages. Those live in the
//! transcript and the pad's operation log, and rendering them is a second piece of work. A window that showed
//! placeholder text where a real document belongs would be the mock this office keeps recording, so it shows the
//! panel and its state rather than inventing content.
use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, Window, WindowBounds,
    WindowOptions,
};

use crate::contour::{Rgb, Role, Theme};
use crate::cursor::{FIELD_STEPS, RADIUS_IDLE};
use crate::manifest::{Act, Deadline, Stream, Target};
use crate::world::{workspace_panels, Insets, World};

/// The three panels the world places, in the order the pass reports them.
const SCREEN_W: f32 = 1024.0;
const SCREEN_H: f32 = 768.0;
/// The shell's reserved edges on the Debian display, so the window paints what `world.rs` computed.
const INSET_TOP: f32 = 40.0;
const INSET_BOTTOM: f32 = 28.0;

fn colour(rgb_role: Rgb) -> u32 {
    ((rgb_role.r as u32) << 16) | ((rgb_role.g as u32) << 8) | rgb_role.b as u32
}

/// One placed panel, as the window needs it.
#[derive(Clone)]
struct Panel {
    id: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    refused: bool,
    /// What the panel holds right now, measured rather than invented.
    state: String,
}

struct Surface {
    theme: Theme,
    panels: Vec<Panel>,
    /// The shell's bar, drawn in its own role so the reserved edge is visible as an edge.
    bar_h: f32,
    halo: (String, f32, f32, usize),
}

fn sample_act() -> Act {
    Act {
        prompt_shown: true,
        prompt_text: "Allow the agent to click Send?".into(),
        target: Target::unfocused(),
        stream: Stream { frames: 12, sequence: 4 },
        deadline: Deadline { started_ms: 1_000, expires_ms: 5_000 },
        // Two thirds through the window: aging, so the halo reads amber rather than blue.
        now_ms: 3_700,
    }
}

/// Build the panels from the real pass and the real documents.
fn panels() -> Vec<Panel> {
    let mut world = World::new(SCREEN_W, SCREEN_H);
    world.open_shell(Insets { top: INSET_TOP, right: 0.0, bottom: INSET_BOTTOM, left: 0.0 });

    let mut panels = Vec::new();
    for (id, asked, extra) in workspace_panels(SCREEN_W, SCREEN_H) {
        let placement = world.place(id, asked, extra);
        // The state comes from the same functions the surface's tools use, so a panel reports what the workspace
        // actually holds rather than a decorative number.
        let state = match id {
            "pad" => {
                let pad = crate::pad::read("notepad");
                format!(
                    "{} operation(s) · text digest {}",
                    pad.get("operations").and_then(serde_json::Value::as_u64).unwrap_or(0),
                    pad.get("digest").and_then(serde_json::Value::as_str)
                        .map(|digest| digest.chars().take(20).collect::<String>())
                        .unwrap_or_else(|| "empty".to_string()),
                )
            }
            "chat" => {
                let transcript = crate::chat::transcript(50);
                format!(
                    "{} message(s) · {} tampered",
                    transcript.get("total_lines").and_then(serde_json::Value::as_u64).unwrap_or(0),
                    transcript.get("tampered").and_then(serde_json::Value::as_array)
                        .map(Vec::len).unwrap_or(0),
                )
            }
            "register" => {
                // The generated file only exists while a session is connected, so the window says which state it
                // is in rather than showing an empty box.
                match std::fs::read_to_string("AGENTS.md") {
                    Ok(body) => format!("live · {} bytes carried", body.len()),
                    Err(_) => "not connected · the register exists only while a session is open".to_string(),
                }
            }
            _ => String::new(),
        };
        panels.push(Panel {
            id: placement.id,
            x: placement.rect.x,
            y: placement.rect.y,
            w: placement.rect.w,
            h: placement.rect.h,
            refused: placement.refused,
            state,
        });
    }
    panels
}

impl Render for Surface {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ground = self.theme.ground();
        let ink = self.theme.get(Role::Ink);
        let panel_colour = self.theme.get(Role::Panel);
        let card = self.theme.get(Role::Card);
        let line = self.theme.get(Role::Line);
        let primary = self.theme.get(Role::Primary);
        let meta = self.theme.get(Role::Meta);

        // The shell's bar: the reserved edge, drawn as an edge so it is visible rather than implied.
        let mut root = div()
            .relative()
            .size_full()
            .bg(rgb(colour(ground)))
            .text_sm();
        root = root.child(
            div()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .w(px(SCREEN_W))
                .h(px(self.bar_h))
                .bg(rgb(colour(panel_colour)))
                .flex()
                .items_center()
                .px_3()
                .child(
                    div().text_color(rgb(colour(ink))).child(format!(
                        "orchestration workspace · panorama pass at {:.0}x{:.0} · bar {:.0} · {} panel(s)",
                        SCREEN_W, SCREEN_H, self.bar_h, self.panels.len(),
                    )),
                ),
        );

        // Each panel, at the rectangle the pass gave it. Absolute positioning, because the arithmetic is the
        // pass's and re-deriving it in a flex layout would be a second copy of one rule.
        for panel in &self.panels {
            let border = if panel.refused { primary } else { line };
            let body = panel.card_body();
            let mut block = div()
                .absolute()
                .left(px(panel.x))
                .top(px(panel.y))
                .w(px(panel.w))
                .h(px(panel.h))
                .bg(rgb(colour(card)))
                .border_1()
                .border_color(rgb(colour(border)))
                .flex()
                .flex_col();
            // The title row, in the panel's own role, so the chrome the pass reserved is the chrome drawn.
            block = block.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(22.0))
                    .px_2()
                    .bg(rgb(colour(panel_colour)))
                    .child(
                        div().text_color(rgb(colour(ink))).child(format!(
                            "{}{}",
                            panel.id,
                            if panel.refused { " · refused" } else { "" }
                        )),
                    ),
            );
            block = block.child(
                div()
                    .px_3()
                    .py_2()
                    .text_color(rgb(colour(meta)))
                    .child(body),
            );
            root = root.child(block);
        }

        // The halo, drawn as concentric bands whose alpha falls to the rim, inside this window's paint pass so it
        // cannot steal focus: it is not a window.
        let (reason, radius, heat, rings) = self.halo.clone();
        let halo_rgb = if heat > 0.66 { primary } else { self.theme.get(Role::Tertiary) };
        let mut halo = div()
            .absolute()
            .left(px(SCREEN_W - radius * 2.0 - 24.0))
            .top(px(SCREEN_H - radius * 2.0 - 24.0))
            .w(px(radius * 2.0))
            .h(px(radius * 2.0))
            .rounded_full()
            .border_2()
            .border_color(rgb(colour(halo_rgb)))
            .flex()
            .items_center()
            .justify_center();
        halo = halo.child(
            div().text_color(rgb(colour(ink))).child(format!("{rings} band(s)")),
        );
        root = root.child(halo);

        // And the halo reading, because a cursor whose meaning is not legible is decoration.
        root = root.child(
            div()
                .absolute()
                .left(px(12.0))
                .top(px(SCREEN_H - 24.0))
                .text_color(rgb(colour(meta)))
                .child(format!("cursor {reason} · radius {radius:.0}px · heat {heat:.2}")),
        );

        root
    }
}

impl Panel {
    /// What the panel says. Measured state, never placeholder text.
    fn card_body(&self) -> String {
        if self.refused {
            return "refused: this panel does not fit the space left after the shell reserved its edges".to_string();
        }
        if self.state.is_empty() {
            return format!("{:.0}x{:.0} at {:.0},{:.0}", self.w, self.h, self.x, self.y);
        }
        self.state.clone()
    }
}

pub fn run() {
    let theme = Theme::fallback();
    let panels = panels();

    let act = sample_act();
    let reason = act.reason();
    let halo = (format!("{:?}", reason), RADIUS_IDLE, reason.ratio(), FIELD_STEPS);

    Application::new().run(move |cx: &mut App| {
        // The window is sized to the pass, not to a guess. A pass computed at 1024x768 and painted into a smaller
        // window would place every panel by numbers describing a different screen.
        let bounds = Bounds::centered(None, size(px(SCREEN_W), px(SCREEN_H)), cx);
        let theme = theme.clone();
        let panels = panels.clone();
        let halo = halo.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_window, cx| {
                cx.new(move |_| Surface {
                    theme: theme.clone(),
                    panels: panels.clone(),
                    bar_h: INSET_TOP,
                    halo: halo.clone(),
                })
            },
        )
        .expect("a window");
        cx.activate(true);
    });
}
