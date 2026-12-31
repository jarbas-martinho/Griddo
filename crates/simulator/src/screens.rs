//! What an iPhone does to its own screens.

use std::collections::BTreeSet;

use griddo_core::{draft::Draft, grid::GridSpec, order, raw::RawIconState, snapshot::Snapshot};
use plist::{Dictionary, Value};

/// Drops empty screens, folders and folder pages, which an iPhone does not keep.
pub(crate) fn without_empty_places(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        for list in &mut lists {
            list.retain_mut(|value| {
                let Some(pages) = folder_pages(value) else {
                    return true;
                };
                pages.retain(|page| page.as_array().is_some_and(|page| !page.is_empty()));
                !pages.is_empty()
            });
        }
        let mut lists = lists.into_iter();
        let dock = lists.next().unwrap_or_default();
        let screens = lists.filter(|list| !list.is_empty());
        std::iter::once(dock).chain(screens).collect()
    })
}

/// Turns a stack that is left with one widget into that widget, with the identifier of the stack.
pub(crate) fn without_stacks_of_one(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        let values = lists.iter_mut().flatten();
        for fields in values.filter_map(Value::as_dictionary_mut) {
            let elements = fields.get("elements").and_then(Value::as_array);
            let Some([Value::Dictionary(widget)]) = elements.map(Vec::as_slice) else {
                continue;
            };
            let mut widget = widget.clone();
            widget.remove("uniqueIdentifier");
            fields.remove("elements");
            // In a stack, it only said which widget was on top.
            fields.remove("userSelectedElementIdentifier");
            fields.extend(widget);
        }
        lists
    })
}

/// Gives an icon to apps that had none, after everything else.
pub(crate) fn with_icons_at_the_end(
    screens: &RawIconState,
    icons: Vec<Value>,
    grid: &GridSpec,
) -> RawIconState {
    icons.into_iter().fold(screens.clone(), |screens, icon| {
        let last_screen = |lists: &mut Vec<Vec<Value>>| {
            if let Some(last) = lists.last_mut() {
                last.push(icon.clone());
            }
        };
        let together = rebuilt(&screens, |mut lists| {
            last_screen(&mut lists);
            lists
        });
        // The core takes a screen that was read as it is, so only the place of the new icon tells.
        let draft = Draft::new(Snapshot::from_raw(&together), grid.clone());
        let cells = draft.cells_of(draft.snapshot().layout());
        let place = cells.last().and_then(|screen| *screen.last()?);
        if !screens.pages().is_empty() && place.is_some() {
            return together;
        }
        rebuilt(&screens, |mut lists| {
            lists.push(Vec::new());
            last_screen(&mut lists);
            lists
        })
    })
}

/// Lists each screen by row and column, whatever the order in which things arrived.
pub(crate) fn as_listed(screens: &RawIconState, grid: &GridSpec) -> RawIconState {
    let snapshot = Snapshot::from_raw(screens);
    let layout = order::as_listed(snapshot.layout(), &snapshot, grid);
    snapshot
        .compose(&layout)
        .unwrap_or_else(|_| screens.clone())
}

/// Puts the widgets of each screen before the icons, each in the order that they had.
pub(crate) fn with_widgets_first(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        for list in &mut lists {
            list.sort_by_key(|value| !value.as_dictionary().is_some_and(is_widget));
        }
        lists
    })
}

/// Gives every widget an identifier that it did not have before.
pub(crate) fn with_new_widget_ids(screens: &RawIconState, write: u32) -> RawIconState {
    rebuilt(screens, |mut lists| {
        for value in lists.iter_mut().flatten() {
            if let Some(fields) = value.as_dictionary_mut().filter(|fields| is_widget(fields)) {
                let old = text(fields, "displayIdentifier").unwrap_or_default();
                let new = format!("{old}+{write}");
                fields.insert("displayIdentifier".into(), Value::String(new));
            }
        }
        lists
    })
}

/// Takes out what the person chose in each widget. In a stack, that field is not a choice.
pub(crate) fn with_reset_widgets(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        let values = lists.iter_mut().flatten();
        for fields in values.filter_map(Value::as_dictionary_mut) {
            if !fields.contains_key("elements") {
                fields.remove("userSelectedElementIdentifier");
            }
        }
        lists
    })
}

/// Drops the later one of two widgets with the same choice, even with one of them in a stack.
/// Measured on a real iPhone.
pub(crate) fn without_repeated_choices(screens: &RawIconState) -> RawIconState {
    let mut seen = BTreeSet::new();
    let mut is_new = |fields: &Dictionary, key| {
        let choice = text(fields, key);
        choice.is_none_or(|choice| seen.insert(choice.to_owned()))
    };
    rebuilt(screens, |mut lists| {
        for list in &mut lists {
            list.retain_mut(|value| {
                let Some(fields) = value.as_dictionary_mut() else {
                    return true;
                };
                if let Some(elements) = fields.get_mut("elements").and_then(Value::as_array_mut) {
                    elements.retain(|element| {
                        let fields = element.as_dictionary();
                        fields.is_none_or(|fields| is_new(fields, "uniqueIdentifier"))
                    });
                    return !elements.is_empty();
                }
                !is_widget(fields) || is_new(fields, "userSelectedElementIdentifier")
            });
        }
        lists
    })
}

