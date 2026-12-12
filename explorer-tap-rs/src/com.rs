//! Apartment-bound ownership of an IUnknown-compatible interface.
#![allow(dead_code)] // Used by the experimental XAML components, not the app yet.

use std::{ffi::c_void, marker::PhantomData, ptr::NonNull, rc::Rc};
use windows_sys::core::GUID;

pub(crate) const E_POINTER: i32 = 0x80004003u32 as i32;
pub(crate) const E_NOINTERFACE: i32 = 0x80004002u32 as i32;
pub(crate) const E_FAIL: i32 = 0x80004005u32 as i32;
pub(crate) const IID_IUNKNOWN: GUID = GUID {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

pub(crate) fn same_guid(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

pub(crate) const fn guid(value: u128) -> GUID {
    GUID {
        data1: (value >> 96) as u32,
        data2: (value >> 80) as u16,
        data3: (value >> 64) as u16,
        data4: (value as u64).to_be_bytes(),
    }
}

pub(crate) fn check(hr: i32) -> Result<(), i32> {
    if hr < 0 {
        Err(hr)
    } else {
        Ok(())
    }
}

/// Obtain a typed method from a QI-verified COM interface.
/// The caller must use the exact slot and ABI from that interface's SDK contract.
pub(crate) unsafe fn method<T: Copy>(object: &ComPtr, slot: usize) -> T {
    assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<usize>());
    let table = *object.as_raw().cast::<*const *const c_void>();
    std::mem::transmute_copy(&*table.add(slot))
}

#[repr(C)]
pub(crate) struct UnknownVtable {
    pub query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
}

pub(crate) struct ComPtr {
    pointer: NonNull<c_void>,
    // A COM pointer cannot be sent to another apartment without marshaling.
    _apartment: PhantomData<Rc<()>>,
}

impl ComPtr {
    /// Takes ownership of one existing COM reference.
    /// The pointer must be null or a valid live IUnknown-compatible interface.
    pub(crate) unsafe fn from_owned(pointer: *mut c_void) -> Result<Self, i32> {
        Ok(Self {
            pointer: NonNull::new(pointer).ok_or(E_POINTER)?,
            _apartment: PhantomData,
        })
    }

    pub(crate) fn as_raw(&self) -> *mut c_void {
        self.pointer.as_ptr()
    }

    pub(crate) fn into_raw(self) -> *mut c_void {
        let pointer = self.as_raw();
        std::mem::forget(self);
        pointer
    }

    pub(crate) fn query(&self, iid: &GUID) -> Result<Self, i32> {
        let mut result = std::ptr::null_mut();
        let hr = unsafe { (self.vtable().query)(self.as_raw(), iid, &mut result) };
        if hr < 0 {
            return Err(hr);
        }
        unsafe { Self::from_owned(result) }
    }

    unsafe fn vtable(&self) -> &UnknownVtable {
        &**self.as_raw().cast::<*const UnknownVtable>()
    }
}

impl Clone for ComPtr {
    fn clone(&self) -> Self {
        unsafe {
            (self.vtable().add_ref)(self.as_raw());
            Self::from_owned(self.as_raw()).expect("non-null owned interface")
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        unsafe { (self.vtable().release)(self.as_raw()) };
    }
}
