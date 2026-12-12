//! Native IVisualTreeServiceCallback2 implementation and BSTR ownership.
//! The handler is apartment-bound, matching the upstream non-agile watcher.
#![allow(dead_code)]

use crate::com::{
    same_guid, ComPtr, UnknownVtable, E_FAIL, E_NOINTERFACE, E_POINTER, IID_IUNKNOWN,
};
use std::{
    cell::RefCell,
    ffi::c_void,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::core::GUID;

const IID_CALLBACK: GUID = GUID {
    data1: 0xaa7a8931,
    data2: 0x80e4,
    data3: 0x4fec,
    data4: [0x8f, 0x3b, 0x55, 0x3f, 0x87, 0xb4, 0x96, 0x6e],
};
const IID_CALLBACK2: GUID = GUID {
    data1: 0xbad9eb88,
    data2: 0xae77,
    data3: 0x4397,
    data4: [0xb9, 0x48, 0x5f, 0xa2, 0xdb, 0x0a, 0x19, 0xea],
};

#[link(name = "oleaut32")]
unsafe extern "system" {
    fn SysFreeString(value: *mut u16);
    fn SysStringLen(value: *const u16) -> u32;
}

#[repr(C)]
pub(crate) struct SourceInfo {
    pub file_name: *mut u16,
    pub line: u32,
    pub column: u32,
    pub char_position: u32,
    pub hash: *mut u16,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ParentChildRelation {
    pub parent: u64,
    pub child: u64,
    pub child_index: u32,
}
#[repr(C)]
pub(crate) struct VisualElement {
    pub handle: u64,
    pub source: SourceInfo,
    pub type_name: *mut u16,
    pub name: *mut u16,
    pub children: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Add {
        relation: ParentChildRelation,
        handle: u64,
        type_name: String,
        name: String,
    },
    Remove {
        handle: u64,
    },
}

struct OwnedBstr(*mut u16);
impl OwnedBstr {
    unsafe fn text(&self) -> String {
        if self.0.is_null() {
            return String::new();
        }
        // BSTRs carry a length and may contain embedded NULs.
        String::from_utf16_lossy(std::slice::from_raw_parts(
            self.0,
            SysStringLen(self.0) as usize,
        ))
    }
}
impl Drop for OwnedBstr {
    fn drop(&mut self) {
        unsafe {
            SysFreeString(self.0);
        }
    }
}

#[repr(C)]
struct CallbackVtable {
    base: UnknownVtable,
    changed: unsafe extern "system" fn(*mut c_void, ParentChildRelation, VisualElement, i32) -> i32,
    state_changed: unsafe extern "system" fn(*mut c_void, u64, i32, *const u16) -> i32,
}
#[repr(C)]
struct Callback {
    vtable: *const CallbackVtable,
    references: AtomicU32,
    owner_thread: u32,
    handler: RefCell<Box<dyn FnMut(Change) -> i32>>,
}
static VTABLE: CallbackVtable = CallbackVtable {
    base: UnknownVtable {
        query,
        add_ref,
        release,
    },
    changed,
    state_changed,
};

pub(crate) fn callback(handler: impl FnMut(Change) -> i32 + 'static) -> ComPtr {
    let object = Box::new(Callback {
        vtable: &VTABLE,
        references: AtomicU32::new(1),
        owner_thread: unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() },
        handler: RefCell::new(Box::new(handler)),
    });
    unsafe { ComPtr::from_owned(Box::into_raw(object).cast()).expect("Box is non-null") }
}

unsafe extern "system" fn query(
    this: *mut c_void,
    iid: *const GUID,
    result: *mut *mut c_void,
) -> i32 {
    if result.is_null() {
        return E_POINTER;
    }
    *result = ptr::null_mut();
    if iid.is_null() {
        return E_POINTER;
    }
    if [IID_IUNKNOWN, IID_CALLBACK, IID_CALLBACK2]
        .iter()
        .any(|i| same_guid(i, &*iid))
    {
        add_ref(this);
        *result = this;
        0
    } else {
        E_NOINTERFACE
    }
}
unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    let previous = (*this.cast::<Callback>())
        .references
        .fetch_add(1, Ordering::Relaxed);
    if previous >= i32::MAX as u32 {
        std::process::abort();
    }
    previous + 1
}
unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let previous = (*this.cast::<Callback>())
        .references
        .fetch_sub(1, Ordering::Release);
    if previous == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        // A user-provided handler destructor must never unwind through COM.
        if catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(this.cast::<Callback>()))
        }))
        .is_err()
        {
            std::process::abort();
        }
    }
    previous - 1
}
unsafe extern "system" fn changed(
    this: *mut c_void,
    relation: ParentChildRelation,
    element: VisualElement,
    mutation: i32,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let change = match mutation {
            0 => {
                let _file = OwnedBstr(element.source.file_name);
                let _hash = OwnedBstr(element.source.hash);
                let type_name = OwnedBstr(element.type_name);
                let name = OwnedBstr(element.name);
                Change::Add {
                    relation,
                    handle: element.handle,
                    type_name: type_name.text(),
                    name: name.text(),
                }
            }
            // xamlOM documents ONLY Handle as valid on Remove. Do not
            // dereference/free the other fields on this path.
            1 => Change::Remove {
                handle: element.handle,
            },
            _ => return 0x80070057u32 as i32,
        };
        if windows_sys::Win32::System::Threading::GetCurrentThreadId()
            != (*this.cast::<Callback>()).owner_thread
        {
            return 0x8001010eu32 as i32; // RPC_E_WRONG_THREAD
        }
        let Ok(mut handler) = (*this.cast::<Callback>()).handler.try_borrow_mut() else {
            return 0x8000000Eu32 as i32;
        };
        handler(change)
    }))
    .unwrap_or(E_FAIL)
}
unsafe extern "system" fn state_changed(_: *mut c_void, _: u64, _: i32, _: *const u16) -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn element(handle: u64) -> VisualElement {
        VisualElement {
            handle,
            source: SourceInfo {
                file_name: ptr::null_mut(),
                line: 0,
                column: 0,
                char_position: 0,
                hash: ptr::null_mut(),
            },
            type_name: ptr::null_mut(),
            name: ptr::null_mut(),
            children: 0,
        }
    }

    #[test]
    fn com_queries_and_clones_balance_references() {
        let marker = Rc::new(());
        let held = marker.clone();
        let callback = callback(move |_| {
            let _ = &held;
            0
        });
        let copy = callback.clone();
        let queried = callback.query(&IID_CALLBACK2).unwrap();
        assert_eq!(queried.as_raw(), callback.as_raw());
        assert_eq!(Rc::strong_count(&marker), 2);
        drop(callback);
        drop(copy);
        assert_eq!(Rc::strong_count(&marker), 2);
        drop(queried);
        assert_eq!(Rc::strong_count(&marker), 1);
    }

    #[test]
    fn rejects_unknown_iid_and_clears_output() {
        let callback = callback(|_| 0);
        let mut output = callback.as_raw();
        let iid = GUID {
            data1: 123,
            ..IID_IUNKNOWN
        };
        unsafe {
            assert_eq!(query(callback.as_raw(), &iid, &mut output), E_NOINTERFACE);
            assert!(output.is_null());
            assert_eq!(
                query(callback.as_raw(), ptr::null(), &mut output),
                E_POINTER
            );
            assert_eq!(query(callback.as_raw(), &iid, ptr::null_mut()), E_POINTER);
        }
    }

    #[test]
    fn dispatches_add_and_remove_and_contains_handler_panics() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let captured = events.clone();
        let callback = callback(move |change| {
            captured.borrow_mut().push(change);
            0
        });
        let relation = ParentChildRelation {
            parent: 1,
            child: 2,
            child_index: 0,
        };
        unsafe {
            assert_eq!(changed(callback.as_raw(), relation, element(2), 0), 0);
            assert_eq!(changed(callback.as_raw(), relation, element(2), 1), 0);
        }
        assert_eq!(
            *events.borrow(),
            [
                Change::Add {
                    relation,
                    handle: 2,
                    type_name: String::new(),
                    name: String::new()
                },
                Change::Remove { handle: 2 },
            ]
        );
        let failing = super::callback(|_| panic!("callback failure"));
        unsafe {
            assert_eq!(changed(failing.as_raw(), relation, element(2), 1), E_FAIL);
        }
    }
}
