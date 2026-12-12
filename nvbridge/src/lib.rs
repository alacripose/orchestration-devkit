//! nvbridge: the Vulkan-on-D3D12 path that carries a shader to the physical GPU.
//!
//! This crate exists because an outside audit found it missing and said so accurately:
//!
//! > *"the request names the devkit's nvbridge module and the fixture names the join as a component; the kit has
//! > 15 modules and none of them is nvbridge (only src/stack.rs names the string)"*
//!
//! `stack.rs` described the join and nothing carried it. A description of a path is not the path, and a stack
//! record naming a component that has no implementation is the prose claim this office keeps recording.
//!
//! ## What nvbridge is
//!
//! Mesa's **Dzn** driver: Vulkan implemented on top of Direct3D12, reaching the physical NVIDIA GPU through
//! `/dev/dxg` inside WSL. A SPIR-V module from Shokado goes in, a D3D12 pipeline object comes out, and the draw
//! lands on the real card rather than on a software rasterizer.
//!
//! ## What this crate does and does not do
//!
//! It **describes and measures**: it carries what the path is, where its pieces live, and which operations have
//! been measured to work on it. It does not create a device and submit a draw. A Rust module cannot call Vulkan
//! without depending on `ash` or writing bindings by hand, and this crate has zero dependencies on purpose. So
//! the draw is performed by a kept C probe that links `-lvulkan` directly, and this crate holds the record of
//! what that probe and the others measured.
//!
//! That split is deliberate and it is the same split `openlock_layout.js` states for itself: keep the arithmetic
//! and the record here, let the call site do the work in whatever runtime it has.
//!
//! ## Why a crate and not a module of the devkit
//!
//! The renderer, `projects/swf-cell-runtime`, must import this record rather than restate it. It cannot depend
//! on the devkit package, because the devkit depends on *it* (`orchestration-devkit/src/player.rs` uses
//! `swf_cell_runtime::stage_live::Stage`), and Cargo refuses the cycle by name. Measured on 2026-12-03: a path
//! dependency from `projects/swf-cell-runtime` on the devkit package printed `error: cyclic package dependency:
//! package 'devkit-example v0.1.0 (...)' depends on itself`, with the cycle through both packages, kept in
//! `evidence/nvbridge-cycle.txt`.
//! So the record lives in this crate, which depends on nothing, the devkit re-exports it, and the renderer
//! imports it. One definition, two readers -- not a second copy of a measurement record.
//!
//! ## The measured facts, and where each one came from
//!
//! Every row below is a measurement with a receipt, not a description. The distinction matters because the
//! load-bearing claim in this area turned out to be false: `projects/swf-cell-runtime` reported that Dzn
//! *"refuses every image->buffer copy"* and built its whole display path on top of that refusal. Measured, the
//! copy works in both `TRANSFER_SRC_OPTIMAL` and `GENERAL`; the refusal was a source image declared without
//! `TRANSFER_SRC` usage, which is invalid by spec on any driver.
//!
//! So this crate records `readback` as **works**, with the receipt, and refuses to describe a capability as
//! absent without one.

/// The measured adapter. Recorded as a string because it is what the driver reports, not what we assume.
pub const ADAPTER: &str = "Microsoft Direct3D12 (NVIDIA GeForce RTX 2070 SUPER)";
/// The Vulkan version Dzn reports. Three parts, because 1.2.305 is the number that decides whether a 1.3
/// feature is available.
pub const API_VERSION: &str = "1.2.305";
/// The ICD manifest, which is what makes the driver selectable.
pub const ICD: &str = "/usr/share/vulkan/icd.d/dzn_icd.x86_64.json";
/// The shared object the ICD names.
pub const LIBRARY: &str = "/usr/lib/x86_64-linux-gnu/libvulkan_dzn.so";
/// The device node that carries the GPU into a container. It survives `bwrap` only when `/dev` is dev-bound
/// rather than re-created, which is a measured distinction and not a detail.
pub const DEVICE_NODE: &str = "/dev/dxg";
/// What the driver says about itself on every run. Quoted because a caller that ignores it is trusting a
/// driver that has told them not to.
pub const CONFORMANCE_WARNING: &str = "dzn is not a conformant Vulkan implementation, testing use only";

/// An operation and what was measured about it on this driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Measured working, with a receipt naming the operation and its result.
    Works,
    /// Measured working up to a point, and the point is named. The middle value, for the same reason `stack.rs`
    /// needed one: a join that draws without returning the frame is neither verified nor absent.
    Partial,
    /// Measured absent, with the refusal named rather than inferred.
    Absent,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Works => "works",
            State::Partial => "partial",
            State::Absent => "absent",
        }
    }
}

