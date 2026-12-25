//! The simulated iPhone answers like a real one, also when things go wrong.

#![allow(clippy::unwrap_used)]

use std::{collections::BTreeSet, io::Cursor, sync::Arc, time::Duration};

use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    check::problems,
    device::{Connection, DeviceError, DeviceGateway, DeviceId, DeviceSession, Readiness},
    item::{GridSize, ItemId, ItemKind},
    layout::{Entry, Layout},
    raw::RawIconState,
    snapshot::Snapshot,
};
use griddo_simulator::{Fault, SimulatedGateway, SimulatedIphone};
use plist::Value;
use pretty_assertions::{assert_eq, assert_ne};

fn demo() -> Arc<SimulatedIphone> {
    SimulatedIphone::demo(Duration::ZERO).into_shared()
}

/// The demonstration after a write, when no app is only in the App Library any more.
async fn settled() -> Arc<SimulatedIphone> {
    let iphone = demo();
    write(&iphone, iphone.screens()).await.unwrap();
    iphone
}

/// The screens of the iPhone in the opposite order.
fn reversed(iphone: &SimulatedIphone) -> RawIconState {
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let mut layout: Layout = snapshot.layout().clone();
    layout.pages.reverse();
    snapshot.compose(&layout).unwrap()
}

async fn write(iphone: &SimulatedIphone, screens: RawIconState) -> Result<(), DeviceError> {
    iphone
        .write_icon_state(ApprovedWrite::for_tests(screens))
        .await
}

#[tokio::test]
async fn the_demonstration_has_a_bit_of_everything_and_fits_the_grid() {
    let iphone = demo();
    let snapshot = Snapshot::from_raw(&iphone.read_icon_state().await.unwrap());
    let grid = iphone.grid().await.unwrap();

    assert_eq!(problems(&snapshot, snapshot.layout(), &grid), []);
    for kind in [
        ItemKind::App,
        ItemKind::WebClip,
        ItemKind::Widget,
        ItemKind::WidgetStack,
    ] {
        assert!(snapshot.items().any(|item| item.kind() == kind), "{kind:?}");
    }
    let mut kinds = snapshot.items().map(|item| item.kind());
    assert!(kinds.all(|kind| kind != ItemKind::Unknown));
    assert_eq!(snapshot.layout().folders().count(), 2);
    for (screen, entries) in snapshot.layout().pages.iter().enumerate() {
        let sizes = entries.iter().map(|entry| match entry {
            griddo_core::layout::Entry::Item { id } => snapshot.item(id).unwrap().size(),
            griddo_core::layout::Entry::Folder(_) => &griddo_core::item::GridSize::Icon,
        });
        assert!(grid.fits(sizes), "screen {screen}");
    }
}

#[tokio::test]
async fn every_app_on_the_screens_is_installed_and_has_an_icon() {
    let iphone = demo();
    let apps = iphone.apps().await.unwrap();
    let installed: BTreeSet<&str> = apps.iter().map(|app| app.bundle_id.as_str()).collect();
    let snapshot = Snapshot::from_raw(&iphone.screens());

    let ids = snapshot.items().filter_map(|item| item.bundle_id());
    for id in ids.filter(|id| !id.starts_with("com.apple.")) {
        assert!(installed.contains(id), "{id}");
    }
    let icon = iphone.icon_png("notion.id").await.unwrap();
    assert!(icon.starts_with(b"\x89PNG"));
    assert_eq!(icon, iphone.icon_png("notion.id").await.unwrap());
    assert_ne!(icon, iphone.icon_png("com.spotify.client").await.unwrap());
}

/// The interface shows the picture as it comes, so the round corners have to be in it.
#[tokio::test]
async fn an_icon_comes_with_the_corners_of_ios() {
    let icon = demo().icon_png("notion.id").await.unwrap();
    let mut reader = png::Decoder::new(Cursor::new(icon)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let picture = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(picture.color_type, png::ColorType::Rgba);

    let last = picture.width - 1;
    let opacity = |x: u32, y: u32| pixels[(y * picture.width + x) as usize * 4 + 3];
    for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
        assert_eq!(opacity(x, y), 0, "the corner at {x}, {y}");
    }
    let middle = last / 2;
    let touched = [(middle, 0), (0, middle), (last, middle), (middle, last)];
    for (x, y) in touched.into_iter().chain([(middle, middle)]) {
        assert_eq!(opacity(x, y), 255, "the point at {x}, {y}");
    }
    let soft = (0..=last).filter(|at| (1..255).contains(&opacity(*at, last / 20)));
    assert!(soft.count() > 0, "the border is not smooth");
}

