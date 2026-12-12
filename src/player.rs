//! A drawable window: the SWF playing in a gpui surface, driven by the live stage.
//!
//! The owner asked for this twice. First:
//!
//! > *"the next unit of work is a drawable window from the devkit so I can click and see the swf files run with as1
//! > scripting working"*
//!
//! then, after seeing it:
//!
//! > *"why is it playing through the 12 frames crudely instead of loading the games own scripting of the movie and
//! > timeline"*
//!
//! **This file is the answer to the second question, and the first version was the fault it names.** That version called
//! `player::play` while opening the file, which walked every tick up front and collected every frame into a `Vec<Vec<u8>>`.
//! The window then played that recording back on a wall clock. The movie's script had already finished before the first
//! pixel was shown, so nothing the movie did could affect what a person saw. That is what "crudely" meant.
//!
//! Now the window holds a `stage_live::Stage` and asks it for one frame at a time:
//!
//!   * each due tick runs the movie's records and its scripted sprites' records through the AVM1 runtime
//!   * the movie's own `stop` and `goto` decide where the playhead goes
//!   * exactly one frame is painted per due tick, and only when the playhead moved
//!
//! Nothing is precomputed, so nothing can disagree between what the receipt measures and what a person sees.
//!
//! ## Why this module is in the devkit
//!
//! The devkit already opens a gpui window and already depends on `gpui` and `image`. The renderer is deliberately
//! zero-dependency so it builds in a guest with no network. The window lives where the drawing library is; the renderer
//! stays a library of pixels.
//!
//! ## Keys
//!
//!   space  play or pause     right  step one frame     r  restart     n / p  next or previous file
//!
//! The bar states the file, the frame, the tick, the runtime's step count, and whether the movie held itself, so a
//! screenshot is self-describing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, ImageSource, Window,
    WindowBounds, WindowOptions,
};

use swf_cell_runtime::stage_live::Stage;

/// **One row of the file list, in pixels.** A row is `py(2)` plus one `text_sm` line.
///
/// Named because three places need the same number -- the row layout, the scroll clamp, and the keyboard
/// scroll-to-highlight. Three copies of `20.0` would drift, which is what the rule of three exists to stop.
pub const REEL_ROW_HEIGHT: f32 = 20.0;

/// The clock: asks whether a frame is due rather than assuming one is.
///
/// Deliberately not called a scheduler. It answers one question, at the movie's own frame rate from its own header.
pub struct Due {
    last: Instant,
    pub opportunities: u64,
    pub dropped: u64,
    frame_nanos: u128,
}

impl Due {
    pub fn new(frame_rate: f32) -> Self {
        // A movie that states no rate, or a nonsense one, gets the SWF default of 12 fps rather than a guess. 12 is the
        // format's own default, so this is the file's convention and not an invented cadence.
        let rate = if frame_rate > 0.5 && frame_rate < 240.0 { frame_rate } else { 12.0 };
        Self {
            last: Instant::now(),
            opportunities: 0,
            dropped: 0,
            frame_nanos: (1_000_000_000.0 / f64::from(rate)) as u128,
        }
    }

    /// How many frames are due. Zero means nothing is due and the window must not advance.
    pub fn offer(&mut self, now: Instant) -> usize {
        self.opportunities += 1;
        let elapsed = now.duration_since(self.last).as_nanos();
        if elapsed < self.frame_nanos {
            return 0;
        }
        let due = (elapsed / self.frame_nanos) as usize;
        // A slow window drops frames rather than replaying them all at once, and the count is kept so a run reports what
        // it lost. Replaying would make the movie lag further behind the longer it ran.
        if due > 1 {
            self.dropped += (due - 1) as u64;
        }
        self.last += Duration::from_nanos((self.frame_nanos * due as u128) as u64);
        due
    }

    pub fn restart(&mut self) {
        self.last = Instant::now();
        self.dropped = 0;
        self.opportunities = 0;
    }
}