/// Drops the last member of the first stack.
pub(crate) fn without_a_stack_member(screens: &RawIconState) -> RawIconState {
    let screens = rebuilt(screens, |mut lists| {
        if let Some(elements) = stacks(&mut lists).next() {
            elements.pop();
        }
        lists
    });
    without_stacks_of_one(&screens)
}

pub(crate) fn with_stacks_turned_around(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        stacks(&mut lists).for_each(|elements| elements.reverse());
        lists
    })
}

/// The same screens without what was chosen in each widget, alone or in a stack.
pub(crate) fn without_choices(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        for element in stacks(&mut lists).flatten() {
            if let Some(fields) = element.as_dictionary_mut() {
                fields.remove("uniqueIdentifier");
            }
        }
        for value in lists.iter_mut().flatten() {
            if let Some(fields) = value.as_dictionary_mut() {
                fields.remove("userSelectedElementIdentifier");
            }
        }
        lists
    })
}

fn stacks(lists: &mut [Vec<Value>]) -> impl Iterator<Item = &mut Vec<Value>> {
    let values = lists.iter_mut().flatten();
    let fields = values.filter_map(Value::as_dictionary_mut);
    let elements = fields.filter_map(|fields| fields.get_mut("elements")?.as_array_mut());
    elements.filter(|elements| elements.len() > 1)
}

/// Takes the first widget, or stack, off the screens.
pub(crate) fn without_the_first_widget(screens: &RawIconState) -> RawIconState {
    let screens = rebuilt(screens, |mut lists| {
        for list in &mut lists {
            let mut values = list.iter();
            let first = values.position(|value| value.as_dictionary().is_some_and(is_widget));
            if let Some(index) = first {
                list.remove(index);
                break;
            }
        }
        lists
    });
    without_empty_places(&screens)
}

/// Puts the last thing of the last screen on a new screen.
pub(crate) fn with_last_item_apart(screens: &RawIconState) -> RawIconState {
    rebuilt(screens, |mut lists| {
        let last = lists.last_mut().and_then(Vec::pop);
        lists.push(last.into_iter().collect());
        lists
    })
}

/// Takes an app away, along with its widgets.
pub(crate) fn without_app(screens: &RawIconState, bundle_id: &str) -> RawIconState {
    let screens = rebuilt(screens, |mut lists| {
        for list in &mut lists {
            list.retain_mut(|value| match folder_pages(value) {
                Some(pages) => {
                    for page in pages.iter_mut().filter_map(Value::as_array_mut) {
                        page.retain_mut(|value| survives(value, bundle_id));
                    }
                    true
                }
                None => survives(value, bundle_id),
            });
        }
        lists
    });
    without_stacks_of_one(&without_empty_places(&screens))
}

fn survives(value: &mut Value, bundle_id: &str) -> bool {
    let Some(fields) = value.as_dictionary_mut() else {
        return true;
    };
    if let Some(elements) = fields.get_mut("elements").and_then(Value::as_array_mut) {
        elements.retain(|element| {
            let fields = element.as_dictionary();
            fields.is_none_or(|fields| !belongs_to(fields, bundle_id))
        });
        return !elements.is_empty();
    }
    !belongs_to(fields, bundle_id)
}

pub(crate) fn belongs_to(fields: &Dictionary, bundle_id: &str) -> bool {
    let owner = if is_widget(fields) {
        text(fields, "containerBundleIdentifier")
    } else {
        text(fields, "bundleIdentifier").or(text(fields, "displayIdentifier"))
    };
    owner == Some(bundle_id)
}

fn is_widget(fields: &Dictionary) -> bool {
    text(fields, "iconType") == Some("custom") || fields.contains_key("elementType")
}

fn folder_pages(value: &mut Value) -> Option<&mut Vec<Value>> {
    let fields = value.as_dictionary_mut()?;
    if text(fields, "listType") != Some("folder") {
        return None;
    }
    fields.get_mut("iconLists")?.as_array_mut()
}

fn text<'a>(fields: &'a Dictionary, key: &str) -> Option<&'a str> {
    fields.get(key).and_then(Value::as_string)
}

fn rebuilt(
    screens: &RawIconState,
    change: impl FnOnce(Vec<Vec<Value>>) -> Vec<Vec<Value>>,
) -> RawIconState {
    let mut lists = vec![screens.dock().to_vec()];
    lists.extend(screens.pages().iter().cloned());
    let value = Value::Array(change(lists).into_iter().map(Value::Array).collect());
    RawIconState::from_value(value).unwrap_or_else(|_| screens.clone())
}