#[tokio::test]
async fn a_picture_shows_the_first_screen_as_it_is_now() {
    let iphone = settled().await;
    let picture = async || iphone.first_screen_png().await.unwrap().unwrap();
    let swapped = |list: usize| {
        let mut lists = iphone.screens().to_value().into_array().unwrap();
        lists[list].as_array_mut().unwrap().swap(2, 3);
        RawIconState::from_value(Value::Array(lists)).unwrap()
    };
    let before = picture().await;
    assert!(before.starts_with(b"\x89PNG"));

    write(&iphone, swapped(2)).await.unwrap();
    assert_eq!(picture().await, before);
    write(&iphone, swapped(1)).await.unwrap();
    assert_ne!(picture().await, before);
}

#[tokio::test]
async fn shows_the_screens_that_were_written() {
    let iphone = settled().await;
    let screens = reversed(&iphone);

    write(&iphone, screens.clone()).await.unwrap();

    assert_eq!(iphone.read_icon_state().await.unwrap(), screens);
}

#[tokio::test]
async fn answers_with_each_screen_by_row_and_column() {
    let iphone = settled().await;
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let of_size = |size: GridSize| {
        let mut items = snapshot.items().filter(move |item| *item.size() == size);
        Entry::item(items.next().unwrap().id().clone())
    };
    let [small, wide] = [GridSize::Small, GridSize::Medium].map(of_size);
    let app = Entry::item(ItemId::new("app:com.apple.mobilesafari"));
    let mut layout = snapshot.layout().clone();
    let lists = std::iter::once(&mut layout.dock).chain(&mut layout.pages);
    for list in lists {
        list.retain(|entry| ![&small, &wide, &app].contains(&entry));
    }
    let sent = vec![small.clone(), wide.clone(), app.clone()];
    layout.pages.insert(0, sent);

    write(&iphone, snapshot.compose(&layout).unwrap())
        .await
        .unwrap();

    let after = Snapshot::from_raw(&iphone.screens());
    // The app fits beside the small widget.
    assert_eq!(after.layout().pages[0], [small, app, wide]);
}

#[tokio::test]
async fn a_write_brings_back_the_apps_that_were_only_in_the_library() {
    let iphone = demo();
    let names = |iphone: &SimulatedIphone| -> Vec<String> {
        let snapshot = Snapshot::from_raw(&iphone.screens());
        let ids = snapshot.layout().item_ids();
        let items = ids.filter_map(|id| snapshot.item(id));
        items.map(|item| item.title().to_owned()).collect()
    };
    let before = names(&iphone);

    write(&iphone, iphone.screens()).await.unwrap();

    let after = names(&iphone);
    let (old, new) = after.split_at(before.len());
    assert_eq!(old, before);
    let library = "Loja de Sapatos, Quiz da Firma, Clube de Vinhos, Dicas";
    assert_eq!(new.join(", "), library);
}

#[tokio::test]
async fn what_comes_back_to_a_full_screen_opens_another() {
    let iphone = demo();
    let before = Snapshot::from_raw(&iphone.screens());
    let mut layout = before.layout().clone();
    let full = layout.pages.remove(1);
    assert_eq!(full.len(), 24);
    layout.pages.push(full.clone());

    let screens = before.compose(&layout).unwrap();
    write(&iphone, screens).await.unwrap();

    let after = Snapshot::from_raw(&iphone.screens());
    let sizes: Vec<usize> = after.layout().pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [18, 19, 12, 3, 24, 4]);
    assert_eq!(after.layout().pages[4], full);
}

/// The names of the fields of a value, in order.
fn fields(value: &Value) -> Vec<&str> {
    let mut fields: Vec<&str> = value
        .as_dictionary()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    fields
}

