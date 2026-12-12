//! Rust port foundation for ExplorerTAP 2026.4.
//!
//! This crate deliberately is not used by the application yet. The official
//! GPLv3 DLL remains the production backend until the injection and XAML
//! visual-tree implementation has parity.

#![cfg(windows)]

mod abi;

pub use abi::{
    AppearanceService, AppearanceServiceVtable, InjectExplorerTap, ITaskbarAppearanceService,
    IVersionedApi, TASKBAR_APPEARANCE_SERVICE_IID, VERSIONED_API_IID,
};

/// ExplorerTAP's public API version used by the controller.
pub const TAP_API_VERSION: u32 = 2026;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_iid_matches_controller_contract() {
        assert_eq!(TASKBAR_APPEARANCE_SERVICE_IID.data1, 0x5bcf9150);
        assert_eq!(VERSIONED_API_IID.data1, 0x7439a25f);
    }
}
