//! A service with a made-up iPhone at the other end of the cable.

#![allow(clippy::unwrap_used, dead_code)]

use std::{path::Path, sync::Arc, time::Duration};

use griddo_core::{
    device::DeviceId,
    edit::{Edit, Picked, Place},
    item::ItemId,
    layout::{Entry, Layout},
    raw::RawIconState,
    snapshot::Snapshot,
};
use griddo_service::{Computer, Home, MemoryVault, Service, Vault};
use griddo_simulator::{SimulatedAccount, SimulatedGateway, SimulatedIphone};
use plist::Value;
use tempfile::TempDir;

pub struct Desk {
    pub service: Arc<Service>,
    pub iphone: Arc<SimulatedIphone>,
    pub account: SimulatedAccount,
    pub vault: Arc<MemoryVault>,
    pub folder: TempDir,
}

impl Desk {
    /// With the iPhone of the demonstration, which answers at once.
    pub fn new() -> Self {
        Self::with([SimulatedIphone::demo(Duration::ZERO).into_shared()])
    }

    pub fn with<const N: usize>(iphones: [Arc<SimulatedIphone>; N]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let vault = Arc::new(MemoryVault::default());
        let account = SimulatedAccount::demo(Duration::ZERO);
        let service = service_with(
            folder.path(),
            vault.clone(),
            iphones.clone(),
            account.clone(),
        );
        Self {
            service: Arc::new(service),
            iphone: iphones[0].clone(),
            account,
            vault,
            folder,
        }
    }

    /// The same computer after the app is closed and opened again.
    pub fn restarted(&self) -> Service {
        let iphone = [self.iphone.clone()];
        let account = self.account.clone();
        service_with(self.folder.path(), self.vault.clone(), iphone, account)
    }

    pub async fn connect(&self) -> Home {
        self.service.connect(demo_id()).await.unwrap()
    }

    /// Takes the cable out and puts it back before anyone looks.
    pub fn plug_again(&self) {
        self.iphone.set_connected(false);
        self.iphone.set_connected(true);
    }
}

pub fn service<const N: usize>(
    folder: &Path,
    vault: Arc<dyn Vault>,
    iphones: [Arc<SimulatedIphone>; N],
) -> Service {
    let account = SimulatedAccount::demo(Duration::ZERO);
    service_with(folder, vault, iphones, account)
}

pub fn service_with<const N: usize>(
    folder: &Path,
    vault: Arc<dyn Vault>,
    iphones: [Arc<SimulatedIphone>; N],
    account: SimulatedAccount,
) -> Service {
    let gateway = Arc::new(SimulatedGateway::new(iphones));
    Service::new(Computer {
        folder: folder.to_owned(),
        cable: Box::new(move |_| gateway.clone()),
        vault,
        address_books: Arc::new(account),
    })
}

pub fn demo_id() -> DeviceId {
    DeviceId::new("SIMULATED-DEMO")
}

pub fn app(bundle_id: &str) -> ItemId {
    ItemId::new(format!("app:{bundle_id}"))
}

/// Takes an app to the beginning of the last screen.
pub fn move_to_last_screen(home: &Home, bundle_id: &str) -> Edit {
    let id = app(bundle_id);
    Edit::Move {
        picked: vec![Picked::Item { id }],
        to: Place::Screen {
            screen: home.draft.layout.pages.len() - 1,
            index: 0,
        },
    }
}

/// The screens as they would be if the person took one app off with a finger.
pub fn without(iphone: &SimulatedIphone, bundle_id: &str) -> RawIconState {
    without_item(iphone, &app(bundle_id))
}

/// The same for anything that is on a screen and not in a folder.
pub fn without_item(iphone: &SimulatedIphone, id: &ItemId) -> RawIconState {
    with_each(iphone, id, |_| None)
}

/// The screens after an app was updated, which leaves everything where it was.
pub fn with_an_update(iphone: &SimulatedIphone, bundle_id: &str) -> RawIconState {
    with_each(iphone, &app(bundle_id), |mut icon| {
        let fields = icon.as_dictionary_mut().unwrap();
        fields.insert("bundleVersion".into(), "2.0".into());
        Some(icon)
    })
}

/// The screens after the first widget of a stack of two was taken off. What is left takes the place
/// and the identifier of the stack.
pub fn with_the_last_of_a_stack(iphone: &SimulatedIphone, id: &ItemId) -> RawIconState {
    with_each(iphone, id, |mut stack| {
        let fields = stack.as_dictionary_mut().unwrap();
        let widgets = fields.remove("elements").unwrap().into_array().unwrap();
        fields.remove("userSelectedElementIdentifier");
        fields.extend(widgets[1].as_dictionary().unwrap().clone());
        Some(stack)
    })
}

/// The screens with something else, or with nothing, where an item was.
fn with_each(
    iphone: &SimulatedIphone,
    id: &ItemId,
    change: impl Fn(Value) -> Option<Value>,
) -> RawIconState {
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let raw = snapshot.item(id).unwrap().raw();
    let lists = iphone.screens().to_value().into_array().unwrap();
    let lists = lists.into_iter().map(|list| {
        let list = list.into_array().unwrap().into_iter();
        let changed = |value| match value == *raw {
            true => change(value),
            false => Some(value),
        };
        Value::Array(list.filter_map(changed).collect())
    });
    RawIconState::from_value(Value::Array(lists.collect())).unwrap()
}

/// Numbers of the screens where the app is loose.
pub fn screens_of(layout: &Layout, bundle_id: &str) -> Vec<usize> {
    let entry = Entry::item(app(bundle_id));
    let screens = layout.pages.iter().enumerate();
    screens
        .filter(|(_, page)| page.contains(&entry))
        .map(|(number, _)| number)
        .collect()
}
