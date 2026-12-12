//! COM class factory/TAPSite and subscription to the Windows visual-tree service.
use crate::{
    com::{
        check, guid, method, same_guid, ComPtr, UnknownVtable, E_FAIL, E_NOINTERFACE, E_POINTER,
        IID_IUNKNOWN,
    },
    diagnostics::TAP_SITE_CLSID,
    visual_tree,
    xaml_diagnostics::XamlDiagnostics,
};
use std::{
    cell::RefCell,
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::core::GUID;

const CLASS_FACTORY: GUID = guid(0x00000001_0000_0000_c000_000000000046);
const OBJECT_WITH_SITE: GUID = guid(0xfc4801a3_2ba9_11cf_a229_00aa003d7352);
const VISUAL_SERVICE: GUID = guid(0x0e79c6e0_85a0_4be8_b41a_655cf1fd19bd);
const CLASS_NOT_AVAILABLE: i32 = 0x80040111u32 as i32;

#[repr(C)]
struct Factory {
    vtable: *const FactoryVtable,
    references: AtomicU32,
}
#[repr(C)]
struct FactoryVtable {
    base: UnknownVtable,
    create:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> i32,
    lock: unsafe extern "system" fn(*mut c_void, i32) -> i32,
}
#[repr(C)]
struct Site {
    vtable: *const SiteVtable,
    references: AtomicU32,
    site: RefCell<Option<ComPtr>>,
    callback: RefCell<Option<ComPtr>>,
}
#[repr(C)]
struct SiteVtable {
    base: UnknownVtable,
    set: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
    get: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
}
static FACTORY: FactoryVtable = FactoryVtable {
    base: UnknownVtable {
        query: factory_query,
        add_ref: factory_add,
        release: factory_release,
    },
    create,
    lock,
};
static SITE: SiteVtable = SiteVtable {
    base: UnknownVtable {
        query: site_query,
        add_ref: site_add,
        release: site_release,
    },
    set: set_site,
    get: get_site,
};
fn boundary(f: impl FnOnce() -> Result<(), i32>) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or(Err(E_FAIL))
        .err()
        .unwrap_or(0)
}

/// XAML Diagnostics calls this export to instantiate the TAP site.
///
/// # Safety
/// CLSID/IID must point to readable GUIDs and output must be writable.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    crate::injection::trace("DllGetClassObject");
    boundary(|| {
        if out.is_null() {
            return Err(E_POINTER);
        }
        *out = ptr::null_mut();
        if clsid.is_null() || iid.is_null() {
            return Err(E_POINTER);
        }
        if !same_guid(&*clsid, &TAP_SITE_CLSID) {
            return Err(CLASS_NOT_AVAILABLE);
        }
        let factory = Box::into_raw(Box::new(Factory {
            vtable: &FACTORY,
            references: AtomicU32::new(1),
        }));
        let hr = factory_query(factory.cast(), iid, out);
        factory_release(factory.cast());
        check(hr)
    })
}
/// The module is pinned after injection; there is no supported live unload.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> i32 {
    1
}