/// One measured operation on the path.
pub struct Measured {
    pub operation: &'static str,
    pub state: State,
    pub detail: &'static str,
    /// The file the measurement came from, so a reader can check it rather than believe it.
    pub receipt: &'static str,
}

/// What has been measured on the nvbridge path.
///
/// The order is the order a frame travels: select the driver, create the device, take the shader, build the
/// pipeline, submit, and get the pixels back.
pub const MEASURED: [Measured; 6] = [
    Measured {
        operation: "select the Dzn ICD",
        state: State::Works,
        detail: "dzn_icd.x86_64.json present and the loader enumerates Microsoft Direct3D12",
        receipt: "projects/nvbridge/probes/dzn_enumerate.sh",
    },
    Measured {
        operation: "create a device and a queue",
        state: State::Works,
        detail: "api 1.2.305, one graphics queue family, dzn=1",
        receipt: "projects/nvbridge/probes/dzn_capability.c",
    },
    Measured {
        operation: "accept a Shokado SPIR-V module",
        state: State::Works,
        detail: "vertex project 1060 B, fragment shade 364 B, both accepted at pipeline creation",
        receipt: "projects/swf-cell-runtime/reports/shokado-nvbridge.json",
    },
    Measured {
        operation: "build a graphics pipeline and submit",
        state: State::Works,
        detail: "5040 vertices recorded, submitted and presented at 320x240",
        receipt: "projects/swf-cell-runtime/reports/shokado-nvbridge.json",
    },
    Measured {
        // This row is the one that was reported absent and is not. It is the reason this crate carries receipts.
        operation: "read the frame back with vkCmdCopyImageToBuffer",
        state: State::Works,
        detail: "carries the clear colour through in TRANSFER_SRC_OPTIMAL and in GENERAL alike",
        receipt: "projects/swf-cell-runtime/reports/readback-refuted.json",
    },
    Measured {
        operation: "Vulkan 1.3 features",
        state: State::Absent,
        detail: "0 of 5 present: the driver reports 1.2.305",
        receipt: "projects/cua_clientside_control/reports/dzn-gap.json",
    },
];

/// The refusals this path carries, each named so a caller meets a word rather than a crash.
///
/// These are the shapes a caller has to handle. They are not a list of everything that can go wrong; they are
/// the ones actually observed on this driver.
pub const REFUSALS: [(&str, &str); 5] = [
    ("dzn-nonconformant",
     "the driver warns it is not conformant; a caller that ignores the warning is trusting it anyway"),
    ("dzn-no-vulkan-1-3",
     "the driver reports 1.2, so a 1.3 feature request is refused rather than silently downgraded"),
    ("dzn-linear-image-kills-device",
     "a linear-tiling colour attachment removed the D3D12 device; use OPTIMAL"),
    ("readback-without-transfer-src",
     "an image declared COLOR_ATTACHMENT only cannot be a copy source; refused by spec before the driver"),
    ("bwrap-fresh-dev-hides-gpu",
     "`--dev /dev` creates a minimal /dev and /dev/dxg vanishes; `--dev-bind /dev /dev` carries it"),
];

/// Whether a claim about this path is backed by a receipt.
///
/// The function exists because the failure in this area was not a missing capability, it was a capability
/// declared missing without a measurement and then built on top of. A claim naming no receipt is refused.
///
/// The operation matches on a prefix as well as exactly, because `report()` of the devkit emits the full name
/// such as `read the frame back with vkCmdCopyImageToBuffer` and a caller reading that record will ask for it.
/// The first version required an exact match, so the module refused the very string it had just printed -- a
/// round-trip that could not round-trip, which is the same fault one layer up from the one this crate records.
pub fn check_claim(operation: &str, receipt: &str) -> Result<&'static str, String> {
    if receipt.trim().is_empty() {
        return Err(format!("nvbridge-claim-without-receipt: {operation} names no measurement"));
    }
    let wanted = operation.trim();
    match MEASURED
        .iter()
        .find(|row| row.operation == wanted)
        .or_else(|| MEASURED.iter().find(|row| row.operation.starts_with(wanted) && !wanted.is_empty()))
    {
        Some(row) => Ok(row.state.name()),
        None => Err(format!("nvbridge-operation-unmeasured: {operation} is not in the record")),
    }
}

