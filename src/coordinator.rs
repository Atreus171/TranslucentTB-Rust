//! ABI of WindowsUdk.UI.Shell.ShellViewCoordinator, matching upstream
//! TranslucentTB 2026.4 WindowsUdk/ShellViewCoordinator.idl (GPLv3).
//! No private DLL is bundled: activation uses the Windows runtime class.
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::core::GUID;

#[link(name = "runtimeobject")]
unsafe extern "system" {
    fn RoInitialize(init: u32) -> i32;
    fn RoUninitialize();
    fn RoGetActivationFactory(
        name: *mut c_void,
        iid: *const GUID,
        factory: *mut *mut c_void,
    ) -> i32;
    fn WindowsCreateString(text: *const u16, len: u32, value: *mut *mut c_void) -> i32;
    fn WindowsDeleteString(value: *mut c_void) -> i32;
}
#[repr(C)]
struct InspectableVtable {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    _get_iids: usize,
    _class_name: usize,
    _trust_level: usize,
}
#[repr(C)]
struct Factory {
    vtable: *const FactoryVtable,
}
#[repr(C)]
struct FactoryVtable {
    base: InspectableVtable,
    create: unsafe extern "system" fn(*mut Factory, i32, *mut *mut Object) -> i32,
}
#[repr(C)]
struct Object {
    vtable: *const CoordinatorVtable,
}
#[repr(C)]
struct CoordinatorVtable {
    base: InspectableVtable,
    _methods_before_visibility: [usize; 7],
    add_visibility: unsafe extern "system" fn(*mut Object, *mut Handler, *mut i64) -> i32,
    remove_visibility: unsafe extern "system" fn(*mut Object, i64) -> i32,
    visibility: unsafe extern "system" fn(*mut Object, *mut i32) -> i32,
}
const FACTORY_IID: GUID = GUID {
    data1: 0xbb8446e1,
    data2: 0x05d0,
    data3: 0x5510,
    data4: [0x80, 0xdd, 0x96, 0xe9, 0xeb, 0xd9, 0xe0, 0x06],
};
// WinRT UUIDv5 of TypedEventHandler<ShellViewCoordinator, IInspectable>.
const HANDLER_IID: GUID = GUID {
    data1: 0xf68a8349,
    data2: 0x15cc,
    data3: 0x5cf9,
    data4: [0x82, 0x29, 0xe2, 0x32, 0xe9, 0x34, 0x93, 0x2d],
};
const UNKNOWN_IID: GUID = GUID {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
const AGILE_IID: GUID = GUID {
    data1: 0x94ea2b94,
    data2: 0xe9cc,
    data3: 0x49e0,
    data4: [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
};
fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}
#[repr(C)]
struct Handler {
    vtable: *const HandlerVtable,
    references: AtomicU32,
}
#[repr(C)]
struct HandlerVtable {
    query: unsafe extern "system" fn(*mut Handler, *const GUID, *mut *mut c_void) -> i32,
    add: unsafe extern "system" fn(*mut Handler) -> u32,
    release: unsafe extern "system" fn(*mut Handler) -> u32,
    invoke: unsafe extern "system" fn(*mut Handler, *mut c_void, *mut c_void) -> i32,
}
unsafe extern "system" fn query(
    this: *mut Handler,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    if iid.is_null() || out.is_null() {
        return 0x80004003u32 as i32;
    }
    *out = ptr::null_mut();
    if [UNKNOWN_IID, AGILE_IID, HANDLER_IID]
        .iter()
        .any(|expected| guid_eq(&*iid, expected))
    {
        add(this);
        *out = this.cast();
        0
    } else {
        0x80004002u32 as i32
    }
}
unsafe extern "system" fn add(this: *mut Handler) -> u32 {
    (*this).references.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(this: *mut Handler) -> u32 {
    let previous = (*this).references.fetch_sub(1, Ordering::Release);
    if previous == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this));
    }
    previous - 1
}
unsafe extern "system" fn invoke(_: *mut Handler, _: *mut c_void, _: *mut c_void) -> i32 {
    crate::runtime::request(crate::runtime::STATE);
    0
}
static HANDLER_VTABLE: HandlerVtable = HandlerVtable {
    query,
    add,
    release,
    invoke,
};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}
pub struct Coordinator {
    object: *mut Object,
    token: Option<i64>,
    _apartment: Apartment,
}
impl Coordinator {
    pub fn new(view: i32) -> Result<Self, String> {
        unsafe {
            check(RoInitialize(0), "RoInitialize")?;
            let apartment = Apartment;
            let name = crate::windows::wide("WindowsUdk.UI.Shell.ShellViewCoordinator");
            let mut string = ptr::null_mut();
            check(
                WindowsCreateString(name.as_ptr(), (name.len() - 1) as u32, &mut string),
                "WindowsCreateString",
            )?;
            let mut factory = ptr::null_mut();
            let hr = RoGetActivationFactory(string, &FACTORY_IID, &mut factory);
            WindowsDeleteString(string);
            check(hr, "ShellViewCoordinator factory")?;
            if factory.is_null() {
                return Err("Null shell factory".into());
            }
            let factory: *mut Factory = factory.cast();
            let mut object = ptr::null_mut();
            let hr = ((*(*factory).vtable).create)(factory, view, &mut object);
            ((*(*factory).vtable).base.release)(factory.cast());
            check(hr, "ShellViewCoordinator.CreateInstance")?;
            if object.is_null() {
                return Err("Null shell coordinator".into());
            }
            let handler = Box::into_raw(Box::new(Handler {
                vtable: &HANDLER_VTABLE,
                references: AtomicU32::new(1),
            }));
            let mut token = 0;
            let hr = ((*(*object).vtable).add_visibility)(object, handler, &mut token);
            release(handler);
            if hr < 0 {
                crate::log(&format!(
                    "Shell view {view} visibility event unavailable: 0x{:08X}",
                    hr as u32
                ));
            }
            Ok(Self {
                object,
                token: (hr >= 0).then_some(token),
                _apartment: apartment,
            })
        }
    }
    pub fn visible(&self) -> Option<bool> {
        let mut value = 1;
        let hr = unsafe { ((*(*self.object).vtable).visibility)(self.object, &mut value) };
        (hr >= 0).then_some(value == 0)
    }
}
impl Drop for Coordinator {
    fn drop(&mut self) {
        unsafe {
            if let Some(token) = self.token {
                ((*(*self.object).vtable).remove_visibility)(self.object, token);
            }
            ((*(*self.object).vtable).base.release)(self.object.cast());
        }
    }
}
fn check(hr: i32, operation: &str) -> Result<(), String> {
    if hr < 0 {
        Err(format!("{operation}: HRESULT 0x{:08X}", hr as u32))
    } else {
        Ok(())
    }
}
#[derive(Default)]
pub struct Slot {
    attempted: bool,
    value: Option<Coordinator>,
}
impl Slot {
    pub fn visible(&mut self, view: i32) -> Option<bool> {
        if !self.attempted {
            self.attempted = true;
            match Coordinator::new(view) {
                Ok(value) => {
                    crate::log(&format!(
                        "Shell view {view}: WindowsUdk coordinator connected"
                    ));
                    self.value = Some(value);
                }
                Err(error) => {
                    crate::log(&format!("Shell view {view}: fallback detector ({error})"))
                }
            }
        }
        self.value.as_ref().and_then(Coordinator::visible)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delegate_com_identity_and_reference_count() {
        unsafe {
            let handler = Box::into_raw(Box::new(Handler {
                vtable: &HANDLER_VTABLE,
                references: AtomicU32::new(1),
            }));
            let mut result = ptr::null_mut();
            assert_eq!(query(handler, &HANDLER_IID, &mut result), 0);
            assert_eq!(result, handler.cast());
            assert_eq!(release(handler), 1);
            assert_eq!(release(handler), 0);
        }
    }
}
