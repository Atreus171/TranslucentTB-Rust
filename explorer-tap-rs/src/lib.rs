//! Experimental Rust implementation of the controller-facing ExplorerTAP ABI.
//!
//! Exports a hook bootstrap, TAPSite class factory and a local COM proxy.
//! XAML calls are dispatched to the Explorer UI thread through fixed-size IPC.
//! The official DLL remains the application's default backend. This crate has
//! native isolated-host tests but is not end-to-end validated in Explorer.

#![cfg(windows)]

mod abi;
mod color;
mod com;
mod composition_brush;
mod diagnostics;
mod effects;
mod injection;
mod server;
mod service;
mod site;
mod taskbars;
mod transport;
mod visual_tree;
mod xaml;
mod xaml_diagnostics;

pub use abi::{
    AppearanceService, AppearanceServiceVtable, ITaskbarAppearanceService, IVersionedApi,
    InjectExplorerTap, TaskbarBrush, TASKBAR_APPEARANCE_SERVICE_IID, VERSIONED_API_IID,
};

/// ExplorerTAP's public API version used by the controller.
pub const TAP_API_VERSION: u32 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_iid_matches_controller_contract() {
        assert_eq!(TASKBAR_APPEARANCE_SERVICE_IID.data1, 0x5bcf9150);
        assert_eq!(VERSIONED_API_IID.data1, 0x7439a25f);
        assert_eq!(TAP_API_VERSION, 4);
    }
}
