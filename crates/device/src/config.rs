use std::{net::SocketAddr, time::Duration};

/// How to reach the USB service and how long to wait for the iPhone.
///
/// The defaults come from measurements on a real iPhone, described in the README of this crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbConfig {
    /// Where the USB service listens. Without it, the address comes from the
    /// `USBMUXD_SOCKET_ADDRESS` variable or is the usual one of the system.
    pub address: Option<SocketAddr>,
    /// Name that identifies this program to the iPhone.
    pub label: String,
    /// How long to wait for each iPhone when listing them, which happens every few seconds.
    pub detection_timeout: Duration,
    /// Limit for each common request.
    pub request_timeout: Duration,
    /// Limit for asking the iPhone to trust this computer, which includes creating the keys.
    pub pairing_timeout: Duration,
    /// Limit for listing the apps and for measuring the data of a group of them.
    pub apps_timeout: Duration,
    /// Limit for removing one app.
    pub removal_timeout: Duration,
    /// How long to wait for a reply after sending new screens. The iPhone may send none.
    pub write_reply_timeout: Duration,
}

impl Default for UsbConfig {
    fn default() -> Self {
        Self {
            address: None,
            label: "Griddo".into(),
            detection_timeout: Duration::from_secs(3),
            request_timeout: Duration::from_secs(10),
            pairing_timeout: Duration::from_secs(60),
            apps_timeout: Duration::from_secs(60),
            removal_timeout: Duration::from_secs(120),
            write_reply_timeout: Duration::from_secs(2),
        }
    }
}