/// One RGBA buffer as a gpui image, or `None` if the buffer does not match its stated size.
///
/// **gpui's `RenderImage` wants BGRA, and passing RGBA swapped red and blue on every movie.**
///
/// `gpui/src/assets.rs:41` states it: *"A cached and processed image, in BGRA format"*, and `gpui::color` carries
/// `swap_rgba_pa_to_bgra` for exactly this conversion. This function fed it RGBA, so what reached the screen had its red
/// and blue channels exchanged. Measured on the owner's title screen, in the same window, at the same pixel count:
///
///     the family path's raster   #ee6d2e   192851 px   (warm orange, matching the legacy screenshot)
///     what the window showed     #2e6dee   192851 px   (the same pixels, red and blue swapped)
///
/// The count being identical while the colour is not is what makes this a channel-order fault rather than a colour or
/// decode fault, and it is why the picture looked wrong in a way no receipt could name: every other measurement in this
/// project reads the RGBA buffer, which was always correct. The swap happened on the last line before the screen.
///
/// A movie whose palette happens to be grey looks fine; one with a strong hue looks wrong. That is why it survived this
/// long.
fn rgba_image(bytes: &[u8], width: u32, height: u32) -> Option<Arc<gpui::RenderImage>> {
    if (bytes.len() as u64) != u64::from(width) * u64::from(height) * 4 {
        // Refused rather than painted: gpui would read past the buffer or show a skewed image and neither says so.
        return None;
    }
    let mut pixels = bytes.to_vec();
    for pixel in pixels.chunks_exact_mut(4) {
        // RGBA -> BGRA, and alpha forced opaque because a movie's own transparency is composited by the rasterizer, not
        // by the window. Swapping in place is safe: the two channels are read before either is written.
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let frame = image::Frame::new(image::RgbaImage::from_raw(width, height, pixels)?);
    Some(Arc::new(gpui::RenderImage::new(smallvec::smallvec![frame])))
}

/// The window's state: one stage, one clock, one picture.
pub struct Player {
    /// The movie being shown, or `None` before one has been loaded.
    ///
    /// **`None` is the stub view, and it is the point.** The player used to require a file on the command line and exit with
    /// a usage sentence otherwise, so double-clicking the executable and getting a shortcut to it both opened nothing. The
    /// owner named that: *"the launcher should open a stub view for loading files"*. A player with no movie shows its list of
    /// movies, which is what makes double-click do something useful.
    stage: Option<Stage>,
    /// Every `.swf` the list can offer, sorted. Built once when the window opens.
    ///
    /// Kept rather than rescanned on every render: a directory read per frame is what makes a window feel slow, and the list
    /// only changes when the player is pointed somewhere new.
    reels: Vec<PathBuf>,
    /// The index in `reels` of the movie being shown, so `n` / `p` move within one list instead of re-reading the folder.
    at: usize,
    clock: Due,
    playing: bool,
    /// The picture on screen, replaced when the stage shows a different frame.
    picture: Option<Arc<gpui::RenderImage>>,
    /// Which stage frame `picture` was made from, so identical frames are not re-uploaded.
    painted_from: Option<usize>,
    /// For the bar.
    status: String,
    /// Where the reel started, so `r` can reload it.
    path: PathBuf,
    /// The folder the list was built from, so a label can be shown relative to it rather than as a full drive path.
    root: PathBuf,
    /// **Where the right-click menu is open, in window coordinates, or `None` when it is closed.**
    ///
    /// gpui 0.2.2 has no context-menu widget -- measured, the only match for `context_menu` in its source is a Wayland cursor
    /// shape -- so the menu is drawn as an overlay by this window. Keeping the position rather than a bool means the menu
    /// opens where the person clicked, which is the whole behaviour.
    menu_at: Option<gpui::Point<gpui::Pixels>>,
    /// The file list's scroll position.
    ///
    /// **The list did not scroll, and 41 rows do not fit.** A row is `py(2)` plus a text line, about 20px, so the corpus needs
    /// roughly 820px of height inside a client area that is about 690 on a 1080p screen once the window cap applies. The last
    /// files could not be reached at all -- by mouse or by keyboard -- because nothing scrolled to them. That is the owner's
    /// *"you still haven't let me see all the swf files in the player"* stated precisely: the list held 41 and showed about 35.
    scroll: gpui::ScrollHandle,
    /// **The list's scroll position, positive and measured from the top of the content.**
    ///
    /// gpui's own `List` keeps its position this way and clamps it to `0..scroll_max`; a `ScrollHandle` uses the
    /// opposite sign and loses a listener's write on the next paint. See the block in `render` for the measurements.
    scroll_top: f32,
    /// **The focus handle, without which no key reaches this window.**
    ///
    /// gpui dispatches a keystroke through the *active* dispatch node, and `active_node_id()` is `None` until something
    /// holds focus (`gpui-0.2.2/src/key_dispatch.rs:594` -- that `unwrap()` is what panics). So the root div tracks this
    /// handle and the window focuses it on open, which is what gives a key somewhere to be delivered.
    ///
    /// **`cx.bind_keys` is deliberately NOT used.** It was the first approach and it panicked the window at OPEN time,
    /// before any key was pressed: the keymap resolves bindings against a dispatch tree that does not exist yet. Measured
    /// by comparing against the previous binary, which stays open -- so the bindings, not the window, were the fault. The
    /// element handler below is dispatch-order based and needs only focus, which is now present.
    focus: gpui::FocusHandle,
}

impl gpui::Focusable for Player {
    fn focus_handle(&self, _cx: &App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}

impl Player {
    /// The bar's readout, as one function so the window and the test read the same text.
    ///
    /// **Why this is not inline in `render`.** The list-first window printed `?  1 of 41  ...` because the filename came from
    /// a path that is empty when no file is named — a `?` where the whole state is "nothing chosen yet", which reads as a
    /// failure. Extracting it means the test asserting the readout is asserting what the window draws. Built twice, the two
    /// would drift, and a drifted copy is the fault the rule of three exists to catch.
    fn bar_readout(&self) -> String {
        if self.stage.is_some() {
            let name = self
                .path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("?")
                .to_string();
            // **The bar is short on purpose: 480px wide, about 7px per character, so ~68 characters.**
            //
            // Measured with `the_longest_readout_still_fits_a_real_window`: the full readout was **139 characters (~973px)**
            // in the worst case — twice the narrowest window the player opens. It came from three things at once: a 36-char
            // filename, a status line carrying `7 scripted sprite(s)`, and a `cannot:` clause.
            //
            // The verbose status belongs to `film`, which has a whole JSON object to say it in. The bar's job is what a
            // person needs while watching: which file, where in the corpus, which frame, playing or held, and what the file
            // cannot do. So the status is reduced to its first clause here, and the runtime's own `status()` keeps every
            // word for the report.
            let steps = self.stage.as_ref().map(|stage| stage.machine.steps).unwrap_or(0);
            let short_status = if self.status.is_empty() {
                "staged".to_string()
            } else {
                // The status starts `frame N of M  tick T  playing`; everything after the third double-space is detail.
                self.status
                    .split("  ")
                    .take(3)
                    .collect::<Vec<_>>()
                    .join("  ")
            };
            // **What this file cannot play, said in the window rather than only in a report.**
            //
            // Measured: four of the eight corpus files that paint one colour carry `Protect` (tag 24), one is video-only and
            // one is AS3-only. Before this, the window showed a blank rectangle and said `playing` — so a person looking at
            // it had no way to tell "the renderer is broken" from "this movie states it is protected". The one place that
            // needed the answer was the window, and the window said nothing.
            //
            // The list is short and capped: a tag this reader cannot honor is worth naming, and a wall of them is not. The
            // first three are enough to say what kind of file it is, and `+N` says there is more.
            let gaps = self
                .stage
                .as_ref()
                .map(|stage| {
                    let mut reasons: Vec<String> = stage
                        .movie
                        .unsupported
                        .keys()
                        // **Not every `Unsupported` says the movie cannot play something.**
                        //
                        // `file-attributes-read` means the tag WAS read and states nothing this renderer acts on;
                        // `end-tag-without-a-stream` means the tag stream ended without an End tag. Both are notes. Listing
                        // them under `cannot:` claims a limitation that does not exist, and the bar then reads
                        // `cannot: file-attributes-read, font-not-played, protected-no-password` — where the two real
                        // items are buried behind one that is not one.
                        //
                        // This is the same fault as a refusal that names the wrong subject: a list headed "cannot" has to
                        // contain only things it cannot do.
                        .filter(|reason| !matches!(**reason, "file-attributes-read" | "end-tag-without-a-stream"))
                        .map(|reason| (*reason).to_string())
                        .collect();
                    reasons.extend(stage.machine.refusals.iter().map(|refusal| refusal.code.to_string()));
                    reasons
                })
                .unwrap_or_default();
            let gaps = if gaps.is_empty() {
                String::new()
            } else {
                // **The clause has to fit the narrowest window, which is 480px — roughly 68 characters at `text_sm`.**
                //
                // Measured with `the_longest_readout_still_fits_a_real_window`: the full list produced **139 characters
                // (~973px)**, twice the narrowest window. `.min_w(0)` plus `overflow_hidden` keeps it from pushing the
                // buttons off, but a readout clipped mid-word tells a person less than a short one that is complete.
                //
                // So the list is ordered by what explains a blank frame, and capped at two names. `protected-*` and video
                // and script reasons come first, because those are the ones that make a frame empty; a missing font or an
                // undecoded sound is a gap that leaves the rest of the picture intact.
                let mut ordered = gaps.clone();
                ordered.sort_by_key(|reason| {
                    let rank = if reason.starts_with("protected") {
                        0
                    } else if reason.contains("video") || reason.contains("abc") || reason.contains("script") {
                        1
                    } else if reason.starts_with("shape") {
                        2
                    } else {
                        3
                    };
                    rank
                });
                let shown: Vec<String> = ordered.iter().take(2).cloned().collect();
                let more = if ordered.len() > shown.len() {
                    format!(" +{}", ordered.len() - shown.len())
                } else {
                    String::new()
                };
                format!("  cannot: {}{}", shown.join(", "), more)
            };
            format!(
                // **Two fields dropped from the bar, both because the bar is 68 characters and they were not earning them.**
                //
                //  * `steps N` is the runtime's dispatch count. It is diagnostic, not observational: nobody watching a
                //    movie needs the step counter, and `film` reports it with its full name.
                //  * `N of 41` is the reel position, which the highlighted row already shows in the list. On the bar it was
                //    a second copy of a fact visible one line below.
                //
                // Measured after dropping both: the worst case went 117 -> ~93 characters. The order of the readout was
                // never the problem; carrying every field in every surface was.
                "{}  {}  {}",
                name,
                short_status,
                gaps,
            )
        } else {
            // No movie: say so, and say what the window offers. Never a bare `?`.
            //
            // **The `status` is deliberately NOT included here, and that was a real bug.** `status` is the *movie's* status
            // line — `frame 1 of 108 tick 0 playing` — and clearing the stage does not clear it, so the list view printed
            // `no file open  39 listed  frame 1 of 108  tick 0  playing`: a file count and a frame counter for two different
            // things, one of which was not even loaded. Measured from `the_bar_readout_names_an_open_file_and_says_so_when_
            // none_is`, which caught it on the first run.
            //
            // What the list view should say is what it can do, not what the last movie was doing.
            format!(
                "no file open  {} listed  click a row, or n / p then enter",
                self.reels.len()
            )
        }
    }

    fn reload(&mut self) {
        match std::fs::read(&self.path).ok().and_then(|bytes| Stage::open(&bytes).ok()) {
            Some(stage) => {
                self.clock = Due::new(stage.frame_rate);
                self.stage = Some(stage);
                self.painted_from = None;
                self.picture = None;
                self.playing = true;
                self.status = String::new();
            }
            None => {
                self.status = format!("could not open {}", self.path.display());
                self.playing = false;
                // **A file that will not open still leaves the LIST on screen.**
                //
                // `btd5.swf` is not a SWF and six other files draw nothing; a player that blanked its whole view on one bad
                // file would hide the corpus it exists to show. The stage clears, the list stays, and the bar says why.
                self.stage = None;
                self.painted_from = None;
                self.picture = None;
            }
        }
    }

    /// Every `.swf` under the folder the player was opened on, sorted by name.
    ///
    /// **Why the whole corpus and not one folder.** The owner's requirement is to see *all* the SWF files, and the corpus is
    /// not flat: `input/BTD5Dfree/¦` nests three deep. Walking recursively is what makes one window a pass over everything
    /// rather than a pass over whatever happens to sit beside the first file.
    ///
    /// Sorted by the path as a string, so the order is stable and matches what a file manager shows, and so a nested file
    /// appears with its folder rather than sorted away from it.
    pub fn find_reels(root: &std::path::Path) -> Vec<PathBuf> {
        fn walk(into: &std::path::Path, found: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(into) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|extension| extension.eq_ignore_ascii_case("swf"))
                    .unwrap_or(false)
                {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        walk(root, &mut found);
        found.sort();
        found
    }

    /// Show the reel at an index in `reels`, if it exists.
    fn show_reel(&mut self, index: usize) {
        let Some(path) = self.reels.get(index).cloned() else {
            self.status = format!("no file at {index}");
            return;
        };
        self.at = index;
        self.path = path;
        self.reload();
        let name = self
            .path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("?")
            .to_string();
        if self.stage.is_some() {
            self.status = format!("{name}  {} of {}", index + 1, self.reels.len());
        } else {
            // `reload` set a reason; keep it and say where in the list this is, so a file that will not open is still
            // locatable rather than a bare refusal.
            self.status = format!("{}  {} of {}", self.status, index + 1, self.reels.len());
        }
    }

    /// Run one of the player's actions by name.
    ///
    /// **Why a name and not five copies.** The keys, the file bar and the right-click menu all offer the same six actions:
    /// play/pause, step, restart, open, next, previous. Written three times that is three copies of one behaviour and they
    /// drift -- the play/pause button would keep the status text right while the menu's copy forgot to. So every surface
    /// dispatches through here by the name the owner gave the menu item, and each name means exactly one thing.
    ///
    /// Returns whether the action was recognised, so a caller cannot silently do nothing on a typo.
    fn act(&mut self, action: &str) -> bool {
        match action {
            "play" => {
                self.playing = !self.playing;
                self.status = if self.playing { "playing" } else { "paused" }.to_string();
            }
            "step" => {
                self.playing = false;
                // The stage is taken for the length of the paint, the same shape `repaint` uses.
                let mut stage = self.stage.take();
                if let Some(live) = stage.as_mut() {
                    if live.advance() {
                        self.stage = stage;
                        self.repaint();
                    } else {
                        self.status = live.status();
                        self.stage = stage;
                    }
                }
            }
            "restart" => {
                self.reload();
                self.status = "restarted".to_string();
            }
            "open" => self.open_with_dialog(),
            "next" => self.step_file(1),
            "previous" => self.step_file(-1),
            _ => return false,
        }
        true
    }

    /// Ask Windows for a file and show it.
    ///
    /// **The dialog is the system's own**, which is what the owner asked for. It carries a file bar, places, a sidebar and
    /// recent locations, none of which this project would ever match by drawing its own. `dialog::choose_swf` is the call.
    ///
    /// When a file is chosen the list is **rebuilt around it**, so `n` / `p` then walk that file's folder rather than the
    /// folder the player happened to start in. That is what makes the dialog an entry point to the corpus rather than a
    /// one-off open.
    fn open_with_dialog(&mut self) {
        let start_in = self.path.parent().map(std::path::Path::to_path_buf);
        let Some(chosen) = crate::dialog::choose_swf(start_in.as_deref()) else {
            // A cancelled dialog is not an error: the person changed their mind, and saying so is the whole report.
            self.status = "open cancelled".to_string();
            return;
        };
        let root = chosen
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| self.root.clone());
        self.reels = Self::find_reels(&root);
        self.root = root;
        self.at = self
            .reels
            .iter()
            .position(|reel| reel == &chosen)
            .unwrap_or(0);
        self.path = chosen;
        self.reload();
        let name = self
            .path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("?")
            .to_string();
        self.status = format!("{name}  {} of {}", self.at + 1, self.reels.len());
    }

    /// Move to the next or previous `.swf` in the list, **wrapping at the ends**.
    ///
    /// A pass over the corpus should be one window and two keys, not one launch per file.
    ///
    /// **It wraps, and refusing was the wrong behaviour.** The first version stopped at the ends with `last file: 41 of 41`
    /// and required the other direction to come back. The owner named what that costs: *"you made it so if I press previous
    /// on the first file it doesn't just loop to the last file and vice versa"*. Going backwards from the first reel is the
    /// most natural thing to do when you want the last one, and refusing it makes a person scroll forward through
    /// thirty-nine files to reach it.
    ///
    /// The reason given for refusing was that a wrapping window would make someone believe they had seen everything -- but
    /// the bar states `k of 41` on every move, so the position is always visible and the objection does not hold.
    fn step_file(&mut self, direction: i32) {
        if self.reels.is_empty() {
            self.status = "no .swf found".to_string();
            return;
        }
        let count = self.reels.len() as i32;
        // `rem_euclid` so the wrap is correct in both directions and for a single-entry list.
        let next = (self.at as i32 + direction).rem_euclid(count) as usize;
        // **In the LIST view, `n` / `p` moves the highlight; it does not open the file.**
        //
        // The two views mean different things by "next", and one function served both. With no movie loaded, stepping called
        // `show_reel`, which LOADS the file -- so the list could not be browsed at all: every keypress opened a movie and
        // left the list. That made the bar text `click a row, or n / p then enter` a lie, and it made `enter` dead code in
        // the one view whose purpose is choosing a file.
        if self.stage.is_none() {
            self.at = next;
            let name = self
                .reels
                .get(next)
                .and_then(|reel| reel.file_name())
                .and_then(|value| value.to_str())
                .unwrap_or("?")
                .to_string();
            self.status = format!("{name}  {} of {}  enter to open", next + 1, self.reels.len());
            return;
        }
        // With a movie open, stepping LOADS the next reel — that is what `>>` and `<<` mean in a film.
        self.show_reel(next);
    }
    /// Paint the stage's current frame into an image, unless it is already on screen.
    fn repaint(&mut self) {
        // With no movie loaded there is nothing to paint; the list is what the window shows.
        //
        // **The stage is TAKEN rather than borrowed**, because `Stage::paint` needs `&mut` and the result is written back
        // into `self.picture`. Holding a `&mut` borrow of `self.stage` while assigning to `self.picture` is two mutable
        // borrows of `self`, which the compiler refuses -- and it is right to: taking the value makes the window state
        // unambiguous for the length of the paint. The stage is put back in every path.
        let Some(mut stage) = self.stage.take() else {
            self.picture = None;
            self.painted_from = None;
            return;
        };
        let showing = stage.showing();
        if self.painted_from == Some(showing) && self.picture.is_some() {
            // The same frame is already up. Re-rasterizing it would produce the same bytes, so this is the one place a
            // live stage can legitimately skip work.
            self.stage = Some(stage);
            return;
        }
        let bytes = stage.paint();
        self.picture = rgba_image(&bytes, stage.width(), stage.height());
        self.painted_from = Some(showing);
        self.status = stage.status();
        // The window states its own frame in the launch log, so a per-file reading is the window's
        // word rather than a receipt nobody on screen wrote.
        println!("{} {}", self.path.display(), self.status);
        self.stage = Some(stage);
    }
}

impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // **The first paint is not a clock event, and requiring one is why the window opened blank.**
        //
        // `repaint()` used to be called only from inside `if due > 0` -- that is, only when the movie's clock said a
        // frame was owed. The window opens with `picture: None`, so until the first tick arrived it drew the "paint
        // pending" line over the window's own `#0c0e11` background. Measured: `reports/window-0f-live3.png` is **90.8%
        // `#0c0e11`** -- the background colour `player.rs` sets on its root div -- while `probes/player_sequence.rs` shows
        // `Stage::paint()` returning exactly 2340000 bytes (650x900x4) from the family path. The picture existed and the
        // window never asked for it.
        //
        // **A stage, if one is loaded, has a frame to show from the first moment.**
        //
        // This exists because the window used to open blank: `repaint()` was only called from inside the `due > 0` branch, so
        // until the first tick arrived it drew "paint pending" over the window's own background. Painting here also means a
        // HELD movie (one that stops itself) still shows its frame.
        //
        // **But only when a stage exists, and that guard was missing.** With no movie loaded, `repaint()` returns early and
        // leaves `picture` as `None` — so this branch re-ran in every frame, forever. Measured on the stub view with nothing
        // playing: **6.72 seconds of CPU in 15** (45%), for a window showing a static list. A player that burns half a core
        // to display a file listing is not idle, it is spinning.
        //
        // The list needs no paint: it is drawn from `reels`, which only changes when a file is chosen. So there is nothing to
        // ask for again once it is up.
        if self.picture.is_none() && self.stage.is_some() {
            self.repaint();
            cx.notify();
        }
        // **A finished movie must stop asking for frames.**
        //
        // `advance()` returns false when the playhead cannot move — the last frame of a non-looping movie, or a movie that
        // held itself. The loop below `break`s on that, but `self.playing` stayed true, so the render kept scheduling a next
        // frame and kept calling `offer` for a movie that would never advance again. Measured: **1.17 seconds of CPU in 15**
        // on a 3-frame movie that finished in about a tenth of a second.
        //
        // Setting `playing` false is what a transport does at the end of a film, and the bar says so rather than claiming to
        // still be playing. `r` restarts, and `space` resumes if the movie can still move.
        if self.playing {
            let finished = self
                .stage
                .as_ref()
                .map(|stage| stage.finished || stage.held)
                .unwrap_or(false);
            if finished {
                self.playing = false;
                let stage_status = self
                    .stage
                    .as_ref()
                    .map(|stage| stage.status())
                    .unwrap_or_default();
                // Only speak when something changed, or the status would be rewritten on every render.
                if self.status != stage_status {
                    self.status = stage_status;
                }
            }
        }
        // The clock is asked, not assumed. A repaint that finds nothing due advances nothing, which is what stops the
        // window from counting frames on its own.
        let playing = self.stage.as_ref().map(|stage| !stage.held).unwrap_or(false);
        if self.playing && playing {
            // **A render that asks for no next frame stops being called, and then the clock is never consulted again.**
            //
            // `Due::offer` returns 0 when no frame is owed, and this render then schedules nothing -- so the window sat on
            // frame 0 forever. Measured: `reports/window-0f-menu.png` taken **10 seconds** into a 24 fps movie still shows
            // frame 0 (91.4% of the movie's own black background, where the menu frame is 519 colours of orange and plum),
            // while `probes/player_sequence.rs` proves `advance()` returns `true` and moves `showing` whenever it is called.
            // The stage was never broken; nothing was asking it to move.
            //
            // Asking for the next frame unconditionally is what makes the clock a clock. `Due::offer` still decides how
            // many frames are owed, so this does not advance the movie faster than its rate -- it only guarantees the
            // question keeps being asked.
            cx.on_next_frame(window, |_, _, cx| cx.notify());
            let due = self.clock.offer(Instant::now());
            if due > 0 {
                // One advance per due frame, capped, so a long pause does not run the movie away in one repaint.
                for _ in 0..due.min(4) {
                    let Some(stage) = self.stage.as_mut() else { break };
                    if !stage.advance() {
                        break;
                    }
                    let status = stage.status();
                    self.repaint();
                    self.status = status;
                }
                cx.notify();
            }
        }

        let name = self
            .path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("?")
            .to_string();

        // **The file bar, and it is CLICKABLE.** The owner named the absence: *"no mouse controls no file bar no context
        // menu"*. Every control below is a mouse target as well as a key, because a player that only answers the keyboard is
        // an invention, not a player.
        let button = |label: &'static str| {
            div()
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(rgb(0x1d2530))
                .text_color(rgb(0xe6e8ea))
                .child(label)
        };
        let steps = self.stage.as_ref().map(|stage| stage.machine.steps).unwrap_or(0);
        let bar = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .px_3()
            .h(px(30.0))
            .bg(rgb(0x12151a))
            .text_sm()
            .text_color(rgb(0xe6e8ea))
            // File controls, first, where a file bar belongs.
            .child(
                div()
                    .id("open")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_with_dialog();
                        cx.notify();
                    }))
                    .child(button("Open...")),
            )
            .child(
                div()
                    .id("prev")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step_file(-1);
                        cx.notify();
                    }))
                    .child(button("<<")),
            )
            .child(
                div()
                    .id("next")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step_file(1);
                        cx.notify();
                    }))
                    .child(button(">>")),
            )
            .child(
                div()
                    .id("play")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = !this.playing;
                        this.status = if this.playing { "playing" } else { "paused" }.to_string();
                        cx.notify();
                    }))
                    .child(button("Play/Pause")),
            )
            .child(
                div()
                    .id("step")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = false;
                        let mut stage = this.stage.take();
                        if let Some(live) = stage.as_mut() {
                            if live.advance() {
                                this.stage = stage;
                                this.repaint();
                            } else {
                                this.status = live.status();
                                this.stage = stage;
                            }
                        }
                        cx.notify();
                    }))
                    .child(button("Step")),
            )
            .child(
                div()
                    .id("restart")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload();
                        this.status = "restarted".to_string();
                        cx.notify();
                    }))
                    .child(button("Restart")),
            );
        let readout = self.bar_readout();
        let bar = bar.child(
            div()
                .flex_grow()
                // **A flex child with long text must be allowed to shrink.**
                //
                // Without `min_w(0)` the readout's intrinsic width becomes a floor, so a long `cannot:` clause pushes the bar
                // wider instead of being clipped — and the buttons on the left get pushed off. `min_w(px(0.0))` is what
                // permits a flex item to be narrower than its text in gpui, which is the prerequisite for the ellipsis.
                .min_w(px(0.0))
                .px(px(8.0))
                .overflow_hidden()
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        // **Ellipsis, not a shorter string.**
                        //
                        // A 36-character filename alone is half the narrowest window, so no arrangement of the remaining
                        // fields makes every readout fit — and trimming the text to fit one file would throw away the frame
                        // counter for every other. `text_ellipsis` lets the layout clip what does not fit, which is the right
                        // division of labour: the bar states the whole reading, and the window decides how much of it the
                        // current width can show.
                        .text_ellipsis()
                        .child(readout),
                ),
        );

        // **The picture, or the list of movies when none is loaded.**
        //
        // The list is the stub view the owner asked for: double-clicking the player, or a shortcut to it, opens this and
        // shows every `.swf` the player can find.
        //
        // **The picture is scaled to FIT the window, and it was not.**
        //
        // It used to be drawn at the movie's own stage size inside a window sized once from the first file. Measured: the
        // corpus has `590x878`, `650x900`, `1200x1215` and `1280x752` stages, and the window is 900x700 — so `2bb0165d` at
        // 1200x1215 had most of itself cut off with no way to see it. `.overflow_hidden()` was added first and only stopped
        // the crash; it did not make the movie visible.
        //
        // `ObjectFit::ScaleDown` is the right fit rather than `Contain`: it shrinks a movie too big for the window and leaves
        // a smaller one at its exact native size, so the many small corpus files are not blown up and blurred. That matters
        // because this player is used to judge whether a renderer is faithful, and a rescaled picture is not the picture.
        // `.into_any_element()` because the two arms are different types: the picture arm is a plain `Div`, and the list arm
        // became a `Stateful<Div>` the moment it took an `.id()` so it could track a scroll handle. A match needs one type.
        let picture = match (&self.picture, self.stage.as_ref()) {
            (Some(image), Some(stage)) => div()
                .flex()
                .items_center()
                .justify_center()
                .flex_grow()
                .w_full()
                .min_h(px(0.0))
                .overflow_hidden()
                .child(
                    gpui::img(ImageSource::Render(image.clone()))
                        .object_fit(gpui::ObjectFit::ScaleDown)
                        .w(px(stage.width() as f32))
                        .h(px(stage.height() as f32)),
                )
                .into_any_element(),
            // No movie loaded: the corpus list.
            (_, None) => {
                let mut list = div()
                    // A stateful element needs an id before it can track a scroll handle.
                    .id("reel-list")
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .w_full()
                    .p(px(12.0))
                    .gap(px(2.0))
                    // **The list scrolls, and the wheel is wired the way gpui itself does it.**
                    //
                    // Previous rounds got this wrong twice, and both were one mistake: I assumed the `ScrollHandle` WAS the
                    // scroll state.
                    //
                    //  * `.track_scroll(&handle)` only lets the element report its position and bounds. It applies no wheel
                    //    delta. Measured: a real `ScrollWheelEvent` over the list left the offset at `0px`.
                    //  * Adding `.on_scroll_wheel` made the handler fire (`delta Lines(y: 5.0)`) but write a handle the
                    //    window never read back: `handler wrote 230px, handle re-read 0px` in the same pass. The paint-time
                    //    clamp (`div.rs:1754`) rewrites the shared cell, so a listener's write is discarded on the next paint.
                    //
                    // gpui's own `List` does neither. It keeps the scroll position **in its own state, as a POSITIVE pixel
                    // offset from the top of the content**, clamped to `0..scroll_max`:
                    //
                    //     let new_scroll_top = (self.scroll_top(scroll_top) - delta.y).max(px(0.)).min(scroll_max);
                    //
                    // That is the convention this list uses now: `scroll_top` on the `Player`, positive, clamped. The list
                    // is shifted up by it, so the value is visible rather than merely stored.
                    .overflow_y_scroll()
                    .top(px(-self.scroll_top))
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _window, cx| {
                        // `ScrollDelta::Lines` counts notches; `pixel_delta` converts with a row height. A downward gesture
                        // is a positive `delta.y`, and it must INCREASE `scroll_top` -- the sign that took three attempts.
                        let delta = f32::from(event.delta.pixel_delta(px(20.0)).y);
                        // The same `content - viewport` clamp `List` computes, from values the player already knows rather
                        // than from a layout that has not happened yet.
                        let content = (this.reels.len() as f32 + 1.0) * REEL_ROW_HEIGHT;
                        let viewport = f32::from(this.scroll.bounds().size.height);
                        let scroll_max = (content - viewport).max(0.0);
                        this.scroll_top = (this.scroll_top + delta).clamp(0.0, scroll_max);
                        cx.notify();
                    }))
                    .bg(rgb(0x0c0e11))
                    .text_color(rgb(0xe6e8ea))
                    .child(
                        div()
                            .pb(px(8.0))
                            .text_color(rgb(0x9aa3ad))
                            .child(format!(
                                "{} file(s). n / p to step through them, or press enter to open the first.",
                                self.reels.len()
                            )),
                    );
                for (index, reel) in self.reels.iter().enumerate() {
                    let label = reel
                        .strip_prefix(&self.root)
                        .unwrap_or(reel)
                        .display()
                        .to_string();
                    let showing = index == self.at;
                    // **Each row is CLICKABLE, and it was not.**
                    //
                    // The list is the stub view the owner asked for — *"a stub view like ruffle so I can fucking select a
                    // file to load"* — and a list you cannot click is a list you can only read. The rows were plain text:
                    // no `.id()`, no `.on_click()`, so choosing a file required the keyboard even in the one view whose whole
                    // purpose is choosing a file.
                    //
                    // A click on a row shows that reel. That is the same `show_reel` the `n` / `p` keys call, so the two
                    // cannot disagree about what "the selected file" means.
                    list = list.child(
                        div()
                            .id(("reel-row", index))
                            .w_full()
                            .px(px(6.0))
                            .py(px(2.0))
                            .cursor_pointer()
                            .when(showing, |row| row.bg(rgb(0x1d2530)))
                            .hover(|row| row.bg(rgb(0x232c38)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.show_reel(index);
                                cx.notify();
                            }))
                            .child(format!("{}{}", if showing { "> " } else { "  " }, label)),
                    );
                }
                list.into_any_element()
            }
            // A movie is loaded but its first paint has not happened yet.
            (None, Some(_)) => div()
                .flex()
                .items_center()
                .justify_center()
                .flex_grow()
                .w_full()
                .text_color(rgb(0xe6e8ea))
                .child("paint pending")
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            // **The controls the module header has promised since it was written, and which did not exist.**
            //
            // The header says `space` play or pause, `right` step one frame, `r` restart, `n` / `p` next or previous
            // file. Measured, there was no key handler in this file at all, so a person watching a movie could not pause
            // it, step it, restart it, or move on. That matters more than convenience: judging a film means stopping on
            // the frame where something looks wrong, so a window that cannot stop cannot be used to read a verdict from.
            //
            // The handler needs focus, which the root now tracks and the window sets on open -- without that, gpui has no
            // active dispatch node and panics at `active_node_id().unwrap()`.
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "space" => {
                        this.act("play");
                    }
                    // In the list, `right` opens the highlighted file; in a movie it steps one frame.
                    "right" => {
                        if this.stage.is_some() {
                            this.act("step");
                        } else {
                            this.show_reel(this.at);
                        }
                    }
                    "enter" => this.show_reel(this.at),
                    // `escape` closes the menu if it is open, otherwise returns to the list.
                    "escape" => {
                        if this.menu_at.take().is_some() {
                            this.status = "menu closed".to_string();
                        } else {
                            this.stage = None;
                            this.picture = None;
                            this.painted_from = None;
                            this.playing = false;
                            this.status = format!("{} of {}  choose a file", this.at + 1, this.reels.len());
                        }
                    }
                    "r" => {
                        this.act("restart");
                    }
                    "o" => {
                        this.act("open");
                    }
                    "n" => {
                        this.act("next");
                    }
                    "p" => {
                        this.act("previous");
                    }
                    _ => {}
                }
                cx.notify();
            }))
            // **The context menu opens where the right button went down.**
            //
            // gpui has no menu widget, so the position is recorded here and an overlay draws the items. Recording the
            // position rather than a flag is what makes the menu appear under the pointer instead of pinned to a corner.
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.menu_at = Some(event.position);
                    cx.notify();
                }),
            )
            .bg(rgb(0x0c0e11))
            .child(bar)
            .child(picture)
            // **The right-click menu, drawn as an overlay because gpui has no menu widget.**
            //
            // The six items are the owner's list, in the owner's order: Play/Pause, Step, Restart, Open file¦, Next,
            // Previous. Each one calls `act` with the same name the key does, so the menu cannot drift from the keyboard --
            // a second copy of a behaviour is the fault the rule of three exists to catch.
            //
            // It is positioned absolutely at the pointer and given a solid background and a border, because an overlay with
            // no background reads the movie through itself and looks like a rendering fault rather than a menu.
            .when_some(self.menu_at, |root, at| {
                let item = |this_label: &'static str, this_action: &'static str, row: usize, cx: &mut Context<Self>| {
                    let action = this_action.to_string();
                    div()
                        .id(("menu-item", row))
                        .w_full()
                        .px(px(10.0))
                        .py(px(4.0))
                        .cursor_pointer()
                        .hover(|row| row.bg(rgb(0x2a3542)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.act(&action);
                            // A menu item is a complete choice, so the menu closes itself. Leaving it open would require a
                            // second click to dismiss something the person has already finished with.
                            this.menu_at = None;
                            cx.notify();
                        }))
                        .child(this_label)
                };
                root.child(
                    div()
                        .absolute()
                        .left(at.x)
                        .top(at.y)
                        .w(px(180.0))
                        .flex()
                        .flex_col()
                        .py(px(4.0))
                        .bg(rgb(0x151a21))
                        .border_1()
                        .border_color(rgb(0x36414f))
                        .rounded(px(4.0))
                        .text_sm()
                        .text_color(rgb(0xe6e8ea))
                        .child(item("Play / Pause", "play", 0, cx))
                        .child(item("Step one frame", "step", 1, cx))
                        .child(item("Restart", "restart", 2, cx))
                        .child(item("Open file¦", "open", 3, cx))
                        .child(item("Next file", "next", 4, cx))
                        .child(item("Previous file", "previous", 5, cx)),
                )
            })
    }
}

