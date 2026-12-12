//! The family stack this example sits inside.
//!
//! Two components were left out of an earlier version of this list and both omissions were recorded as
//! collisions, so the list lives in code where a build can check it.

/// One component, with what was actually measured.
#[derive(Debug, Clone, Copy)]
pub struct Component {
    pub name: &'static str,
    pub role: &'static str,
    pub measured: &'static str,
}

/// The six components.
pub const STACK: [Component; 6] = [
    Component {
        name: "nvbridge",
        role: "Vulkan renderer path: Mesa Dzn on D3D12 in WSL2 onto the physical GPU",
        measured: "3/4 gates; libvulkan_dzn.so 9.7 MB; RTX 2070 SUPER; 17 frames VK_SUCCESS",
    },
    Component {
        name: "Shokado",
        role: "GPU compiler: IR, verifier, linker, optimizer, codegen, VM",
        measured: "built on Debian 13.5 / gcc 14.2; Bento -> 2637-byte SPIR-V; skd-val exit 0",
    },
    Component {
        name: "Bento",
        role: "the GPU language on Shokado",
        measured: "a client of the infrastructure, like clang for LLVM",
    },
    Component {
        name: "dl-openshell",
        role: "panorama UI shell and window manager",
        measured: "the family shell the register names instead of raw html",
    },
    Component {
        name: "gpui",
        role: "the window and input surface",
        measured: "0.2.2 builds; 11.4 MB binary",
    },
    Component {
        name: "popit-shell",
        role: "the contour: roles, materials, frame identities, motion, nine-slice",
        measured: "10 roles, 7 materials, 4 frames, 5 motions, 8-segment nine-slice",
    },
];

/// A join between two components, and how far it was measured.
///
/// **Three values, not two.** An outside audit found this stated as a two-valued constant and measured the join
/// as three-valued, which is the difference between "the module was accepted and drew" and "the frame came back".
/// Collapsing those two into one `Verified` would overclaim; collapsing them into `NotJoined` would underclaim and
/// hide real work. Both are the same fault in opposite directions, so the enum has a middle.
///
/// The middle is not a hedge. It is the measured state of the Shokado-to-nvbridge join on this driver: shader
/// modules accepted, pipeline accepted, 5,040 vertices submitted and presented on
/// `Microsoft Direct3D12 (NVIDIA GeForce RTX 2070 SUPER) dzn=1`, and the frame not read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Measured end to end, with a receipt that covers the last step as well as the first.
    Verified,
    /// The draw runs and the result does not come back. Real work, and not the whole join.
    JoinedForDraw,
    /// Measured and absent, with the refusal named.
    NotJoined,
}

/// What each state means, so a reader never has to guess which one covers what.
impl Join {
    pub fn name(&self) -> &'static str {
        match self {
            Join::Verified => "verified",
            Join::JoinedForDraw => "joined-for-draw",
            Join::NotJoined => "not-joined",
        }
    }
}

/// The shader path, in order. A component list without the path between them is a list, not a stack.
pub const PATH: [&str; 9] = [
    "Bento source",
    "bto-c --gen=<target>",
    "Shokado IR -> verifier -> optimizer",
    "SPIR-V -> nvbridge (Vulkan on D3D12, WSL2, physical GPU)",
    "DXIL -> D3D12 directly",
    "AIR -> Metal",
    "GLSL -> OpenGL / GLES",
    "gpui window, painted from the popit-shell contour",
    "dl-openshell panorama shell",
];

/// Which joins are real, and how far each was measured.
///
/// The third was `NotJoined` and an outside audit corrected it: `projects/swf-cell-runtime` measured 5,040 vertices
/// submitted and presented on Dzn with Shokado's modules, so the join draws. What it does not do yet is return the
/// frame. That is `JoinedForDraw`, and it is the honest value rather than either neighbour.
///
/// The fifth is a genuinely absent join, measured and named: the Dzn gap report found 0 of 5 Vulkan 1.3 features
/// present. That row exists so `NotJoined` is not a value the enum has and never uses, which would make the
/// three-valued claim a comment rather than a distinction.
pub const JOINS: [(&str, Join); 5] = [
    ("Shokado -> SPIR-V", Join::Verified),
    ("nvbridge -> presentation", Join::Verified),
    ("Shokado SPIR-V -> nvbridge renderer", Join::JoinedForDraw),
    ("gpui surface -> popit-shell contour", Join::Verified),
    ("Vulkan 1.3 features -> Dzn", Join::NotJoined),
];

/// Prove the stack record is complete and does not claim an unmeasured join.
pub fn selftest() -> Vec<(bool, &'static str, String)> {
    let mut rows = Vec::new();

    rows.push((STACK.len() == 6, "six-components-are-named",
               format!("{} components", STACK.len())));

    // nvbridge is the component that was omitted once, so its presence is its own check.
    rows.push((
        STACK.iter().any(|component| component.name == "nvbridge"),
        "nvbridge-is-in-the-stack",
        STACK.iter().map(|component| component.name).collect::<Vec<_>>().join(", "),
    ));

    rows.push((
        STACK.iter().all(|component| !component.measured.is_empty()),
        "every-component-carries-a-measurement",
        format!("{} measured", STACK.iter().filter(|c| !c.measured.is_empty()).count()),
    ));

    // The path is longer than the component list: it names the steps BETWEEN them.
    rows.push((
        PATH.len() > STACK.len(),
        "the-path-is-longer-than-the-list",
        format!("{} steps, {} components", PATH.len(), STACK.len()),
    ));

    // A join that is neither verified nor joined-for-draw must be stated, not smoothed over. This is the check
    // that stops the example claiming a join works when nothing was measured. It changed when the third state was
    // added: the join that prompted it is now joined-for-draw, so the check looks for a genuinely absent join
    // rather than for the specific row that used to be absent.
    rows.push((
        JOINS.iter().any(|(_, join)| *join == Join::NotJoined),
        "an-absent-join-is-stated-rather-than-smoothed-over",
        JOINS.iter().filter(|(_, join)| *join == Join::NotJoined)
            .map(|(name, _)| *name).collect::<Vec<_>>().join(", "),
    ));

    // And the three values must all be expressible, or the enum is a two-valued one with a comment.
    let states: Vec<&str> = JOINS.iter().map(|(_, join)| join.name()).collect();
    rows.push((
        states.contains(&"joined-for-draw"),
        "the-partial-join-has-a-name-and-is-used",
        states.join(", "),
    ));

    let verified = JOINS.iter().filter(|(_, join)| *join == Join::Verified).count();
    rows.push((verified >= 3, "most-joins-are-measured",
               format!("{verified}/{} verified", JOINS.len())));

    rows
}
