//! The click test, kept but not built by default.
//!
//! This module needs `gpui` feature `test-support`, which is requested by the `gpui-test-harness` cargo feature. It is
//! not on by default because part of the bar CANNOT be clicked in a headless test: `Open...` calls the native Windows dialog
//! through `GetOpenFileNameW`, and a modal system dialog cannot open inside a test dispatch -- it terminates the process.
//!
//! The test that does work is in `minimal_click_test.rs`: it clicks a real button (`<<`) on a real window with a real movie,
//! and asserts the reel wrapped backwards to the last file. That is the owner's own requirement -- *"if I press previous on
//! the first file it doesn't just loop to the last file and vice versa"* -- so one assertion covers the click and the wrap.
//!
//! See `evidence/buttons-work-measured.md` for the measurements and the button positions.
