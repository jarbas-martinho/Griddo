//! How many things fit on a screen, in the dock and in a folder.

use std::collections::BTreeMap;

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};

use crate::item::GridSize;

/// Widgets start only at every other row, or at any row when they are lower than this.
const WIDGET_STEP: u8 = 2;

/// Columns and rows that something takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Span {
    pub columns: u8,
    pub rows: u8,
}

impl Span {
    pub const ICON: Self = Self::new(1, 1);

    pub const fn new(columns: u8, rows: u8) -> Self {
        Self { columns, rows }
    }

    pub fn slots(self) -> usize {
        usize::from(self.columns) * usize::from(self.rows)
    }
}

/// Place of an item on a screen, counted from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Cell {
    pub column: u8,
    pub row: u8,
    pub span: Span,
}

/// Limits of one iPhone.
///
/// The defaults are those of the current iPhones. [`GridSpec::from_metrics`] replaces them
/// with what the connected iPhone says about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GridSpec {
    pub columns: u8,
    pub rows: u8,
    pub dock_capacity: u16,
    pub max_pages: u16,
    pub folder_columns: u8,
    pub folder_rows: u8,
    pub folder_max_pages: u16,
    /// Space taken by each widget size.
    #[cfg_attr(feature = "ts", ts(as = "BTreeMap<String, Span>"))]
    pub widget_spans: BTreeMap<GridSize, Span>,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            columns: 4,
            rows: 6,
            dock_capacity: 4,
            max_pages: 15,
            folder_columns: 3,
            folder_rows: 3,
            folder_max_pages: 15,
            widget_spans: BTreeMap::from([
                (GridSize::Small, Span::new(2, 2)),
                (GridSize::Medium, Span::new(4, 2)),
                (GridSize::Large, Span::new(4, 4)),
                (GridSize::ExtraLarge, Span::new(4, 6)),
            ]),
        }
    }
}

impl GridSpec {
    /// Reads the reply of the iPhone to `getHomeScreenIconMetrics`.
    ///
    /// A limit that is missing or makes no sense keeps its default.
    pub fn from_metrics(metrics: &Dictionary) -> Self {
        let mut spec = Self::default();
        replace(&mut spec.columns, metrics, "homeScreenIconColumns");
        replace(&mut spec.rows, metrics, "homeScreenIconRows");
        replace(
            &mut spec.dock_capacity,
            metrics,
            "homeScreenIconDockMaxCount",
        );
        replace(&mut spec.max_pages, metrics, "homeScreenIconMaxPages");
        replace(
            &mut spec.folder_columns,
            metrics,
            "homeScreenIconFolderColumns",
        );
        replace(&mut spec.folder_rows, metrics, "homeScreenIconFolderRows");
        replace(
            &mut spec.folder_max_pages,
            metrics,
            "homeScreenIconFolderMaxPages",
        );
        spec
    }

    /// Places on one screen.
    pub fn page_slots(&self) -> usize {
        Span::new(self.columns, self.rows).slots()
    }

    /// Apps on one page of a folder.
    pub fn folder_page_slots(&self) -> usize {
        Span::new(self.folder_columns, self.folder_rows).slots()
    }

    /// Apps in a whole folder.
    pub fn folder_slots(&self) -> usize {
        self.folder_page_slots() * usize::from(self.folder_max_pages)
    }

    /// Splits the apps of a folder into pages.
    pub fn folder_pages<T: Clone>(&self, apps: &[T]) -> Vec<Vec<T>> {
        let pages = apps.chunks(self.folder_page_slots().max(1));
        pages.map(<[T]>::to_vec).collect()
    }

    /// Space taken by a size, or `None` when this version does not know the size.
    pub fn span(&self, size: &GridSize) -> Option<Span> {
        match size {
            GridSize::Icon => Some(Span::ICON),
            size => self.widget_spans.get(size).copied(),
        }
    }

