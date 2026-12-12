//! The world: openlock's panorama layout pass, ported to Rust, drawn with the popit-shell contour.
//!
//! The owner asked for the workspace world rebuilt "in family form". Buffy's answer was a browser page with a
//! canvas — raw HTML, a second server, and a stream carrying zero frames. This is the same requirement built on
//! the two systems the family register actually names:
//!
//!     the openlock panorama system    for the layout pass: who gets which rectangle of the world
//!     the popit-shell 9-slice         for the drawing: the contour, the roles, the derived ground
//!
//! ## The layout pass is ported, not reimplemented
//!
//! `openlock/clientaddon/panorama/scripts/openlock_layout.js` is 327 lines and states its own property, which is
//! why it ports cleanly:
//!
//! > *"It deliberately holds no Panorama references. The shell measures the live tree and passes plain
//! > rectangles, so the same pass can run in the game, in the dashboard editor and in the headless harness. Keep
//! > the arithmetic here; call sites only ask for a placement."*
//!
//! So the algorithm is real arithmetic over rectangles and it does not care what runtime runs it. The port keeps
//! the three behaviours that matter and names them rather than paraphrasing them:
//!
//!   * it reserves the edge insets the shell occupies, so a docked bar is one number and not every call site
//!   * every participant asks for a rectangle with `place()` and gets back the rectangle it should draw
//!   * **a participant that cannot fit is refused by name instead of being silently clipped**
//!
//! That last one is the whole reason this is a port rather than a rewrite. A world that clips a panel silently is
//! a world that lies about what it is showing. The refusal carries the numbers: what was needed and what was
//! available after the shell reserved its edges.
//!
//! ## Why not a save-file of rectangles
//!
//! The same reason the pad keeps operations. A world that stores where things are is a world where two agents
//! disagree about where they are. So participants register and ask each pass, and every placement is computed.
//!
//! ## What this does not do
//!
//! It draws nothing. The rectangles are handed to the gpui surface, which paints them with the contour's roles.
//! Keeping the arithmetic separate from the paint is the JS module's own stated property, and it is what lets the
//! same world be checked headlessly by `selftest` instead of only by looking at a window.

use crate::envelope::CheckRow;
use serde_json::{json, Value};

/// A rectangle in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn fits(&self, available_w: f32, available_h: f32) -> bool {
        self.w <= available_w && self.h <= available_h
    }
}

/// The edges the shell occupies. A docked bar changes one number, not every call site.
#[derive(Debug, Clone, Copy, Default)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// Where a participant should draw, and whether it was refused.
#[derive(Debug, Clone)]
pub struct Placement {
    pub id: String,
    pub rect: Rect,
    /// How far the participant moved from where it asked to be. Zero means it got what it wanted.
    pub dx: f32,
    pub dy: f32,
    /// True when the shell is closed and the participant draws exactly where it asked.
    pub first: bool,
    pub refused: bool,
    pub reason: String,
}

/// One participant: a panel, a pad, a chat column, the halo.
#[derive(Debug, Clone)]
struct Participant {
    id: String,
    asked: Rect,
    pre_shell: Option<Rect>,
    extra_top: f32,
}

/// The layout pass: the one owner of "who gets this space".
#[derive(Debug)]
pub struct World {
    pub screen_w: f32,
    pub screen_h: f32,
    pub insets: Insets,
    pub open: bool,
    participants: Vec<Participant>,
    pub refusals: Vec<(String, String)>,
}

