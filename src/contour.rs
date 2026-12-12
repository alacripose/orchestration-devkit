//! The family contour, read from `popit-shell` rather than invented.
//!
//! Sources, each named where its values appear below:
//!   `ui/package.js`        the ten role variables and `groundFrom`
//!   `ui/contour-theme.css` the material roles, frame weights and motion profiles
//!   `ui/contour.json`      the measured nine-slice outline

/// The ten roles the settings package publishes, in `ROLE_VARS` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Surface,
    Primary,
    Tertiary,
    Emphasis,
    Ink,
    Line,
    Panel,
    Card,
    Meta,
    Deep,
}

impl Role {
    /// The CSS custom property each role writes, from `ui/package.js` `ROLE_VARS`.
    pub const fn variable(self) -> &'static str {
        match self {
            Role::Surface => "--popit-surface",
            Role::Primary => "--popit-primary",
            Role::Tertiary => "--popit-tertiary",
            Role::Emphasis => "--popit-emphasis",
            Role::Ink => "--popit-ink",
            Role::Line => "--popit-line",
            Role::Panel => "--popit-panel",
            Role::Card => "--popit-card",
            Role::Meta => "--popit-meta",
            Role::Deep => "--popit-deep",
        }
    }

    pub const ALL: [Role; 10] = [
        Role::Surface,
        Role::Primary,
        Role::Tertiary,
        Role::Emphasis,
        Role::Ink,
        Role::Line,
        Role::Panel,
        Role::Card,
        Role::Meta,
        Role::Deep,
    ];
}

/// A colour as the contour treats it: 8-bit channels, no assumption about gamma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches('#');
        if text.len() != 6 {
            return None;
        }
        let value = u32::from_str_radix(text, 16).ok()?;
        Some(Self {
            r: ((value >> 16) & 255) as u8,
            g: ((value >> 8) & 255) as u8,
            b: (value & 255) as u8,
        })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// `groundFrom` from `ui/package.js`: keep the hue, cap the lightness at 44/255 per channel.
    ///
    /// Verbatim: *"A window ground keeps the palette's hue but never its lightness: `deep` can be a saturated
    /// blue, and a whole window painted in it stops reading as a window."*
    pub fn ground_from(self) -> Self {
        let max = self.r.max(self.g).max(self.b).max(1) as f32;
        let factor = (1.0f32).min(44.0 / max);
        let scale = |part: u8| ((part as f32) * factor).round() as u8;
        Self {
            r: scale(self.r),
            g: scale(self.g),
            b: scale(self.b),
        }
    }
}

/// A frame identity, from `ui/contour-theme.css`. The weight is a keyline inside the same measured path:
/// *"Frame identity is a keyline treatment inside the same measured path, never a second silhouette."*
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Popit,
    Ios,
    Material,
    Touchwiz,
}

impl Frame {
    /// `(stroke mix, stroke width)` in the order the CSS writes them.
    pub const fn stroke(self) -> (f32, f32) {
        match self {
            Frame::Popit => (0.62, 1.5),
            Frame::Ios => (0.38, 0.9),
            Frame::Material => (0.28, 0.75),
            Frame::Touchwiz => (0.72, 1.8),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Frame::Popit => "popit",
            Frame::Ios => "ios",
            Frame::Material => "material",
            Frame::Touchwiz => "touchwiz",
        }
    }
}

/// The seven materials. *"No material invents a second geometry."*
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Paper,
    Card,
    Glass,
    Tint,
    Ink,
    Accent,
    Bare,
}

impl Material {
    /// `(opacity, rim mix)` from the `--contour-opacity` / `--contour-rim` each rule sets.
    pub const fn layer(self) -> (f32, f32) {
        match self {
            Material::Paper => (0.52, 0.38),
            Material::Card => (0.56, 0.32),
            Material::Glass => (0.42, 0.24),
            Material::Tint => (0.40, 0.44),
            Material::Ink => (0.32, 0.34),
            Material::Accent => (0.42, 0.46),
            Material::Bare => (0.0, 0.0),
        }
    }

