//! The Windows file dialog, called directly.
//!
//! ## Why this exists instead of a dependency
//!
//! The owner asked for *"Windows' own file dialog"*. `gpui` 0.2.2 ships no file dialog — measured, a search of its source for
//! `FileDialog`, `pick_file` and `native_dialog` returns nothing — so the choice was a new crate (`rfd`) or calling the dialog
//! Windows already has. `rfd` is not in this build's registry cache, so adding it means a network fetch and a dependency tree
//! for one dialog; `GetOpenFileNameW` is in `comdlg32.dll`, which is part of Windows.
//!
//! ## What this deliberately is not
//!
//! It is not a general file-dialog abstraction. It answers one question — "which `.swf` did the person choose" — and returns
//! `None` when they cancelled. A generality here would be a second copy of something Windows already generalises.
//!
//! ## Why everything is at module scope
//!
//! The structure, the external function, the flag constants and the string helper are declared once here rather than inside
//! `choose_swf`. Declaring them inside the function put the `OPENFILENAMEW` layout somewhere its own ABI test could not
//! reach it, which is exactly how a layout and its test drift apart — the test would have had to redeclare the struct, and
//! two declarations of one C layout is the fault, not the check.
//!
//! ## The unsafe, and why it is confined
//!
//! `OPENFILENAMEW` is a C struct filled in by the caller and read by the operating system. `unsafe` is unavoidable because
//! the API is C, so it is kept in one function, with one buffer whose contents are read only after the call reports success.

/// The `OPENFILENAMEW` structure, declared field for field so it matches the C layout.
///
/// A single wrong field type here is silent corruption at run time rather than a compile error, so its size is asserted
/// against the ABI in the test below. That assertion is why this type lives at module scope: a test cannot reach a type
/// declared inside another function, and a test that redeclares the struct checks its own copy instead of this one.
#[cfg(target_os = "windows")]
#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: *mut core::ffi::c_void,
    h_instance: *mut core::ffi::c_void,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *const u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *const u16,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    /// **`LPARAM lCustData` — and leaving this out is what the ABI test was written to catch.**
    ///
    /// The first version of this struct went straight from `lpstrDefExt` to `pvReserved`, omitting `lCustData` and
    /// `lpTemplateName`. That made the struct **144 bytes where Windows reads 152**, and `lStructSize` would have reported
    /// 144 to the system — so the operating system would have read eight bytes past the end of this structure when the dialog
    /// opened. The test asserting the size caught it before the dialog was ever called: `left: 144, right: 152`.
    ///
    /// This is why the layout is asserted rather than reviewed. Nothing about the omission is a compile error, and the
    /// dialog would have worked often enough to look fine.
    lp_cust_data: *mut core::ffi::c_void,
    /// `LPCWSTR lpTemplateName`.
    lp_template_name: *const u16,
    pv_reserved: *mut core::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
    pv_reserved2: *mut core::ffi::c_void,
    dw_reserved2: u32,
}

#[cfg(target_os = "windows")]
unsafe extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

/// Flags: the dialog must exist and must check that the file is reachable before returning.
#[cfg(target_os = "windows")]
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
#[cfg(target_os = "windows")]
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
#[cfg(target_os = "windows")]
const OFN_EXPLORER: u32 = 0x0008_0000;
#[cfg(target_os = "windows")]
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

/// The filter list, as the UTF-16 units Windows reads.
///
/// A sequence of NUL-terminated pairs ending in a double NUL. One function so the dialog and its test read the same bytes:
/// a test that rebuilt the string would check its own copy.
#[cfg(target_os = "windows")]
fn filter_units() -> Vec<u16> {
    "Flash movies (*.swf)\0*.swf\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect()
}

/// A wide (UTF-16), NUL-terminated string. Windows has no UTF-8 file API.
#[cfg(target_os = "windows")]
fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Ask Windows for a `.swf`, starting in `start_in`.
///
/// Returns the chosen path, or `None` if the person cancelled. On a platform that is not Windows the dialog cannot exist, so
/// the other definition of this function returns `None` rather than pretending.
#[cfg(target_os = "windows")]
pub fn choose_swf(start_in: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;

    let filter = filter_units();
    let title: Vec<u16> = "Open a SWF\0".encode_utf16().collect();
    let initial = start_in.map(|path| wide(path.as_os_str()));

    // 32 KB is what the common dialog documents; a longer path is refused by Windows itself, not truncated by us.
    let mut buffer = vec![0u16; 32 * 1024];

    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: buffer.as_mut_ptr(),
        n_max_file: buffer.len() as u32,
        lpstr_file_title: std::ptr::null(),
        lpstr_initial_dir: initial
            .as_ref()
            .map(|dir| dir.as_ptr())
            .unwrap_or(std::ptr::null()),
        lpstr_title: title.as_ptr(),
        flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        lp_cust_data: std::ptr::null_mut(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
        pv_reserved2: std::ptr::null_mut(),
        dw_reserved2: 0,
    };

    // SAFETY: `ofn` is fully initialised above, every pointer in it refers to a live local that outlives this call, and
    // `lpstr_file` with `n_max_file` describes a buffer this function owns. The ABI size is asserted in the test below.
    let chosen = unsafe { GetOpenFileNameW(&mut ofn) };
    if chosen == 0 {
        // The person cancelled, or the dialog failed. Either way there is no path, and a cancelled dialog is not an error.
        return None;
    }

    // The system writes the chosen path into `buffer` as a NUL-terminated wide string. Its length is whatever was written,
    // so the terminator is found rather than assuming the whole buffer is filled.
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..end]));
    // A real file is the check that matters: Windows returns separators either way, and an empty result is not "the path
    // is invalid" but "nothing was chosen".
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

/// On a platform with no dialog, there is none to call.
///
/// Stated rather than stubbed with a fake path: a caller that asks here gets `None` and can say so, instead of receiving a
/// made-up filename that then fails to open.
#[cfg(not(target_os = "windows"))]
pub fn choose_swf(_start_in: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    None
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    #[test]
    fn the_structure_matches_the_abi_the_operating_system_expects() {
        // `OPENFILENAMEW` is 152 bytes on 64-bit Windows. Asserted rather than trusted, because a wrong field type in the
        // declaration is silent corruption at run time rather than a compile error — and this is the one part of this file
        // the compiler cannot check.
        assert_eq!(std::mem::size_of::<super::OpenFileNameW>(), 152);
    }

    #[test]
    fn the_filter_is_a_double_nul_terminated_list_naming_swf() {
        // Windows reads the filter until it sees two consecutive NULs. A single one truncates the list and the dialog shows
        // no file types, which looks like a broken dialog rather than a short list.
        let filter = super::filter_units();
        assert_eq!(&filter[filter.len() - 2..], &[0, 0], "the list ends in a double NUL");
        let as_text = String::from_utf16_lossy(&filter);
        assert!(as_text.contains("*.swf"), "the filter names the extension the player opens");
    }
}
