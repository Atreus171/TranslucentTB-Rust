//! Owned IXamlDiagnostics interface access (xamlOM.h).
#![allow(dead_code)]

use crate::com::{ComPtr, UnknownVtable};
use std::{ffi::c_void, ptr};
use windows_sys::{core::GUID, Win32::Foundation::RECT};

const IID_DIAGNOSTICS: GUID = GUID {
    data1: 0x18c9e2b6,
    data2: 0x3f43,
    data3: 0x4116,
    data4: [0x9f, 0x2b, 0xff, 0x93, 0x5d, 0x77, 0x70, 0xd2],
};

#[repr(C)]
struct DiagnosticsVtable {
    base: UnknownVtable,
    dispatcher: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    layer: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    application: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    from_handle: unsafe extern "system" fn(*mut c_void, u64, *mut *mut c_void) -> i32,
    to_handle: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u64) -> i32,
    hit_test: unsafe extern "system" fn(*mut c_void, RECT, *mut u32, *mut *mut u64) -> i32,
    register: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u64) -> i32,
    initialization_data: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32,
}

#[derive(Clone)]
pub(crate) struct XamlDiagnostics(ComPtr);

impl XamlDiagnostics {
    pub(crate) fn from_site(site: &ComPtr) -> Result<Self, i32> {
        Ok(Self(site.query(&IID_DIAGNOSTICS)?))
    }

    fn vtable(&self) -> &DiagnosticsVtable {
        // QI ensures that this pointer has exactly the IXamlDiagnostics ABI.
        unsafe { &**self.0.as_raw().cast::<*const DiagnosticsVtable>() }
    }

    pub(crate) fn object_for_handle(&self, handle: u64) -> Result<ComPtr, i32> {
        let mut value = ptr::null_mut();
        let hr = unsafe { (self.vtable().from_handle)(self.0.as_raw(), handle, &mut value) };
        if hr < 0 {
            return Err(hr);
        }
        // GetIInspectableFromHandle returns an owning COM reference.
        unsafe { ComPtr::from_owned(value) }
    }

    pub(crate) fn handle_for(&self, object: &ComPtr) -> Result<u64, i32> {
        let mut handle = 0;
        let hr =
            unsafe { (self.vtable().to_handle)(self.0.as_raw(), object.as_raw(), &mut handle) };
        if hr < 0 {
            Err(hr)
        } else {
            Ok(handle)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_slots_match_sdk() {
        let slot = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<DiagnosticsVtable>(), 11 * slot);
        assert_eq!(
            std::mem::offset_of!(DiagnosticsVtable, from_handle),
            6 * slot
        );
        assert_eq!(std::mem::offset_of!(DiagnosticsVtable, to_handle), 7 * slot);
    }
}