    /// The role whose colour the material wash is mixed from.
    pub const fn wash_role(self) -> Option<Role> {
        match self {
            Material::Paper | Material::Card => Some(Role::Card),
            Material::Glass => Some(Role::Meta),
            Material::Tint => Some(Role::Primary),
            Material::Ink => Some(Role::Ink),
            Material::Accent => Some(Role::Tertiary),
            Material::Bare => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Material::Paper => "paper",
            Material::Card => "card",
            Material::Glass => "glass",
            Material::Tint => "tint",
            Material::Ink => "ink",
            Material::Accent => "accent",
            Material::Bare => "bare",
        }
    }
}

/// The motion vocabulary. `reveal` is the calm default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Reveal,
    Pop,
    Fold,
    Snap,
    Sweep,
}

impl Motion {
    /// Duration in milliseconds, from the animation shorthand in `ui/contour-theme.css`.
    pub const fn millis(self) -> u64 {
        match self {
            // 220ms cubic-bezier(0.22, 0.68, 0.28, 1) is the shared curve for every profile.
            Motion::Reveal | Motion::Pop | Motion::Fold | Motion::Sweep => 220,
            Motion::Snap => 140,
        }
    }

    /// The cubic-bezier control points: `(0.22, 0.68, 0.28, 1)`, shared by every profile.
    pub const BEZIER: (f32, f32, f32, f32) = (0.22, 0.68, 0.28, 1.0);

    pub const fn name(self) -> &'static str {
        match self {
            Motion::Reveal => "reveal",
            Motion::Pop => "pop",
            Motion::Fold => "fold",
            Motion::Snap => "snap",
            Motion::Sweep => "sweep",
        }
    }
}

/// The measured nine-slice outline from `ui/contour.json`, in the page-9 PDF content stream's units.
pub mod nine_slice {
    pub const SOURCE: &str = "F:/Documents/portal-shell/internal/shell/outline.go, measured from the page 9 PDF";
    pub const LEFT: f32 = 445.05;
    pub const RIGHT: f32 = 526.95;
    pub const TOP: f32 = 514.348;
    pub const BOTTOM: f32 = 635.652;
    pub const START: (f32, f32) = (461.43, 634.0);

    /// Eight cubic segments as `(c1x, c1y, c2x, c2y, endx, endy)`, verbatim from the JSON.
    pub const SEGMENTS: [[f32; 6]; 8] = [
        [473.52, 635.652, 498.48, 635.652, 510.57, 634.0],
        [520.71, 634.0, 525.0, 625.15, 525.0, 612.17],
        [526.95, 591.52, 526.95, 558.48, 525.0, 537.83],
        [525.0, 524.85, 520.71, 516.0, 510.57, 516.0],
        [498.48, 514.348, 473.52, 514.348, 461.43, 516.0],
        [451.29, 516.0, 447.0, 524.85, 447.0, 537.83],
        [445.05, 558.48, 445.05, 591.52, 447.0, 612.17],
        [447.0, 625.15, 451.29, 634.0, 461.43, 634.0],
    ];

    /// Map a point in the measured box onto a surface of `width` by `height`.
    pub fn fit(x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
        let span_x = RIGHT - LEFT;
        let span_y = BOTTOM - TOP;
        (
            (x - LEFT) / span_x * width,
            (y - TOP) / span_y * height,
        )
    }
}

/// A theme as the settings package publishes it.
#[derive(Debug, Clone)]
pub struct Theme {
    pub roles: [(Role, Rgb); 10],
    pub frame: Frame,
    pub material: Material,
    pub motion: Motion,
    pub reduced_motion: bool,
}

impl Theme {
    /// The ground is derived, never copied from `deep`. See `Rgb::ground_from`.
    pub fn ground(&self) -> Rgb {
        self.get(Role::Deep).ground_from()
    }

    pub fn get(&self, role: Role) -> Rgb {
        self.roles
            .iter()
            .find(|(candidate, _)| *candidate == role)
            .map(|(_, value)| *value)
            .unwrap_or(Rgb::new(0x0c, 0x0e, 0x11))
    }

