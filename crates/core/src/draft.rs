//! The layout that a person is working on, before anything goes to the iPhone.

use crate::{
    check::{self, Problem},
    edit::{self, Edit, EditError},
    error::CoreError,
    grid::{Cell, GridSpec},
    item::ItemId,
    layout::{Entry, Layout},
    order::as_listed,
    repair::repair,
    snapshot::Snapshot,
};

/// A layout that starts as the iPhone showed it and changes one step at a time.
///
/// It is always in the order of [`as_listed`], so that what is sent is also what comes back.
#[derive(Clone, Debug)]
pub struct Draft {
    snapshot: Snapshot,
    grid: GridSpec,
    original: Layout,
    layout: Layout,
    undone: Vec<Layout>,
    past: Vec<Layout>,
}

impl Draft {
    pub fn new(snapshot: Snapshot, grid: GridSpec) -> Self {
        let original = as_listed(snapshot.layout(), &snapshot, &grid);
        Self {
            layout: original.clone(),
            original,
            snapshot,
            grid,
            undone: Vec::new(),
            past: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn grid(&self) -> &GridSpec {
        &self.grid
    }

    /// The layout before any change.
    pub fn original(&self) -> &Layout {
        &self.original
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Makes one change. It is refused when something would not fit, and then the draft stays as
    /// it was.
    pub fn apply(&mut self, edit: &Edit) -> Result<(), EditError> {
        self.step_to(&self.preview(edit)?);
        Ok(())
    }

    /// What a change would give, or why it would be refused.
    ///
    /// Screens and folders that it leaves empty are still there, so that their numbers and the
    /// positions on them stay the same while the person drags.
    pub fn preview(&self, edit: &Edit) -> Result<Layout, EditError> {
        let layout = edit::preview(edit, &self.layout, &self.snapshot, &self.grid)?;
        let problems = check::problems(&self.snapshot, &layout, &self.grid);
        match problems.into_iter().next() {
            Some(problem) => Err(EditError::DoesNotFit(problem)),
            None => Ok(layout),
        }
    }

    /// Makes one change, and what does not fit goes to the next screen with room.
    ///
    /// Folders without a name get `folder_name`.
    pub fn apply_making_room(&mut self, edit: &Edit, folder_name: &str) -> Result<(), EditError> {
        let layout = edit::apply(edit, &self.layout, &self.snapshot, &self.grid)?;
        let layout = repair(&layout, &self.snapshot, &self.grid, folder_name)?;
        self.step_to(&layout);
        Ok(())
    }

    /// Replaces the whole layout in one step, such as with a suggestion or a backup.
    pub fn replace(&mut self, layout: &Layout) -> Result<(), CoreError> {
        self.snapshot.check_items(layout)?;
        self.step_to(layout);
        Ok(())
    }

    /// Goes one step back. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.layout, previous);
        self.undone.push(current);
        true
    }

    /// Repeats a step that was undone. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.undone.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.layout, next);
        self.past.push(current);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Whether writing the draft would change anything on the iPhone.
    pub fn is_changed(&self) -> bool {
        self.layout != self.original
    }

    /// Where each entry of each screen goes, in the same order. `None` for what does not fit.
    pub fn cells(&self) -> Vec<Vec<Option<Cell>>> {
        self.cells_of(&self.layout)
    }

    /// The same for another layout with the items of this read.
    pub fn cells_of(&self, layout: &Layout) -> Vec<Vec<Option<Cell>>> {
        let pages = layout.pages.iter();
        pages.map(|page| self.arrange(page)).collect()
    }

    fn arrange(&self, page: &[Entry]) -> Vec<Option<Cell>> {
        let sizes = page
            .iter()
            .map(|entry| check::size_of(&self.snapshot, entry));
        self.grid.arrange(sizes)
    }

    /// The draft as a write should leave it.
    ///
    /// The iPhone puts the apps that are only in the App Library at the end of the last screen.
    /// When it is full, they go on to a new one.
    pub fn after_a_write<'a>(&self, coming_back: impl IntoIterator<Item = &'a ItemId>) -> Layout {
        let mut layout = self.layout.clone();
        for id in coming_back {
            let mut last = layout.pages.pop().unwrap_or_default();
            last.push(Entry::item(id.clone()));
            let has_a_place = self.arrange(&last).last().is_some_and(Option::is_some);
            let on_the_next = if has_a_place { None } else { last.pop() };
            layout.pages.push(last);
            layout.pages.extend(on_the_next.map(|entry| vec![entry]));
        }
        as_listed(&layout, &self.snapshot, &self.grid)
    }

    /// What has to be solved before the draft can be written.
    pub fn problems(&self) -> Vec<Problem> {
        check::problems(&self.snapshot, &self.layout, &self.grid)
    }

    fn step_to(&mut self, layout: &Layout) {
        let layout = as_listed(layout, &self.snapshot, &self.grid);
        if layout != self.layout {
            self.past.push(std::mem::replace(&mut self.layout, layout));
            self.undone.clear();
        }
    }
}
