//! nvbridge: the Vulkan-on-D3D12 path that carries a shader to the physical GPU.
//!
//! The record itself lives in `orchestration-devkit/nvbridge` (`devkit-nvbridge`) and is re-exported here,
//! for the MCP surface that names it (`src/mcp.rs` asks `crate::nvbridge::check_claim`). It moved there on
//! 2026-12-03 so `projects/swf-cell-runtime` could import it: that renderer cannot depend on this package,
//! because this package depends on it (`src/player.rs` uses `swf_cell_runtime::stage_live::Stage`) and Cargo
//! refuses a cycle by name. `evidence/handoff.jsonl` carries the measured refusal and this row.
//!
//! [The rest of this module's doc is the record's own: see `devkit-nvbridge/src/lib.rs` for what nvbridge is,
//! what has been measured on it, and each refusal it carries. Keeping one copy of that prose is the point of the
//! move, so a second statement here would be the drift the family records as `family-devkits-do-not-drift`.]

pub use devkit_nvbridge::{
    check_claim, Measured, State, ADAPTER, API_VERSION, CONFORMANCE_WARNING, DEVICE_NODE, ICD, LIBRARY,
    MEASURED, REFUSALS,
};

use serde_json::{json, Value};

/// The record's rows in the devkit's own row type.
///
/// The crate reports `(state, check, detail)` and this function maps them into `envelope::CheckRow`, so the
/// family keeps one row type (the envelope's) and `main.rs` reads one shape from every module.
pub fn selftest() -> Vec<crate::envelope::CheckRow> {
    devkit_nvbridge::selftest()
        .into_iter()
        .map(|(state, check, detail)| crate::envelope::CheckRow { state, check, detail })
        .collect()
}

/// The path as the surface reports it: the adapter, each measured operation, and where its receipt is.
pub fn report() -> Value {
    json!({
        "schema": "popit.nvbridge/1",
        "what": "the Vulkan-on-D3D12 path that carries a shader to the physical GPU",
        "adapter": ADAPTER,
        "api_version": API_VERSION,
        "conformance_warning": CONFORMANCE_WARNING,
        "pieces": { "icd": ICD, "library": LIBRARY, "device_node": DEVICE_NODE },
        "measured": MEASURED.iter().map(|row| json!({
            "operation": row.operation,
            "state": row.state.name(),
            "detail": row.detail,
            "receipt": row.receipt,
        })).collect::<Vec<_>>(),
        "refusals": REFUSALS.iter().map(|(code, why)| json!({ "code": code, "why": why }))
            .collect::<Vec<_>>(),
        "what_this_module_does_not_do": "it does not create a device or submit a draw; the devkit has zero dependencies and a Vulkan call needs bindings or a linked probe, so the draw lives in a kept C probe and this module holds the record",
    })
}