#[test]
fn the_widgets_have_the_fields_that_ios_27_sends() {
    let snapshot = Snapshot::from_raw(&demo().screens());
    let widgets: Vec<_> = snapshot
        .items()
        .filter(|item| item.kind().is_widget())
        .collect();
    assert_eq!(widgets.len(), 3);
    for widget in widgets {
        let raw = widget.raw().as_dictionary().unwrap();
        let mut expected = vec!["allowsExternalSuggestions", "allowsSuggestions"];
        if widget.kind() == ItemKind::Widget {
            expected.extend(["bundleIdentifier", "containerBundleIdentifier"]);
            expected.extend(["displayIdentifier", "elementType"]);
        } else {
            expected.extend(["displayIdentifier", "elements"]);
        }
        expected.extend(["gridSize", "iconLists", "iconType"]);
        if widget.has_choice() {
            expected.push("userSelectedElementIdentifier");
        }
        if widget.kind() == ItemKind::Widget {
            expected.push("widgetIdentifier");
        }
        assert_eq!(fields(widget.raw()), expected);
        assert_eq!(raw["iconLists"], Value::Array(Vec::new()));
        let elements = raw.get("elements").and_then(Value::as_array);
        for element in elements.into_iter().flatten() {
            assert_eq!(
                fields(element),
                [
                    "bundleIdentifier",
                    "containerBundleIdentifier",
                    "elementType",
                    "uniqueIdentifier",
                    "widgetIdentifier"
                ]
            );
        }
    }
}

#[tokio::test]
async fn a_stack_that_is_written_with_one_widget_becomes_that_widget() {
    let before = Snapshot::from_raw(&demo().screens());
    let without_a_choice = |kind| {
        let mut items = before.items();
        items.find(|item| item.kind() == kind && !item.has_choice())
    };
    let stack = without_a_choice(ItemKind::WidgetStack).unwrap();
    let mut one = stack.raw().clone();
    let elements = one.as_dictionary_mut().unwrap().get_mut("elements");
    elements.unwrap().as_array_mut().unwrap().remove(0);
    let lists = [vec![], vec![one]].map(Value::Array);
    let screens = RawIconState::from_value(Value::Array(lists.to_vec())).unwrap();
    let iphone = SimulatedIphone::with_screens(screens.clone());

    write(&iphone, screens).await.unwrap();

    let after = Snapshot::from_raw(&iphone.screens());
    let left = after.item(stack.id()).unwrap();
    assert_eq!(left.owners(), &stack.owners()[1..]);
    assert_eq!(left.size(), stack.size());
    // Measured on an iPhone: it is like any other widget.
    let other = without_a_choice(ItemKind::Widget).unwrap();
    assert_eq!(fields(left.raw()), fields(other.raw()));
}

#[tokio::test]
async fn removing_an_app_takes_its_widget_out_of_a_stack() {
    // The calendar is part of iOS, so here it passes for an app that can be removed.
    let app = "com.example.calendar";
    let screens = String::from_utf8(demo().screens().to_plist_bytes().unwrap());
    let screens = screens.unwrap().replace("com.apple.mobilecal", app);
    let screens = RawIconState::from_plist_bytes(screens.as_bytes()).unwrap();
    let before = Snapshot::from_raw(&screens);
    let mut items = before.items();
    let stack = items.find(|item| item.kind() == ItemKind::WidgetStack);
    let stack = stack.unwrap();
    let iphone = SimulatedIphone::with_screens(screens);

    let removal = ApprovedRemoval::for_tests(app);
    iphone.remove_app(removal).await.unwrap();

    let after = Snapshot::from_raw(&iphone.screens());
    let left = after.item(stack.id()).unwrap();
    assert_eq!(left.owners(), &stack.owners()[1..]);
    assert!(!fields(left.raw()).contains(&"elements"));
}

#[tokio::test]
async fn removing_an_app_takes_its_icon_its_widgets_and_its_data() {
    let iphone = demo();
    let has = |snapshot: &Snapshot, id: &str| snapshot.item(&ItemId::new(id)).is_some();
    let removed = "com.example.blocos3d";

    let removal = ApprovedRemoval::for_tests(removed);
    iphone.remove_app(removal).await.unwrap();

    let after = Snapshot::from_raw(&iphone.read_icon_state().await.unwrap());
    assert!(!has(&after, "app:com.example.blocos3d"));
    assert!(has(&after, "app:com.example.xadrezmestre"));
    let mut apps = iphone.apps().await.unwrap().into_iter();
    assert!(apps.all(|app| app.bundle_id != removed));
    let asked = [removed.to_owned(), "notion.id".to_owned()];
    let sizes = iphone.data_sizes(&asked).await.unwrap();
    assert_eq!(sizes.into_keys().collect::<Vec<_>>(), ["notion.id"]);
}

