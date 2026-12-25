//! Anything shown in the table editor: rows and columns of text over the
//! project. The master data lists (`sheet.rs`) and the views of the plans
//! (`mic_grid.rs` …) implement [`Grid`]; copy and paste (TSV, as Excel and
//! Numbers use it) work the same for all of them.

use crate::model::{Project, COLORS};
use crate::time::{parse_duration, parse_number};
use std::cmp::Ordering;

/// What a column holds (decides the editor and the parsing).
#[derive(Clone, Debug, PartialEq)]
pub enum ColKind {
    Text,
    /// A number (e.g. a frequency in MHz).
    Number,
    /// A duration typed as "m:ss".
    Duration,
    /// One of [`crate::model::COLORS`].
    Color,
    /// One of a fixed set of words (the editor offers them in a menu).
    Choice(Vec<String>),
    /// A person from the cast, by name.
    Person,
    /// Shown, not edited (worked out from other data).
    Fixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: String,
    pub kind: ColKind,
    /// Suggested width in points.
    pub width: f32,
}

pub fn col(title: impl Into<String>, kind: ColKind, width: f32) -> Column {
    Column {
        title: title.into(),
        kind,
        width,
    }
}

/// How a single cell is marked (on top of the row colour).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellMark {
    /// Colour name of the cell ([`crate::model::COLORS`]).
    pub color: String,
    /// Draw it as a problem.
    pub warn: bool,
    /// Shown when the pointer rests on the cell.
    pub hint: String,
    /// Faint text for an empty cell, with a faint colour (mic plot: still
    /// wearing the transmitter, but off stage).
    pub ghost: String,
}

pub trait Grid {
    /// Names the table (undo steps and the editor's state are kept per key).
    fn key(&self) -> String;
    fn columns(&self, p: &Project) -> Vec<Column>;
    fn len(&self, p: &Project) -> usize;
    /// The text shown in (and edited from) a cell.
    fn text(&self, p: &Project, row: usize, col: usize) -> String;
    /// Set a cell from text. On an error nothing changes.
    fn set(&self, p: &mut Project, row: usize, col: usize, value: &str) -> Result<(), String>;

    /// The row's colour name ("" = none).
    fn color(&self, _p: &Project, _row: usize) -> String {
        String::new()
    }
    fn mark(&self, _p: &Project, _row: usize, _col: usize) -> Option<CellMark> {
        None
    }
    /// Rows can be added, removed and moved.
    fn editable_rows(&self) -> bool {
        false
    }
    /// Insert an empty row at `at`; returns its index.
    fn insert(&self, _p: &mut Project, at: usize) -> usize {
        at
    }
    fn remove(&self, _p: &mut Project, _rows: &[usize]) {}
    /// Move rows before the row at `to`; returns their new indices.
    fn move_rows(&self, _p: &mut Project, rows: &[usize], _to: usize) -> Vec<usize> {
        rows.to_vec()
    }
}

/// The given rows as TSV (all columns).
pub fn copy(g: &dyn Grid, p: &Project, rows: &[usize]) -> String {
    let cols = g.columns(p).len();
    let grid: Vec<Vec<String>> = rows
        .iter()
        .map(|r| (0..cols).map(|c| g.text(p, *r, c)).collect())
        .collect();
    to_tsv(&grid)
}

/// Paste a TSV grid with its top left cell at (`row`, `column`); rows are
/// added at the end as needed (where the grid allows it). Fixed columns are
/// skipped. Returns the rows touched and one message per cell that could not
/// be read (those cells are left as they were).
pub fn paste(
    g: &dyn Grid,
    p: &mut Project,
    row: usize,
    column: usize,
    tsv: &str,
) -> (Vec<usize>, Vec<String>) {
    let rows: Vec<usize> = (row..g.len(p)).collect();
    paste_rows(g, p, &rows, column, tsv)
}

