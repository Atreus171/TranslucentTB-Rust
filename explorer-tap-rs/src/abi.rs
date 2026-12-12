use core::ffi::c_void;
use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::core::GUID;

type DWORD = u32;
type HRESULT = i32;

#[repr(C)]
pub struct ITaskbarAppearanceService {
    pub vtable: *const AppearanceServiceVtable,
}

#[repr(C)]
pub struct IVersionedApi {
    pub vtable: *const VersionedApiVtable,
}

#[repr(C)]
pub struct AppearanceService {
    pub vtable: *const AppearanceServiceVtable,
}

#[repr(C)]
pub struct AppearanceServiceVtable {
    pub query_interface:
        unsafe extern "system" fn(*mut AppearanceService, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut AppearanceService) -> u32,
    pub release: unsafe extern "system" fn(*mut AppearanceService) -> u32,
    pub set_taskbar_appearance:
        unsafe extern "system" fn(*mut AppearanceService, HWND, i32, u32) -> HRESULT,
    pub set_taskbar_blur:
        unsafe extern "system" fn(*mut AppearanceService, HWND, u32, f32) -> HRESULT,
    pub return_taskbar_to_default:
        unsafe extern "system" fn(*mut AppearanceService, HWND) -> HRESULT,
    pub set_taskbar_border:
        unsafe extern "system" fn(*mut AppearanceService, HWND, BOOL) -> HRESULT,
    pub restore_all:
        unsafe extern "system" fn(*mut AppearanceService) -> HRESULT,
    pub restore_when_process_dies:
        unsafe extern "system" fn(*mut AppearanceService, DWORD) -> HRESULT,
    pub kill_explorer_when_package_uninstalls:
        unsafe extern "system" fn(*mut AppearanceService, *const u16) -> HRESULT,
}

#[repr(C)]
pub struct VersionedApiVtable {
    pub query_interface:
        unsafe extern "system" fn(*mut IVersionedApi, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut IVersionedApi) -> u32,
    pub release: unsafe extern "system" fn(*mut IVersionedApi) -> u32,
    pub get_version: unsafe extern "system" fn(*mut IVersionedApi, *mut DWORD) -> HRESULT,
}

pub type InjectExplorerTap = unsafe extern "system" fn(
    HWND,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;

pub const TASKBAR_APPEARANCE_SERVICE_IID: GUID = GUID {
    data1: 0x5bcf9150,
    data2: 0xc28a,
    data3: 0x4ef2,
    data4: [0x91, 0x3c, 0x4c, 0x3e, 0xa2, 0xf5, 0xea, 0xd0],
};

// IVersionedApi from the upstream ExplorerTAP IDL.
pub const VERSIONED_API_IID: GUID = GUID {
    data1: 0x7439a25f,
    data2: 0x6505,
    data3: 0x4361,
    data4: [0xab, 0xb2, 0xdc, 0x2f, 0xa9, 0xf3, 0xa2, 0x2a],
};