#[tokio::test]
async fn removing_an_app_frees_the_space_of_the_app_and_of_its_data() {
    let iphone = demo();
    let chosen = "com.example.blocos3d";
    let before = iphone.condition().await.unwrap();
    let apps = iphone.apps().await.unwrap();
    let app = apps.iter().find(|app| app.bundle_id == chosen).unwrap();
    let data = iphone.data_sizes(&[chosen.to_owned()]).await.unwrap()[chosen];

    let removal = ApprovedRemoval::for_tests(chosen);
    iphone.remove_app(removal).await.unwrap();

    let after = iphone.condition().await.unwrap();
    let freed = after.free_bytes.unwrap() - before.free_bytes.unwrap();
    assert_eq!(freed, app.app_bytes.unwrap() + data);
    assert_eq!(after.total_bytes, before.total_bytes);
    assert!(before.battery_percent.is_some());
}

#[tokio::test]
async fn does_not_remove_what_is_part_of_ios() {
    let iphone = demo();
    let before = iphone.screens();

    let result = iphone
        .remove_app(ApprovedRemoval::for_tests("com.apple.mobilesafari"))
        .await;

    assert!(matches!(result, Err(DeviceError::Refused(_))));
    assert_eq!(iphone.screens(), before);
}

#[tokio::test]
async fn fails_in_the_ways_that_it_was_told_to() {
    let faulty = async |fault: Fault| {
        let iphone = settled().await;
        iphone.add_fault(fault);
        let screens = reversed(&iphone);
        (iphone, screens)
    };

    let (locked, screens) = faulty(Fault::Locked).await;
    assert_eq!(write(&locked, screens).await, Err(DeviceError::Locked));
    assert_eq!(locked.writes(), 1);

    let (ignores, screens) = faulty(Fault::IgnoresWrites).await;
    write(&ignores, screens.clone()).await.unwrap();
    assert_ne!(ignores.screens(), screens);

    let (before, screens) = faulty(Fault::DropsBeforeWrite).await;
    let result = write(&before, screens.clone()).await;
    assert_eq!(result, Err(DeviceError::Disconnected));
    assert_ne!(before.screens(), screens);
    assert_eq!(before.info().await, Err(DeviceError::Disconnected));

    let (after, screens) = faulty(Fault::DropsAfterWrite).await;
    let result = write(&after, screens.clone()).await;
    assert_eq!(result, Err(DeviceError::Disconnected));
    assert_eq!(after.screens(), screens);

    let (slow, screens) = faulty(Fault::TakesReads(2)).await;
    write(&slow, screens.clone()).await.unwrap();
    assert_ne!(slow.read_icon_state().await.unwrap(), screens);
    assert_ne!(slow.read_icon_state().await.unwrap(), screens);
    assert_eq!(slow.read_icon_state().await.unwrap(), screens);

    let (loses, screens) = faulty(Fault::LosesAWidget).await;
    let widgets = |screens: &RawIconState| {
        let snapshot = Snapshot::from_raw(screens);
        let widgets = snapshot.items().filter(|item| item.kind().is_widget());
        widgets.count()
    };
    write(&loses, screens.clone()).await.unwrap();
    assert_eq!((widgets(&screens), widgets(&loses.screens())), (3, 2));
}

/// Whatever goes wrong, a real iPhone lists each screen by row and column.
#[tokio::test]
async fn puts_the_widgets_first_and_lists_them_where_they_are() {
    let iphone = settled().await;
    iphone.add_fault(Fault::PutsWidgetsFirst);
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let mut layout = snapshot.layout().clone();
    let small = layout.pages[0].remove(0);
    let wide = layout.pages[3].remove(0);
    let apps = layout.pages[1].split_off(19);
    let sent = [apps.clone(), vec![small.clone(), wide.clone()]].concat();
    layout.pages.insert(0, sent);

    write(&iphone, snapshot.compose(&layout).unwrap())
        .await
        .unwrap();

    let after = Snapshot::from_raw(&iphone.screens());
    let (beside, below) = apps.split_at(4);
    let expected = [&[small], beside, &[wide], below].concat();
    assert_eq!(after.layout().pages[0], expected);
}

