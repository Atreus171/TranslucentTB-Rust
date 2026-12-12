//! Visual-tree registration state, independent of COM and XAML objects.
//! Frame handles are supplied by XAML Diagnostics, not HWNDs.
#![allow(dead_code)]

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    Background,
    Border,
}

#[derive(Default, Debug)]
pub(crate) struct Taskbar {
    pub(crate) host_window: isize,
    pub(crate) background: Option<u64>,
    pub(crate) border: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Taskbars {
    frames: HashMap<u64, Taskbar>,
}

impl Taskbars {
    pub(crate) fn register(&mut self, frame: u64, host_window: isize) {
        self.frames.insert(
            frame,
            Taskbar {
                host_window,
                ..Taskbar::default()
            },
        );
    }

    pub(crate) fn register_element(&mut self, frame: u64, element: Element, handle: u64) -> bool {
        let Some(taskbar) = self.frames.get_mut(&frame) else {
            return false;
        };
        match element {
            Element::Background => taskbar.background = Some(handle),
            Element::Border => taskbar.border = Some(handle),
        }
        true
    }

    pub(crate) fn unregister(&mut self, frame: u64) -> Option<Taskbar> {
        self.frames.remove(&frame)
    }

    pub(crate) fn get(&self, frame: u64) -> Option<&Taskbar> {
        self.frames.get(&frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_is_isolated_per_frame() {
        let mut bars = Taskbars::default();
        bars.register(1, 100);
        bars.register(2, 200);
        assert!(bars.register_element(1, Element::Background, 11));
        assert!(bars.register_element(2, Element::Border, 22));
        assert_eq!(bars.get(1).unwrap().background, Some(11));
        assert_eq!(bars.get(1).unwrap().border, None);
        assert_eq!(bars.get(2).unwrap().border, Some(22));
        assert_eq!(bars.get(2).unwrap().host_window, 200);
        assert!(!bars.register_element(3, Element::Border, 33));
        assert!(bars.unregister(1).is_some());
        assert!(bars.get(1).is_none());
        assert!(bars.get(2).is_some());
    }

    #[test]
    fn registering_a_frame_again_clears_old_elements() {
        let mut bars = Taskbars::default();
        bars.register(1, 100);
        bars.register_element(1, Element::Background, 11);
        bars.register(1, 101);
        assert_eq!(bars.get(1).unwrap().host_window, 101);
        assert_eq!(bars.get(1).unwrap().background, None);
    }
}