/// Like [`paste`], into these rows from top to bottom (a table that is
/// sorted or filtered); what is left over is added at the end.
pub fn paste_rows(
    g: &dyn Grid,
    p: &mut Project,
    rows: &[usize],
    column: usize,
    tsv: &str,
) -> (Vec<usize>, Vec<String>) {
    let grid = parse_tsv(tsv);
    let cols = g.columns(p);
    // Whole rows (as copying gives them) go in as whole rows, wherever the
    // cursor is.
    let whole = cols.len() > 1 && grid.iter().all(|r| r.len() == cols.len());
    let column = if whole { 0 } else { column };
    let mut touched = Vec::new();
    let mut errors = Vec::new();
    for (i, cells) in grid.iter().enumerate() {
        let r = match rows.get(i) {
            Some(r) => *r,
            None if g.editable_rows() => {
                let n = g.len(p);
                g.insert(p, n)
            }
            None => break,
        };
        touched.push(r);
        for (j, cell) in cells.iter().enumerate() {
            let c = column + j;
            let Some(column) = cols.get(c) else { break };
            if column.kind == ColKind::Fixed {
                continue;
            }
            if let Err(e) = g.set(p, r, c, cell) {
                errors.push(format!("row {}, {}: {e}", r + 1, column.title));
            }
        }
    }
    (touched, errors)
}

/// Empty every cell of these rows (cut). What cannot be empty stays.
pub fn clear(g: &dyn Grid, p: &mut Project, rows: &[usize]) {
    let cols = g.columns(p);
    for r in rows {
        for (c, _) in cols
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind != ColKind::Fixed)
        {
            if *r < g.len(p) && !g.text(p, *r, c).is_empty() {
                let _ = g.set(p, *r, c, "");
            }
        }
    }
}

/// The rows that contain every word of `filter`, in the order of a column
/// (`sort`: the column, and whether from the largest to the smallest). Empty
/// cells come last either way, equal ones stay in the project's order.
pub fn arrange(g: &dyn Grid, p: &Project, sort: Option<(usize, bool)>, filter: &str) -> Vec<usize> {
    let cols = g.columns(p);
    let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let mut rows: Vec<usize> = (0..g.len(p))
        .filter(|r| {
            words.is_empty() || {
                let cells: Vec<String> = (0..cols.len())
                    .map(|c| g.text(p, *r, c).to_lowercase())
                    .collect();
                words.iter().all(|w| cells.iter().any(|c| c.contains(w)))
            }
        })
        .collect();
    if let Some((c, down)) = sort {
        if let Some(kind) = cols.get(c).map(|c| &c.kind) {
            let mut keyed: Vec<(String, usize)> = rows
                .into_iter()
                .map(|r| (g.text(p, r, c).trim().to_lowercase(), r))
                .collect();
            keyed.sort_by(|(a, _), (b, _)| {
                let o = compare(kind, a, b);
                match a.is_empty() || b.is_empty() {
                    true => a.is_empty().cmp(&b.is_empty()),
                    false if down => o.reverse(),
                    false => o,
                }
            });
            rows = keyed.into_iter().map(|(_, r)| r).collect();
        }
    }
    rows
}

/// Bring the rows into this order for good.
pub fn reorder(g: &dyn Grid, p: &mut Project, order: &[usize]) {
    let mut now: Vec<usize> = (0..g.len(p)).collect();
    for (to, want) in order.iter().enumerate() {
        if let Some(from) = now.iter().position(|r| r == want).filter(|f| *f != to) {
            g.move_rows(p, &[from], to);
            let r = now.remove(from);
            now.insert(to.min(now.len()), r);
        }
    }
}

/// Two texts of a column (lower case) by what they mean.
fn compare(kind: &ColKind, a: &str, b: &str) -> Ordering {
    let by = |f: &dyn Fn(&str) -> Option<f64>| match (f(a), f(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        // What cannot be read comes after the rest.
        (x, y) => x.is_none().cmp(&y.is_none()),
    };
    let place = |list: &[String]| {
        let at = |t: &str| list.iter().position(|c| c.to_lowercase() == t);
        by(&|t| at(t).map(|i| i as f64))
    };
    let first = match kind {
        ColKind::Number => by(&parse_number),
        ColKind::Duration => by(&parse_duration),
        ColKind::Choice(c) => place(c),
        ColKind::Color => place(&COLORS.map(str::to_string)),
        _ => Ordering::Equal,
    };
    first.then_with(|| natural(a, b))
}

/// "tx 2" before "tx 10".
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a, b);
    let digits = |t: &str| t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    loop {
        let (n, m) = (digits(x), digits(y));
        if n > 0 && m > 0 {
            let (i, j) = (
                x[..n].trim_start_matches('0'),
                y[..m].trim_start_matches('0'),
            );
            let o = i.len().cmp(&j.len()).then_with(|| i.cmp(j));
            if o != Ordering::Equal {
                return o;
            }
            (x, y) = (&x[n..], &y[m..]);
            continue;
        }
        let (mut i, mut j) = (x.chars(), y.chars());
        match (i.next(), j.next()) {
            (Some(c), Some(d)) if c == d => (x, y) = (i.as_str(), j.as_str()),
            (c, d) => return c.cmp(&d).then_with(|| a.cmp(b)),
        }
    }
}