#[tokio::test]
async fn is_found_and_opened_through_the_gateway() {
    let iphone = demo();
    let gateway = SimulatedGateway::new([iphone.clone()]);
    let devices = gateway.devices().await.unwrap();
    let id = &devices[0].id;
    assert!(gateway.connect(id).await.is_ok());

    iphone.set_readiness(Readiness::NeedsTrust);
    assert_eq!(
        gateway.connect(id).await.unwrap_err(),
        DeviceError::NeedsTrust
    );
    assert_eq!(
        gateway.connect(&DeviceId::new("other")).await.unwrap_err(),
        DeviceError::Disconnected
    );
    iphone.set_connected(false);
    assert!(gateway.devices().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_connection_ends_when_the_cable_goes_out_even_if_it_comes_back() {
    let iphone = demo();
    let gateway = SimulatedGateway::new([iphone.clone()]);
    let id = gateway.devices().await.unwrap()[0].id.clone();
    let before = gateway.connect(&id).await.unwrap();
    assert!(before.apps().await.is_ok());

    iphone.set_connected(false);
    iphone.set_connected(true);
    let after = gateway.connect(&id).await.unwrap();

    assert_eq!(before.apps().await.unwrap_err(), DeviceError::Disconnected);
    assert!(after.apps().await.is_ok());
}

#[tokio::test]
async fn can_pass_for_an_iphone_on_a_real_cable() {
    let iphone = SimulatedIphone::demo(Duration::ZERO).on_a_cable("SIMULATED-CABLE", "Cabo");
    let gateway = SimulatedGateway::new([iphone.into_shared()]);

    let devices = gateway.devices().await.unwrap();
    let session = gateway.connect(&devices[0].id).await.unwrap();
    let info = session.info().await.unwrap();

    assert_eq!(devices[0].connection, Connection::Usb);
    assert_eq!(devices[0].name.as_deref(), Some("Cabo"));
    assert_eq!(info.connection, Connection::Usb);
    assert_eq!(info.name, "Cabo");
    assert_eq!(info.id, DeviceId::new("SIMULATED-CABLE"));
}

#[tokio::test]
async fn a_screenshot_goes_to_the_photos() {
    let iphone = demo();
    assert_eq!(iphone.screenshots().await, Ok(Vec::new()));

    iphone.take_screenshot();
    iphone.take_screenshot();

    let names = iphone.screenshots().await.unwrap();
    assert_eq!(names, ["100APPLE/IMG_0001.PNG", "100APPLE/IMG_0002.PNG"]);
    let png = iphone.screenshot_png(&names[0]).await.unwrap().unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let other = iphone.screenshot_png("100APPLE/IMG_0003.PNG").await;
    assert_eq!(other.unwrap_err().code(), "device.refused");
}

#[tokio::test]
async fn a_saved_picture_only_looks_like_a_screenshot_by_its_name() {
    let iphone = demo();
    iphone.save_picture();
    let name = &iphone.screenshots().await.unwrap()[0];

    let error = iphone.screenshot_png(name).await.unwrap_err();

    assert_eq!(error.code(), "device.refused");
}

#[tokio::test]
async fn a_screenshot_may_take_a_while_to_be_saved() {
    let iphone = demo();
    iphone.add_fault(Fault::SavesScreenshotsLate);
    iphone.take_screenshot();
    let name = &iphone.screenshots().await.unwrap()[0];

    assert_eq!(iphone.screenshot_png(name).await, Ok(None));
    assert!(iphone.screenshot_png(name).await.unwrap().is_some());
}

#[tokio::test]
async fn the_photos_may_be_out_of_reach() {
    let iphone = demo();
    iphone.add_fault(Fault::HidesPhotos);

    let error = iphone.screenshots().await.unwrap_err();

    assert_eq!(error.code(), "device.refused");
}
