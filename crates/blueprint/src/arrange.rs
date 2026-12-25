//! Which rows a table shows, and in which order: sorted by a column, filtered
//! by a text. Only the view: the project keeps its order.
//!
//! The order stands still while the table is edited (a row must not jump away
//! under the cursor); it is worked out again when the sorting or the filter
//! changes, or the project somewhere else.

use bp_core::grid::{self, Column, Grid};
use bp_core::model::Project;
use std::sync::Arc;

/// What an order was worked out for.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    generation: u64,
    len: usize,
    sort: Option<(usize, bool)>,
    filter: String,
}

#[derive(Clone, Debug, Default)]
pub struct Arrange {
    /// Column, and whether from the largest to the smallest.
    pub sort: Option<(usize, bool)>,
    /// Rows must contain every word of it.
    pub filter: String,
    order: Arc<Vec<usize>>,
    made: Option<Made>,
}

impl Arrange {
    /// Not all rows in the project's order.
    pub fn active(&self) -> bool {
        self.sort.is_some() || !self.filter.trim().is_empty()
    }

    pub fn filtered(&self) -> bool {
        !self.filter.trim().is_empty()
    }

    pub fn clear(&mut self) {
        self.sort = None;
        self.filter.clear();
    }

    /// The rows to show, from top to bottom.
    pub fn order(&self) -> Arc<Vec<usize>> {
        self.order.clone()
    }

    /// Up, down, the project's order again.
    pub fn sort_by(&mut self, col: usize) {
        self.sort = match self.sort {
            Some((c, false)) if c == col => Some((col, true)),
            Some((c, true)) if c == col => None,
            _ => Some((col, false)),
        };
    }

    /// Work the order out again where something changed.
    pub fn update(&mut self, g: &dyn Grid, p: &Project, columns: &[Column], generation: u64) {
        if self.sort.is_some_and(|(c, _)| c >= columns.len()) {
            self.sort = None;
        }
        let len = g.len(p);
        let now = Made {
            // Without sorting and filter it does not matter what changed.
            generation: if self.active() { generation } else { 0 },
            len,
            sort: self.sort,
            filter: self.filter.clone(),
        };
        if self.made.as_ref() == Some(&now) {
            return;
        }
        self.order = Arc::new(if self.active() {
            grid::arrange(g, p, self.sort, &self.filter)
        } else {
            (0..len).collect()
        });
        self.made = Some(now);
    }

    /// The table itself changed the project (`before` → `after`): keep the
    /// order as it is, changed by `f`. Nothing to do where the order is old
    /// anyway.
    fn keep(&mut self, before: u64, after: u64, len: usize, f: impl FnOnce(&mut Vec<usize>)) {
        if !self.active() {
            return;
        }
        if let Some(m) = self.made.as_mut().filter(|m| m.generation == before) {
            m.generation = after;
            m.len = len;
            f(Arc::make_mut(&mut self.order));
        }
    }

    /// Cells were set; rows from `old_len` on are new.
    pub fn changed(&mut self, before: u64, after: u64, old_len: usize, len: usize) {
        self.keep(before, after, len, |o| {
            o.retain(|r| *r < len);
            o.extend(old_len..len);
        });
    }

    /// A row was added at `row`; show it beside `cursor` where that is its neighbour.
    pub fn inserted(&mut self, before: u64, after: u64, len: usize, row: usize, cursor: usize) {
        self.keep(before, after, len, |o| {
            let at = |r: usize| o.iter().position(|x| *x == r);
            let above = row.checked_sub(1).and_then(at).map(|i| i + 1);
            let below = at(row);
            let i = match cursor + 1 == row {
                true => above.or(below),
                false => below.or(above),
            }
            .unwrap_or(o.len());
            for r in o.iter_mut().filter(|r| **r >= row) {
                *r += 1;
            }
            o.insert(i, row);
        });
    }

    /// These rows were deleted.
    pub fn removed(&mut self, before: u64, after: u64, len: usize, rows: &[usize]) {
        self.keep(before, after, len, |o| {
            o.retain(|r| !rows.contains(r));
            for r in o.iter_mut() {
                *r -= rows.iter().filter(|x| *x < r).count();
            }
        });
    }
}
