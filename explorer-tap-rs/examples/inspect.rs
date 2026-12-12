//! Checks DLL exports and native class-factory activation without injection.
use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        },
    },
};
type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
#[repr(C)]
struct Unknown {
    query: Query,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}
#[repr(C)]
struct Factory {
    base: Unknown,
    create:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> i32,
}
fn guid(n: u128) -> GUID {
    GUID {
        data1: (n >> 96) as u32,
        data2: (n >> 80) as u16,
        data3: (n >> 64) as u16,
        data4: (n as u64).to_be_bytes(),
    }
}
fn main() -> Result<(), String> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Pass the absolute experimental DLL path")?;
    let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let module = LoadLibraryExW(
            wide.as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        for export in [
            c"InjectExplorerTAP",
            c"DllGetClassObject",
            c"DllCanUnloadNow",
            c"RustTapHook",
        ] {
            if GetProcAddress(module, export.as_ptr().cast()).is_none() {
                FreeLibrary(module);
                return Err(format!("Missing export: {}", export.to_string_lossy()));
            }
            println!("Export OK: {}", export.to_string_lossy());
        }
        let get: unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> i32 =
            std::mem::transmute(
                GetProcAddress(module, windows_sys::core::s!("DllGetClassObject")).unwrap(),
            );
        let mut factory = ptr::null_mut();
        let hr = get(
            &guid(0x31213658_fd16_4328_b5e2_ed2903adbd2d),
            &guid(0x00000001_0000_0000_c000_000000000046),
            &mut factory,
        );
        if hr < 0 {
            FreeLibrary(module);
            return Err(format!("Class factory HRESULT: 0x{:08X}", hr as u32));
        }
        let vtable = &**factory.cast::<*const Factory>();
        let mut site = ptr::null_mut();
        let hr = (vtable.create)(
            factory,
            ptr::null_mut(),
            &guid(0xfc4801a3_2ba9_11cf_a229_00aa003d7352),
            &mut site,
        );
        (vtable.base.release)(factory);
        if hr < 0 {
            FreeLibrary(module);
            return Err(format!("TAPSite HRESULT: 0x{:08X}", hr as u32));
        }
        let table = &**site.cast::<*const Unknown>();
        (table.release)(site);
        FreeLibrary(module);
        println!("Native TAPSite activation OK. No Explorer injection performed.");
    }
    Ok(())
}