    /// A motion is held still when the package says reduced, regardless of its profile.
    pub fn motion_millis(&self) -> u64 {
        if self.reduced_motion {
            // `animation-duration: 0.01ms` in the reduced-motion rule, rounded to 0 here.
            0
        } else {
            self.motion.millis()
        }
    }

    /// The family default, used only when no package has been applied. It is the palette the CSS falls back
    /// to in `color-mix(in srgb, var(--popit-primary, #b08d57) ...)` and the ground `#0c0e11`.
    pub fn fallback() -> Self {
        Self {
            roles: [
                (Role::Surface, Rgb::new(0x14, 0x10, 0x0b)),
                (Role::Primary, Rgb::new(0xb0, 0x8d, 0x57)),
                (Role::Tertiary, Rgb::new(0xd9, 0xc9, 0xa6)),
                (Role::Emphasis, Rgb::new(0xf0, 0xc4, 0x54)),
                (Role::Ink, Rgb::new(0xe6, 0xdb, 0xc2)),
                (Role::Line, Rgb::new(0xb0, 0x8d, 0x57)),
                (Role::Panel, Rgb::new(0x14, 0x10, 0x0b)),
                (Role::Card, Rgb::new(0x2a, 0x20, 0x12)),
                (Role::Meta, Rgb::new(0x0b, 0x0d, 0x0f)),
                (Role::Deep, Rgb::new(0x0c, 0x0e, 0x11)),
            ],
            frame: Frame::Popit,
            material: Material::Paper,
            motion: Motion::Reveal,
            reduced_motion: false,
        }
    }
}

/// Prove the contour's own arithmetic, because a wrong ground is a surface that stops reading as a window.
pub fn selftest() -> Vec<(bool, &'static str, String)> {
    let mut rows = Vec::new();

    let deep = Rgb::new(0x0c, 0x0e, 0x11);
    let ground = deep.ground_from();
    rows.push((
        ground.to_hex() == "#0c0e11",
        "ground-from-dark-is-unchanged",
        format!("{} -> {}", deep.to_hex(), ground.to_hex()),
    ));

    // A saturated blue is capped, not adopted: every channel <= 44.
    let blue = Rgb::new(0x20, 0x60, 0xff);
    let capped = blue.ground_from();
    rows.push((
        capped.r <= 44 && capped.g <= 44 && capped.b <= 44,
        "ground-caps-a-saturated-palette",
        format!("{} -> {}", blue.to_hex(), capped.to_hex()),
    ));

    // Hue survives the cap: the channel order is preserved.
    rows.push((
        capped.b >= capped.g && capped.g >= capped.r,
        "ground-keeps-the-hue",
        format!("{} keeps b>=g>=r", capped.to_hex()),
    ));

    let theme = Theme::fallback();
    rows.push((
        theme.ground().to_hex() == "#0c0e11",
        "fallback-ground-is-the-family-ground",
        theme.ground().to_hex(),
    ));

    // Reduced motion holds still even for an animated profile.
    let mut still = Theme::fallback();
    still.reduced_motion = true;
    rows.push((
        still.motion_millis() == 0,
        "reduced-motion-holds-still",
        format!("{} -> {}ms", still.motion.name(), still.motion_millis()),
    ));

    // The nine-slice fits whichever size it is given, and the corners map to the corners.
    let (x0, y0) = nine_slice::fit(nine_slice::LEFT, nine_slice::TOP, 640.0, 400.0);
    let (x1, y1) = nine_slice::fit(nine_slice::RIGHT, nine_slice::BOTTOM, 640.0, 400.0);
    rows.push((
        (x0.abs() < 0.01) && (y0.abs() < 0.01) && ((x1 - 640.0).abs() < 0.01) && ((y1 - 400.0).abs() < 0.01),
        "nine-slice-fits-the-surface",
        format!("({x0:.1},{y0:.1}) -> ({x1:.1},{y1:.1})"),
    ));

    rows
}
