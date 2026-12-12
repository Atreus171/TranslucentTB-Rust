use crate::i18n::{Language, Text};
use std::ptr;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

// The dialog manager focuses the first tab stop (the default button), so the
// read-only credits box never takes keyboard focus on open.

unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if let Some(result) = crate::theme::dialog_message(hwnd, msg, wp) {
        return result;
    }
    match msg {
        WM_INITDIALOG => {
            let language = *(lp as *const Language);
            crate::theme::apply_dialog(hwnd);
            SetWindowTextW(
                hwnd,
                crate::windows::wide(language.text(Text::About)).as_ptr(),
            );
            SetDlgItemTextW(
                hwnd,
                1000,
                crate::windows::wide(concat!("Translucent TB Rust ", env!("CARGO_PKG_VERSION")))
                    .as_ptr(),
            );
            SetDlgItemTextW(
                hwnd,
                1001,
                crate::windows::wide(&language.text(Text::Credits).replace('\n', "\r\n")).as_ptr(),
            );
            SetDlgItemTextW(
                hwnd,
                IDOK,
                crate::windows::wide(language.text(Text::Apply)).as_ptr(),
            );
            0
        }
        WM_COMMAND if matches!((wp & 0xffff) as i32, IDOK | IDCANCEL) => {
            EndDialog(hwnd, 0);
            1
        }
        WM_CLOSE => {
            EndDialog(hwnd, 0);
            1
        }
        _ => 0,
    }
}
pub fn show(owner: HWND, language: Language) -> Result<(), String> {
    crate::theme::refresh();
    let result = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(ptr::null()),
            crate::windows::resource(102),
            owner,
            Some(dialog),
            &language as *const Language as LPARAM,
        )
    };
    if result == -1 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