impl World {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        Self {
            screen_w, screen_h, insets: Insets::default(), open: false,
            participants: Vec::new(), refusals: Vec::new(),
        }
    }

    /// Open the shell. Opening reserves the edges and starts refusing what will not fit.
    pub fn open_shell(&mut self, insets: Insets) {
        self.insets = insets;
        self.open = true;
        self.refusals.clear();
    }

    /// Close the shell. Every participant returns to the rectangle it held before the shell opened.
    pub fn close_shell(&mut self) {
        self.open = false;
        for participant in &mut self.participants {
            if let Some(pre) = participant.pre_shell {
                participant.asked = pre;
            }
        }
    }

    /// Ask where a participant should draw.
    ///
    /// `extra_top` is the chrome the participant needs above its content, such as a window's title row. The pass
    /// reserves the bar first, then that chrome, which is the order the JS module documents.
    pub fn place(&mut self, id: &str, asked: Rect, extra_top: f32) -> Placement {
        let index = match self.participants.iter().position(|p| p.id == id) {
            Some(index) => index,
            None => {
                self.participants.push(Participant {
                    id: id.to_string(), asked, pre_shell: None, extra_top: 0.0,
                });
                self.participants.len() - 1
            }
        };

        if !self.open {
            let participant = &mut self.participants[index];
            participant.asked = asked;
            return Placement {
                id: id.to_string(), rect: asked, dx: 0.0, dy: 0.0,
                first: false, refused: false, reason: String::new(),
            };
        }

        let participant = &mut self.participants[index];
        let first = participant.pre_shell.is_none();
        if first {
            participant.pre_shell = Some(asked);
        }
        participant.asked = asked;
        participant.extra_top = extra_top.max(0.0);

        let left = self.insets.left;
        let top = self.insets.top + participant.extra_top;
        let available_w = self.screen_w - self.insets.left - self.insets.right;
        let available_h = self.screen_h - top - self.insets.bottom;

        // A participant that cannot fit keeps its own rectangle rather than being scaled into a hole or clipped.
        // It is better to leave the game drawing its own surface than to show a panel that is not the panel.
        if available_w < 1.0 || available_h < 1.0 || !asked.fits(available_w, available_h) {
            let reason = format!(
                "needs {}x{} in {}x{} after the shell reserves its edges",
                round(asked.w), round(asked.h), round(available_w.max(0.0)), round(available_h.max(0.0))
            );
            if !self.refusals.iter().any(|(refused, _)| refused == id) {
                self.refusals.push((id.to_string(), reason.clone()));
            }
            let participant = &mut self.participants[index];
            return Placement {
                id: id.to_string(), rect: participant.asked, dx: 0.0, dy: 0.0,
                first: false, refused: true, reason,
            };
        }

        let x = clamp(asked.x, left, left + available_w - asked.w);
        let y = clamp(asked.y, top, top + available_h - asked.h);
        let participant = &mut self.participants[index];
        Placement {
            id: id.to_string(),
            rect: Rect::new(x, y, asked.w, asked.h),
            dx: x - asked.x,
            dy: y - asked.y,
            first,
            refused: false,
            reason: String::new(),
        }
    }

    /// The world as the surface reports it, with each participant's placement.
    pub fn report(&self) -> Value {
        let mut panels = Vec::new();
        for participant in &self.participants {
            let left = self.insets.left;
            let top = self.insets.top + participant.extra_top;
            let available_w = self.screen_w - self.insets.left - self.insets.right;
            let available_h = self.screen_h - top - self.insets.bottom;
            let fits = available_w >= 1.0 && available_h >= 1.0 && participant.asked.fits(available_w, available_h);
            panels.push(json!({
                "id": participant.id,
                "asked": rect_json(participant.asked),
                "placed": rect_json(if fits && self.open {
                    Rect::new(
                        clamp(participant.asked.x, left, left + available_w - participant.asked.w),
                        clamp(participant.asked.y, top, top + available_h - participant.asked.h),
                        participant.asked.w, participant.asked.h)
                } else { participant.asked }),
                "refused": self.open && !fits,
            }));
        }
        json!({
            "screen": { "w": self.screen_w, "h": self.screen_h },
            "shell_open": self.open,
            "insets": {
                "top": self.insets.top, "right": self.insets.right,
                "bottom": self.insets.bottom, "left": self.insets.left,
            },
            "available": {
                "w": self.screen_w - self.insets.left - self.insets.right,
                "h": self.screen_h - self.insets.top - self.insets.bottom,
            },
            "panels": panels,
            "refusals": self.refusals.iter().map(|(id, why)| json!({ "id": id, "why": why }))
                .collect::<Vec<_>>(),
        })
    }
}

