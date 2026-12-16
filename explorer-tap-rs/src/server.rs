//! Explorer-side state. All XAML objects stay on the callback/UI thread.
use crate::{
    abi::TaskbarBrush,
    com::E_FAIL,
    transport::{self, Request},
    visual_tree::Change,
    xaml::{self, Shape},
    xaml_diagnostics::XamlDiagnostics,
};
use std::{cell::RefCell, collections::HashMap, ptr};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, WPARAM,
    },
    System::{
        DataExchange::COPYDATASTRUCT,
        LibraryLoader::GetModuleHandleW,
        Threading::{
            GetCurrentProcessId, OpenProcess, RegisterWaitForSingleObject, UnregisterWaitEx,
            WaitForSingleObject, PROCESS_SYNCHRONIZE, WT_EXECUTEONLYONCE,
        },
    },
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

struct Frame {
    root: crate::com::ComPtr,
    window: HWND,
    background: Option<Shape>,
    border: Option<Shape>,
}
impl Frame {
    fn restore(&self) -> Result<(), i32> {
        if let Some(shape) = &self.background {
            shape.restore()?;
        }
        if let Some(shape) = &self.border {
            shape.restore()?;
        }
        Ok(())
    }
}
const CONTROLLER_EXITED: u32 = WM_APP + 0x51;
struct Watch {
    process: HANDLE,
    wait: HANDLE,
    context: *mut HWND,
}
impl Watch {
    unsafe fn new(pid: u32, window: HWND) -> Result<Self, i32> {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return Err(last_error());
        }
        let context = Box::into_raw(Box::new(window));
        let mut wait = ptr::null_mut();
        if RegisterWaitForSingleObject(
            &mut wait,
            process,
            Some(controller_exited),
            context.cast(),
            u32::MAX,
            WT_EXECUTEONLYONCE,
        ) == 0
        {
            let hr = last_error();
            drop(Box::from_raw(context));
            CloseHandle(process);
            return Err(hr);
        }
        Ok(Self {
            process,
            wait,
            context,
        })
    }
}
unsafe extern "system" fn controller_exited(context: *mut std::ffi::c_void, _: u8) {
    // Do not touch any XAML/COM object on this thread-pool callback.
    PostMessageW(*context.cast::<HWND>(), CONTROLLER_EXITED, 0, 0);
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            // Wait for the raw context to stop being used before freeing it.
            UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE);
            drop(Box::from_raw(self.context));
            CloseHandle(self.process);
        }
    }
}
struct State {
    window: HWND,
    diagnostics: XamlDiagnostics,
    parents: HashMap<u64, u64>,
    sources: HashMap<u64, crate::com::ComPtr>,
    frames: HashMap<u64, Frame>,
    watch: Option<Watch>,
    owner_pid: u32,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

/// Collects every handle in the subtree rooted at `handle`, using the tracked
/// child -> parent map. The root is always included; cycles cannot loop forever.
fn subtree(parents: &HashMap<u64, u64>, handle: u64) -> Vec<u64> {
    let mut pending = vec![handle];
    let mut visited = std::collections::HashSet::new();
    visited.insert(handle);
    let mut index = 0;
    while index < pending.len() {
        let parent = pending[index];
        index += 1;
        for (&child, &owner) in parents {
            if owner == parent && visited.insert(child) {
                pending.push(child);
            }
        }
    }
    pending
}

pub(crate) fn change(diagnostics: &XamlDiagnostics, event: Change) -> i32 {
    let result = STATE.with(|cell| {
        let mut state = cell.try_borrow_mut().map_err(|_| 0x8000000eu32 as i32)?;
        if state.is_none() {
            *state = Some(State::new(diagnostics.clone())?);
        }
        state.as_mut().unwrap().changed(event)
    });
    result.err().unwrap_or(0)
}

impl State {
    fn new(diagnostics: XamlDiagnostics) -> Result<Self, i32> {
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class_name: Vec<u16> = transport::SERVER_CLASS
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != 1410 {
                return Err(last_error());
            }
            // An invisible top-level window is discoverable by EnumWindows,
            // unlike HWND_MESSAGE, and dispatches on this exact XAML thread.
            let window = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            if window.is_null() {
                return Err(last_error());
            }
            Ok(Self {
                window,
                diagnostics,
                parents: HashMap::new(),
                sources: HashMap::new(),
                frames: HashMap::new(),
                watch: None,
                owner_pid: 0,
            })
        }
    }
    fn changed(&mut self, event: Change) -> Result<(), i32> {
        match event {
            Change::Add {
                relation,
                handle,
                type_name,
                name,
            } => {
                self.parents.insert(handle, relation.parent);
                match type_name.as_str() {
                    "Windows.UI.Xaml.Hosting.DesktopWindowXamlSource" => {
                        self.sources
                            .insert(handle, self.diagnostics.object_for_handle(handle)?);
                    }
                    "Taskbar.TaskbarFrame" => {
                        let object = self.diagnostics.object_for_handle(handle)?;
                        let root = xaml::root_content(&object)?;
                        self.frames.insert(
                            handle,
                            Frame {
                                root,
                                window: ptr::null_mut(),
                                background: None,
                                border: None,
                            },
                        );
                    }
                    "Windows.UI.Xaml.Shapes.Rectangle"
                        if name == "BackgroundFill" || name == "BackgroundStroke" =>
                    {
                        let mut ancestor = relation.parent;
                        let mut frame_id = None;
                        for _ in 0..256 {
                            if self.frames.contains_key(&ancestor) {
                                frame_id = Some(ancestor);
                                break;
                            }
                            let Some(parent) = self.parents.get(&ancestor) else {
                                break;
                            };
                            if *parent == ancestor {
                                break;
                            }
                            ancestor = *parent;
                        }
                        if let Some(frame_id) = frame_id {
                            let object = self.diagnostics.object_for_handle(handle)?;
                            let shape = Shape::new(&object)?;
                            let frame = self.frames.get_mut(&frame_id).unwrap();
                            if name == "BackgroundFill" {
                                frame.background = Some(shape);
                            } else {
                                frame.border = Some(shape);
                            }
                        }
                    }
                    _ => {}
                }
                for frame in self
                    .frames
                    .values_mut()
                    .filter(|frame| frame.window.is_null())
                {
                    for source in self.sources.values() {
                        if let Ok(content) = xaml::source_content(source) {
                            if content.as_raw() == frame.root.as_raw() {
                                let host = xaml::source_window(source)?;
                                frame.window = unsafe { GetAncestor(host, GA_ROOT) };
                                break;
                            }
                        }
                    }
                }
            }
            Change::Remove { handle } => {
                // XAML removes an entire subtree at once (taskbar host, frame,
                // shapes). Drop every tracked descendant too, otherwise their
                // `parents`/`sources` entries survive and accumulate each time
                // Explorer recreates the taskbar.
                for id in subtree(&self.parents, handle) {
                    if let Some(frame) = self.frames.remove(&id) {
                        let _ = frame.restore();
                    }
                    self.parents.remove(&id);
                    self.sources.remove(&id);
                }
            }
        }
        Ok(())
    }
    fn restore(&self) -> Result<(), i32> {
        for frame in self.frames.values() {
            frame.restore()?;
        }
        Ok(())
    }
    fn request(&mut self, request: Request) -> Result<(), i32> {
        if request.version != 1 || request.reserved != 0 {
            return Err(0x80070057u32 as i32);
        }
        match request.operation {
            transport::PROBE => return Ok(()),
            transport::RESTORE => return self.restore(),
            transport::WATCH => unsafe {
                if self.owner_pid == request.value && self.watch.is_some() {
                    return Ok(());
                }
                if self.watch.is_some() {
                    // Permit a new controller only after the previous one exits.
                    if WaitForSingleObject(self.watch.as_ref().unwrap().process, 0) != 0 {
                        return Err(0x8000000eu32 as i32);
                    }
                    self.restore()?;
                    self.watch = None;
                }
                self.watch = Some(Watch::new(request.value, self.window)?);
                self.owner_pid = request.value;
                return Ok(());
            },
            _ => {}
        }
        let window = request.taskbar as usize as HWND;
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
        }
        if pid != unsafe { GetCurrentProcessId() } {
            return Err(0x80070057u32 as i32);
        }
        let frame = self
            .frames
            .values_mut()
            .find(|f| f.window == window)
            .ok_or(0x8000000au32 as i32)?;
        match request.operation {
            transport::NORMAL => frame.background.as_ref().map_or(Ok(()), Shape::restore),
            transport::SET => {
                let kind = TaskbarBrush::try_from(request.value as i32)
                    .map_err(|_| 0x80070057u32 as i32)?;
                let brush = xaml::brush(kind, request.color)?;
                frame
                    .background
                    .as_mut()
                    .ok_or(0x8000000au32 as i32)?
                    .fill(&brush)?;
                unsafe {
                    if SetWindowSubclass(window, Some(taskbar_proc), transport::MAGIC, 0) == 0 {
                        return Err(E_FAIL);
                    }
                }
                Ok(())
            }
            transport::BORDER => {
                let shape = frame.border.as_mut().ok_or(0x8000000au32 as i32)?;
                if request.value != 0 {
                    shape.restore()
                } else {
                    shape.fill(&xaml::brush(TaskbarBrush::SolidColor, 0)?)
                }
            }
            transport::BLUR => {
                frame
                    .background
                    .as_mut()
                    .ok_or(0x8000000au32 as i32)?
                    .blur(request.amount, request.color)?;
                unsafe {
                    if SetWindowSubclass(window, Some(taskbar_proc), transport::MAGIC, 0) == 0 {
                        return Err(E_FAIL);
                    }
                }
                Ok(())
            }
            _ => Err(0x80070057u32 as i32),
        }
    }
}
unsafe fn last_error() -> i32 {
    (0x80070000 | (GetLastError() & 0xffff)) as i32
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let result = std::panic::catch_unwind(|| match message {
        WM_COPYDATA => {
            if l == 0 {
                return 0x80070057u32 as i32 as isize;
            }
            let data = &*(l as *const COPYDATASTRUCT);
            if data.dwData != transport::MAGIC
                || data.cbData as usize != std::mem::size_of::<Request>()
                || data.lpData.is_null()
            {
                return 0x80070057u32 as i32 as isize;
            }
            let request = ptr::read_unaligned(data.lpData.cast::<Request>());
            STATE.with(|cell| {
                let Ok(mut state) = cell.try_borrow_mut() else {
                    return 0x8000000eu32 as i32 as isize;
                };
                state
                    .as_mut()
                    .ok_or(E_FAIL)
                    .and_then(|s| s.request(request))
                    .err()
                    .unwrap_or(0) as isize
            })
        }
        CONTROLLER_EXITED => {
            STATE.with(|cell| {
                if let Ok(mut state) = cell.try_borrow_mut() {
                    if let Some(state) = state.as_mut() {
                        if state
                            .watch
                            .as_ref()
                            .is_some_and(|p| WaitForSingleObject(p.process, 0) == 0)
                        {
                            let _ = state.restore();
                            state.watch = None;
                            state.owner_pid = 0;
                        }
                    }
                }
            });
            0
        }
        _ => DefWindowProcW(window, message, w, l),
    });
    result.unwrap_or(E_FAIL as isize)
}
unsafe extern "system" fn taskbar_proc(
    window: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // Keep the host transparent. Painting BLACK_BRUSH here creates visible
    // black flashes/blocks behind the XAML surface on some Windows builds.
    DefSubclassProc(window, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::subtree;
    use std::collections::HashMap;

    #[test]
    fn subtree_includes_root_and_all_descendants() {
        // 1 -> 2 -> {3, 4}; 5 is unrelated; 6 -> 6 is a self-cycle.
        let parents = HashMap::from([(2, 1), (3, 2), (4, 2), (5, 9), (6, 6)]);
        let mut ids = subtree(&parents, 1);
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2, 3, 4]);
    }

    #[test]
    fn subtree_tolerates_a_missing_root_and_cycles() {
        let parents = HashMap::from([(6, 6)]);
        assert_eq!(subtree(&parents, 42), vec![42]);
        assert_eq!(subtree(&parents, 6), vec![6]);
    }
}
