//! How many things fit on a screen, in the dock and in a folder.

use std::collections::BTreeMap;

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};

use crate::item::GridSize;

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

    /// Lays the items out in order, each in the first free place where it fits.
    ///
    /// The result has one entry per item, with `None` for those that do not fit or whose
    /// size is unknown. The iPhone has the last word, which is why Griddo always reads the
    /// screens again after a write.
    pub fn arrange<'a>(&self, sizes: impl IntoIterator<Item = &'a GridSize>) -> Vec<Option<Cell>> {
        let mut taken = vec![false; self.page_slots()];
        sizes
            .into_iter()
            .map(|size| {
                let span = self.span(size)?;
                let cell = self.first_free(&taken, span)?;
                for index in self.slots_of(cell) {
                    taken[index] = true;
                }
                Some(cell)
            })
            .collect()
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

    fn first_free(&self, taken: &[bool], span: Span) -> Option<Cell> {
        if span.slots() == 0 || span.columns > self.columns || span.rows > self.rows {
            return None;
        }
        let last_row = self.rows - span.rows;
        let last_column = self.columns - span.columns;
        (0..=last_row)
            .flat_map(|row| {
                (0..=last_column)
                    .step_by(usize::from(span.columns))
                    .map(move |column| Cell { column, row, span })
            })
            .find(|cell| self.slots_of(*cell).all(|index| !taken[index]))
    }

    fn slots_of(&self, cell: Cell) -> impl Iterator<Item = usize> + use<> {
        let width = usize::from(self.columns);
        let columns = usize::from(cell.column)..usize::from(cell.column + cell.span.columns);
        let rows = usize::from(cell.row)..usize::from(cell.row + cell.span.rows);
        rows.flat_map(move |row| columns.clone().map(move |column| row * width + column))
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