fn rect_json(rect: Rect) -> Value {
    json!({ "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h })
}

fn clamp(value: f32, low: f32, high: f32) -> f32 {
    if high < low { low } else { value.max(low).min(high) }
}

fn round(value: f32) -> i64 {
    value.round() as i64
}

/// The three participants the workspace world actually has, named rather than invented.
///
/// A world with three panels is not a demo: it is the workspace the owner asked for. The pad, the conversation,
/// and the register. The halo cursor draws over them without taking a rectangle, because a cursor is not a panel.
///
/// **The heights are computed from the available box, not from the screen.** The first version sized each panel to
/// `screen_h - gutter*2`, which is 744 at 1024x768, and the pass correctly refused two of them: after the bar and
/// the bottom inset there are only 700. The layout was wrong and the pass was right, which is the direction a
/// refusal should point.
pub fn workspace_panels(screen_w: f32, screen_h: f32) -> Vec<(&'static str, Rect, f32)> {
    let gutter = 12.0;
    let column = (screen_w - gutter * 3.0) / 2.0;
    // The shell reserves these on the Debian display, so the panels are sized to what is left rather than to the
    // screen. A layout that asks for the whole screen and lets the pass clip it is the clipping the pass refuses.
    let reserved_top = 40.0;
    let reserved_bottom = 28.0;
    let body_h = screen_h - reserved_top - reserved_bottom - gutter * 2.0;
    // The register sits along the bottom of the right column. The other two share the height above it.
    let register_h: f32 = 96.0_f32.min(body_h * 0.2);
    let column_h = (body_h - register_h - gutter).max(0.0);
    vec![
        // The pad takes the left column, with a title row.
        ("pad", Rect::new(gutter, gutter, column, column_h), 22.0),
        // The conversation takes the right column, same height.
        ("chat", Rect::new(gutter * 2.0 + column, gutter, column, column_h), 22.0),
        // The register sits under the conversation, inside the same column.
        ("register", Rect::new(gutter * 2.0 + column, gutter + column_h + gutter, column, register_h), 18.0),
    ]
}

/// Prove the pass reserves edges, moves what fits, refuses what does not, and restores on close.
pub fn selftest() -> Vec<CheckRow> {
    let mut rows: Vec<CheckRow> = Vec::new();

    // Closed: a participant draws exactly where it asked.
    let mut world = World::new(1024.0, 768.0);
    let asked = Rect::new(10.0, 10.0, 400.0, 300.0);
    let closed = world.place("pad", asked, 0.0);
    rows.push(CheckRow {
        state: if closed.rect == asked && !closed.refused { "held" } else { "REFUSED" },
        check: "a-closed-shell-leaves-a-panel-where-it-asked",
        detail: format!("{:?}", closed.rect),
    });

    // Open with a 48px bar: a panel at y=10 is pushed down to the bar.
    let mut world = World::new(1024.0, 768.0);
    world.open_shell(Insets { top: 48.0, right: 0.0, bottom: 40.0, left: 0.0 });
    let placed = world.place("pad", Rect::new(10.0, 10.0, 400.0, 300.0), 22.0);
    rows.push(CheckRow {
        state: if placed.rect.y == 70.0 && placed.dy == 60.0 { "held" } else { "REFUSED" },
        check: "the-pass-reserves-the-bar-and-the-panel-chrome",
        detail: format!("y {} dy {}", placed.rect.y, placed.dy),
    });

    // The available height is the screen minus the bar, the chrome and the bottom inset.
    let report = world.report();
    let available_h = report["available"]["h"].as_f64().unwrap_or(0.0);
    rows.push(CheckRow {
        state: if (available_h - 680.0).abs() < 0.01 { "held" } else { "REFUSED" },
        check: "the-available-box-is-the-screen-minus-the-reserved-edges",
        detail: format!("{available_h} of 768 - 48 - 40"),
    });

    // A panel that cannot fit is refused BY NAME, with the numbers.
    let mut world = World::new(1024.0, 768.0);
    world.open_shell(Insets { top: 48.0, right: 0.0, bottom: 40.0, left: 0.0 });
    let too_big = world.place("huge", Rect::new(0.0, 0.0, 2000.0, 300.0), 0.0);
    rows.push(CheckRow {
        state: if too_big.refused && too_big.reason.contains("needs 2000x300") { "held" } else { "REFUSED" },
        check: "a-panel-that-cannot-fit-is-refused-by-name-with-its-numbers",
        detail: too_big.reason.clone(),
    });

    // And it keeps its own rectangle rather than being clipped into a hole.
    rows.push(CheckRow {
        state: if too_big.rect.w == 2000.0 { "held" } else { "REFUSED" },
        check: "a-refused-panel-keeps-its-own-rect-rather-than-being-clipped",
        detail: format!("w {}", too_big.rect.w),
    });

    // Closing restores the pre-shell rectangle. A world that does not restore is a world that ate the layout.
    let mut world = World::new(1024.0, 768.0);
    let original = Rect::new(10.0, 10.0, 400.0, 300.0);
    world.place("pad", original, 22.0);
    world.open_shell(Insets { top: 48.0, right: 0.0, bottom: 40.0, left: 0.0 });
    world.place("pad", original, 22.0);
    world.close_shell();
    let restored = world.place("pad", original, 22.0);
    rows.push(CheckRow {
        state: if restored.rect.y == original.y { "held" } else { "REFUSED" },
        check: "closing-the-shell-restores-every-panel",
        detail: format!("y back to {}", restored.rect.y),
    });

    // The real workspace's three panels all fit at the family's 1024x768.
    let mut world = World::new(1024.0, 768.0);
    world.open_shell(Insets { top: 40.0, right: 0.0, bottom: 28.0, left: 0.0 });
    let mut refusals = 0;
    for (id, rect, extra) in workspace_panels(1024.0, 768.0) {
        if world.place(id, rect, extra).refused {
            refusals += 1;
        }
    }
    rows.push(CheckRow {
        state: if refusals == 0 { "held" } else { "REFUSED" },
        check: "the-workspace-panels-fit-the-debian-display",
        detail: format!("pad + chat + register at 1024x768, {refusals} refused"),
    });

    // The proportional layout scales down and refuses nothing, which is correct behaviour rather than a broken
    // refusal. So the refusal is tested where it actually happens: a panel with a FIXED minimum size, on a screen
    // that cannot hold it. A dialogue with a required width, a side-by-side diff, a fixed-size video preview.
    //
    // The first version of this check asserted a refusal for the proportional layout at a small screen, and the
    // pass correctly refused nothing. Two attempts to make that check fail were both wrong: the layout was doing
    // its job and the check was measuring the wrong property.
    let mut small = World::new(640.0, 400.0);
    small.open_shell(Insets { top: 40.0, right: 0.0, bottom: 28.0, left: 0.0 });
    let fixed = small.place("fixed-panel", Rect::new(10.0, 10.0, 700.0, 200.0), 0.0);
    rows.push(CheckRow {
        state: if fixed.refused { "held" } else { "REFUSED" },
        check: "a-fixed-size-panel-is-refused-on-a-screen-that-cannot-hold-it",
        detail: fixed.reason.clone(),
    });

    // And the proportional layout adapts, which is the behaviour that made the earlier check wrong.
    let mut fits = World::new(640.0, 400.0);
    fits.open_shell(Insets { top: 40.0, right: 0.0, bottom: 28.0, left: 0.0 });
    let mut refused_at_small = 0;
    for (id, rect, extra) in workspace_panels(640.0, 400.0) {
        if fits.place(id, rect, extra).refused {
            refused_at_small += 1;
        }
    }
    rows.push(CheckRow {
        state: if refused_at_small == 0 { "held" } else { "REFUSED" },
        check: "the-proportional-layout-adapts-to-a-smaller-screen",
        detail: format!("{refused_at_small} refused at 640x400, which is the layout working"),
    });

    // Clamp must not invert when the high bound is below the low one. The JS has this guard and so must the port,
    // or a panel narrower than the insets returns a negative span.
    rows.push(CheckRow {
        state: if clamp(5.0, 10.0, 2.0) == 10.0 { "held" } else { "REFUSED" },
        check: "clamp-does-not-invert-when-the-range-is-empty",
        detail: format!("{}", clamp(5.0, 10.0, 2.0)),
    });

    rows
}