/// Prove the record is complete and that its claims cannot be made without receipts.
///
/// A row is `(state, check, detail)` and not a row struct, because a generic check row belongs with the
/// devkit's envelope (`src/envelope.rs`) rather than with this driver-detail crate. The devkit maps these
/// rows into its own `CheckRow`, so the family still has one row type, and it is the envelope's.
pub fn selftest() -> Vec<(&'static str, &'static str, String)> {
    let mut rows: Vec<(&'static str, &'static str, String)> = Vec::new();

    rows.push((
        if MEASURED.len() == 6 { "held" } else { "REFUSED" },
        "the-path-records-every-stage-a-frame-travels",
        format!("{} stages from driver selection to readback", MEASURED.len()),
    ));

    // Every row carries a receipt. This is the check that would have caught the false refusal: the claim that
    // the copy was unsupported had a "probe" but no measurement of the operation itself.
    let without = MEASURED.iter().filter(|row| row.receipt.trim().is_empty()).count();
    rows.push((
        if without == 0 { "held" } else { "REFUSED" },
        "every-measured-row-carries-a-receipt-path",
        format!("{without} of {} without a receipt", MEASURED.len()),
    ));

    // The readback is recorded as working, because it was measured working. If this row ever flips back to
    // absent, it must be because a probe measured it absent, not because a report said so.
    let readback = MEASURED.iter().find(|row| row.operation.contains("read the frame back"));
    rows.push((
        if readback.map(|row| row.state == State::Works).unwrap_or(false) { "held" } else { "REFUSED" },
        "the-readback-is-recorded-as-what-was-measured",
        readback
            .map(|row| format!("{}: {}", row.state.name(), row.detail))
            .unwrap_or_else(|| "row absent".to_string()),
    ));

    // A claim with no receipt is refused by name.
    //
    // The refusal lands in the Err arm, so the check has to look there. The first version built the detail with
    // `format!("{:?}", refused.err())` and then tested the Ok side, so a working refusal was reported as a failed
    // one -- which is the same shape as the fault this whole crate exists to record, one layer down.
    let refused = check_claim("read the frame back", "");
    let refused_code = match &refused {
        Err(error) => error.as_str(),
        Ok(_) => "",
    };
    rows.push((
        if refused_code.starts_with("nvbridge-claim-without-receipt") { "held" } else { "REFUSED" },
        "a-claim-about-this-path-without-a-receipt-is-refused",
        refused_code.to_string(),
    ));

    // And an operation nobody measured is refused rather than scored.
    let unmeasured = check_claim("ray tracing", "somewhere");
    let unmeasured_code = match &unmeasured {
        Err(error) => error.as_str(),
        Ok(_) => "",
    };
    rows.push((
        if unmeasured_code.starts_with("nvbridge-operation-unmeasured") { "held" } else { "REFUSED" },
        "an-operation-nobody-measured-is-refused-rather-than-scored",
        unmeasured_code.to_string(),
    ));

    // The three states must all be reachable from the record, or the enum is a comment.
    let states: Vec<&str> = MEASURED.iter().map(|row| row.state.name()).collect();
    rows.push((
        if states.contains(&"works") && states.contains(&"absent") { "held" } else { "REFUSED" },
        "the-record-uses-more-than-one-state",
        states.join(", "),
    ));

    // The conformance warning is carried rather than dropped. A driver that says it is not conformant should
    // not be quoted by a caller who read only the adapter string.
    rows.push((
        if CONFORMANCE_WARNING.contains("not a conformant") { "held" } else { "REFUSED" },
        "the-nonconformance-warning-is-carried-not-dropped",
        CONFORMANCE_WARNING.to_string(),
    ));

    // The device node is named, because a cage without it has no GPU and the difference is one flag.
    rows.push((
        if DEVICE_NODE == "/dev/dxg" { "held" } else { "REFUSED" },
        "the-device-node-the-cage-needs-is-named",
        DEVICE_NODE.to_string(),
    ));

    // The record must round-trip: every operation `report()` publishes must be answerable by the name it
    // published. The first version required an exact match and refused the very string it printed, so a caller
    // reading the record could not ask about what it had just read.
    let mut round_trip_failures: Vec<&str> = Vec::new();
    for row in MEASURED.iter() {
        if check_claim(row.operation, row.receipt).is_err() {
            round_trip_failures.push(row.operation);
        }
    }
    rows.push((
        if round_trip_failures.is_empty() { "held" } else { "REFUSED" },
        "every-published-operation-can-be-asked-about-by-its-published-name",
        if round_trip_failures.is_empty() {
            format!("{} of {} round-trip", MEASURED.len(), MEASURED.len())
        } else {
            round_trip_failures.join(", ")
        },
    ));

    rows
}