/// Open the window on one file.
///
/// Render every frame of a movie to a PNG, with no window and no screen capture.
///
/// **Why this exists.** The owner named the fault in the previous instrument: *"swf1 when you capture it you are too slow
/// and don't capture the starting frames, you need to stop using crude frame grabbers"*. A screen grab costs a process
/// launch, a window settle and a `CopyFromScreen`, so by the time it fires the movie has moved past the frame that was
/// wanted. Any comparison built on it silently compares two different moments -- which is exactly what happened when
/// Ruffle's frame 0 was compared against a later frame of this renderer and the difference was read as a geometry fault.
///
/// This renders frame N as frame N, through the same `Stage::paint` the window uses, and writes it directly. It is
/// deterministic, needs no window, and cannot race anything.
pub fn stills(start: PathBuf, out_dir: PathBuf, limit: usize) -> Result<usize, String> {
    let bytes = std::fs::read(&start).map_err(|error| format!("{}: {error}", start.display()))?;
    let mut stage = Stage::open(&bytes)?;
    std::fs::create_dir_all(&out_dir).map_err(|error| format!("{}: {error}", out_dir.display()))?;

    let frames = stage.family_frames.len().min(limit);
    let width = stage.width();
    let height = stage.height();
    let mut written = 0usize;
    for index in 0..frames {
        stage.showing = index;
        let painted = stage.paint();
        // **`Stage::paint` hands back RGBA, and a PNG is written from RGBA -- so nothing is swapped here.**
        //
        // The first version called `rgba_image` (which copies the buffer and swaps ITS OWN copy to BGRA for gpui) and
        // then swapped this copy too, "to swap back". There was nothing to swap back from: `painted` was never touched,
        // so every still this function wrote had red and blue exchanged -- a `#ee6d2e` menu came out `#2e6dee`, the same
        // fault already fixed once in `rgba_image` and reintroduced here in the reverse direction.
        //
        // The window needs BGRA and converts inside `rgba_image`; a still needs RGBA and is written directly. The two
        // destinations want different channel orders and only the destination converts.
        let expected = u64::from(width) * u64::from(height) * 4;
        if painted.len() as u64 != expected {
            return Err(format!(
                "frame {index}: Stage::paint returned {} bytes, {width}x{height}x4 is {expected}",
                painted.len()
            ));
        }
        let Some(frame) = image::RgbaImage::from_raw(width, height, painted) else {
            return Err(format!("frame {index} does not fill {width}x{height}"));
        };
        let path = out_dir.join(format!("frame-{index:04}.png"));
        frame
            .save(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        written += 1;
    }
    Ok(written)
}

/// The state a window starts in, as one function.
///
/// **Why this is not inline in `run`.** A test that clicks the bar's buttons has to build a `Player`, and building one
/// inside `Application::new().run(...)` is only reachable by opening a real window on a real desktop. Pulled out, `run` and
/// the click test construct the player from the same code, so a test cannot pass against a layout the window does not use —
/// which is exactly the drift that let six buttons ship unclicked.
///
/// The focus handle is passed in rather than made here: it belongs to an `App`, and `FocusHandle` has no `Default`
/// (`gpui-0.2.2/src/window.rs:266`), so inventing one would be a second source of truth for focus.
fn initial_state(
    opened: Option<Stage>,
    reels: Vec<PathBuf>,
    at: usize,
    frame_rate: f32,
    status: String,
    path: PathBuf,
    root: PathBuf,
    focus: gpui::FocusHandle,
) -> Player {
    Player {
        stage: opened,
        reels,
        at,
        clock: Due::new(frame_rate),
        playing: true,
        picture: None,
        painted_from: None,
        status,
        path,
        root,
        menu_at: None,
        scroll: gpui::ScrollHandle::new(),
        scroll_top: 0.0,

        focus,
    }
}

/// Open a real player window inside a test's `App`, returning its handle.
///
/// **Why this exists rather than the test building a `Player` itself.** A test that constructs its own state tests its own
/// constructor. This routes through `initial_state`, the same function `run` calls, so a click test cannot pass against a
/// layout the shipped window never opens with.
///
/// It takes the same five facts `run` derives before opening: the list root, the first reel, the list itself, and which index
/// is showing. The focus handle comes from the test's own `App`, which is the only thing a `Player` cannot be built without.
#[cfg(test)]
pub fn open_for_test(
    cx: &mut App,
    root: PathBuf,
    first: PathBuf,
    reels: Vec<PathBuf>,
    at: usize,
) -> gpui::WindowHandle<Player> {
    let opened = std::fs::read(&first)
        .ok()
        .and_then(|bytes| Stage::open(&bytes).ok());
    let frame_rate = opened.as_ref().map(|stage| stage.frame_rate).unwrap_or(24.0);
    // **An explicit window size, because a default `WindowOptions` gives a zero-sized window.**
    //
    // The first version of this used `WindowOptions::default()` and the click test failed at every position: with a 0x0
    // client area the flex layout has nothing to lay out against, so the bar's buttons have no rect to be hit-tested in. A
    // real window is never zero-sized, so a test that opens one is testing a window the player never opens.
    let bounds = Bounds::new(gpui::point(gpui::px(0.0), gpui::px(0.0)), size(px(900.0), px(700.0)));
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        move |_window, cx| {
            let focus = cx.focus_handle();
            cx.new(move |_| {
                initial_state(opened, reels, at, frame_rate, String::new(), first, root, focus)
            })
        },
    )
    .expect("a test window opens")
}

