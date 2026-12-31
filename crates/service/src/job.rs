//! Something that takes long with the open iPhone, while everything else goes on.

use std::sync::atomic::{AtomicU64, Ordering};

use griddo_core::stop::Stop;
use tokio::sync::{Mutex, MutexGuard};

use crate::failure::ServiceError;

/// One at a time, and none goes on after the iPhone is changed for another.
#[derive(Debug, Default)]
pub(crate) struct Job {
    turn: Mutex<()>,
    pub(crate) stop: Stop,
    /// How many times the iPhone changed.
    iphone: AtomicU64,
}

/// The time of one job. Another one starts after it is dropped.
#[derive(Debug)]
pub(crate) struct Turn<'a> {
    job: &'a Job,
    iphone: u64,
    _turn: MutexGuard<'a, ()>,
}

impl Job {
    /// Starts a job. It has to come before asking for the iPhone, so that a change in between is
    /// noticed.
    pub(crate) async fn begin(&self) -> Result<Turn<'_>, ServiceError> {
        let turn = match self.turn.try_lock() {
            Ok(turn) => turn,
            // The last one is only putting its things away.
            Err(_) if self.stop.is_asked() => self.turn.lock().await,
            Err(_) => return Err(ServiceError::Busy),
        };
        let iphone = self.now();
        self.stop.begin();
        Ok(Turn {
            job: self,
            iphone,
            _turn: turn,
        })
    }

    /// Ends what is going on, since it is about an iPhone that nobody has open any more.
    pub(crate) fn leave(&self) {
        self.iphone.fetch_add(1, Ordering::SeqCst);
        self.stop.ask();
    }

    /// Tells one open iPhone from the next.
    pub(crate) fn now(&self) -> u64 {
        self.iphone.load(Ordering::SeqCst)
    }
}

impl Turn<'_> {
    /// Whether the iPhone of the start is still the open one.
    pub(crate) fn is_current(&self) -> bool {
        self.job.now() == self.iphone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_at_a_time_until_somebody_asks_to_stop() {
        let job = Job::default();
        let first = job.begin().await.unwrap();
        assert!(matches!(job.begin().await, Err(ServiceError::Busy)));
        job.leave();
        assert!(!first.is_current());
        let (second, ()) = tokio::join!(job.begin(), async { drop(first) });
        assert!(second.unwrap().is_current());
        assert!(!job.stop.is_asked());
    }
}
