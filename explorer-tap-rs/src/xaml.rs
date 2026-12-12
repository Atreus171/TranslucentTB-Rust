//! Small, typed projections of SDK XAML interfaces omitted by windows-sys.
use crate::{
    abi::TaskbarBrush,
    color::Color,
    com::{check, guid, method, ComPtr, IID_IUNKNOWN},
};
use std::{ffi::c_void, ptr};
use windows_sys::{core::GUID, Win32::Foundation::HWND};

const SHAPE: GUID = guid(0x786f2b75_9aa0_454d_ae06_a2466e37c832);
const BRUSH: GUID = guid(0x8806a321_1e06_422c_a1cc_01696559e021);
const SOLID_FACTORY: GUID = guid(0xd935ce0c_86f5_4da6_8a27_b1619ef7f92b);
const ACRYLIC_FACTORY: GUID = guid(0x81a32568_f6cc_4013_8363_928ae23b7a61);
const ACRYLIC: GUID = guid(0x79bbcf4e_cd66_4f1b_a8b6_cd6d2977c18d);
const ELEMENT10: GUID = guid(0xd531c629_ad2c_5f6b_adcf_fb87287d18d7);
const ROOT: GUID = guid(0x34b50756_1696_5b6d_8e9b_c71464ccad5a);
const SOURCE: GUID = guid(0xd585bfe1_00ff_51be_ba1d_a1329956ea0a);
const NATIVE_SOURCE: GUID = guid(0x3cbcf1bf_2f76_4e9c_96ab_e84b37972554);

#[link(name = "runtimeobject")]
unsafe extern "system" {
    fn WindowsCreateString(text: *const u16, len: u32, result: *mut *mut c_void) -> i32;
    fn WindowsDeleteString(value: *mut c_void) -> i32;
    fn RoGetActivationFactory(name: *mut c_void, iid: *const GUID, value: *mut *mut c_void) -> i32;
}

pub(crate) fn factory(name: &str, iid: &GUID) -> Result<ComPtr, i32> {
    let text: Vec<u16> = name.encode_utf16().collect();
    let mut string = ptr::null_mut();
    let mut object = ptr::null_mut();
    unsafe {
        check(WindowsCreateString(
            text.as_ptr(),
            text.len() as u32,
            &mut string,
        ))?;
        let hr = RoGetActivationFactory(string, iid, &mut object);
        WindowsDeleteString(string);
        check(hr)?;
        ComPtr::from_owned(object)
    }
}