    /// Lays the items out in order, as an iPhone does when it takes new screens.
    ///
    /// Icons fill the places from the top left corner. A widget goes to the first start with
    /// nothing in its way. When there is none, or when that would leave a whole row empty above it,
    /// the widget goes to the start before, and the icons that were there move on. This agrees with
    /// what was measured on iOS 27.3, but the iPhone has the last word, which is why Griddo always
    /// reads the screens again after a write.
    ///
    /// The result has one entry per item, with `None` for those that do not fit or whose
    /// size is unknown.
    pub fn arrange<'a>(&self, sizes: impl IntoIterator<Item = &'a GridSize>) -> Vec<Option<Cell>> {
        // The places that no widget takes, by row and column.
        let mut open: Vec<usize> = (0..self.page_slots()).collect();
        let mut icons = Vec::new();
        let mut cells = Vec::new();
        for (index, size) in sizes.into_iter().enumerate() {
            let cell = match self.span(size) {
                Some(Span::ICON) => {
                    icons.push(index);
                    None
                }
                Some(span) => self.widget_place(&open, icons.len(), span),
                None => None,
            };
            if let Some(cell) = cell {
                open.retain(|slot| self.slots_of(cell).all(|taken| taken != *slot));
            }
            cells.push(cell);
        }
        for (index, slot) in icons.into_iter().zip(open) {
            cells[index] = self.cells(Span::ICON, 1).nth(slot);
        }
        cells
    }

    /// The order in which the iPhone lists these items once they are on a screen: by row and then
    /// by column. An icon that fills a gap comes before the widget that left it there.
    ///
    /// `None` when something has no place, because then nobody can tell what the screen looks like.
    pub fn listed_order<'a>(
        &self,
        sizes: impl IntoIterator<Item = &'a GridSize>,
    ) -> Option<Vec<usize>> {
        let cells: Vec<Cell> = self.arrange(sizes).into_iter().collect::<Option<_>>()?;
        let mut order: Vec<usize> = (0..cells.len()).collect();
        order.sort_by_key(|&index| (cells[index].row, cells[index].column));
        Some(order)
    }

    /// Whether all the items fit together on one screen.
    pub fn fits<'a>(&self, sizes: impl IntoIterator<Item = &'a GridSize>) -> bool {
        self.arrange(sizes).iter().all(Option::is_some)
    }

    /// Where a widget goes when it comes after so many icons.
    fn widget_place(&self, open: &[usize], icons: usize, span: Span) -> Option<Cell> {
        if span.slots() == 0 || icons + span.slots() > open.len() {
            return None;
        }
        let is_free = |slot: &usize| open[icons..].contains(slot);
        let is_empty = |row| (0..self.columns).all(|column| is_free(&self.slot(column, row)));
        let mut before = None;
        for cell in self.cells(span, span.rows.min(WIDGET_STEP)) {
            if self.slots_of(cell).all(|slot| is_free(&slot)) {
                let leaves_a_gap = (0..cell.row).any(is_empty);
                return before.filter(|_| leaves_a_gap).or(Some(cell));
            }
            if self.slots_of(cell).all(|slot| open.contains(&slot)) {
                before = Some(cell);
            }
        }
        before
    }

    /// The places where something of this size may start, by row and column.
    fn cells(&self, span: Span, row_step: u8) -> impl Iterator<Item = Cell> + use<> {
        let starts = |all: u8, size: u8, step: u8| {
            let last = all.checked_sub(size);
            last.into_iter()
                .flat_map(move |last| (0..=last).step_by(usize::from(step)))
        };
        let rows = starts(self.rows, span.rows, row_step);
        let columns = starts(self.columns, span.columns, span.columns);
        rows.flat_map(move |row| {
            let columns = columns.clone();
            columns.map(move |column| Cell { column, row, span })
        })
    }

    /// The number of a place, counted by row from the top left corner.
    pub(crate) fn slot(&self, column: u8, row: u8) -> usize {
        usize::from(row) * usize::from(self.columns) + usize::from(column)
    }

    fn slots_of(&self, cell: Cell) -> impl Iterator<Item = usize> {
        let rows = cell.row..cell.row + cell.span.rows;
        rows.flat_map(move |row| {
            let columns = cell.column..cell.column + cell.span.columns;
            columns.map(move |column| self.slot(column, row))
        })
    }
}

fn replace<T: TryFrom<u64>>(target: &mut T, metrics: &Dictionary, key: &str) {
    let value = match metrics.get(key) {
        Some(Value::Integer(value)) => value.as_unsigned(),
        Some(Value::Real(value)) if value.fract() == 0.0 && *value >= 0.0 => Some(*value as u64),
        _ => None,
    };
    if let Some(value) = value
        .filter(|value| *value > 0)
        .and_then(|value| T::try_from(value).ok())
    {
        *target = value;
    }
}