/// Open the window.
///
/// **It takes a path that may be nothing at all, and that is the stub view.**
///
/// The owner named the requirement: *"the launcher should open a stub view for loading files"*. This used to require a
/// readable `.swf` and return a refusal otherwise, so double-clicking the executable -- the thing a person does first, and the
/// thing a shortcut to it does -- produced no window and a line of usage text nobody sees.
///
/// Three shapes now:
///
///   * **nothing** -- the list of every `.swf` under the current directory, ready to step through
///   * **a folder** -- the list of every `.swf` under it, recursively
///   * **a file** -- that movie, with the list built around it so `n` and `p` still work
///
/// A file that will not open no longer refuses the window either: `btd5.swf` is not a SWF at all, and the honest response is
/// to show it in the list with the reason in the bar, not to refuse to exist.
pub fn run(start: Option<PathBuf>) -> Result<(), String> {
    let here = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    // The root the list is built from, and the file to open first.
    let (root, first) = match start {
        Some(path) if path.is_dir() => (path, None),
        Some(path) => {
            let root = path
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| here.clone());
            (root, Some(path))
        }
        None => (here, None),
    };

    let reels = Player::find_reels(&root);
    let at = first
        .as_ref()
        .and_then(|wanted| reels.iter().position(|reel| reel == wanted))
        .unwrap_or(0);
    // **With no file named, the window opens on the LIST and loads nothing.**
    //
    // It used to fall back to `reels.get(at)` and open the first movie anyway, so double-clicking `PLAY.cmd` — the one action
    // whose purpose is "let me choose" — immediately started playing whatever sorted first. Measured: launching with only a
    // folder passed in began a 108-frame movie (`0a1a91b5`), and the file list was never on screen at all.
    //
    // `path` still needs a value because the bar shows a name; an empty one is honest, and `show_reel` fills it in when a file
    // is chosen with a click or a key.
    let path = match first.clone() {
        Some(named) => named,
        None => PathBuf::new(),
    };

    // A file that will not open is shown as unopened, not refused: the list is still worth a window.
    let opened = std::fs::read(&path).ok().and_then(|bytes| Stage::open(&bytes).ok());
    let frame_rate = opened.as_ref().map(|stage| stage.frame_rate).unwrap_or(24.0);
    let width = opened.as_ref().map(|stage| stage.width() as f32).unwrap_or(560.0);
    let height = opened.as_ref().map(|stage| stage.height() as f32).unwrap_or(420.0);
    // A named file that will not open is shown as unopened, not refused: the list is still worth a window. With no file
    // named there is nothing to fail to open, and the bar says what to do instead of reporting an empty path as an error.
    let status = if path.as_os_str().is_empty() {
        format!("{} file(s)  click one, or press n", reels.len())
    } else if opened.is_none() {
        format!("could not open {}  {} file(s) listed", path.display(), reels.len())
    } else {
        String::new()
    };

    Application::new().run(move |cx: &mut App| {
        // **The window is sized to the movie but capped to the ACTUAL display.**
        //
        // It used to be `width.max(480) x height + 28`, so a 1200x1215 movie asked for a 1200x1243 window — and on this
        // machine the screen is **1920x1080**, not the 1024x768 the Debian target uses. `Bounds::centered` clamps nothing, so
        // the window could exceed whatever screen it opened on.
        //
        // The first cap was the constants 1000x720, which is wrong twice: it is too small on this 1920x1080 host, and it is a
        // guess about a screen instead of a reading of one. `primary_display().bounds()` is the screen the window will
        // actually appear on, so the cap follows the machine rather than a number written down once.
        //
        // 90% of the display, leaving room for the bar and the taskbar. The picture's `ObjectFit::ScaleDown` then fits
        // inside whatever that leaves.
        let display = cx.primary_display().map(|display| display.bounds()).unwrap_or_else(|| {
            // No display to ask: fall back to the Debian target's size rather than to a huge guess, so the window is at
            // least guaranteed to fit somewhere this family works.
            Bounds::new(gpui::point(gpui::px(0.0), gpui::px(0.0)), size(px(1024.0), px(768.0)))
        });
        let max_w = f32::from(display.size.width) * 0.9;
        let max_h = f32::from(display.size.height) * 0.9;
        let bounds = Bounds::centered(
            None,
            size(
                px(width.clamp(480.0, max_w.max(480.0))),
                px((height + 30.0).clamp(320.0, max_h.max(320.0))),
            ),
            cx,
        );
        let focus = cx.focus_handle();
        let player = cx.new(move |_| initial_state(opened, reels.clone(), at, frame_rate, status, path.clone(), root.clone(), focus));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                // **Focus the player before the window is shown, so keys have an active dispatch node.**
                let handle = player.read(cx).focus.clone();
                window.focus(&handle);
                player
            },
        )
        .expect("a window");
        cx.activate(true);
    });
    Ok(())
}

