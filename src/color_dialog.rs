use crate::{
    backend::Backend,
    config::Appearance,
    i18n::{Language, Text},
};
use std::{cell::RefCell, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};
struct Preview {
    appearance: Appearance,
    language: Language,
    syncing: bool,
    result: Option<u32>,
    pending: bool,
}
struct DialogState<'a> {
    preview: RefCell<Preview>,
    backend: RefCell<&'a mut Backend>,
    bars: Vec<HWND>,
}
unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if let Some(result) = crate::theme::dialog_message(hwnd, msg, wp) {
        return result;
    }
    if msg == WM_INITDIALOG {
        crate::theme::apply_dialog(hwnd);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, lp);
        let state = &*(lp as *const DialogState<'_>);
        let Ok(mut preview) = state.preview.try_borrow_mut() else {
            return 0;
        };
        SetWindowTextW(
            hwnd,
            crate::windows::wide(preview.language.text(Text::Color)).as_ptr(),
        );
        SetDlgItemTextW(
            hwnd,
            IDOK,
            crate::windows::wide(preview.language.text(Text::Apply)).as_ptr(),
        );
        SetDlgItemTextW(
            hwnd,
            IDCANCEL,
            crate::windows::wide(preview.language.text(Text::Cancel)).as_ptr(),
        );
        SetDlgItemTextW(
            hwnd,
            205,
            crate::windows::wide(preview.language.text(Text::Preview)).as_ptr(),
        );
        let color = preview.appearance.abgr().unwrap_or(0);
        preview.syncing = true;
        for channel in 0..4 {
            let value = color >> (channel * 8) & 255;
            SendDlgItemMessageW(hwnd, 301 + channel, TBM_SETRANGE, 1, (255isize) << 16);
            SendDlgItemMessageW(hwnd, 301 + channel, TBM_SETPOS, 1, value as isize);
            SetDlgItemInt(hwnd, 401 + channel, value, 0);
        }
        preview.syncing = false;
        preview.pending = true;
        SetTimer(hwnd, 1, 16, None);
        return 1;
    }
    let context = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const DialogState<'_>;
    if context.is_null() {
        return 0;
    }
    let state = &*context;
    if msg == WM_TIMER && wp == 1 {
        KillTimer(hwnd, 1);
        let appearance = {
            let Ok(mut preview) = state.preview.try_borrow_mut() else {
                return 1;
            };
            preview.pending = false;
            preview.appearance.clone()
        };
        // COM can pump a nested Windows message loop. Don't hold the UI
        // state borrow while calling the renderer: input must remain usable.
        if let Ok(mut backend) = state.backend.try_borrow_mut() {
            let appearances = vec![appearance; state.bars.len()];
            if let Err(error) = backend.apply(&state.bars, &appearances) {
                crate::log(&error);
            }
        } else if let Ok(mut preview) = state.preview.try_borrow_mut() {
            preview.pending = true;
            SetTimer(hwnd, 1, 16, None);
        }
        return 1;
    }
    let Ok(mut preview) = state.preview.try_borrow_mut() else {
        return 0;
    };
    match msg {
        WM_COMMAND if wp as u16 as i32 == IDOK => {
            preview.result = preview.appearance.abgr().ok();
            EndDialog(hwnd, IDOK as isize);
            return 1;
        }
        WM_COMMAND if wp as u16 as i32 == IDCANCEL => {
            EndDialog(hwnd, 0);
            return 1;
        }
        WM_CLOSE => {
            EndDialog(hwnd, 0);
            return 1;
        }
        WM_HSCROLL | WM_COMMAND => {
            if preview.syncing {
                return 0;
            }
            let id = if msg == WM_HSCROLL {
                GetDlgCtrlID(lp as HWND)
            } else {
                wp as u16 as i32
            };
            let editing = msg == WM_COMMAND && (wp >> 16) as u16 == EN_CHANGE as u16;
            if !(msg == WM_HSCROLL && (301..=304).contains(&id)
                || editing && (401..=404).contains(&id))
            {
                return 0;
            }
            let channel = if editing { id - 401 } else { id - 301 };
            let value = if editing {
                let mut valid = 0;
                let value = GetDlgItemInt(hwnd, id, &mut valid, 0);
                if valid == 0 || value > 255 {
                    return 0;
                }
                value
            } else {
                SendDlgItemMessageW(hwnd, id, WM_USER, 0, 0) as u32
            };
            preview.syncing = true;
            if editing {
                SendDlgItemMessageW(hwnd, 301 + channel, TBM_SETPOS, 1, value as isize);
            } else {
                SetDlgItemInt(hwnd, 401 + channel, value, 0);
            }
            preview.syncing = false;
            let shift = channel * 8;
            let old = preview.appearance.abgr().unwrap_or(0);
            preview
                .appearance
                .set_abgr((old & !(255 << shift)) | (value << shift));
            if !preview.pending {
                preview.pending = true;
                SetTimer(hwnd, 1, 16, None);
            }
            return 1;
        }
        _ => {}
    }
    0
}
pub fn choose(
    owner: HWND,
    backend: &mut Backend,
    appearance: &Appearance,
    language: Language,
) -> Result<Option<u32>, String> {
    unsafe {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        InitCommonControlsEx(&controls);
        let context = DialogState {
            backend: RefCell::new(backend),
            bars: crate::windows::taskbars(),
            preview: RefCell::new(Preview {
                appearance: appearance.clone(),
                language,
                syncing: false,
                result: None,
                pending: false,
            }),
        };
        let result = DialogBoxParamW(
            GetModuleHandleW(ptr::null()),
            crate::windows::resource(101),
            owner,
            Some(dialog),
            (&context as *const DialogState<'_>) as isize,
        );
        if result == -1 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(context.preview.into_inner().result)
        }
    }
}
