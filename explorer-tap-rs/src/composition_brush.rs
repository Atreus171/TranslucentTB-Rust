//! Composable XamlCompositionBrushBase with native connected/disconnected overrides.
use crate::com::{
    check, guid, method, same_guid, ComPtr, UnknownVtable, E_FAIL, E_NOINTERFACE, E_POINTER,
    IID_IUNKNOWN,
};
use std::{
    cell::RefCell,
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::core::GUID;

const INSPECTABLE: GUID = guid(0xaf86e2e0_b12d_4c6a_9c5a_d7aa65101e90);
const OVERRIDES: GUID = guid(0xd19127f1_38b4_4ea1_8f33_849629a4c9c1);
const PROTECTED: GUID = guid(0x1513f3d8_0457_4e1c_ad77_11c1d9879743);
const BRUSH: GUID = guid(0x8806a321_1e06_422c_a1cc_01696559e021);

#[link(name = "runtimeobject")]
unsafe extern "system" {
    fn WindowsCreateString(text: *const u16, length: u32, result: *mut *mut c_void) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemAlloc(size: usize) -> *mut c_void;
}
#[repr(C)]
struct InspectableVtable {
    base: UnknownVtable,
    iids: unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut GUID) -> i32,
    name: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    trust: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32,
}
#[repr(C)]
struct OverridesVtable {
    base: InspectableVtable,
    connected: unsafe extern "system" fn(*mut c_void) -> i32,
    disconnected: unsafe extern "system" fn(*mut c_void) -> i32,
}
#[repr(C)]
struct Outer {
    vtable: *const InspectableVtable,
    overrides: *const OverridesVtable,
    references: AtomicU32,
    inner: RefCell<Option<ComPtr>>,
    composition: ComPtr,
}
static INSPECTABLE_TABLE: InspectableVtable = InspectableVtable {
    base: UnknownVtable {
        query,
        add_ref,
        release,
    },
    iids,
    name,
    trust,
};
static OVERRIDES_TABLE: OverridesVtable = OverridesVtable {
    base: InspectableVtable {
        base: UnknownVtable {
            query: override_query,
            add_ref: override_add,
            release: override_release,
        },
        iids: override_iids,
        name: override_name,
        trust: override_trust,
    },
    connected,
    disconnected,
};

pub(crate) fn create(composition: ComPtr) -> Result<ComPtr, i32> {
    let factory = crate::xaml::factory(
        "Windows.UI.Xaml.Media.XamlCompositionBrushBase",
        &guid(0x394f0823_2451_4ed8_bd24_488149b3428d),
    )?;
    let object = Box::into_raw(Box::new(Outer {
        vtable: &INSPECTABLE_TABLE,
        overrides: &OVERRIDES_TABLE,
        references: AtomicU32::new(1),
        inner: RefCell::new(None),
        composition,
    }));
    unsafe {
        let initial_reference = ComPtr::from_owned(object.cast())?;
        let create: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *mut *mut c_void,
            *mut *mut c_void,
        ) -> i32 = method(&factory, 6);
        let mut inner = ptr::null_mut();
        let mut value = ptr::null_mut();
        let hr = create(
            factory.as_raw(),
            initial_reference.as_raw(),
            &mut inner,
            &mut value,
        );
        let owned_inner = if inner.is_null() {
            None
        } else {
            Some(ComPtr::from_owned(inner)?)
        };
        check(hr)?;
        *(*object).inner.borrow_mut() = owned_inner;
        let value = ComPtr::from_owned(value)?;
        let brush = value.query(&BRUSH)?;
        drop(initial_reference);
        Ok(brush)
    }
}
unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    if iid.is_null() {
        return E_POINTER;
    }
    if same_guid(&*iid, &IID_IUNKNOWN) || same_guid(&*iid, &INSPECTABLE) {
        *out = this;
    } else if same_guid(&*iid, &OVERRIDES) {
        *out = ptr::addr_of_mut!((*this.cast::<Outer>()).overrides).cast();
    } else {
        let Ok(inner) = (*this.cast::<Outer>()).inner.try_borrow() else {
            return E_FAIL;
        };
        return match inner
            .as_ref()
            .ok_or(E_NOINTERFACE)
            .and_then(|p| p.query(&*iid))
        {
            Ok(object) => {
                *out = object.into_raw();
                0
            }
            Err(hr) => hr,
        };
    }
    add_ref(this);
    0
}
unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    let old = (*this.cast::<Outer>())
        .references
        .fetch_add(1, Ordering::Relaxed);
    if old >= i32::MAX as u32 {
        std::process::abort();
    }
    old + 1
}
unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let old = (*this.cast::<Outer>())
        .references
        .fetch_sub(1, Ordering::Release);
    if old == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this.cast::<Outer>()));
    }
    old - 1
}
unsafe extern "system" fn iids(_: *mut c_void, count: *mut u32, out: *mut *mut GUID) -> i32 {
    if count.is_null() || out.is_null() {
        return E_POINTER;
    }
    *count = 0;
    *out = ptr::null_mut();
    let values = CoTaskMemAlloc(std::mem::size_of::<GUID>()).cast::<GUID>();
    if values.is_null() {
        return 0x8007000eu32 as i32;
    }
    *values = OVERRIDES;
    *count = 1;
    *out = values;
    0
}
unsafe extern "system" fn name(_: *mut c_void, out: *mut *mut c_void) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let name: Vec<u16> = "TranslucentRust.BlurBrush".encode_utf16().collect();
    WindowsCreateString(name.as_ptr(), name.len() as u32, out)
}
unsafe extern "system" fn trust(_: *mut c_void, out: *mut i32) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    *out = 0;
    0
}
unsafe fn outer(this: *mut c_void) -> *mut c_void {
    this.cast::<u8>()
        .sub(std::mem::offset_of!(Outer, overrides))
        .cast()
}
unsafe extern "system" fn override_query(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    query(outer(this), iid, out)
}
unsafe extern "system" fn override_add(this: *mut c_void) -> u32 {
    add_ref(outer(this))
}
unsafe extern "system" fn override_release(this: *mut c_void) -> u32 {
    release(outer(this))
}
unsafe extern "system" fn override_iids(
    this: *mut c_void,
    count: *mut u32,
    out: *mut *mut GUID,
) -> i32 {
    iids(outer(this), count, out)
}
unsafe extern "system" fn override_name(this: *mut c_void, out: *mut *mut c_void) -> i32 {
    name(outer(this), out)
}
unsafe extern "system" fn override_trust(this: *mut c_void, out: *mut i32) -> i32 {
    trust(outer(this), out)
}
unsafe fn set_composition(this: *mut c_void, connected: bool) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let object = &*outer(this).cast::<Outer>();
        let inner = object
            .inner
            .try_borrow()
            .map_err(|_| E_FAIL)?
            .as_ref()
            .ok_or(E_FAIL)?
            .clone();
        let protected = inner.query(&PROTECTED)?;
        let put: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 = method(&protected, 7);
        check(put(
            protected.as_raw(),
            if connected {
                object.composition.as_raw()
            } else {
                ptr::null_mut()
            },
        ))
    }))
    .unwrap_or(Err(E_FAIL))
    .err()
    .unwrap_or(0)
}
unsafe extern "system" fn connected(this: *mut c_void) -> i32 {
    set_composition(this, true)
}
unsafe extern "system" fn disconnected(this: *mut c_void) -> i32 {
    set_composition(this, false)
}
