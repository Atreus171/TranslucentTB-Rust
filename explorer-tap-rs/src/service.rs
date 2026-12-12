//! ABI-compatible local COM proxy. XAML calls are transported to its UI thread.
use crate::{
    abi::*,
    com::{same_guid, E_NOINTERFACE, E_POINTER, IID_IUNKNOWN},
    transport::{self, Request},
};
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{
    core::GUID,
    Win32::Foundation::{BOOL, HWND},
};

#[repr(C)]
struct Proxy {
    appearance: AppearanceService,
    version: IVersionedApi,
    references: AtomicU32,
    explorer: u32,
}
static APPEARANCE: AppearanceServiceVtable = AppearanceServiceVtable {
    query_interface: query,
    add_ref,
    release,
    set_taskbar_appearance: set,
    set_taskbar_blur: blur,
    return_taskbar_to_default: normal,
    set_taskbar_border: border,
    restore_all: restore,
    restore_when_process_dies: watch,
    kill_explorer_when_package_uninstalls: uninstall,
};
static VERSION: VersionedApiVtable = VersionedApiVtable {
    query_interface: version_query,
    add_ref: version_add_ref,
    release: version_release,
    get_version,
};
pub(crate) fn create(explorer: u32) -> *mut AppearanceService {
    Box::into_raw(Box::new(Proxy {
        appearance: AppearanceService {
            vtable: &APPEARANCE,
        },
        version: IVersionedApi { vtable: &VERSION },
        references: AtomicU32::new(1),
        explorer,
    }))
    .cast()
}
unsafe extern "system" fn query(
    this: *mut AppearanceService,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    if iid.is_null() {
        return E_POINTER;
    }
    if same_guid(&*iid, &IID_IUNKNOWN) || same_guid(&*iid, &TASKBAR_APPEARANCE_SERVICE_IID) {
        *out = this.cast();
    } else if same_guid(&*iid, &VERSIONED_API_IID) {
        *out = ptr::addr_of_mut!((*this.cast::<Proxy>()).version).cast();
    } else {
        return E_NOINTERFACE;
    }
    add_ref(this);
    0
}
unsafe extern "system" fn add_ref(this: *mut AppearanceService) -> u32 {
    let old = (*this.cast::<Proxy>())
        .references
        .fetch_add(1, Ordering::Relaxed);
    if old >= i32::MAX as u32 {
        std::process::abort();
    }
    old + 1
}
unsafe extern "system" fn release(this: *mut AppearanceService) -> u32 {
    let old = (*this.cast::<Proxy>())
        .references
        .fetch_sub(1, Ordering::Release);
    if old == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this.cast::<Proxy>()));
    }
    old - 1
}
unsafe fn from_version(this: *mut IVersionedApi) -> *mut AppearanceService {
    this.cast::<u8>()
        .sub(std::mem::offset_of!(Proxy, version))
        .cast()
}
unsafe extern "system" fn version_query(
    this: *mut IVersionedApi,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    query(from_version(this), iid, out)
}
unsafe extern "system" fn version_add_ref(this: *mut IVersionedApi) -> u32 {
    add_ref(from_version(this))
}
unsafe extern "system" fn version_release(this: *mut IVersionedApi) -> u32 {
    release(from_version(this))
}
unsafe extern "system" fn get_version(_: *mut IVersionedApi, result: *mut u32) -> i32 {
    if result.is_null() {
        return E_POINTER;
    }
    *result = crate::TAP_API_VERSION;
    0
}
unsafe fn dispatch(this: *mut AppearanceService, request: Request, all: bool) -> i32 {
    // No Rust panic may unwind into the native controller.
    std::panic::catch_unwind(|| {
        let pid = (*this.cast::<Proxy>()).explorer;
        if all {
            transport::broadcast(pid, &request)
        } else {
            transport::send_for_taskbar(pid, &request)
        }
    })
    .map(|r| r.err().unwrap_or(0))
    .unwrap_or(crate::com::E_FAIL)
}
unsafe extern "system" fn set(
    this: *mut AppearanceService,
    taskbar: HWND,
    brush: i32,
    color: u32,
) -> i32 {
    if TaskbarBrush::try_from(brush).is_err() {
        return 0x80070057u32 as i32;
    }
    let mut r = Request::new(transport::SET, taskbar);
    r.value = brush as u32;
    r.color = color;
    dispatch(this, r, false)
}
unsafe extern "system" fn blur(
    this: *mut AppearanceService,
    taskbar: HWND,
    color: u32,
    amount: f32,
) -> i32 {
    if !amount.is_finite() || !(0.0..=250.0).contains(&amount) {
        return 0x80070057u32 as i32;
    }
    let mut r = Request::new(transport::BLUR, taskbar);
    r.amount = amount;
    r.color = color;
    dispatch(this, r, false)
}
unsafe extern "system" fn normal(this: *mut AppearanceService, taskbar: HWND) -> i32 {
    dispatch(this, Request::new(transport::NORMAL, taskbar), false)
}
unsafe extern "system" fn border(
    this: *mut AppearanceService,
    taskbar: HWND,
    visible: BOOL,
) -> i32 {
    let mut r = Request::new(transport::BORDER, taskbar);
    r.value = u32::from(visible != 0);
    dispatch(this, r, false)
}
unsafe extern "system" fn restore(this: *mut AppearanceService) -> i32 {
    dispatch(
        this,
        Request::new(transport::RESTORE, ptr::null_mut()),
        true,
    )
}
unsafe extern "system" fn watch(this: *mut AppearanceService, pid: u32) -> i32 {
    let mut r = Request::new(transport::WATCH, ptr::null_mut());
    r.value = pid;
    dispatch(this, r, true)
}
unsafe extern "system" fn uninstall(_: *mut AppearanceService, _: *const u16) -> i32 {
    // This unpackaged DLL must not terminate Explorer on a package change.
    0x80004001u32 as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_and_appearance_share_com_identity_and_lifetime() {
        unsafe {
            let service = create(0);
            let mut version = ptr::null_mut();
            assert_eq!(query(service, &VERSIONED_API_IID, &mut version), 0);
            let version = version.cast::<IVersionedApi>();
            let mut api = 0;
            assert_eq!(get_version(version, &mut api), 0);
            assert_eq!(api, 4);
            let mut identity = ptr::null_mut();
            assert_eq!(version_query(version, &IID_IUNKNOWN, &mut identity), 0);
            assert_eq!(identity, service.cast());
            assert_eq!(release(service), 2);
            assert_eq!(release(identity.cast()), 1);
            assert_eq!(version_release(version), 0);
        }
    }
}
