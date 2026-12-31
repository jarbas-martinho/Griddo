//! Computers with made-up iPhones on the cable and a made-up account of contacts.

use std::{
    collections::HashMap,
    fmt, io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use griddo_core::device::Readiness;
use griddo_service::{Computer, MemoryVault, Service};
use griddo_simulator::{AccountFault, Fault, SimulatedAccount, SimulatedGateway, SimulatedIphone};
use serde::Deserialize;
use tempfile::TempDir;

/// The iPhones of each desk. Only the first one starts on the cable.
const IPHONES: [(&str, &str); 2] = [
    ("SIMULATED-FIRST", "iPhone de teste"),
    ("SIMULATED-SECOND", "iPhone de trabalho"),
];

pub(crate) struct Desk {
    pub(crate) service: Service,
    pub(crate) iphones: [Arc<SimulatedIphone>; IPHONES.len()],
    pub(crate) account: SimulatedAccount,
}

impl Desk {
    fn new(folder: PathBuf, delay: Duration) -> Self {
        let iphones = IPHONES.map(|(id, name)| {
            let iphone = SimulatedIphone::demo(delay);
            iphone.on_a_cable(id, name).into_shared()
        });
        for iphone in &iphones[1..] {
            iphone.set_connected(false);
        }
        let gateway = Arc::new(SimulatedGateway::new(iphones.clone()));
        let account = SimulatedAccount::demo(delay);
        let service = Service::new(Computer {
            folder,
            cable: Box::new(move |_| gateway.clone()),
            vault: Arc::new(MemoryVault::default()),
            address_books: Arc::new(account.clone()),
        });
        Self {
            service,
            iphones,
            account,
        }
    }
}

/// All the desks, which appear when somebody asks for them.
pub(crate) struct Desks {
    delay: Duration,
    folder: TempDir,
    desks: Mutex<HashMap<String, Arc<Desk>>>,
}

impl Desks {
    pub(crate) fn new(delay: Duration) -> io::Result<Self> {
        Ok(Self {
            delay,
            folder: tempfile::tempdir()?,
            desks: Mutex::default(),
        })
    }

    pub(crate) fn at(&self, name: &str) -> Arc<Desk> {
        let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(desk) = desks.get(name) {
            return desk.clone();
        }
        // The name comes from outside, so it does not go into the path.
        let folder = self.folder.path().join(desks.len().to_string());
        let desk = Arc::new(Desk::new(folder, self.delay));
        desks.insert(name.to_owned(), desk.clone());
        desk
    }
}

impl fmt::Debug for Desks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Desks").finish_non_exhaustive()
    }
}

/// What a test makes happen to an iPhone. What it does not say stays as it was.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Happening {
    connected: Option<bool>,
    readiness: Option<Readiness>,
    /// How long each answer takes.
    delay_ms: Option<u64>,
    /// These take the place of the faults from before.
    faults: Option<Vec<Fault>>,
    /// How many screenshots the person takes now.
    screenshots: u32,
    /// Widgets made with Claude that the person adds now.
    widgets: Vec<AddedWidget>,
}

#[derive(Debug, Deserialize)]
struct AddedWidget {
    size: String,
    /// What is chosen in it, which tells it from the others.
    choice: String,
}

impl Happening {
    pub(crate) fn happen_to(self, iphone: &SimulatedIphone) {
        if let Some(connected) = self.connected {
            iphone.set_connected(connected);
        }
        if let Some(readiness) = self.readiness {
            iphone.set_readiness(readiness);
        }
        if let Some(delay) = self.delay_ms {
            iphone.set_delay(Duration::from_millis(delay));
        }
        if let Some(faults) = self.faults {
            iphone.clear_faults();
            for fault in faults {
                iphone.add_fault(fault);
            }
        }
        for _ in 0..self.screenshots {
            iphone.take_screenshot();
        }
        for widget in self.widgets {
            iphone.add_claude_widget(&widget.size, &widget.choice);
        }
    }
}

/// What a test makes happen to the account of contacts, in the same way.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AccountHappening {
    delay_ms: Option<u64>,
    faults: Option<Vec<AccountFault>>,
}

impl AccountHappening {
    pub(crate) fn happen_to(self, account: &SimulatedAccount) {
        if let Some(delay) = self.delay_ms {
            account.set_delay(Duration::from_millis(delay));
        }
        if let Some(faults) = self.faults {
            account.set_faults(faults);
        }
    }
}