/// Cells to TSV; cells with tabs, line breaks or quotes are quoted (as Excel does).
pub fn to_tsv(grid: &[Vec<String>]) -> String {
    let cell = |s: &String| {
        if s.contains(['\t', '\n', '\r', '"']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.clone()
        }
    };
    grid.iter()
        .map(|row| row.iter().map(cell).collect::<Vec<_>>().join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// TSV to cells (Excel quoting understood; a trailing line break ignored).
pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    let mut at_start = true;
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' if at_start => {
                quoted = true;
                at_start = false;
            }
            '\t' => {
                row.push(std::mem::take(&mut cell));
                at_start = true;
            }
            // Old Mac files end their lines with a return alone.
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                at_start = true;
            }
            _ => {
                cell.push(c);
                at_start = false;
            }
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Sheet;

    fn tx(rows: &str) -> Project {
        let mut p = Project::default();
        let (_, errors) = paste(&Sheet::Transmitters, &mut p, 0, 0, rows);
        assert!(errors.is_empty(), "{errors:?}");
        p
    }
    fn names(p: &Project, rows: &[usize]) -> Vec<String> {
        rows.iter()
            .map(|r| Sheet::Transmitters.text(p, *r, 1))
            .collect()
    }

    #[test]
    fn rows_are_sorted_by_what_a_column_means() {
        let g = Sheet::Transmitters;
        let p = tx("10\tTx 10\t\t\t518.25\n2\tTx 2\t\t\t1785.5\n\tspare\n1\ttx 1\t\t\t518.2");
        let by = |c, down| names(&p, &arrange(&g, &p, Some((c, down)), ""));
        assert_eq!(by(0, false), ["tx 1", "Tx 2", "Tx 10", "spare"]);
        assert_eq!(by(0, true), ["Tx 10", "Tx 2", "tx 1", "spare"]);
        assert_eq!(by(1, false), ["spare", "tx 1", "Tx 2", "Tx 10"]);
        assert_eq!(by(4, false), ["tx 1", "Tx 10", "Tx 2", "spare"]);
        assert_eq!(
            names(&p, &arrange(&g, &p, None, "TX 518")),
            ["Tx 10", "tx 1"]
        );
        assert!(arrange(&g, &p, Some((0, false)), "nobody").is_empty());
        assert_eq!(natural("a", "a"), Ordering::Equal);
        assert_eq!(natural("ä2", "ä10"), Ordering::Less);
    }

    #[test]
    fn a_sorted_order_can_be_kept() {
        let g = Sheet::Transmitters;
        let mut p = tx("3\tc\n1\ta\n4\td\n2\tb");
        let order = arrange(&g, &p, Some((0, false)), "");
        reorder(&g, &mut p, &order);
        assert_eq!(names(&p, &[0, 1, 2, 3]), ["a", "b", "c", "d"]);
    }

    #[test]
    fn whole_rows_are_pasted_as_whole_rows() {
        let g = Sheet::Transmitters;
        let mut p = tx("1\ta\n2\tb\n3\tc");
        let text = copy(&g, &p, &[0]);
        // The cursor is on "Name" of the last row.
        paste(&g, &mut p, 2, 1, &text);
        assert_eq!(names(&p, &[0, 1, 2]), ["a", "b", "a"]);
        assert_eq!(g.text(&p, 2, 0), "1");
        // Single cells still go where the cursor is, into the rows shown.
        let (rows, _) = paste_rows(&g, &mut p, &[2, 0], 1, "x\ny\nz");
        assert_eq!(rows, [2, 0, 3]);
        assert_eq!(names(&p, &[0, 1, 2, 3]), ["y", "b", "x", "z"]);
        clear(&g, &mut p, &[1]);
        assert_eq!(names(&p, &[0, 1, 2, 3]), ["y", "", "x", "z"]);
        assert_eq!(g.text(&p, 1, 0), "");
    }
}
