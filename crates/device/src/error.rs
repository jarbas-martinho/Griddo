//! Turns what the library says into the errors that Griddo knows.

use std::io::ErrorKind;

use griddo_core::device::DeviceError;
use idevice::{
    IdeviceError as Error, afc::errors::AfcError as Afc,
    installation_proxy::InstallationProxyError, usbmuxd::errors::UsbmuxdError as Usb,
};

pub(crate) fn translate(error: Error) -> DeviceError {
    match error {
        // The encryption reports its own failures as if they came from the socket.
        Error::Socket(error) if error.kind() == ErrorKind::InvalidData => {
            DeviceError::UnexpectedReply(error.to_string())
        }
        Error::Socket(_)
        | Error::NoEstablishedConnection
        | Error::SessionInactive
        | Error::DeviceNotFound
        | Error::Usbmuxd(Usb::BadDevice | Usb::ConnectionRefused) => DeviceError::Disconnected,
        Error::DeviceLocked | Error::PasswordProtected => DeviceError::Locked,
        Error::InvalidHostID | Error::PairingDialogResponsePending => DeviceError::NeedsTrust,
        Error::UserDeniedPairing => DeviceError::TrustDenied,
        Error::UnknownErrorType(reason)
        | Error::InternalError(reason)
        | Error::ApplicationVerificationFailed(reason)
        | Error::InstallationProxy(InstallationProxyError::OperationFailed(reason)) => {
            DeviceError::Refused(reason)
        }
        Error::GetProhibited | Error::ServiceNotFound => DeviceError::Refused(error.to_string()),
        // The library uses the same type for what it could not understand.
        Error::Afc(Afc::InvalidMagic | Afc::UnknownOpcode | Afc::MissingAttribute) => {
            DeviceError::UnexpectedReply(error.to_string())
        }
        Error::Afc(reason) => DeviceError::Refused(reason.to_string()),
        other => DeviceError::UnexpectedReply(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use pretty_assertions::assert_eq;

    use super::*;

    fn refused(reason: &str) -> DeviceError {
        DeviceError::Refused(reason.into())
    }

    #[test]
    fn a_broken_connection_means_that_the_iphone_left() {
        for error in [
            Error::Socket(io::ErrorKind::ConnectionReset.into()),
            Error::Socket(io::ErrorKind::UnexpectedEof.into()),
            Error::NoEstablishedConnection,
            Error::SessionInactive,
            Error::DeviceNotFound,
            Error::Usbmuxd(Usb::BadDevice),
            Error::Usbmuxd(Usb::ConnectionRefused),
        ] {
            assert_eq!(translate(error), DeviceError::Disconnected);
        }
    }

    #[test]
    fn a_failure_of_the_encryption_is_not_taken_for_a_loose_cable() {
        let error = io::Error::new(io::ErrorKind::InvalidData, "fatal alert");

        assert_eq!(
            translate(Error::Socket(error)),
            DeviceError::UnexpectedReply("fatal alert".into())
        );
    }

    #[test]
    fn says_what_the_person_has_to_do_on_the_iphone() {
        for (error, expected) in [
            (Error::DeviceLocked, DeviceError::Locked),
            (Error::PasswordProtected, DeviceError::Locked),
            (Error::InvalidHostID, DeviceError::NeedsTrust),
            (Error::PairingDialogResponsePending, DeviceError::NeedsTrust),
            (Error::UserDeniedPairing, DeviceError::TrustDenied),
        ] {
            assert_eq!(translate(error), expected);
        }
    }

    #[test]
    fn keeps_the_reason_of_a_refusal() {
        for (error, reason) in [
            (Error::UnknownErrorType("Why".into()), "Why"),
            (Error::InternalError("Why".into()), "Why"),
            (Error::ApplicationVerificationFailed("Why".into()), "Why"),
            (
                Error::InstallationProxy(InstallationProxyError::OperationFailed("Why".into())),
                "Why",
            ),
            (Error::Afc(Afc::PermDenied), "Permission denied"),
            (Error::GetProhibited, "this request was prohibited"),
            (Error::ServiceNotFound, "service not found"),
        ] {
            assert_eq!(translate(error), refused(reason));
        }
    }

    #[test]
    fn anything_else_is_an_unexpected_reply() {
        assert_eq!(
            translate(Error::NotEnoughBytes(1, 4)),
            DeviceError::UnexpectedReply("not enough bytes, expected 4, got 1".into())
        );
    }
}
