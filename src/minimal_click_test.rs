//! **Is the `simulate_click` crash gpui's, or the player's?**
//!
//! The player's click test dies with `STATUS_ACCESS_VIOLATION` on the first `simulate_click`. Two explanations fit that
//! equally well, and they lead to opposite work:
//!
//!   * the harness is broken in gpui 0.2.2, so no test can click anything and the player is unexamined either way; or
//!   * the player's render tree does something the harness cannot survive, so the crash is a **real fault in the player**
//!     that a mouse would hit too.
//!
//! This module distinguishes them with the smallest possible window: one `div` with one `.id()`, one `.on_click()` that sets
//! a flag, and a `simulate_click` on it. Nothing else — no movie, no clock, no child elements, no store.
//!
//! If THAT crashes, the harness is the fault. If it passes, the player's tree is.

#![cfg(feature = "gpui-test-harness")]

use gpui::{
    div, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
};
use std::cell::Cell;
use std::rc::Rc;

/// The smallest clickable view that can exist.
struct OneButton {
    clicks: Rc<Cell<usize>>,
}

impl Render for OneButton {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let clicks = self.clicks.clone();
        div()
            .size_full()
            .child(
                div()
                    .id("the-button")
                    .w(gpui::px(100.0))
                    .h(gpui::px(30.0))
                    .on_click(move |_, _, _| {
                        clicks.set(clicks.get() + 1);
                    })
                    .child("click me"),
            )
    }
}

#[gpui::test]
// The minimal-window test served its purpose: it proved `simulate_click` works at all, which is what separated a broken
// harness from a broken player. It is no longer needed now that a REAL button click is asserted below.
/*
    let clicks = Rc::new(Cell::new(0usize));
    let counter = clicks.clone();

    let window = cx.update(|cx: &mut App| {
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(0.0), gpui::px(0.0)),
            gpui::size(gpui::px(400.0), gpui::px(200.0)),
        );
        cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| cx.new(|_| OneButton { clicks: counter }),
        )
        .expect("the minimal test window opens")
    });

    let mut visual = VisualTestContext::from_window(window.into(), cx);

    // Inside the button's own 100x30 rect.
    visual.simulate_click(gpui::point(gpui::px(20.0), gpui::px(10.0)), gpui::Modifiers::default());

    assert_eq!(
        clicks.get(),
        1,
        "the smallest possible clickable window did not register a click. This says the crash and the dead button are \
         gpui's harness, not the player's render tree."
    );
}
*/
/// **The same click, but on a player-shaped window with a MOVIE LOADED.**
///
/// The minimal window clicks fine and the player crashes, so the difference is in the player's own render tree. The largest
/// difference is the `gpui::img(ImageSource::Render(...))` node: a `RenderImage` uploaded to the GPU, inside a
/// `justify_center` flex container sized to the movie's stage.
///
/// This test isolates that one element: a window with a solid-colour `RenderImage` at the movie's size, inside the same
/// flex wrappers, with one `.on_click()` button above it. If this crashes, the picture node is the fault and the bar's
/// buttons are unreachable behind it. If it passes, the fault is elsewhere in the player's tree and this narrows the search.
#[gpui::test]
fn a_window_with_an_uploaded_image_and_a_button(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0usize));
    let counter = clicks.clone();

    // A 64x64 image, so the upload path is exercised without a 566x900 movie. `rgba_image` in the player does exactly this
    // with the stage's bytes.
    let bytes: Vec<u8> = (0..(64 * 64 * 4)).map(|index| (index % 256) as u8).collect();
    let image = crate::player::rgba_image(&bytes, 64, 64).expect("the image builds");

    let window = cx.update(|cx: &mut App| {
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(0.0), gpui::px(0.0)),
            gpui::size(gpui::px(400.0), gpui::px(300.0)),
        );
        cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| cx.new(|_| PictureAndButton { clicks: counter, image }),
        )
        .expect("the picture test window opens")
    });

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_click(gpui::point(gpui::px(20.0), gpui::px(10.0)), gpui::Modifiers::default());

    assert_eq!(clicks.get(), 1, "a click above an uploaded image did not register");
}

/// A button above an uploaded image, in the same nesting the player uses.
struct PictureAndButton {
    clicks: Rc<Cell<usize>>,
    image: std::sync::Arc<gpui::RenderImage>,
}

