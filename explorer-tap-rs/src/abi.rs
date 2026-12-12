use core::ffi::c_void;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{BOOL, HWND};

type Dword = u32;
type Hresult = i32;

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
        unsafe extern "system" fn(*mut AppearanceService, *const GUID, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "system" fn(*mut AppearanceService) -> u32,
    pub release: unsafe extern "system" fn(*mut AppearanceService) -> u32,
    pub set_taskbar_appearance:
        unsafe extern "system" fn(*mut AppearanceService, HWND, i32, u32) -> Hresult,
    pub set_taskbar_blur:
        unsafe extern "system" fn(*mut AppearanceService, HWND, u32, f32) -> Hresult,
    pub return_taskbar_to_default:
        unsafe extern "system" fn(*mut AppearanceService, HWND) -> Hresult,
    pub set_taskbar_border:
        unsafe extern "system" fn(*mut AppearanceService, HWND, BOOL) -> Hresult,
    pub restore_all: unsafe extern "system" fn(*mut AppearanceService) -> Hresult,
    pub restore_when_process_dies:
        unsafe extern "system" fn(*mut AppearanceService, Dword) -> Hresult,
    pub kill_explorer_when_package_uninstalls:
        unsafe extern "system" fn(*mut AppearanceService, *const u16) -> Hresult,
}

#[repr(C)]
pub struct VersionedApiVtable {
    pub query_interface:
        unsafe extern "system" fn(*mut IVersionedApi, *const GUID, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "system" fn(*mut IVersionedApi) -> u32,
    pub release: unsafe extern "system" fn(*mut IVersionedApi) -> u32,
    pub get_version: unsafe extern "system" fn(*mut IVersionedApi, *mut Dword) -> Hresult,
}

pub type InjectExplorerTap =
    unsafe extern "system" fn(HWND, *const GUID, *mut *mut c_void) -> Hresult;

/// Integer values defined by the upstream TaskbarBrush.idl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum TaskbarBrush {
    Acrylic = 0,
    SolidColor = 1,
}

impl TryFrom<i32> for TaskbarBrush {
    type Error = ();
    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Acrylic),
            1 => Ok(Self::SolidColor),
            _ => Err(()),
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_brush_values_match_idl() {
        assert_eq!(TaskbarBrush::try_from(0), Ok(TaskbarBrush::Acrylic));
        assert_eq!(TaskbarBrush::try_from(1), Ok(TaskbarBrush::SolidColor));
        assert!(TaskbarBrush::try_from(2).is_err());
    }

    #[test]
    fn com_vtables_have_expected_slots() {
        let slot = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<AppearanceServiceVtable>(), 10 * slot);
        assert_eq!(std::mem::size_of::<VersionedApiVtable>(), 4 * slot);
        assert_eq!(
            std::mem::offset_of!(AppearanceServiceVtable, set_taskbar_appearance),
            3 * slot
        );
        assert_eq!(
            std::mem::offset_of!(
                AppearanceServiceVtable,
                kill_explorer_when_package_uninstalls
            ),
            9 * slot
        );
    }
}
