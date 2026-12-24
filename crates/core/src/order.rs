//! The order in which an iPhone lists what is on its screens.
//!
//! It places what it receives as [`GridSpec::arrange`] does and answers later by row and column. So
//! an app sent after a wide widget comes back before it when there was a gap to fill. With every
//! layout in that order, two of them are equal exactly when their screens look the same, and
//! placing one of them again moves nothing.

use crate::{check::size_of, grid::GridSpec, layout::Layout, snapshot::Snapshot};

/// The same screens, each in the order in which the iPhone will list it.
///
/// A screen with something that has no known place keeps the order that it has.
pub fn as_listed(layout: &Layout, snapshot: &Snapshot, grid: &GridSpec) -> Layout {
    let mut layout = layout.normalized();
    for page in &mut layout.pages {
        let sizes = page.iter().map(|entry| size_of(snapshot, entry));
        if let Some(order) = grid.listed_order(sizes) {
            *page = order.iter().map(|&index| page[index].clone()).collect();
        }
    }
    layout
}