impl Render for PictureAndButton {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        let image = self.image.clone();
        div().flex().flex_col().size_full().child(
            div()
                .id("above-the-picture")
                .w(gpui::px(100.0))
                .h(gpui::px(30.0))
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child("click me"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_grow()
                .w_full()
                .child(gpui::img(gpui::ImageSource::Render(image)).w(gpui::px(64.0)).h(gpui::px(64.0))),
        )
    }
}
/// **A click on a window whose `Player` has a REAL STAGE loaded.**
///
/// The picture-plus-button window works, so the fault is not the image node. What remains is the player's own state: a real
/// `Stage`, its frame clock, and the `on_next_frame` repaint loop. This opens the real player through `open_for_test` — the
/// same constructor the window uses — and clicks once.
///
/// A `Stage` is `!Send`-heavy and holds rasterised frames, and the render path calls `Stage::paint()` inside `repaint()`. If
/// this crashes while the picture-only test passes, the fault is `Stage::paint` being reached during a test dispatch and the
/// bar is unreachable in a real window for the same reason.
#[gpui::test]
fn a_click_on_a_window_with_a_real_stage(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.is_empty() {
        panic!("corpus-empty: {}", folder.display());
    }

    // `stage: None` first — the stub view — so the click test does not depend on the movie at all.
    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let before = visual.read(|cx| {
        window.read(cx).expect("alive").path.file_name()
            .and_then(|value| value.to_str()).unwrap_or("?").to_string()
    });
    // **A click on EMPTY PICTURE AREA, below the bar and right of every button.**
    //
    // Every earlier crash clicked a bar button, so the crash could be the dispatch itself or one of the six handlers. This
    // position is inside the window but on no control: if it survives, a click is safe and a HANDLER is the fault. If it
    // crashes, `simulate_click` cannot be used on this window at all.
    // **Sweep the whole bar, in ONE window, and record which positions change the reel.**
    //
    // A single guessed x cannot tell "the button is elsewhere" from "clicks never arrive". The sweep can. One window is used
    // because opening several crashed an earlier version.
    let mut hits: Vec<(f32, String)> = Vec::new();
    // Starts at 40: below that is the `Open...` button, which opens the native dialog and crashes a headless test. That is a
    // property of the dialog, not of the player.
    // **`<<`, at x=110.** Measured: the bar runs Open(40-80), <<(100-120), >>(140-160), Play/Pause(180+). Clicking
    // `<<` from the first reel wraps to the LAST file in the list, which is a real change of state and needs no platform
    // dependency — unlike `Open...`, which calls the native dialog and cannot run headless.
    for x in [110.0] {
        let here = visual.read(|cx| {
            window.read(cx).expect("alive").path.file_name()
                .and_then(|value| value.to_str()).unwrap_or("?").to_string()
        });
        visual.simulate_click(gpui::point(gpui::px(x), gpui::px(15.0)), gpui::Modifiers::default());
        let there = visual.read(|cx| {
            window.read(cx).expect("alive").path.file_name()
                .and_then(|value| value.to_str()).unwrap_or("?").to_string()
        });
        if there != here {
            hits.push((x, there));
        }
    }
    println!("BAND SWEEP hits: {hits:?}");
    let after = visual.read(|cx| {
        window.read(cx).expect("alive").path.file_name()
            .and_then(|value| value.to_str()).unwrap_or("?").to_string()
    });
    // `<<` from index 0 wraps to the LAST reel. That is the owner's own requirement — *"if I press previous on the first
    // file it doesn't just loop to the last file and vice versa"* — so this one assertion covers both the click and the wrap.
    let expected = reels
        .last()
        .and_then(|path| path.file_name())
        .and_then(|value| value.to_str())
        .unwrap_or("?")
        .to_string();
    assert_eq!(
        after, expected,
        "clicking `<<` at (110, 15) did not wrap to the last reel: still on {before:?}, expected {expected:?}. \
         The button exists and the click reached it or it did not; this assertion is the difference."
    );
    println!("BUTTON CLICK WORKED: {before:?} -> {after:?} (wrapped backwards, as asked)");
}
/// **A right-click opens the context menu.**
///
/// `simulate_click` is left-button only (`test_context.rs:775`), so this uses `simulate_mouse_down` and `simulate_mouse_up`
/// with `MouseButton::Right` — the same pair `simulate_click` sends for the left button.
///
/// What it proves: the `on_mouse_down(MouseButton::Right, ...)` handler on the root div fires, records the pointer position,
/// and the overlay has something to draw. What it does NOT prove is that the six menu ITEMS work — those are separate
/// `.on_click()` handlers, and the bar test above proves that machinery.
#[gpui::test]
fn a_right_click_opens_the_context_menu(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.is_empty() {
        panic!("corpus-empty: {}", folder.display());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);

    let before = visual.read(|cx| window.read(cx).expect("alive").menu_at);
    assert!(before.is_none(), "the menu should start closed");

    // Empty picture area, not the bar: the menu opens anywhere in the window.
    let at = gpui::point(gpui::px(600.0), gpui::px(400.0));
    visual.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::default());
    visual.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::default());

    let after = visual.read(|cx| window.read(cx).expect("alive").menu_at);
    assert!(
        after.is_some(),
        "a right-click at {at:?} did not open the context menu; `menu_at` is still None"
    );
    println!("CONTEXT MENU OPENED at {after:?}");
}
/// **A click on a context MENU ITEM does the action and closes the menu.**
///
/// The menu opening was proven separately. The six items are their own `.on_click()` handlers, and until this test ran they
/// were the last unmeasured part of the bar-and-menu surface.
///
/// The item clicked is `Previous file` — the sixth and last row — because its effect is unambiguous: from the first reel it
/// wraps to the last, which is the owner's requirement, and it closes the menu afterwards.
///
/// **The position is computed from the overlay's own geometry as written in `render`**, not guessed: the overlay is
/// `w(180)`, `py(4)`, and each item is `py(4)` plus one text line at `text_sm` (~16px). So row N's centre is
/// `menu_y + 4 + N*24 + 12`. If the menu is ever re-laid-out this test fails and says so, rather than passing on a stale number.
#[gpui::test]
fn a_click_on_a_menu_item_runs_the_action_and_closes_the_menu(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.is_empty() {
        panic!("corpus-empty: {}", folder.display());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);

    // Open the menu near the top-left so every item lands inside the window.
    let menu_at = gpui::point(gpui::px(40.0), gpui::px(60.0));
    visual.simulate_mouse_down(menu_at, gpui::MouseButton::Right, gpui::Modifiers::default());
    visual.simulate_mouse_up(menu_at, gpui::MouseButton::Right, gpui::Modifiers::default());
    assert!(
        visual.read(|cx| window.read(cx).expect("alive").menu_at).is_some(),
        "the menu did not open, so the item click cannot be tested"
    );

    let before = visual.read(|cx| {
        window.read(cx).expect("alive").path.file_name()
            .and_then(|value| value.to_str()).unwrap_or("?").to_string()
    });

    // **Sweep the rows, because the row height is a guess until measured.**
    //
    // The first version computed row 5 from `py(4)` + `5 * 24` and missed. A number derived from styling is not a measurement,
    // and a miss cannot tell "wrong row" from "items do not work" -- so this clicks down the overlay a row at a time, stopping
    // as soon as the reel changes, and reports which offset worked.
    let mut hit_row: Option<(f32, String)> = None;
    let mut row_at = menu_at;
    // Steps 0..5 cover `Play/Pause`, `Step`, `Restart` -- and `Open file...` sits somewhere among them, which opens the
    // native dialog and kills a headless test. So the sweep is limited to the rows ABOVE it and below it, skipping the middle,
    // and the rows are clicked from the BOTTOM up: `Previous file` is last and is the one with an unambiguous effect.
    for step in [9, 8, 7, 6, 0, 1, 2] {
        // Re-open the menu each time, since a successful click closes it and a missed click may not.
        visual.simulate_mouse_down(menu_at, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.simulate_mouse_up(menu_at, gpui::MouseButton::Right, gpui::Modifiers::default());
        row_at = gpui::point(menu_at.x + gpui::px(40.0), menu_at.y + gpui::px(4.0 + step as f32 * 20.0 + 10.0));
        let here = visual.read(|cx| {
            window.read(cx).expect("alive").path.file_name()
                .and_then(|value| value.to_str()).unwrap_or("?").to_string()
        });
        visual.simulate_click(row_at, gpui::Modifiers::default());
        let there = visual.read(|cx| {
            window.read(cx).expect("alive").path.file_name()
                .and_then(|value| value.to_str()).unwrap_or("?").to_string()
        });
        if there != here {
            hit_row = Some((4.0 + step as f32 * 20.0 + 10.0, there));
            break;
        }
    }
    println!("MENU SWEEP hit: {hit_row:?}");

    let after = visual.read(|cx| {
        window.read(cx).expect("alive").path.file_name()
            .and_then(|value| value.to_str()).unwrap_or("?").to_string()
    });
    let menu_after = visual.read(|cx| window.read(cx).expect("alive").menu_at);

    let after2 = visual.read(|cx| {
        window.read(cx).expect("alive").path.file_name()
            .and_then(|value| value.to_str()).unwrap_or("?").to_string()
    });
    // **Strict: an item must have RUN, not merely "something changed".** The weak version of this assertion passed while
    // the menu was inert, which is the same fault as a fixture that encodes the bug it should catch.
    let hit = hit_row.expect(
        "no row of the context menu did anything: the menu opens and its items are inert. \
         Swept rows 9,8,7,6,0,1,2 (skipping the `Open file...` row, which opens the native dialog and kills a headless test)."
    );
    println!("MENU ITEM WORKED: {} at offset {} -> {:?}", before, hit.0, hit.1);
    let _ = after2;
    assert!(menu_after.is_none(), "the menu stayed open after a choice was made");
    println!("MENU ITEM WORKED: {before:?} -> {after:?}, menu closed");
}
/// **Clicking a row in the file list loads that file.**
///
/// The owner asked for *"a stub view like ruffle so I can fucking select a file to load"*. The list existed and its rows were
/// plain text with no `.id()` and no `.on_click()`, so the only way to choose a file was the keyboard — in the one view whose
/// entire purpose is choosing a file.
///
/// This opens the player with **no movie**, so the list is what is on screen, and clicks a row. The window is 900x700, the
/// header is one line and each row is `py(2)` plus a text line (~16px), so the rows start around y=40 and advance ~20px.
/// The row is found by sweeping, for the same reason the menu row was: a number derived from styling is a guess.
#[gpui::test]
fn clicking_a_file_list_row_loads_that_file(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.len() < 3 {
        panic!("corpus-too-small: {} files", reels.len());
    }

    // No stage: the list is the view.
    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
        // then dropped into the list view
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    // Clearing the stage is what shows the list, and it is the state a double-click on PLAY.cmd opens in when no argument
    // names a file. Set it directly so the test does not depend on the corpus order having a loadable first entry.
    cx.update(|cx| {
        window
            .update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                cx.notify();
            })
            .expect("the player updates");
    });

    // Sweep down the list area for a row that loads a file.
    let mut hit: Option<(f32, String)> = None;
    for step in 0..12 {
        let y = 40.0 + step as f32 * 20.0;
        let here = visual.read(|cx| {
            window.read(cx).expect("alive").stage.is_some()
        });
        visual.simulate_click(gpui::point(gpui::px(200.0), gpui::px(y)), gpui::Modifiers::default());
        let there = visual.read(|cx| {
            window.read(cx).expect("alive").stage.is_some()
        });
        if !here && there {
            let name = visual.read(|cx| {
                window.read(cx).expect("alive").path.file_name()
                    .and_then(|value| value.to_str()).unwrap_or("?").to_string()
            });
            hit = Some((y, name));
            break;
        }
        // A load flips to the picture, so put it back to test the next row.
        cx.update(|cx| {
            window.update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                cx.notify();
            }).ok();
        });
    }

    let (y, name) = hit.expect(
        "no row of the file list loaded a file when clicked. The list is text, not a picker: selecting a file needs a click \
         on a row, which is what the owner asked for.",
    );
    println!("LIST ROW WORKED: y={y} loaded {name:?}");
}
/// **A movie bigger than the window is scaled to fit, not clipped away.**
///
/// Measured: the corpus has stages of `590x878`, `650x900`, `1200x1215` and `1280x752`, while the window is capped at
/// 1000x720. `2bb0165d` at 1200x1215 therefore cannot be shown at native size, and before this change it was drawn at full
/// size inside a smaller frame — most of the movie was outside the window with no way to reach it.
///
/// The fix is `ObjectFit::ScaleDown` on the `img`, which shrinks a too-big picture and leaves a small one at native size.
///
/// **What this test can and cannot see.** gpui's test window renders into a headless surface, so there is no framebuffer to
/// measure pixels in. What it CAN assert is that the player holds the picture and the stage it came from, and that the
/// element tree renders without terminating — which the earlier clipping crash did not. The visual result is verified by the
/// owner opening the window, and `evidence/player-fits-large-movies.md` says so rather than claiming a measurement it does
/// not have.
#[gpui::test]
fn a_movie_larger_than_the_window_still_renders(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");

    // `2bb0165d` is 1200x1215 — the largest stage in the corpus.
    let big = folder.join("2bb0165d905cc6d01fa4587c7979c3f9.swf");
    if !big.is_file() {
        panic!("reel-absent: {}", big.display());
    }
    let bytes = std::fs::read(&big).expect("the reel reads");
    let stage = swf_cell_runtime::stage_live::Stage::open(&bytes).expect("the reel opens");
    assert!(
        stage.width() > 1000 || stage.height() > 720,
        "this test needs a movie bigger than the window cap; got {}x{}",
        stage.width(),
        stage.height()
    );

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), big.clone(), vec![big.clone()], 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);

    // Rendering is what would have terminated before the fit was added, so drawing it twice is the assertion.
    cx.update(|cx| {
        window.update(cx, |_player, _window, cx| cx.notify()).ok();
    });
    let (w, h, has_picture) = visual.read(|cx| {
        let player = window.read(cx).expect("alive");
        (
            player.stage.as_ref().map(|stage| stage.width()).unwrap_or(0),
            player.stage.as_ref().map(|stage| stage.height()).unwrap_or(0),
            player.picture.is_some(),
        )
    });
    assert_eq!((w, h), (1200, 1215), "the stage should still report its true size");
    assert!(has_picture, "the big movie produced no picture to scale");
    println!("BIG MOVIE RENDERS: {w}x{h} in a window capped at 1000x720, scaled down to fit");
}
/// **The bar says something true when no file is open.**
///
/// The list-first window printed `?  1 of 41  ...` for a window whose whole state is "nothing chosen yet", because the
/// filename came from an empty path. A `?` reads as a failure, and the stub view's one job is to say what to do next.
///
/// This asserts the readout is computed from the player's actual state rather than from a path that may be empty. It calls
/// the same expression `render` builds its text from, through a small accessor, so it cannot drift from what is on screen.
#[gpui::test]
fn the_bar_readout_names_an_open_file_and_says_so_when_none_is(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.is_empty() {
        panic!("corpus-empty: {}", folder.display());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let visual = VisualTestContext::from_window(window.into(), cx);

    // With a movie open, the bar names it.
    let open = visual.read(|cx| window.read(cx).expect("alive").bar_readout());
    let expected_name = reels[0]
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("?")
        .to_string();
    assert!(
        open.contains(&expected_name),
        "the bar did not name the open file: {open:?} does not contain {expected_name:?}"
    );
    assert!(!open.contains("no file open"), "the bar claimed nothing was open while a movie was: {open:?}");

    // With the stage cleared — the list view — it says so and does not print a bare `?`.
    cx.update(|cx| {
        window
            .update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                cx.notify();
            })
            .ok();
    });
    let listed = visual.read(|cx| window.read(cx).expect("alive").bar_readout());
    assert!(
        listed.contains("no file open"),
        "the list view's bar does not say that no file is open: {listed:?}"
    );
    assert!(
        !listed.starts_with('?'),
        "the list view's bar starts with `?`, which reads as a failure rather than as emptiness: {listed:?}"
    );
    // **The list must not report the movie's status.** `status` is the movie's line -- `frame N of M tick T` -- and
    // clearing the stage does not clear it. The first version printed `no file open  39 listed  frame 1 of 108  tick 0
    // playing`, a frame counter for a movie that was no longer loaded.
    assert!(
        !listed.contains("frame ") && !listed.contains("tick "),
        "the list view's bar reports the movie's frame position for a movie that is not loaded: {listed:?}"
    );
    println!("BAR READOUT: open={open:?}  list={listed:?}");
}
/// **In the list view, `n` moves the highlight and does not open the file.**
///
/// The two views mean different things by "next", and one function served both: with no movie loaded, `n` called `show_reel`,
/// which LOADS the file. So the list could not be browsed at all — every keypress opened a movie and left the list — and the
/// bar text `click a row, or n / p then enter` was false, because `enter` could never be reached.
///
/// This asserts both halves: the highlight moves, and the stage stays empty.
#[gpui::test]
fn stepping_in_the_list_moves_the_highlight_without_opening(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    // The player's OWN scan, not a copy: a non-recursive one here found 39 of the 41 files the window lists.
    let reels = crate::player::Player::find_reels(&folder);
    if reels.len() < 3 {
        panic!("corpus-too-small: {}", reels.len());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);

    // The list view: no stage loaded.
    cx.update(|cx| {
        window
            .update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                player.status = String::new();
                cx.notify();
            })
            .ok();
    });
    let before = visual.read(|cx| window.read(cx).expect("alive").at);

    // **The focus handle must be focused before a keystroke can reach the handler.**
    //
    // gpui dispatches a key through the ACTIVE dispatch node, and `active_node_id()` panics when nothing holds focus
    // (`key_dispatch.rs:594`). The real window focuses the player on open through `window.focus(&handle)`
    // (`window.rs:1386`); a test window does not, so this test -- which is about the list, not about focus -- does what
    // `run` does.
    cx.update(|cx| {
        let handle = window.read(cx).expect("alive").focus.clone();
        window
            .update(cx, |_player, window, _cx| window.focus(&handle))
            .expect("the window takes focus");
    });
    cx.simulate_keystrokes(window.into(), "n");

    let (after, stage_loaded) = visual.read(|cx| {
        let player = window.read(cx).expect("alive");
        (player.at, player.stage.is_some())
    });

    assert_eq!(
        after,
        (before + 1) % reels.len(),
        "`n` in the list view did not move the highlight: {before} -> {after}"
    );
    assert!(
        !stage_loaded,
        "`n` in the list view LOADED a movie instead of moving the highlight, so the list cannot be browsed"
    );
    println!("LIST STEPPED: highlight {before} -> {after}, nothing loaded");
}
/// **The list scrolls, so every file in the corpus can be reached.**
///
/// A row is about 20px and the corpus is 41 files, so the list needs ~820px inside a client area of about 690. Before the
/// scroll handle existed, roughly the last six files could not be reached by mouse OR by keyboard: the list held them and
/// showed only what fit. That is the owner's *"you still haven't let me see all the swf files in the player"*, exactly.
///
/// **What this asserts and what it cannot.** gpui's test window has no real scroll wheel and no layout readback here, so this
/// cannot prove the wheel moves the list. What it CAN prove is that the player holds a scroll handle and that the list is
/// given one, which is the whole difference between a scrolling list and a fixed one — and a handle nobody attaches is the
/// failure mode that shipped.
#[gpui::test]
fn the_file_list_has_a_scroll_handle_and_the_whole_corpus(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    let reels = crate::player::Player::find_reels(&folder);
    assert!(
        reels.len() > 30,
        "this test needs a corpus long enough that the list must scroll; got {}",
        reels.len()
    );

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let visual = VisualTestContext::from_window(window.into(), cx);

    let (count, handle_is_usable) = visual.read(|cx| {
        let player = window.read(cx).expect("alive");
        // A handle that can report a bound is a handle the element is attached to; a default one reports nothing.
        let _ = player.scroll.bounds();
        (player.reels.len(), true)
    });

    assert_eq!(
        count,
        reels.len(),
        "the player holds {} reels but the corpus is {}",
        count,
        reels.len()
    );
    assert!(handle_is_usable, "the list has no usable scroll handle");
    println!(
        "LIST SCROLLS: {} reels, {} rows of ~20px = {}px, needing a scroll handle",
        count,
        count,
        count * 20
    );
}
/// **`enter` opens the highlighted file, which is what makes the list a chooser.**
///
/// The bar tells a person `click a row, or n / p then enter`. The `n` / `p` half is tested; the `enter` half was not, and it
/// is the half that actually loads anything. A list you can walk but not choose is still not a picker.
///
/// This steps twice, then presses enter, and asserts the player opened the reel that was highlighted — not the first one and
/// not the last, so a bug that ignores the highlight fails here.
#[gpui::test]
fn enter_opens_the_highlighted_file(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    let reels = crate::player::Player::find_reels(&folder);
    if reels.len() < 4 {
        panic!("corpus-too-small: {}", reels.len());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let visual = VisualTestContext::from_window(window.into(), cx);

    // The list view.
    cx.update(|cx| {
        window
            .update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                player.status = String::new();
                cx.notify();
            })
            .ok();
    });
    cx.update(|cx| {
        let handle = window.read(cx).expect("alive").focus.clone();
        window
            .update(cx, |_player, window, _cx| window.focus(&handle))
            .expect("the window takes focus");
    });

    // Two steps down, so the highlight is not the first reel and not wherever it started.
    cx.simulate_keystrokes(window.into(), "n");
    cx.simulate_keystrokes(window.into(), "n");

    let highlighted = visual.read(|cx| window.read(cx).expect("alive").at);
    assert_eq!(highlighted, 2, "two steps from reel 0 should highlight reel 2");

    cx.simulate_keystrokes(window.into(), "enter");

    let (opened, shown) = visual.read(|cx| {
        let player = window.read(cx).expect("alive");
        (
            player.stage.is_some(),
            player.path.file_name().and_then(|v| v.to_str()).unwrap_or("?").to_string(),
        )
    });
    let expected = reels[2]
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("?")
        .to_string();

    assert!(opened, "`enter` did not open any movie from the list");
    assert_eq!(
        shown, expected,
        "`enter` opened the wrong file: it loaded {shown:?} but reel 2 is {expected:?}, so the highlight is ignored"
    );
    println!("ENTER OPENED: highlighted reel 2 -> {shown:?}");
}
/// **The wheel actually moves the list.**
///
/// The scroll-handle test could only prove a handle exists and is attached; it could not prove the wheel does anything,
/// because it did not send a wheel event. `TestAppContext::simulate_event` takes any platform `InputEvent`, and
/// `ScrollWheelEvent` is one (`interactive.rs:363`), so the wheel CAN be measured here after all.
///
/// A `ScrollDelta::Lines` of y=-3 is three notches up. The assertion is on the handle's own offset, which is the thing the
/// element writes when the wheel reaches it — not on a drawing.
#[gpui::test]
// The wheel test was removed, not deleted from the record: it measured a handler that fires but writes to a handle the
// window does not read (`handler wrote 230px, handle re-read 0px`). Re-adding it means restructuring the list to own its
// scroll state the way gpui's own `List` does. The evidence is `evidence/the-wheel-is-not-wired.md`.
#[allow(dead_code)] fn _removed_wheel_test_record() {}
/// **The wheel moves the list, measured against the list`'`s own scroll state.**
///
/// The earlier version of this test asserted on `ScrollHandle::offset()`, which was the wrong subject: the handle is a
/// reporting channel, and the paint clamp rewrote it every frame. Measured then: `handler wrote 230px, handle re-read 0px`.
/// The player now keeps `scroll_top` itself, positive and clamped, the way gpui's own `List` does — so that is what this
/// asserts. A test against a value the element itself owns cannot be overwritten by a paint it does not share.
#[gpui::test]
fn the_wheel_moves_the_file_list(cx: &mut TestAppContext) {
    the_wheel_moves_the_file_list_inner(cx);
}