unsafe fn get_object(object: &ComPtr, slot: usize) -> Result<Option<ComPtr>, i32> {
    let get: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = method(object, slot);
    let mut value = ptr::null_mut();
    check(get(object.as_raw(), &mut value))?;
    if value.is_null() {
        Ok(None)
    } else {
        Ok(Some(ComPtr::from_owned(value)?))
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UiColor {
    a: u8,
    r: u8,
    g: u8,
    b: u8,
}
impl From<Color> for UiColor {
    fn from(c: Color) -> Self {
        Self {
            a: c.a,
            r: c.r,
            g: c.g,
            b: c.b,
        }
    }
}

pub(crate) fn brush(kind: TaskbarBrush, abgr: u32) -> Result<ComPtr, i32> {
    let color = UiColor::from(Color::from_abgr(abgr));
    unsafe {
        let object = match kind {
            TaskbarBrush::SolidColor => {
                let f = factory("Windows.UI.Xaml.Media.SolidColorBrush", &SOLID_FACTORY)?;
                let create: unsafe extern "system" fn(
                    *mut c_void,
                    UiColor,
                    *mut *mut c_void,
                ) -> i32 = method(&f, 6);
                let mut value = ptr::null_mut();
                check(create(f.as_raw(), color, &mut value))?;
                ComPtr::from_owned(value)?
            }
            TaskbarBrush::Acrylic => {
                let f = factory("Windows.UI.Xaml.Media.AcrylicBrush", &ACRYLIC_FACTORY)?;
                let create: unsafe extern "system" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut *mut c_void,
                    *mut *mut c_void,
                ) -> i32 = method(&f, 6);
                let mut inner = ptr::null_mut();
                let mut value = ptr::null_mut();
                let hr = create(f.as_raw(), ptr::null_mut(), &mut inner, &mut value);
                let _inner = if inner.is_null() {
                    None
                } else {
                    Some(ComPtr::from_owned(inner)?)
                };
                check(hr)?;
                let object = ComPtr::from_owned(value)?.query(&ACRYLIC)?;
                let source: unsafe extern "system" fn(*mut c_void, i32) -> i32 = method(&object, 7);
                check(source(object.as_raw(), 1))?; // Backdrop, not HostBackdrop
                let tint: unsafe extern "system" fn(*mut c_void, UiColor) -> i32 =
                    method(&object, 9);
                check(tint(object.as_raw(), color))?;
                object
            }
        };
        object.query(&BRUSH)
    }
}

pub(crate) struct Shape {
    object: ComPtr,
    original: Option<ComPtr>,
}
impl Shape {
    pub(crate) fn new(object: &ComPtr) -> Result<Self, i32> {
        let object = object.query(&SHAPE)?;
        let original = unsafe { get_object(&object, 6)? };
        Ok(Self { object, original })
    }
    pub(crate) fn fill(&mut self, brush: &ComPtr) -> Result<(), i32> {
        // Some taskbar shapes are delivered before their system Fill exists.
        // Capture it before modifying anything; never lose the restore brush.
        if self.original.is_none() {
            self.original = unsafe { get_object(&self.object, 6)? };
        }
        if self.original.is_none() {
            return Err(0x8000000au32 as i32);
        } // E_PENDING
        self.put(brush)
    }
    fn put(&self, brush: &ComPtr) -> Result<(), i32> {
        unsafe {
            let put: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
                method(&self.object, 7);
            check(put(self.object.as_raw(), brush.as_raw()))
        }
    }
    pub(crate) fn restore(&self) -> Result<(), i32> {
        if let Some(brush) = &self.original {
            self.put(brush)?;
        }
        Ok(())
    }

    pub(crate) fn blur(&mut self, amount: f32, abgr: u32) -> Result<(), i32> {
        use windows::{
            core::Interface,
            UI::Composition::{CompositionBrush, Visual},
        };
        let preview = factory(
            "Windows.UI.Xaml.Hosting.ElementCompositionPreview",
            &guid(0x08c92b38_ec99_4c55_bc85_a1c180b27646),
        )?;
        let ui = self
            .object
            .query(&guid(0x676d0be9_b65c_41c6_ba40_58cf87f201c1))?;
        let mut visual = ptr::null_mut();
        unsafe {
            let get: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32 =
                method(&preview, 6);
            check(get(preview.as_raw(), ui.as_raw(), &mut visual))?;
        }
        let visual = unsafe { ComPtr::from_owned(visual)? };
        let visual = unsafe { Visual::from_raw(visual.into_raw()) };
        let compositor = visual.Compositor().map_err(|e| e.code().0)?;
        let effect = crate::effects::blur_brush(
            &compositor,
            amount,
            Color::from_abgr(abgr).as_normalized_rgba(),
        )
        .map_err(|e| e.code().0)?;
        let composition: CompositionBrush = effect.cast().map_err(|e| e.code().0)?;
        let composition = unsafe { ComPtr::from_owned(composition.into_raw())? };
        self.fill(&crate::composition_brush::create(composition)?)
    }
}

pub(crate) fn root_content(element: &ComPtr) -> Result<ComPtr, i32> {
    let element = element.query(&ELEMENT10)?;
    let root = unsafe { get_object(&element, 8)? }.ok_or(0x8000000au32 as i32)?;
    let root = root.query(&ROOT)?;
    let content = unsafe { get_object(&root, 6)? }.ok_or(0x8000000au32 as i32)?;
    content.query(&IID_IUNKNOWN)
}
pub(crate) fn source_content(source: &ComPtr) -> Result<ComPtr, i32> {
    let source = source.query(&SOURCE)?;
    let content = unsafe { get_object(&source, 6)? }.ok_or(0x8000000au32 as i32)?;
    content.query(&IID_IUNKNOWN)
}
pub(crate) fn source_window(source: &ComPtr) -> Result<HWND, i32> {
    let native = source.query(&NATIVE_SOURCE)?;
    let mut window = ptr::null_mut();
    unsafe {
        // IDesktopWindowXamlSourceNative: IUnknown, AttachToWindow, get_WindowHandle.
        let get: unsafe extern "system" fn(*mut c_void, *mut HWND) -> i32 = method(&native, 4);
        check(get(native.as_raw(), &mut window))?;
    }
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only touches this test process, never Explorer or the taskbar.
    #[test]
    #[ignore = "Requires an interactive Windows session with XAML Islands support"]
    fn native_xaml_brushes_and_composition_graph() {
        use windows_sys::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
        };
        unsafe {
            check(CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32)).unwrap();
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    unsafe {
                        CoUninitialize();
                    }
                }
            }
            let _apartment = Apartment;
            let manager_factory = factory(
                "Windows.UI.Xaml.Hosting.WindowsXamlManager",
                &guid(0x28258a12_7d82_505b_b210_712b04a58882),
            )
            .unwrap_or_else(|hr| panic!("WindowsXamlManager factory: 0x{:08X}", hr as u32));
            let initialize: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                method(&manager_factory, 6);
            let mut manager = ptr::null_mut();
            check(initialize(manager_factory.as_raw(), &mut manager)).unwrap_or_else(|hr| {
                panic!("WindowsXamlManager initialization: 0x{:08X}", hr as u32)
            });
            let _manager = ComPtr::from_owned(manager).unwrap();
            let solid = brush(TaskbarBrush::SolidColor, 0xff0033ff)
                .unwrap_or_else(|hr| panic!("SolidColorBrush: 0x{:08X}", hr as u32));
            let acrylic = brush(TaskbarBrush::Acrylic, 0x66000000)
                .unwrap_or_else(|hr| panic!("AcrylicBrush: 0x{:08X}", hr as u32));
            let rectangle_factory = factory(
                "Windows.UI.Xaml.Shapes.Rectangle",
                &guid(0x00000035_0000_0000_c000_000000000046),
            )
            .unwrap();
            let rectangle = get_object(&rectangle_factory, 6).unwrap().unwrap();
            // Put the shape in a real, isolated XAML island so GetElementVisual
            // returns a compositor-backed visual rather than null.
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let host = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                windows_sys::core::w!("Rust TAP native test"),
                WS_OVERLAPPEDWINDOW,
                -32000,
                -32000,
                64,
                64,
                ptr::null_mut(),
                ptr::null_mut(),
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null()),
                ptr::null(),
            );
            assert!(!host.is_null());
            struct Host(HWND);
            impl Drop for Host {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                    }
                }
            }
            let _host = Host(host);
            let source_factory = factory(
                "Windows.UI.Xaml.Hosting.DesktopWindowXamlSource",
                &guid(0x5cd61dc0_2561_56e1_8e75_6e44173805e3),
            )
            .unwrap();
            let create: unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                *mut *mut c_void,
                *mut *mut c_void,
            ) -> i32 = method(&source_factory, 6);
            let mut inner = ptr::null_mut();
            let mut source = ptr::null_mut();
            check(create(
                source_factory.as_raw(),
                ptr::null_mut(),
                &mut inner,
                &mut source,
            ))
            .unwrap();
            let _inner = ComPtr::from_owned(inner).ok();
            let source = ComPtr::from_owned(source).unwrap();
            let native = source.query(&NATIVE_SOURCE).unwrap();
            let attach: unsafe extern "system" fn(*mut c_void, HWND) -> i32 = method(&native, 3);
            check(attach(native.as_raw(), host)).unwrap();
            let content = rectangle
                .query(&guid(0x676d0be9_b65c_41c6_ba40_58cf87f201c1))
                .unwrap();
            let source = source.query(&SOURCE).unwrap();
            let set_content: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
                method(&source, 7);
            check(set_content(source.as_raw(), content.as_raw())).unwrap();
            assert_ne!(
                SetWindowPos(
                    source_window(&source).unwrap(),
                    ptr::null_mut(),
                    0,
                    0,
                    64,
                    64,
                    SWP_NOZORDER | SWP_SHOWWINDOW
                ),
                0
            );
            ShowWindow(host, SW_SHOWNOACTIVATE);
            let mut message = std::mem::zeroed();
            while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            assert_eq!(
                root_content(&rectangle).unwrap().as_raw(),
                source_content(&source).unwrap().as_raw()
            );
            let shape = rectangle.query(&SHAPE).unwrap();
            let put: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 = method(&shape, 7);
            check(put(shape.as_raw(), solid.as_raw())).unwrap();
            let mut shape = Shape::new(&rectangle).unwrap();
            shape.fill(&acrylic).unwrap();
            shape
                .blur(20.0, 0x40000000)
                .unwrap_or_else(|hr| panic!("XAML blur brush: 0x{:08X}", hr as u32));
            shape.restore().unwrap();
            let restored = get_object(&shape.object, 6)
                .unwrap()
                .unwrap()
                .query(&IID_IUNKNOWN)
                .unwrap();
            assert_eq!(
                restored.as_raw(),
                solid.query(&IID_IUNKNOWN).unwrap().as_raw()
            );
            let compositor = windows::UI::Composition::Compositor::new().unwrap();
            crate::effects::blur_brush(&compositor, 20.0, [0.0, 0.0, 0.0, 0.25])
                .unwrap_or_else(|e| panic!("Blur graph: {e}"));

            if let Some(dll) = std::env::var_os("RUST_TAP_TEST_DLL") {
                // Load the TAP into THIS isolated XAML host, never Explorer.
                // Keep pumping its STA while diagnostics invokes SetSite.
                let dll = std::fs::canonicalize(dll).unwrap();
                let initialize = std::thread::spawn(move || {
                    crate::diagnostics::initialize_current_process(&dll)
                });
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
                while !initialize.is_finished() {
                    while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Isolated diagnostics timed out"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                initialize
                    .join()
                    .unwrap()
                    .unwrap_or_else(|hr| panic!("Isolated diagnostics: 0x{:08X}", hr as u32));
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                let pid = windows_sys::Win32::System::Threading::GetCurrentProcessId();
                while crate::transport::servers(pid).is_empty()
                    && std::time::Instant::now() < deadline
                {
                    while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                crate::transport::broadcast(
                    pid,
                    &crate::transport::Request::new(crate::transport::PROBE, ptr::null_mut()),
                )
                .unwrap_or_else(|hr| panic!("Isolated TAP transport: 0x{:08X}", hr as u32));
            }
        }
    }
}
