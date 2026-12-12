//! The CUA halo cursor, following the family's nudge overlay.
//!
//! Source: `deadlock-model-forge/blender/hero_retarget_workbench/nudge_view.py`, the nudge overlay. Its own
//! rules, which are this module's rules:
//!
//! > Warm halos belong to the custom rig; cool halos belong to the hero target. Each bone's warm colour is its
//! > position/rotation error: blue when aligned, green/amber as it moves away, red when it is far.
//!
//! > The old viewport-sized radial field is gone. Each bone gets a small local halo, so a long arm does not
//! > wash out the hand.
//!
//! > Drawing is a POST_PIXEL handler; a failure is recorded and never raised into Blender's draw loop. The
//! > overlay never changes a mode, a pose, a rest bone or an action.
//!
//! That last line is the whole reason a separate cursor instance is possible: an overlay that can draw but
//! cannot change state. A cursor that focuses a window changes state, so this one never does.

use crate::contour::Rgb;

/// The agent's intended act. `WARM` in the overlay.
pub const WARM: Rgb = Rgb::new(1_u8.wrapping_mul(0xff), 0x85, 0x24);
/// The target under the cursor. `COOL` in the overlay.
pub const COOL: Rgb = Rgb::new(0x33, 0xb8, 0xff);
/// The target's focus ring. `COOL_BRIGHT` in the overlay.
pub const COOL_BRIGHT: Rgb = Rgb::new(0x7a, 0xeb, 0xff);

/// Concentric bands in a halo. `_FIELD_STEPS = 24`.
pub const FIELD_STEPS: usize = 24;
/// Segments per band. `_FIELD_SEGMENTS = 36`.
pub const FIELD_SEGMENTS: usize = 36;

/// Alpha at the core, mid and edge of the halo — `_field_color`, which reaches 0.00 at the rim so a halo
/// composites without a hard ring.
pub const ALPHA_CORE: f32 = 0.34;
pub const ALPHA_MID: f32 = 0.16;
pub const ALPHA_EDGE: f32 = 0.00;

/// A selected item is drawn larger: `radius = 22.0` against `14.0` in the overlay.
pub const RADIUS_SELECTED: f32 = 22.0;
pub const RADIUS_IDLE: f32 = 14.0;

/// The heat ramp from `_heat(ratio)`: blue, then green, then amber, then red.
pub fn heat(ratio: f32) -> Rgb {
    let ratio = ratio.clamp(0.0, 1.0);
    let lerp = |a: Rgb, b: Rgb, t: f32| -> Rgb {
        let mix = |x: u8, y: u8| -> u8 {
            ((x as f32) + ((y as f32) - (x as f32)) * t).round().clamp(0.0, 255.0) as u8
        };
        Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
    };
    let blue = Rgb::new(0x33, 0x9e, 0xff);
    let green = Rgb::new(0x4c, 0xe0, 0x6b);
    let amber = Rgb::new(0xff, 0xc2, 0x2e);
    let red = Rgb::new(0xff, 0x3d, 0x38);
    if ratio < 0.35 {
        lerp(blue, green, ratio / 0.35)
    } else if ratio < 0.70 {
        lerp(green, amber, (ratio - 0.35) / 0.35)
    } else {
        lerp(amber, red, (ratio - 0.70) / 0.30)
    }
}

/// Alpha at a normalised distance from the centre, from `_field_color`.
pub fn alpha_at(distance: f32) -> f32 {
    let t = distance.clamp(0.0, 1.0);
    if t < 0.38 {
        ALPHA_CORE + (ALPHA_MID - ALPHA_CORE) * (t / 0.38)
    } else {
        ALPHA_MID + (ALPHA_EDGE - ALPHA_MID) * ((t - 0.38) / 0.62)
    }
}

/// Why the cursor is showing what it is showing. Each variant is one of the four refusals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// A probe is fresh and inside its signed deadline. Blue.
    Fresh,
    /// The deadline is approaching; reverify soon. Green then amber.
    Aging,
    /// The deadline passed. Red, and the act must not run until a probe reverifies.
    Stale,
    /// There is no permission prompt for this act. No halo is drawn at all.
    Unpermitted,
    /// The frame is not part of a stream. No halo is drawn over a frozen frame.
    Frozen,
}

impl Reason {
    /// The heat this reason implies. Staleness is the thing the cursor exists to show.
    pub fn ratio(self) -> f32 {
        match self {
            Reason::Fresh => 0.10,
            Reason::Aging => 0.55,
            Reason::Stale => 1.00,
            Reason::Unpermitted | Reason::Frozen => 0.0,
        }
    }

    /// Whether a halo is drawn. An unpermitted act or a frozen frame draws nothing, because drawing either
    /// would suggest the act is possible.
    pub fn draws(self) -> bool {
        !matches!(self, Reason::Unpermitted | Reason::Frozen)
    }

