//! The flash player: open a `.swf` in a window.
//!
//! ## Why this is its own executable and not a devkit subcommand
//!
//! The owner, 2026-12-04: *"projects need their own executables to have a top level shortcut ... the executable should
//! have been the flash player we've been working on"*.
//!
//! The player has been reachable as `devkit-example player <file>` — an operator verb behind an operator tool that also
//! carries the signed stream, the tool surface, `selftest`, `audit`, `judge` and `film`. A top-level shortcut to that is a
//! shortcut to a devkit, not to a player: a person who wants to watch a movie has to know the tool, the verb and the path.
//!
//! So the player is a first-class binary. `swf-player.exe <file.swf>` opens the window, and a shortcut to it with a file
//! dragged on is one click. Nothing here routes through the devkit's dispatch: this module only needs `gpui` and
//! `swf_cell_runtime`, so the player is not coupled to the instrument that measures it.
//!
//! ## The navigation the window carries
//!
//! `space` play or pause, `right` step one frame, `r` restart, `n` / `p` the next or previous `.swf` in the same folder.
//! That makes one window a pass over a whole folder rather than one launch per file.

// The player module is shared with `devkit-example`, which carries the same file. `#[path]` keeps one source of truth: two
// copies of a window would drift, and the rule of three is a guard in this kit for exactly that reason. The path is written
// from THIS file's directory (`src/bin/`), so it reaches back up into `src/`.
#[path = "../player.rs"]
mod player;
#[path = "../dialog.rs"]
mod dialog;

fn main() {
    // **No argument opens the list, which is what makes double-click do something.**
    //
    // This used to refuse without a file and exit 2 with a usage sentence. The owner named the consequence: *"the launcher
    // should open a stub view for loading files"*. A double-click, or a shortcut with no argument, is the most common way a
    // person starts a player, and it produced no window at all.
    //
    // So the argument is optional and all three shapes are useful:
    //
    //     swf-player                  the list of every .swf it can find, ready to step through
    //     swf-player <folder>         the list under that folder, recursively
    //     swf-player <file.swf>       that movie, with the list built around it
    let path = std::env::args().nth(1).map(std::path::PathBuf::from);
    match player::run(path) {
        Ok(()) => {}
        Err(refusal) => {
            eprintln!("REFUSED player-window-refused: {refusal}");
            std::process::exit(2);
        }
    }
}
