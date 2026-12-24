//! Proof that a change to the iPhone was checked and approved.
//!
//! These types cannot be created outside the core. A device implementation receives them by
//! value, so the code that talks to the iPhone cannot be asked to write or remove anything
//! that skipped the checks or the person's approval, and cannot do it twice.

use crate::raw::RawIconState;

/// A home screen that passed every check and that the person approved.
#[derive(Debug)]
#[must_use = "an approved write does nothing until it is sent to the iPhone"]
pub struct ApprovedWrite {
    state: RawIconState,
}

impl ApprovedWrite {
    #[cfg_attr(not(any(test, feature = "test-support")), expect(dead_code))]
    pub(crate) fn new(state: RawIconState) -> Self {
        Self { state }
    }

    /// Skips the approval. Only for tests of crates that implement the device contract.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_tests(state: RawIconState) -> Self {
        Self::new(state)
    }

    /// The home screen to send.
    pub fn state(&self) -> &RawIconState {
        &self.state
    }

    pub fn into_state(self) -> RawIconState {
        self.state
    }
}

/// One app that the person chose to remove, knowing that its data goes with it.
#[derive(Debug)]
#[must_use = "an approved removal does nothing until it is sent to the iPhone"]
pub struct ApprovedRemoval {
    bundle_id: String,
}

impl ApprovedRemoval {
    #[cfg_attr(not(any(test, feature = "test-support")), expect(dead_code))]
    pub(crate) fn new(bundle_id: impl Into<String>) -> Self {
        Self {
            bundle_id: bundle_id.into(),
        }
    }

    /// Skips the approval. Only for tests of crates that implement the device contract.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_tests(bundle_id: impl Into<String>) -> Self {
        Self::new(bundle_id)
    }

    /// Bundle id of the app to remove.
    pub fn bundle_id(&self) -> &str {
        &self.bundle_id
    }
}
