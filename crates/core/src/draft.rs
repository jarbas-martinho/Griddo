//! The layout that a person is working on, before anything goes to the iPhone.

use crate::{
    check::{self, Problem},
    edit::{self, Edit, EditError, Place},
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
    /// Whether the person left empty places on the iPhone. The original has them closed already,
    /// as any write does.
    has_gaps: bool,
    now: Step,
    undone: Vec<Step>,
    past: Vec<Step>,
}

/// What is asked for at one moment of the work.
#[derive(Clone, Debug)]
struct Step {
    layout: Layout,
    /// Whether closing the empty places is wanted too. Without it, a layout like the original has
    /// nothing to change.
    closes_gaps: bool,
}

impl Draft {
    pub fn new(snapshot: Snapshot, grid: GridSpec) -> Self {
        let original = as_listed(snapshot.layout(), &snapshot, &grid);
        let now = Step {
            layout: original.clone(),
            closes_gaps: false,
        };
        Self {
            has_gaps: original != snapshot.layout().normalized(),
            now,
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
        &self.now.layout
    }

    /// Makes one change. It is refused when something would not fit, and then the draft stays as
    /// it was.
    pub fn apply(&mut self, edit: &Edit) -> Result<(), EditError> {
        self.step_to(&self.preview(edit)?, self.now.closes_gaps);
        Ok(())
    }

    /// What a change would give, or why it would be refused.
    ///
    /// Screens and folders that it leaves empty are still there, so that their numbers and the
    /// positions on them stay the same while the person drags.
    pub fn preview(&self, edit: &Edit) -> Result<Layout, EditError> {
        let layout = edit::preview(edit, self.layout(), &self.snapshot, &self.grid)?;
        let problems = check::problems(&self.snapshot, &layout, &self.grid);
        match problems.into_iter().next() {
            Some(problem) => Err(EditError::DoesNotFit(problem)),
            None => Ok(layout),
        }
    }

    /// Makes one change, and what does not fit goes to the next screen with room. What was picked
    /// stays on the screen that was asked for, and it is the others that make room.
    ///
    /// Folders without a name get `folder_name`.
    pub fn apply_making_room(&mut self, edit: &Edit, folder_name: &str) -> Result<(), EditError> {
        let mut edit = edit.clone();
        loop {
            let asked = edit::apply(&edit, self.layout(), &self.snapshot, &self.grid)?;
            let layout = repair(&asked, &self.snapshot, &self.grid, folder_name)?;
            if edit::is_done(&edit, &asked, &layout) || !self.one_place_before(&mut edit) {
                self.step_to(&layout, self.now.closes_gaps);
                return Ok(());
            }
        }
    }

    /// Asks for one place before on the same screen. Returns whether there was one.
    fn one_place_before(&self, edit: &mut Edit) -> bool {
        let Edit::Move {
            to: Place::Screen { screen, index },
            ..
        } = edit
        else {
            return false;
        };
        let last = self.layout().pages.get(*screen).map_or(0, Vec::len);
        let Some(before) = (*index).min(last).checked_sub(1) else {
            return false;
        };
        *index = before;
        true
    }

    /// Replaces the whole layout in one step, such as with a suggestion.
    pub fn replace(&mut self, layout: &Layout) -> Result<(), CoreError> {
        self.snapshot.check_items(layout)?;
        self.step_to(layout, false);
        Ok(())
    }

    /// The same for the screens that the person wants to see on the iPhone, such as those of a
    /// backup. They are a change even when closing the empty places is all that is left to do.
    pub fn ask_for(&mut self, layout: &Layout) -> Result<(), CoreError> {
        self.snapshot.check_items(layout)?;
        self.step_to(layout, !self.is_on_the_iphone(layout));
        Ok(())
    }

    /// Whether closing the empty places is part of what the person asked for.
    pub fn closes_gaps(&self) -> bool {
        self.now.closes_gaps
    }

    /// Whether the iPhone already lists its screens like this.
    pub fn is_on_the_iphone(&self, layout: &Layout) -> bool {
        let now = self.snapshot.layout().normalized();
        layout.normalized() == now || self.as_listed(layout) == now
    }

    /// Any layout of these items in the order in which the iPhone would list it.
    pub fn as_listed(&self, layout: &Layout) -> Layout {
        as_listed(layout, &self.snapshot, &self.grid)
    }

    /// Goes one step back. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.now, previous);
        self.undone.push(current);
        true
    }

    /// Repeats a step that was undone. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.undone.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.now, next);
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
        self.now.layout != self.original || self.now.closes_gaps
    }

    /// Where each entry of each screen goes, in the same order. `None` for what does not fit.
    pub fn cells(&self) -> Vec<Vec<Option<Cell>>> {
        self.cells_of(self.layout())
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
        let mut layout = self.layout().clone();
        for id in coming_back {
            let mut last = layout.pages.pop().unwrap_or_default();
            last.push(Entry::item(id.clone()));
            let has_a_place = self.arrange(&last).last().is_some_and(Option::is_some);
            let on_the_next = if has_a_place { None } else { last.pop() };
            layout.pages.push(last);
            layout.pages.extend(on_the_next.map(|entry| vec![entry]));
        }
        self.as_listed(&layout)
    }

    /// What has to be solved before the draft can be written.
    pub fn problems(&self) -> Vec<Problem> {
        check::problems(&self.snapshot, self.layout(), &self.grid)
    }

    fn step_to(&mut self, layout: &Layout, closes_gaps: bool) {
        let next = Step {
            layout: self.as_listed(layout),
            closes_gaps: closes_gaps && self.has_gaps,
        };
        // The empty places only matter when there is nothing else to change.
        let is_same = next.layout == self.now.layout
            && (next.layout != self.original || next.closes_gaps == self.now.closes_gaps);
        if !is_same {
            self.past.push(std::mem::replace(&mut self.now, next));
            self.undone.clear();
        }
    }
}