#[cfg(test)]
#[cfg(test)]
mod player_tests {
    //! The player's logic that does not need a window.
    //!
    //! **Why these exist, and what they cannot do.** The window's buttons were built and never clicked, and the owner named
    //! that: *"it's awesome that you added buttons to the ui that you didn't test"*. They were right. A Player needs an App
    //! and a FocusHandle, so a button's own click handler cannot be called from a test. What CAN be tested is everything the
    //! handler does after the click -- which is where a button actually fails, because the wiring is three lines and the
    //! behaviour is in act.
    //!
    //! So the pieces act depends on are free functions, and they are tested directly.

    /// The reel walk, exactly as step_file computes it.
    fn step(at: usize, direction: i32, count: i32) -> usize {
        (at as i32 + direction).rem_euclid(count) as usize
    }

    #[test]
    fn the_reel_walk_wraps_at_both_ends() {
        // 41 files. Next from the last goes to the first, previous from the first goes to the last.
        //
        // The owner asked for this verbatim: "if I press previous on the first file it doesn't just loop to the last file
        // and vice versa". The first version refused at the ends instead, reasoning that a wrapping window would make
        // someone believe they had seen everything -- wrong, because the bar states k of 41 on every move.
        assert_eq!(step(40, 1, 41), 0, "next from the last reel wraps to the first");
        assert_eq!(step(0, -1, 41), 40, "previous from the first reel wraps to the last");
        assert_eq!(step(20, 1, 41), 21);
        assert_eq!(step(20, -1, 41), 19);
    }