unsafe fn query_one(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
    supported: &GUID,
    add: unsafe extern "system" fn(*mut c_void) -> u32,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    if iid.is_null() {
        return E_POINTER;
    }
    if same_guid(&*iid, &IID_IUNKNOWN) || same_guid(&*iid, supported) {
        add(this);
        *out = this;
        0
    } else {
        E_NOINTERFACE
    }
}
unsafe extern "system" fn factory_query(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    query_one(this, iid, out, &CLASS_FACTORY, factory_add)
}
unsafe extern "system" fn site_query(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    query_one(this, iid, out, &OBJECT_WITH_SITE, site_add)
}
fn increment(refs: &AtomicU32) -> u32 {
    let old = refs.fetch_add(1, Ordering::Relaxed);
    if old >= i32::MAX as u32 {
        std::process::abort();
    }
    old + 1
}
unsafe extern "system" fn factory_add(this: *mut c_void) -> u32 {
    increment(&(*this.cast::<Factory>()).references)
}
unsafe extern "system" fn site_add(this: *mut c_void) -> u32 {
    increment(&(*this.cast::<Site>()).references)
}
unsafe extern "system" fn factory_release(this: *mut c_void) -> u32 {
    let old = (*this.cast::<Factory>())
        .references
        .fetch_sub(1, Ordering::Release);
    if old == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this.cast::<Factory>()));
    }
    old - 1
}
unsafe extern "system" fn site_release(this: *mut c_void) -> u32 {
    let old = (*this.cast::<Site>())
        .references
        .fetch_sub(1, Ordering::Release);
    if old == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this.cast::<Site>()));
    }
    old - 1
}
unsafe extern "system" fn create(
    _: *mut c_void,
    outer: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    boundary(|| {
        if out.is_null() {
            return Err(E_POINTER);
        }
        *out = ptr::null_mut();
        if !outer.is_null() {
            return Err(0x80040110u32 as i32);
        } // CLASS_E_NOAGGREGATION
        let site = Box::into_raw(Box::new(Site {
            vtable: &SITE,
            references: AtomicU32::new(1),
            site: RefCell::new(None),
            callback: RefCell::new(None),
        }));
        let hr = site_query(site.cast(), iid, out);
        site_release(site.cast());
        check(hr)
    })
}
unsafe extern "system" fn lock(_: *mut c_void, _: i32) -> i32 {
    0
}
unsafe extern "system" fn set_site(this: *mut c_void, object: *mut c_void) -> i32 {
    crate::injection::trace("TAPSite::SetSite");
    let hr = boundary(|| {
        let site = &*this.cast::<Site>();
        if object.is_null() {
            site.site.borrow_mut().take();
            site.callback.borrow_mut().take();
            return Ok(());
        }
        if site.callback.borrow().is_some() {
            return Err(0x8000000eu32 as i32);
        }
        // Borrow the caller's reference with AddRef, rather than stealing it.
        let table = &**object.cast::<*const UnknownVtable>();
        (table.add_ref)(object);
        let object = ComPtr::from_owned(object)?;
        let diagnostics = XamlDiagnostics::from_site(&object)?;
        let service = object.query(&VISUAL_SERVICE)?;
        let callback =
            visual_tree::callback(move |event| crate::server::change(&diagnostics, event));
        subscribe(&service, &callback)?;
        *site.site.borrow_mut() = Some(object);
        *site.callback.borrow_mut() = Some(callback);
        Ok(())
    });
    if hr < 0 {
        crate::injection::trace(&format!("SetSite failed: 0x{:08X}", hr as u32));
    }
    hr
}
unsafe extern "system" fn get_site(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    boundary(|| {
        if out.is_null() {
            return Err(E_POINTER);
        }
        *out = ptr::null_mut();
        if iid.is_null() {
            return Err(E_POINTER);
        }
        let site = &*this.cast::<Site>();
        let state = site.site.borrow();
        *out = state.as_ref().ok_or(E_FAIL)?.query(&*iid)?.into_raw();
        Ok(())
    })
}

fn subscribe(service: &ComPtr, callback: &ComPtr) -> Result<(), i32> {
    // Exceptional SDK API, following upstream visualtreewatcher.cpp:
    // AdviseVisualTreeChange is invoked from a worker and dispatches callbacks
    // to the XAML UI thread. These local interfaces have no registered proxy.
    // Transfer ONLY owning references for this specific call, never make
    // general ComPtr or any XAML object Send. The callback additionally checks
    // its thread before touching apartment-bound state.
    let service_raw = service.clone().into_raw() as usize;
    let callback_raw = callback.clone().into_raw() as usize;
    let result = std::thread::Builder::new()
        .name("TAP visual subscription".into())
        .spawn(move || {
            let result = (|| unsafe {
                let service = ComPtr::from_owned(service_raw as *mut c_void)?;
                let callback = ComPtr::from_owned(callback_raw as *mut c_void)?;
                let advise: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
                    method(&service, 3);
                check(advise(service.as_raw(), callback.as_raw()))
            })();
            crate::injection::subscription_finished(result);
        });
    if result.is_err() {
        unsafe {
            drop(ComPtr::from_owned(service_raw as *mut c_void));
            drop(ComPtr::from_owned(callback_raw as *mut c_void));
        }
        return Err(E_FAIL);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn factory_creates_site_and_rejects_aggregation() {
        unsafe {
            let mut factory = ptr::null_mut();
            assert_eq!(
                DllGetClassObject(&TAP_SITE_CLSID, &CLASS_FACTORY, &mut factory),
                0
            );
            let mut site = ptr::null_mut();
            assert_eq!(
                create(factory, factory, &OBJECT_WITH_SITE, &mut site),
                0x80040110u32 as i32
            );
            assert!(site.is_null());
            assert_eq!(
                create(factory, ptr::null_mut(), &OBJECT_WITH_SITE, &mut site),
                0
            );
            let mut unknown = ptr::null_mut();
            assert_eq!(site_query(site, &IID_IUNKNOWN, &mut unknown), 0);
            assert_eq!(unknown, site);
            assert_eq!(site_release(unknown), 1);
            assert_eq!(site_release(site), 0);
            assert_eq!(factory_release(factory), 0);
        }
    }
}