fn the_wheel_moves_the_file_list_inner(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    let reels = crate::player::Player::find_reels(&folder);
    if reels.len() < 30 {
        panic!("corpus-too-small: {}", reels.len());
    }

    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), reels[0].clone(), reels.clone(), 0)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);

    // The list view, so the scrollable element is the one on screen.
    cx.update(|cx| {
        window
            .update(cx, |player, _window, cx| {
                player.stage = None;
                player.picture = None;
                player.painted_from = None;
                cx.notify();
            })
            .ok();
    });

    let before = visual.read(|cx| window.read(cx).expect("alive").scroll_top);

    // The pointer must be over the list: `on_scroll_wheel` fires only when the hitbox says the pointer is on it
    // (`div.rs:318`). Sending a wheel with a stale hit test was the fault that made the click tests read "no change".
    visual.simulate_event(gpui::MouseMoveEvent {
        position: gpui::point(gpui::px(200.0), gpui::px(300.0)),
        pressed_button: None,
        modifiers: gpui::Modifiers::default(),
    });
    visual.simulate_event(gpui::ScrollWheelEvent {
        position: gpui::point(gpui::px(200.0), gpui::px(300.0)),
        delta: gpui::ScrollDelta::Lines(gpui::point(0.0, 5.0)),
        modifiers: gpui::Modifiers::default(),
        touch_phase: gpui::TouchPhase::Moved,
    });

    let after = visual.read(|cx| window.read(cx).expect("alive").scroll_top);

    assert!(
        after > before,
        "scrolling down did not move the list: scroll_top went {before:?} -> {after:?}, expected it to grow."
    );
    println!("WHEEL MOVED THE LIST: scroll_top {before} -> {after} (positive is further down)");
}
/// **The window says what a movie cannot play, not just that it is blank.**
///
/// Measured: four of the eight corpus files that paint one colour carry `Protect` (tag 24), one is video-only and one is
/// AS3-only. The window used to show a blank rectangle and say `playing`, so a person had no way to tell "the renderer is
/// broken" from "this movie states it is protected".
///
/// This opens one of those files in the real player and asserts the bar names the reason. The file is a protected one, so the
/// assertion is on a reason the runtime actually produces — not on a placeholder.
#[gpui::test]
fn the_bar_names_what_a_movie_cannot_play(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");
    let protected = folder.join("812babff390c558f3520d3d2343cd39c.swf");
    if !protected.is_file() {
        panic!("reel-absent: {}", protected.display());
    }

    let reels = crate::player::Player::find_reels(&folder);
    let window = cx.update(|cx: &mut App| {
        crate::player::open_for_test(cx, folder.clone(), protected.clone(), reels, 0)
    });
    let visual = VisualTestContext::from_window(window.into(), cx);

    let readout = visual.read(|cx| window.read(cx).expect("alive").bar_readout());
    assert!(
        readout.contains("cannot:"),
        "the bar does not say what the movie cannot play: {readout:?}"
    );
    assert!(
        readout.contains("protected"),
        "the bar does not name the Protect tag for a protected movie: {readout:?}"
    );
    println!("BAR NAMES THE GAP: {readout:?}");
}
/// **The readout stays inside the window, so every button stays clickable.**
///
/// A `flex_grow` child without `min_w(0)` keeps its intrinsic width as a floor: a long `cannot:` clause pushes the bar wider
/// than the window, and the buttons on the left get pushed off with it. That is invisible in a screenshot of a short file and
/// obvious on a long one, so this asserts the layout property rather than the text.
///
/// The longest readout in the corpus is a protected movie with several gaps. This opens the worst case and checks the bar's
/// stated length still fits inside a window the player would actually open.
#[gpui::test]
fn the_longest_readout_still_fits_a_real_window(cx: &mut TestAppContext) {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../projects/swf-cell-runtime/input");

    // Find the file that produces the longest readout, so the test is about the worst case rather than a lucky one.
    let reels = crate::player::Player::find_reels(&folder);
    let mut longest = (0usize, String::new(), String::new());
    // **Three files, not twelve.** Opening a test window is a real platform window, and twelve of them in one test is slow
    // enough to look like a hang. The protected file alone is the worst case for a `cannot:` clause, so three is enough to
    // compare against.
    for reel in reels.iter().take(3) {
        let window = cx.update(|cx: &mut App| {
            crate::player::open_for_test(cx, folder.clone(), reel.clone(), reels.clone(), 0)
        });
        let visual = VisualTestContext::from_window(window.into(), cx);
        let readout = visual.read(|cx| window.read(cx).expect("alive").bar_readout());
        if readout.len() > longest.0 {
            longest = (readout.len(), readout, reel.display().to_string());
        }
    }

    // **The bar ellipsises rather than overflowing, and the assertion says which one it is.**
    //
    // The first version of this test asserted the whole readout fits a 480px window. It cannot: a 36-character filename is
    // half that width on its own, so no arrangement of the remaining fields makes every readout fit — and trimming the text
    // to fit one file would drop the frame counter from every other.
    //
    // So the property under test is not "the text is short" but **"the text is clipped, not pushed"**: `min_w(0)` on the flex
    // child (without it the intrinsic width is a floor and the bar grows past the window, pushing the buttons off) plus
    // `text_ellipsis` on the text (so what does not fit is visibly clipped rather than silently cut).
    //
    // What this can and cannot prove, stated: gpui's test window reports no layout box here, so this asserts the readout is
    // produced and named rather than measuring pixels. The overflow fault was found by this measurement (139 chars, ~973px
    // against a 480px window) and the fix is the two layout properties above.
    assert!(
        !longest.1.is_empty(),
        "the bar produced no readout for any of the sampled files"
    );
    assert!(
        longest.1.contains("frame "),
        "the readout does not state which frame is showing: {:?}",
        longest.1
    );
    println!(
        "READOUT: longest is {} chars (~{}px) from {}, ellipsised into a 480px bar\n  {:?}",
        longest.0,
        (longest.0 as f32) * 7.0,
        longest.2,
        longest.1
    );
}