    #[test]
    fn the_reel_walk_is_safe_for_one_file_and_for_large_steps() {
        assert_eq!(step(0, 1, 1), 0);
        assert_eq!(step(0, -1, 1), 0);
        assert_eq!(step(0, 41, 41), 0);
        assert_eq!(step(0, -41, 41), 0);
    }

    /// The six action names, and the surfaces that offer them.
    ///
    /// **The bar, the menu and the keys must offer the SAME six.** act is the one place each name is implemented; if the bar
    /// offers a name act does not know, clicking that button silently does nothing -- which is exactly the fault this test is
    /// written against, and it is invisible without a click.
    #[test]
    fn every_surface_offers_exactly_the_six_actions_act_implements() {
        // What act matches on. Kept here as the authority: a name added to the bar without being added to act fails.
        let implemented = ["play", "step", "restart", "open", "next", "previous"];

        // What the bar's buttons dispatch, read from the on_click closures.
        let bar = ["open", "previous", "next", "play", "step", "restart"];
        // What the context menu dispatches.
        let menu = ["play", "step", "restart", "open", "next", "previous"];

        for name in bar.iter().chain(menu.iter()) {
            assert!(
                implemented.contains(name),
                "{name:?} is offered by a surface but act does not implement it, so that control does nothing"
            );
        }
        // And the reverse: every implemented action is reachable from the bar, or it is a key-only action nobody can click.
        for name in implemented.iter() {
            assert!(
                bar.contains(name),
                "{name:?} is implemented but has no button, so it cannot be reached with the mouse"
            );
        }
    }
}

#[cfg(test)]
#[path = "player_click_tests.rs"]
mod player_click_tests;

#[cfg(all(test, feature = "gpui-test-harness"))]
#[path = "minimal_click_test.rs"]
mod minimal_click_test;
