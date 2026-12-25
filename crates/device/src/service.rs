//! A service of the iPhone, with a connection that stays open from one request to the next.

use std::{pin::Pin, time::Duration};

use griddo_core::device::DeviceError;
use idevice::{IdeviceError, IdeviceService};
use tokio::sync::{Mutex, MutexGuard};

use crate::{
    error::translate,
    link::{Link, within},
};

/// The answer to one request, on its way.
pub(crate) type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, IdeviceError>> + Send + 'a>>;

/// Requests wait for each other, because the answers come without saying what they answer.
pub(crate) struct Service<S>(Mutex<Option<S>>);

impl<S: IdeviceService> Service<S> {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Asks for something that changes nothing on the iPhone.
    ///
    /// The iPhone closes connections that stay idle. When that happened, the request goes again
    /// through a new one, once.
    pub(crate) async fn read<T>(
        &self,
        link: &Link,
        limit: Duration,
        request: impl for<'a> Fn(&'a mut S) -> Answer<'a, T>,
    ) -> Result<T, DeviceError> {
        let mut kept = self.0.lock().await;
        // Out of its place, the connection is dropped if anything goes wrong from here on,
        // even when the caller gives up. A late answer would be taken for the next one.
        if let Some(mut service) = kept.take() {
            match ask(limit, request(&mut service)).await {
                Ok(answer) => {
                    *kept = Some(service);
                    return Ok(answer);
                }
                Err(DeviceError::Disconnected) => {}
                Err(error) => return Err(error),
            }
        }
        let mut service = link.open().await?;
        let answer = ask(limit, request(&mut service)).await?;
        *kept = Some(service);
        Ok(answer)
    }

    /// Closes the connection and holds back every other request, to change something.
    pub(crate) async fn stop(&self) -> MutexGuard<'_, Option<S>> {
        let mut kept = self.0.lock().await;
        *kept = None;
        kept
    }
}

/// Waits for an answer, but not forever.
pub(crate) async fn ask<T>(
    limit: Duration,
    answer: impl Future<Output = Result<T, IdeviceError>>,
) -> Result<T, DeviceError> {
    within(limit, async { answer.await.map_err(translate) }).await
}