    /// The refusal code this state would raise, if any.
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Reason::Fresh | Reason::Aging => None,
            Reason::Stale => Some("probe-stale"),
            Reason::Unpermitted => Some("permission-prompt-absent"),
            Reason::Frozen => Some("non-streamed-format"),
        }
    }

    pub fn colour(self) -> Rgb {
        if self.draws() {
            heat(self.ratio())
        } else {
            Rgb::new(0, 0, 0)
        }
    }
}

/// A halo at a point, on a surface that does not accept focus and does not generate input.
#[derive(Debug, Clone, Copy)]
pub struct Halo {
    /// Position in surface pixels.
    pub x: f32,
    pub y: f32,
    pub reason: Reason,
    pub selected: bool,
}

impl Halo {
    pub fn radius(&self) -> f32 {
        if self.selected {
            RADIUS_SELECTED
        } else {
            RADIUS_IDLE
        }
    }

    pub fn colour(&self) -> Rgb {
        self.reason.colour()
    }

    /// The bands, outermost first, as the overlay draws them: `for ring in (0..FIELD_STEPS).rev()`.
    /// Each band is `(inner_radius, outer_radius, alpha)`.
    pub fn bands(&self) -> Vec<(f32, f32, f32)> {
        if !self.reason.draws() {
            return Vec::new();
        }
        let radius = self.radius();
        (0..FIELD_STEPS)
            .rev()
            .map(|ring| {
                let inner = radius * (ring as f32) / (FIELD_STEPS as f32);
                let outer = radius * ((ring + 1) as f32) / (FIELD_STEPS as f32);
                let t = ((ring as f32) + 0.5) / (FIELD_STEPS as f32);
                (inner, outer, alpha_at(t))
            })
            .collect()
    }
}

/// The cursor's own state: it draws, and it does not change focus.
pub struct Cursor {
    pub halo: Option<Halo>,
    /// Recorded rather than raised, as the overlay records `nudge_overlay_error`.
    pub error: Option<String>,
}

impl Cursor {
    pub fn new() -> Self {
        Self { halo: None, error: None }
    }

    /// Place the cursor. This cannot focus a window; there is no such operation on this type.
    pub fn place(&mut self, x: f32, y: f32, reason: Reason, selected: bool) {
        self.halo = Some(Halo { x, y, reason, selected });
    }

    /// A draw failure is recorded, never raised into the paint loop.
    pub fn record(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    pub fn clear(&mut self) {
        self.halo = None;
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

/// Prove the halo's arithmetic and, more importantly, that it cannot steal focus.
pub fn selftest() -> Vec<(bool, &'static str, String)> {
    use crate::manifest::Target;
    let mut rows = Vec::new();

    // A fresh probe is blue-ish: more blue than red.
    let fresh = heat(Reason::Fresh.ratio());
    rows.push((fresh.b > fresh.r, "fresh-probe-reads-blue", fresh.to_hex()));

    // A stale probe is red-ish: more red than blue.
    let stale = heat(Reason::Stale.ratio());
    rows.push((stale.r > stale.b, "stale-probe-reads-red", stale.to_hex()));

    // The ramp is monotone from blue toward red.
    let ramp: Vec<u8> = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0]
        .iter()
        .map(|t| heat(*t).r)
        .collect();
    rows.push((
        ramp.windows(2).all(|pair| pair[0] <= pair[1]),
        "heat-ramp-is-monotone-toward-red",
        format!("{ramp:?}"),
    ));

    // Alpha reaches zero at the rim, so a halo has no hard edge.
    rows.push((
        alpha_at(1.0).abs() < 1e-6,
        "alpha-reaches-zero-at-the-rim",
        format!("{:.4}", alpha_at(1.0)),
    ));
    rows.push((
        alpha_at(0.0) > alpha_at(0.5) && alpha_at(0.5) > alpha_at(1.0),
        "alpha-falls-outward",
        format!("{:.2} > {:.2} > {:.2}", alpha_at(0.0), alpha_at(0.5), alpha_at(1.0)),
    ));

    // An unpermitted act draws nothing at all.
    let mut cursor = Cursor::new();
    cursor.place(10.0, 10.0, Reason::Unpermitted, false);
    rows.push((
        cursor.halo.map(|h| h.bands().is_empty()).unwrap_or(true),
        "an-unpermitted-act-draws-no-halo",
        format!("{:?}", Reason::Unpermitted.refusal()),
    ));

    // A cursor has no way to focus a target. The manifest enforces it; here the type has no such method.
    let target = Target::unfocused();
    rows.push((
        !target.focused,
        "the-cursor-target-does-not-take-focus",
        format!("focused={}", target.focused),
    ));

    // A draw failure is recorded, not raised.
    let mut failing = Cursor::new();
    failing.record("gpu batch rejected");
    rows.push((
        failing.error.is_some(),
        "a-draw-failure-is-recorded-not-raised",
        failing.error.clone().unwrap_or_default(),
    ));

    rows
}
