use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// The way to give up on something that takes long, from outside of it.
#[derive(Debug, Default)]
pub struct Stop {
    asked: AtomicBool,
    bell: Notify,
}

impl Stop {
    /// Starts again, for what comes next.
    pub fn begin(&self) {
        self.asked.store(false, Ordering::SeqCst);
    }

    pub fn ask(&self) {
        self.asked.store(true, Ordering::SeqCst);
        self.bell.notify_waiters();
    }

    pub fn is_asked(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
    }

    /// Waits for some work, or gives `None` as soon as somebody asks to stop.
    pub async fn or<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let bell = self.bell.notified();
        tokio::pin!(bell);
        // From here on no ring is lost, even one that comes before the wait.
        bell.as_mut().enable();
        if self.is_asked() {
            return None;
        }
        tokio::select! {
            done = work => Some(done),
            () = bell => None,
        }
    }
}
