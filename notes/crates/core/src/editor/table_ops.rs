//! 表格 operations on the document: cell / row / column selection and the
//! edits behind the table toolbar and the block menu.

use super::core::{Core, EditKind, Pos, Seg, Selection, TITLE, block_at, block_at_mut};
use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellSelKind {
    /// A rectangle dragged across cells.
    Range,
    /// Whole rows (row bar).
    Rows,
    /// Whole columns (column bar).
    Cols,
}

/// Selected cells of one table, from `anchor` to `head` (grid slots).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellSel {
    pub table: BlockId,
    pub anchor: (usize, usize),
    pub head: (usize, usize),
    pub kind: CellSelKind,
}

impl CellSel {
    /// The selected slots before merged cells widen them.
    pub fn raw(&self, t: &Table) -> CellRange {
        let (nr, nc) = (t.rows.len().max(1), t.ncols().max(1));
        let clamp = |(r, c): (usize, usize)| (r.min(nr - 1), c.min(nc - 1));
        let mut r = CellRange::span(clamp(self.anchor), clamp(self.head));
        match self.kind {
            CellSelKind::Rows => (r.left, r.right) = (0, nc - 1),
            CellSelKind::Cols => (r.top, r.bottom) = (0, nr - 1),
            CellSelKind::Range => {}
        }
        r
    }
}

/// Where a caret entering these blocks lands.
fn first_leaf(blocks: &[Block]) -> Option<BlockId> {
    let b = blocks.first()?;
    match &b.kind {
        k if k.has_text() => Some(b.id),
        BlockKind::Table(t) => t.cells().next().and_then(|(_, _, c)| first_leaf(&c.blocks)),
        k if k.is_container() => first_leaf(&b.children).or(Some(b.id)),
        _ => Some(b.id),
    }
}

/// The text blocks in a table's first row.
pub fn first_row_text(t: &Table) -> Vec<BlockId> {
    let mut out = vec![];
    t.cells().filter(|(r, _, _)| *r == 0).for_each(|(_, _, c)| text_blocks(&c.blocks, &mut out));
    out
}

pub(super) fn text_blocks(blocks: &[Block], out: &mut Vec<BlockId>) {
    for b in blocks {
        if b.kind.has_text() {
            out.push(b.id);
        }
        text_blocks(&b.children, out);
        if let BlockKind::Table(t) = &b.kind {
            for (_, _, c) in t.cells() {
                text_blocks(&c.blocks, out);
            }
        }
    }
}

impl Core {
    pub fn table(&self, id: BlockId) -> Option<&Table> {
        match &self.block(id)?.kind {
            BlockKind::Table(t) => Some(t),
            _ => None,
        }
    }

    fn table_mut(&mut self, id: BlockId) -> Option<&mut Table> {
        let p = self.path(id)?;
        match &mut block_at_mut(&mut self.doc.blocks, &p)?.kind {
            BlockKind::Table(t) => Some(t),
            _ => None,
        }
    }

    /// The innermost table cell holding `id`: (table, row, column).
    pub fn cell_of(&self, id: BlockId) -> Option<(BlockId, usize, usize)> {
        let p = self.path(id)?;
        let i = p.iter().rposition(|s| matches!(s, Seg::Cell(..)))?;
        let Seg::Cell(r, c, _) = p[i] else { return None };
        Some((block_at(&self.doc.blocks, &p[..i])?.id, r, c))
    }

    /// The cell of `table` holding `id`, in a table or block inside it too.
    pub fn cell_in(&self, table: BlockId, id: BlockId) -> Option<(usize, usize)> {
        let p = self.path(id)?;
        p.iter().enumerate().find_map(|(i, s)| match s {
            Seg::Cell(r, c, _) if block_at(&self.doc.blocks, &p[..i]).is_some_and(|b| b.id == table) => Some((*r, *c)),
            _ => None,
        })
    }

    /// The selected cells' table and rectangle (merged cells included whole).
    pub fn cell_range(&self) -> Option<(BlockId, CellRange)> {
        let s = self.cell_sel?;
        let t = self.table(s.table)?;
        Some((s.table, t.expand(s.raw(t))))
    }

    /// Top-level blocks of the selected cells.
    pub fn cell_blocks(&self) -> Vec<BlockId> {
        let Some((id, r)) = self.cell_range() else { return vec![] };
        let t = self.table(id).unwrap();
        t.cells_in(r).into_iter().flat_map(|(row, col)| t.rows[row][col].blocks.iter().map(|b| b.id)).collect()
    }

    /// Every text block in the selected cells.
    pub fn cell_text_blocks(&self) -> Vec<BlockId> {
        let Some((id, r)) = self.cell_range() else { return vec![] };
        let t = self.table(id).unwrap();
        let mut out = vec![];
        for (row, col) in t.cells_in(r) {
            text_blocks(&t.rows[row][col].blocks, &mut out);
        }
        out
    }

    /// 转为公式 on selected cells: each paragraph's words in them become one inline equation of
    /// them, cell by cell (Feishu's), as one undo step; a code block, a blank line and one holding an
    /// inline object are left. Returns how many were turned.
    pub fn cells_to_equations(&mut self) -> usize {
        let ids: Vec<BlockId> = self.cell_text_blocks().into_iter().filter(|id| {
            !self.is_code(*id) && self.text_of(*id).is_some_and(|t| !t.text.trim().is_empty() && t.runs.iter().all(|r| r.marks.inline.is_none()))
        }).collect();
        if ids.is_empty() { return 0 }
        self.checkpoint(EditKind::Other);
        self.break_coalescing();
        for id in &ids {
            let Some(t) = self.text_of(*id) else { continue };
            let mut marks = t.runs.first().map(|r| r.marks.clone()).unwrap_or_default();
            marks.code = false;
            marks.link = None;
            marks.inline = Some(crate::docxml::to_inline(InlineKind::Equation(t.plain_text())));
            let n = t.len();
            let mut ins = RichText::default();
            ins.push(crate::model::EQUATION, marks);
            if let Some(t) = self.text_mut(*id) { t.replace(0..n, &ins); }
        }
        for p in [&mut self.sel.anchor, &mut self.sel.head] {
            if ids.contains(&p.block) { p.offset = p.offset.min(crate::model::EQUATION.len()); }
        }
        ids.len()
    }

    /// The selected cells as (row, column) origins.
    pub fn selected_cells(&self) -> Vec<(usize, usize)> {
        self.cell_range().and_then(|(id, r)| Some(self.table(id)?.cells_in(r))).unwrap_or_default()
    }

    /// The selection when it is one merged cell (拆分单元格).
    pub fn merged_selected(&self) -> Option<(BlockId, usize, usize)> {
        let (id, r) = self.cell_range()?;
        let t = self.table(id)?;
        match t.cells_in(r).as_slice() {
            &[(row, col)] if t.rows[row][col].colspan > 1 || t.rows[row][col].rowspan > 1 => Some((id, row, col)),
            _ => None,
        }
    }

    /// The first selected cell, whose style the toolbar shows.
    pub fn first_selected_cell(&self) -> Option<&TableCell> {
        let (id, _) = self.cell_range()?;
        let &(r, c) = self.selected_cells().first()?;
        Some(&self.table(id)?.rows[r][c])
    }

    /// Caret at the start of the cell covering slot (r, c), clamped to the grid.
    pub fn caret_in_cell(&mut self, table: BlockId, r: usize, c: usize) {
        let Some(t) = self.table(table) else { return };
        if t.rows.is_empty() || t.ncols() == 0 {
            return;
        }
        let (r, c) = t.origin(r.min(t.rows.len() - 1), c.min(t.ncols() - 1));
        if let Some(id) = first_leaf(&t.rows[r][c].blocks) {
            self.sel = Selection::caret(Pos::new(id, 0));
        }
    }

    /// Shift+↑/↓ from the first / last text block of a cell leaves the cell's
    /// text: that one cell becomes the selection (Feishu). None anywhere else.
    pub fn cell_edge_sel(&self, id: BlockId, down: bool) -> Option<CellSel> {
        let (table, r, c) = self.cell_of(id)?;
        let mut ids = vec![];
        text_blocks(&self.table(table)?.rows.get(r)?.get(c)?.blocks, &mut ids);
        let edge = if down { ids.last() } else { ids.first() };
        (edge == Some(&id)).then_some(CellSel { table, anchor: (r, c), head: (r, c), kind: CellSelKind::Range })
    }

    /// The one cell the caret or the selected text is in, for its 填充柄 (#707). None while cells or
    /// blocks are selected, where the text goes on into another cell, and in an empty cell (nothing to carry on).
    pub fn caret_cell(&self) -> Option<CellSel> {
        if self.cell_sel.is_some() || self.in_block_mode() { return None }
        let at = self.cell_of(self.sel.head.block)?;
        if self.cell_of(self.sel.anchor.block) != Some(at) { return None }
        let (table, r, c) = at;
        let cell = self.table(table)?.rows.get(r)?.get(c)?;
        if cell.blocks.iter().all(|b| b.kind == BlockKind::Text && b.text.is_empty() && b.children.is_empty()) { return None }
        Some(CellSel { table, anchor: (r, c), head: (r, c), kind: CellSelKind::Range })
    }

    pub fn select_cells(&mut self, s: CellSel) {
        self.block_sel = None;
        self.cell_sel = Some(s);
        self.caret_in_cell(s.table, s.anchor.0, s.anchor.1);
    }

    /// One undo step changing table `id`; false when it isn't a table.
    fn edit_table(&mut self, id: BlockId, f: impl FnOnce(&mut Table)) -> bool {
        if self.table(id).is_none() {
            return false;
        }
        self.hinted(&[id], None, |c| {
            c.checkpoint(EditKind::Other);
            let t = c.table_mut(id).unwrap();
            f(t);
            t.repair();
        });
        true
    }

    fn grid_target(&self) -> Option<(BlockId, usize, usize)> {
        match self.cell_range() {
            Some((id, r)) => Some((id, r.top, r.left)),
            None => self.cell_of(self.sel.head.block),
        }
    }

    /// Only infer a grid in empty cells (#964). An explicit selection bounds the
    /// write, including when its anchor is below or to the right of the head.
    pub(super) fn paste_text_grid(&mut self, text: &str) -> bool {
        if !text.contains(['\t', '\n']) { return false }
        let Some((id, top, left)) = self.grid_target() else { return false };
        let Some(target) = self.table(id) else { return false };
        let selection = self.cell_range().map(|(_, r)| r);
        let mut source = if let Some((rows, cols)) = crate::paste::spreadsheet_rows(text) {
            // Check the destination before padding ragged clipboard rows to a rectangle.
            let (r, c) = (top + rows.len() - 1, left + cols - 1);
            if r >= target.rows.len() || c >= target.ncols() || selection.is_some_and(|s| !s.contains(r,c)) {
                if selection.is_none() { return false }
                self.notice = Some("请选中足够的空白单元格再粘贴");
                return true;
            }
            crate::paste::spreadsheet_table(rows, cols)
        } else {
            if text.contains('\t') { return false }
            let lines: Vec<_> = text.lines().collect();
            if lines.len() < 2 || lines.iter().all(|l| l.trim().is_empty()) { return false }
            // A selected range or the terminating newline of a spreadsheet column
            // makes empty rows significant. Ordinary paragraphs still paste as prose.
            if selection.is_none() && (lines.len() > target.rows.len().saturating_sub(top)
                || !text.ends_with('\n') && lines.iter().any(|l| l.trim().is_empty())) { return false }
            let parsed = crate::paste::markdown_to_blocks(text, Default::default());
            let mut blocks = parsed.into_iter();
            let mut rows = Vec::with_capacity(lines.len());
            for line in lines {
                let b = if line.trim().is_empty() { Block::text(line) } else {
                    let Some(b) = blocks.next() else { return false };
                    if b.kind != BlockKind::Text || b.text.text != line || !b.children.is_empty() { return false }
                    b
                };
                rows.push(vec![TableCell { blocks: vec![b], ..TableCell::empty() }]);
            }
            if blocks.next().is_some() { return false }
            Block::new(BlockKind::Table(Table { markdown_widths: None, rows, header_rows: 0, header_col: false, col_widths: vec![Table::MIN_WIDTH], caption: None, nowrap: vec![] }), RichText::default())
        };
        let BlockKind::Table(t) = &mut source.kind else { return false };
        let fits = t.rows.iter_mut().enumerate().all(|(y, row)| row.iter_mut().enumerate().all(|(x, src)| {
            let (r, c) = (top + y, left + x);
            if selection.is_some_and(|s| !s.contains(r, c)) { return false }
            let Some(cell) = target.rows.get(r).and_then(|row| row.get(c)) else { return false };
            let [b] = cell.blocks.as_slice() else { return false };
            if cell.rowspan != 1 || cell.colspan != 1 || b.kind != BlockKind::Text || !b.children.is_empty() || !b.text.is_empty() { return false }
            // Plain text supplies neither paragraph alignment nor background.
            // A quoted spreadsheet field can supply several paragraphs per cell.
            for line in &mut src.blocks {
                line.align = b.align;
                line.bg.clone_from(&b.bg);
            }
            true
        }));
        if !fits {
            if selection.is_none() { return false }
            self.notice = Some("请选中足够的空白单元格再粘贴");
            return true;
        }
        self.paste_blocks(vec![source]);
        true
    }

    /// Pasting exactly one table (empty paragraphs aside) into a table
    /// writes its cells from the selection's top-left (or the caret's) cell,
    /// adding rows and columns as needed, then selects them.
    pub(super) fn paste_table_matrix(&mut self, blocks: &[Block]) -> bool {
        let mut rest = blocks.iter().filter(|b| !(matches!(b.kind, BlockKind::Text) && b.text.is_empty() && b.children.is_empty()));
        let (Some(Block { kind: BlockKind::Table(src), .. }), None) = (rest.next(), rest.next()) else { return false };
        let Some((table, r0, c0)) = self.grid_target() else { return false };
        let (h, w) = (src.rows.len(), src.ncols());
        if h == 0 || w == 0 {
            return false;
        }
        // Check every destination before changing the table. A matching merge
        // has no source cell at its covered positions.
        let Some(target) = self.table(table) else { return false };
        if src.cells().any(|(r, c, _)| target.rows.get(r0 + r).and_then(|row| row.get(c0 + c)).is_some_and(TableCell::is_covered)) {
            self.notice = Some("请先拆分目标区域的合并单元格再粘贴");
            return true;
        }
        let mut src = src.clone();
        for cell in src.rows.iter_mut().flatten() { self.pasted_comments(&mut cell.blocks); }
        self.edit_table(table, |t| {
            while t.rows.len() < r0 + h {
                t.insert_row(t.rows.len());
            }
            while t.ncols() < c0 + w {
                t.insert_col(t.ncols());
            }
            for (r, c, cell) in src.cells() {
                let slot = &mut t.rows[r0 + r][c0 + c];
                if slot.is_covered() {
                    continue;
                }
                slot.blocks = cell.blocks.iter().map(|b| b.fresh_ids()).collect();
                if slot.blocks.is_empty() {
                    slot.blocks.push(Block::text(""));
                }
                if cell.bg.is_some() {
                    slot.bg = cell.bg.clone();
                }
            }
        });
        self.select_cells(CellSel { table, anchor: (r0, c0), head: (r0 + h - 1, c0 + w - 1), kind: CellSelKind::Range });
        true
    }

    /// A new row (or column) before boundary `at`; the caret goes into it.
    pub fn table_insert(&mut self, table: BlockId, cols: bool, at: usize) {
        if !self.edit_table(table, |t| if cols { t.insert_col(at) } else { t.insert_row(at) }) {
            return;
        }
        self.cell_sel = None;
        if cols { self.caret_in_cell(table, 0, at) } else { self.caret_in_cell(table, at, 0) }
    }

    /// Deletes the selected rows / columns; all of them delete the table.
    pub fn table_delete_selected(&mut self) {
        let Some(s) = self.cell_sel else { return };
        let Some(t) = self.table(s.table) else { return };
        let r = s.raw(t);
        let all = match s.kind {
            CellSelKind::Rows => r.top == 0 && r.bottom + 1 >= t.rows.len(),
            CellSelKind::Cols => r.left == 0 && r.right + 1 >= t.ncols(),
            CellSelKind::Range => return,
        };
        let first = t.cells().next().and_then(|(_, _, c)| first_leaf(&c.blocks));
        self.cell_sel = None;
        if all {
            // The unit after the table takes the first cell's place.
            let us = self.units();
            let i = first.and_then(|id| us.iter().position(|u| u.id == id));
            self.delete_block(s.table);
            let us = self.units();
            let target = i.and_then(|i| us.get(i)).or(us.last()).map(|u| u.id).unwrap_or(TITLE);
            self.sel = Selection::caret(Pos::new(target, 0));
            return;
        }
        self.edit_table(s.table, |t| match s.kind {
            CellSelKind::Rows => t.delete_rows(r.top..r.bottom + 1),
            _ => t.delete_cols(r.left..r.right + 1),
        });
        match s.kind {
            CellSelKind::Rows => self.caret_in_cell(s.table, r.top, 0),
            _ => self.caret_in_cell(s.table, 0, r.left),
        }
    }

    pub fn table_merge(&mut self) {
        let Some((id, r)) = self.cell_range() else { return };
        if self.selected_cells().len() < 2 {
            return;
        }
        self.edit_table(id, |t| t.merge(r));
        self.select_cells(CellSel { table: id, anchor: (r.top, r.left), head: (r.top, r.left), kind: CellSelKind::Range });
    }

    /// Splits the selected merged cell; the former span stays selected.
    pub fn table_unmerge(&mut self) {
        let Some((id, r, c)) = self.merged_selected() else { return };
        let cell = &self.table(id).unwrap().rows[r][c];
        let head = (r + cell.rowspan as usize - 1, c + cell.colspan as usize - 1);
        self.edit_table(id, |t| t.unmerge(r, c));
        self.select_cells(CellSel { table: id, anchor: (r, c), head, kind: CellSelKind::Range });
    }

    fn edit_cells(&mut self, f: impl Fn(&mut TableCell)) {
        let Some((id, _)) = self.cell_range() else { return };
        let cells = self.selected_cells();
        self.edit_table(id, |t| cells.iter().for_each(|&(r, c)| f(&mut t.rows[r][c])));
    }

    pub fn table_set_bg(&mut self, bg: Option<ColorName>) {
        self.edit_cells(|c| c.bg = bg.clone());
    }

    /// "middle" / "bottom"; top is the default (None).
    pub fn table_set_valign(&mut self, v: Option<&str>) {
        self.edit_cells(|c| c.valign = v.map(str::to_string));
    }

    /// A Markdown table keeps one alignment per column: every text block in
    /// the columns of the selected cells (or of the caret's cell) takes `a`.
    pub fn table_align_columns(&mut self, a: Align) {
        let (id, left, right) = match self.cell_range() {
            Some((id, r)) => (id, r.left, r.right),
            None => match self.cell_of(self.sel.head.block) {
                Some((id, _, c)) => (id, c, c),
                None => return,
            },
        };
        fn set(blocks: &mut [Block], a: Align) {
            for b in blocks {
                b.align = a;
                set(&mut b.children, a);
            }
        }
        self.edit_table(id, |t| {
            for row in &mut t.rows {
                for (c, cell) in row.iter_mut().enumerate() {
                    if c <= right && c + cell.colspan.max(1) as usize > left {
                        set(&mut cell.blocks, a);
                        // `:---`, so a theme that centres cells leaves the column where it was put
                        cell.explicit_left = a == Align::Left;
                    }
                }
            }
        });
    }

    /// Empties the selected cells (Backspace, ⌘X); the selection stays.
    pub fn table_clear_cells(&mut self) {
        let Some(s) = self.cell_sel else { return };
        self.edit_cells(|c| {
            let mut blank = Block::text("");
            if let Some(first) = c.blocks.first() {
                blank.align = first.align;
                blank.bg.clone_from(&first.bg);
            }
            c.blocks = vec![blank];
        });
        self.caret_in_cell(s.table, s.anchor.0, s.anchor.1);
    }

    /// Commits a column resize; false when nothing changed. A table that filled its text column
    /// (`Table::fits`, drawn in one `avail` wide) keeps its other columns as they were drawn.
    pub fn table_set_width(&mut self, table: BlockId, col: usize, w: f32, avail: f32) -> bool {
        let Some(widths) = self.table(table).map(|t| t.widths_in(avail)) else { return false };
        self.table_set_width_from(table, col, w, widths)
    }

    /// A full page or a theme may display narrower columns than the default automatic layout.
    pub fn table_set_width_from(&mut self, table: BlockId, col: usize, w: f32, mut widths: Vec<f32>) -> bool {
        let Some(t) = self.table(table) else { return false };
        if !w.is_finite() || t.ncols() != widths.len() || (!t.fits() && t.col_widths != widths && !crate::markdown::uses_content_widths(t))
            || widths.iter().any(|x| !x.is_finite()) { return false }
        let w = w.max(Table::MIN_WIDTH).round();
        if widths.get(col).is_none_or(|x| *x == w) {
            return false;
        }
        widths[col] = w;
        let markdown = self.markdown;
        self.edit_table(table, |t| {
            t.col_widths = widths;
            // A real drag can land exactly on the snapshot when a full page scaled the grid.
            if markdown { t.markdown_widths = Some(Default::default()); }
        })
    }

    /// 自动换行 off (`nowrap`) or on for columns `cols`; false when nothing changed.
    pub fn table_set_nowrap(&mut self, table: BlockId, cols: std::ops::Range<usize>, nowrap: bool) -> bool {
        let Some(t) = self.table(table) else { return false };
        if cols.clone().filter(|&c| c < t.ncols()).all(|c| t.nowrap(c) == nowrap) { return false; }
        self.edit_table(table, |t| t.set_nowrap(cols, nowrap))
    }

    /// 均分列宽: every column gets the average width.
    pub fn table_distribute(&mut self, table: BlockId) {
        self.table_distribute_in(table, None);
    }

    /// Full page width may have stretched an automatic Markdown table beyond its stored widths.
    pub fn table_distribute_in(&mut self, table: BlockId, displayed: Option<f32>) {
        let markdown = self.markdown;
        self.edit_table(table, |t| {
            let total = displayed.filter(|w| w.is_finite() && *w >= Table::MIN_WIDTH * t.ncols() as f32
                && !t.fits() && crate::markdown::uses_content_widths(t)).unwrap_or_else(|| t.col_widths.iter().sum());
            let avg = (total / t.col_widths.len().max(1) as f32).round();
            if markdown && t.col_widths.iter().any(|&w| w != avg) {
                t.markdown_widths = Some(Default::default());
            }
            t.col_widths.fill(avg);
        });
    }

    pub fn table_toggle_header_row(&mut self, table: BlockId) {
        self.edit_table(table, |t| t.header_rows = if t.header_rows > 0 { 0 } else { 1 });
    }

    pub fn table_toggle_header_col(&mut self, table: BlockId) {
        self.edit_table(table, |t| t.header_col = !t.header_col);
    }

    /// Moves the selected rows / columns before boundary `to`; they stay
    /// selected. False when that leaves them where they are.
    pub fn table_move_selected(&mut self, to: usize) -> bool {
        let Some(s) = self.cell_sel else { return false };
        let Some((id, r)) = self.cell_range() else { return false };
        let cols = match s.kind {
            CellSelKind::Cols => true,
            CellSelKind::Rows => false,
            CellSelKind::Range => return false,
        };
        let (a, b) = if cols { (r.left, r.right) } else { (r.top, r.bottom) };
        if (a..=b + 1).contains(&to) {
            return false;
        }
        self.edit_table(id, |t| if cols { t.move_cols(a..b + 1, to) } else { t.move_rows(a..b + 1, to) });
        let (a, b) = if to < a { (to, to + b - a) } else { (to - (b + 1 - a), to - 1) };
        let (anchor, head) = if cols { ((0, a), (0, b)) } else { ((a, 0), (b, 0)) };
        self.select_cells(CellSel { table: id, anchor, head, kind: s.kind });
        true
    }

    /// 填充柄 (#599): the selected cells carried on to slot `to`, down, up, right or left, whichever
    /// way `to` lies past them (down or up first): each line going that way goes on as a series where
    /// its cells are text in one style that has one (`table::fill::series`: numbers, 第1章, 周一 …; a
    /// bold 3, 4 goes on as a bold 5, #707), or with `Fill::Copy`, and otherwise repeats them, content,
    /// colour and alignment. Refused where a merged cell is in the way. The selection grows over the filled cells.
    pub fn table_fill(&mut self, to: (usize, usize), mode: crate::table_model::fill::Fill) -> bool {
        use crate::table_model::{self as tm, fill};
        let Some((id, r)) = self.cell_range() else { return false };
        let Some(t) = self.table(id) else { return false };
        let (nr, nc) = (t.rows.len(), t.ncols());
        let (to_r, to_c) = (to.0.min(nr.saturating_sub(1)), to.1.min(nc.saturating_sub(1)));
        // which way, and the cells it reaches
        let (down, up, right, left) = (to_r > r.bottom, to_r < r.top, to_c > r.right, to_c < r.left);
        let vertical = down || up;
        if !(vertical || right || left) { return false }
        let target = if down { CellRange { top: r.bottom + 1, bottom: to_r, ..r } } else if up { CellRange { top: to_r, bottom: r.top - 1, ..r } }
            else if right { CellRange { left: r.right + 1, right: to_c, ..r } } else { CellRange { left: to_c, right: r.left - 1, ..r } };
        let whole = CellRange { top: r.top.min(target.top), bottom: r.bottom.max(target.bottom), left: r.left.min(target.left), right: r.right.max(target.right) };
        let merged = (whole.top..=whole.bottom).any(|y| (whole.left..=whole.right).any(|x| { let c = &t.rows[y][x]; c.colspan > 1 || c.rowspan > 1 || c.is_covered() }));
        if merged { return false }
        // one line at a time along the drag: (the source slots, the target slots nearest first)
        let lines: Vec<(Vec<(usize, usize)>, Vec<(usize, usize)>)> = if vertical {
            (r.left..=r.right).map(|x| ((r.top..=r.bottom).map(|y| (y, x)).collect(),
                if down { (target.top..=target.bottom).map(|y| (y, x)).collect() } else { (target.top..=target.bottom).rev().map(|y| (y, x)).collect() })).collect()
        } else {
            (r.top..=r.bottom).map(|y| ((r.left..=r.right).map(|x| (y, x)).collect(),
                if right { (target.left..=target.right).map(|x| (y, x)).collect() } else { (target.left..=target.right).rev().map(|x| (y, x)).collect() })).collect()
        };
        let back = up || left;
        // a cell's words, when it is one line of plain text (no styles, links or objects in it)
        let plain = |c: &TableCell| -> Option<String> {
            let [b] = c.blocks.as_slice() else { return None };
            (matches!(b.kind, BlockKind::Text) && b.children.is_empty() && b.text.runs.iter().all(|r| r.marks == Marks::default()) && !b.text.text.contains('\u{fffc}')).then(|| b.text.text.clone())
        };
        // a cell's words and their style, when it is one line of text all in one style (no links, comments or objects)
        let styled = |c: &TableCell| -> Option<(String, Marks)> {
            let [b] = c.blocks.as_slice() else { return None };
            let m = b.text.runs.first().map(|r| r.marks.clone()).unwrap_or_default();
            (matches!(b.kind, BlockKind::Text) && b.children.is_empty() && m.link.is_none() && m.inline.is_none() && m.comments.is_empty()
                && b.text.runs.iter().all(|r| r.marks == m) && !b.text.text.contains('\u{fffc}')).then(|| (b.text.text.clone(), m))
        };
        let field = |ty| tm::Field { id: 0, name: String::new(), ty, opts: tm::FieldOpts::default(), desc: String::new() };
        let mut writes: Vec<((usize, usize), TableCell)> = vec![];
        for (src, dst) in &lines {
            let cells: Vec<&TableCell> = src.iter().map(|&(y, x)| &t.rows[y][x]).collect();
            // the source cell each target repeats (its look, and its content when copied)
            let like = |k: usize| if back { cells[(cells.len() - 1) - (k % cells.len())] } else { cells[k % cells.len()] };
            let words: Option<Vec<String>> = cells.iter().map(|c| styled(c).map(|(s, _)| s)).collect();
            let series: Option<Vec<String>> = words.filter(|_| mode == fill::Fill::Series).map(|w| {
                let nums: Option<Vec<f64>> = w.iter().map(|s| s.trim().parse::<f64>().ok().filter(|n| n.is_finite() && !s.trim().is_empty())).collect();
                let (f, vals) = match nums {
                    Some(n) => (field(tm::FieldType::Number), n.into_iter().map(tm::Value::Number).collect::<Vec<_>>()),
                    None => (field(tm::FieldType::Text), w.into_iter().map(tm::Value::Text).collect()),
                };
                let out = fill::series(&f, &vals, dst.len(), back, fill::Fill::Series);
                out.into_iter().map(|v| match v { tm::Value::Number(n) => if n.fract() == 0. && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }, tm::Value::Text(s) => s, _ => String::new() }).collect()
            });
            for (k, slot) in dst.iter().enumerate() {
                let from = like(k);
                let mut cell = TableCell { explicit_left: from.explicit_left, blocks: from.blocks.iter().map(Block::fresh_ids).collect(), bg: from.bg.clone(), valign: from.valign.clone(), colspan: 1, rowspan: 1 };
                if let Some(words) = &series && let Some((_, marks)) = styled(from) && let Some(b) = cell.blocks.first_mut() {
                    b.text = RichText::plain(words[k].clone());
                    for r in &mut b.text.runs { r.marks = marks.clone(); }
                }
                writes.push((*slot, cell));
            }
        }
        let changed = writes.iter().any(|((y, x), c)| { let old = &t.rows[*y][*x]; plain(old) != plain(c) || old.bg != c.bg || old.valign != c.valign || plain(old).is_none() });
        if !changed { return false }
        self.edit_table(id, |t| for ((y, x), c) in writes { t.rows[y][x] = c; });
        let anchor = if back { (whole.bottom, whole.right) } else { (whole.top, whole.left) };
        let head = if back { (whole.top, whole.left) } else { (whole.bottom, whole.right) };
        self.select_cells(CellSel { table: id, anchor, head, kind: CellSelKind::Range });
        true
    }

    /// The selected cells as a table of their own (copy).
    pub fn selected_cells_content(&self) -> Vec<Block> {
        let Some((id, r)) = self.cell_range() else { return vec![] };
        let Some(t) = self.table(id) else { return vec![] };
        let mut sub = Table {
            markdown_widths: None,
            col_widths: t.col_widths[r.left..=r.right].to_vec(),
            header_rows: if r.top == 0 { t.header_rows } else { 0 },
            header_col: t.header_col && r.left == 0,
            caption: None,
            rows: t.rows[r.top..=r.bottom].iter().map(|row| row[r.left..=r.right].to_vec()).collect(),
            nowrap: (r.left..=r.right).map(|c| t.nowrap(c)).collect(),
        };
        sub.repair();
        vec![Block::new(BlockKind::Table(sub), RichText::default()).fresh_ids()]
    }
}

#[cfg(test)]
mod tests {
    use super::{CellSel, CellSelKind};
    use crate::editor::core::{Core, Pos, Selection};
    use crate::model::*;

    fn core_with(nr: usize, nc: usize) -> (Core, BlockId) {
        let t = Table {
            markdown_widths: None,
            col_widths: vec![Table::DEFAULT_WIDTH; nc],
            header_rows: 0,
            header_col: false,
            caption: None,
            rows: (0..nr)
                .map(|r| (0..nc).map(|c| TableCell { blocks: vec![Block::text(&format!("{r}{c}"))], ..TableCell::empty() }).collect())
                .collect(),
            nowrap: vec![],
        };
        let b = Block::new(BlockKind::Table(t), RichText::default());
        let id = b.id;
        let core = Core::new(Document { title: RichText::plain("t"), blocks: vec![b, Block::text("after")], ..Default::default() });
        (core, id)
    }

    fn text(c: &Core, id: BlockId, r: usize, col: usize) -> String {
        c.table(id).unwrap().rows[r][col].blocks.iter().map(|b| b.text.text.clone()).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn clear_then_paste_keeps_paragraph_and_cell_colors_separate() {
        let (mut c, id) = core_with(2, 2);
        for (r, name) in ["red", "yellow"].into_iter().enumerate() {
            let cell = &mut c.table_mut(id).unwrap().rows[r][0];
            cell.bg = Some(ColorName("green".into()));
            cell.blocks[0].bg = Some(ColorName(name.into()));
            cell.blocks[0].align = Align::Center;
        }
        c.select_cells(CellSel { table: id, anchor: (1,0), head: (0,0), kind: CellSelKind::Range });
        let before = c.doc.clone();
        c.table_clear_cells();
        c.caret_in_cell(id, 0, 0);
        let blank = c.doc.clone();
        c.paste_markdown("\"first\r\nsecond\"\r\nthird\r\n");
        assert_eq!(text(&c, id, 0, 0), "first|second");
        assert_eq!(text(&c, id, 1, 0), "third");
        for (r, name) in ["red", "yellow"].into_iter().enumerate() {
            let cell = &c.table(id).unwrap().rows[r][0];
            assert_eq!(cell.bg, Some(ColorName("green".into())));
            for b in &cell.blocks {
                assert_eq!(b.bg, Some(ColorName(name.into())));
                assert_eq!(b.align, Align::Center);
            }
            assert_eq!(text(&c, id, r, 1), format!("{r}1"));
        }
        let painted = c.doc.clone();
        assert!(c.undo());
        assert_eq!(c.doc, blank);
        assert!(c.undo());
        assert_eq!(c.doc, before);
        assert!(c.redo() && c.redo());
        assert_eq!(c.doc, painted);
    }

    #[test]
    fn matrix_paste_rejects_a_covered_destination_before_writing_or_growing() {
        let (mut c, id) = core_with(2, 3);
        let initial = c.doc.clone();
        c.select_cells(CellSel { table: id, anchor: (1, 1), head: (1, 2), kind: CellSelKind::Range });
        c.table_merge();
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 2), kind: CellSelKind::Range });
        let merged = c.doc.clone();
        let source = core_with(3, 4).0;
        c.paste_blocks(source.doc.blocks[..1].to_vec());
        assert!(c.notice.take().is_some());
        assert_eq!(c.doc, merged);
        assert!(c.undo());
        assert_eq!(c.doc, initial);
        assert!(c.redo());
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 2), kind: CellSelKind::Range });
        let copy = c.selected_cells_content();
        c.paste_blocks(copy);
        assert!(c.notice.is_none());
        assert_eq!(crate::docxml::serialize(&c.doc), crate::docxml::serialize(&merged));
    }

    #[test]
    fn paste_grid_preserves_blank_rows_and_aligned_columns() {
        let (mut c, id) = core_with(5, 2);
        c.select_cells(CellSel { table: id, anchor: (4,0), head: (1,0), kind: CellSelKind::Range });
        c.table_align_columns(Align::Right);
        c.table_clear_cells();
        let before = crate::docxml::serialize(&c.doc);
        for selected in [true, false] {
            if !selected { c.cell_sel = None; c.caret_in_cell(id, 1, 0); }
            c.paste_markdown(if selected { "one\n\nthree\nfour" } else { "one\r\n\r\nthree\r\nfour\r\n" });
            for (r, value) in ["00", "one", "", "three", "four"].iter().enumerate() {
                assert_eq!(text(&c, id, r, 0), *value);
                assert_eq!(text(&c, id, r, 1), format!("{r}1"));
                if r > 0 { assert_eq!(c.table(id).unwrap().rows[r][0].blocks[0].align, Align::Right); }
            }
            assert!(c.undo());
            assert_eq!(crate::docxml::serialize(&c.doc), before);
        }
    }

    #[test]
    fn paste_grid_preflights_every_cell_even_with_reversed_selection() {
        let (mut c, id) = core_with(4, 3);
        c.select_cells(CellSel { table: id, anchor: (2,1), head: (1,1), kind: CellSelKind::Range });
        c.table_clear_cells();
        let blank = crate::docxml::serialize(&c.doc);
        for clip in ["a\tb", "a\nb\nc"] {
            c.paste_markdown(clip);
            assert!(c.notice.take().is_some());
            assert_eq!(crate::docxml::serialize(&c.doc), blank);
        }
        c.paste_markdown("first\nlast");
        assert_eq!(text(&c, id, 1, 1), "first");
        assert_eq!(text(&c, id, 2, 1), "last");
        assert_eq!(text(&c, id, 2, 0), "20");
        let saved = crate::docxml::serialize(&c.doc);
        c.paste_markdown("overwrite\nexisting");
        assert!(c.notice.take().is_some());
        assert_eq!(crate::docxml::serialize(&c.doc), saved);
        assert!(c.undo());
        assert_eq!(crate::docxml::serialize(&c.doc), blank);
    }

    #[test]
    fn paste_single_excel_column_keeps_quoted_lines_blanks_and_neighbours() {
        let (mut c, id) = core_with(6, 2);
        c.select_cells(CellSel { table: id, anchor: (4,0), head: (1,0), kind: CellSelKind::Range });
        c.table_clear_cells();
        let before = crate::docxml::serialize(&c.doc);
        c.paste_markdown("\"a\nb\"\r\n\r\n\"x\"\"y\"\r\n\"c\td\"\r\n");
        for (r, value) in ["00", "a|b", "", "x\"y", "c\td", "50"].iter().enumerate() {
            assert_eq!(text(&c,id,r,0), *value);
            assert_eq!(text(&c,id,r,1), format!("{r}1"));
        }
        let pasted = crate::docxml::serialize(&c.doc);
        assert!(c.undo());
        assert_eq!(crate::docxml::serialize(&c.doc), before);
        assert!(c.redo());
        assert_eq!(crate::docxml::serialize(&c.doc), pasted);
    }

    #[test]
    fn spreadsheet_column_distinguishes_prose_and_preserves_occupied_cells() {
        for prose in ["\"words\"\nnext", "\"start\nend\"", "\"a\nb\" still text\nnext", "\"no end\nnext"] {
            assert!(crate::paste::spreadsheet_rows(prose).is_none());
        }
        assert!(crate::paste::tsv_table("\"one\ncell\"\r\n").is_none());
        let (mut c, id) = core_with(3, 1);
        c.select_cells(CellSel { table: id, anchor: (0,0), head: (1,0), kind: CellSelKind::Range });
        let before = crate::docxml::serialize(&c.doc);
        c.paste_markdown("\"a\nb\"\r\nend\r\n");
        assert!(c.notice.is_some());
        assert_eq!(crate::docxml::serialize(&c.doc), before);
    }

    #[test]
    fn a_range_dragged_by_its_corner_fills_on() {
        use crate::table_model::fill::Fill;
        let (mut c, id) = core_with(4, 3);
        // 5, 7 down: numbers going up by 2
        { let t = c.table_mut(id).unwrap(); t.rows[0][0].blocks = vec![Block::text("5")]; t.rows[1][0].blocks = vec![Block::text("7")]; }
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 0), kind: CellSelKind::Range });
        assert!(c.table_fill((3, 0), Fill::Series));
        assert_eq!((text(&c, id, 2, 0), text(&c, id, 3, 0)), ("9".into(), "11".into()));
        assert_eq!(c.cell_range().map(|(_, r)| (r.top, r.bottom, r.left, r.right)), Some((0, 3, 0, 0)));
        c.undo();
        assert_eq!(text(&c, id, 2, 0), "20");
        // copied instead
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 0), kind: CellSelKind::Range });
        assert!(c.table_fill((3, 0), Fill::Copy));
        assert_eq!((text(&c, id, 2, 0), text(&c, id, 3, 0)), ("5".into(), "7".into()));
        // text with a number, to the left; and a linked cell repeats as it is
        let t = c.table_mut(id).unwrap();
        t.rows[0][2].blocks = vec![Block::text("第3章")];
        t.rows[1][2].blocks[0].text.runs[0].marks.link = Some("https://a.b".into());
        c.select_cells(CellSel { table: id, anchor: (0, 2), head: (1, 2), kind: CellSelKind::Range });
        assert!(c.table_fill((0, 0), Fill::Series));
        assert_eq!((text(&c, id, 0, 1), text(&c, id, 0, 0)), ("第2章".into(), "第1章".into()));
        assert_eq!(text(&c, id, 1, 0), "12");
        assert!(c.table(id).unwrap().rows[1][0].blocks[0].text.runs[0].marks.link.is_some());
        // a merged cell in the way: nothing
        c.select_cells(CellSel { table: id, anchor: (2, 1), head: (3, 2), kind: CellSelKind::Range });
        c.table_merge();
        c.select_cells(CellSel { table: id, anchor: (0, 1), head: (0, 1), kind: CellSelKind::Range });
        assert!(!c.table_fill((3, 1), Fill::Series));
    }

    /// #707: one cell's words repeat and a whole number goes up by 1; 3, 4 go on as 5, 6, in a Markdown
    /// table's bold, centred column too (they came out as 3, 4 again).
    #[test]
    fn one_cell_and_styled_numbers_fill_on() {
        use crate::table_model::fill::Fill;
        let (mut c, id) = core_with(4, 3);
        let one = |r, col| CellSel { table: id, anchor: (r, col), head: (r, col), kind: CellSelKind::Range };
        { let t = c.table_mut(id).unwrap(); t.rows[0][0].blocks = vec![Block::text("4")]; t.rows[0][1].blocks = vec![Block::text("列表")]; }
        c.select_cells(one(0, 0));
        assert!(c.table_fill((2, 0), Fill::Series));
        assert_eq!((text(&c, id, 1, 0), text(&c, id, 2, 0), text(&c, id, 3, 0)), ("5".into(), "6".into(), "30".into()));
        c.select_cells(one(0, 1));
        assert!(c.table_fill((2, 1), Fill::Series));
        assert_eq!((text(&c, id, 1, 1), text(&c, id, 2, 1)), ("列表".into(), "列表".into()));

        let doc = crate::markdown::parse_file("| n | w |\n|:-:|---|\n| **3** | a |\n| **4** | b |\n|  |  |\n|  |  |\n", "t", None);
        let id = doc.blocks.iter().find(|b| matches!(b.kind, BlockKind::Table(_))).unwrap().id;
        let mut c = Core::new(doc);
        c.select_cells(CellSel { table: id, anchor: (1, 0), head: (2, 1), kind: CellSelKind::Range });
        assert!(c.table_fill((4, 1), Fill::Series));
        assert_eq!((text(&c, id, 3, 0), text(&c, id, 4, 0)), ("5".into(), "6".into()));
        assert_eq!((text(&c, id, 3, 1), text(&c, id, 4, 1)), ("a".into(), "b".into()));
        let b = &c.table(id).unwrap().rows[4][0].blocks[0];
        assert!(b.text.runs.iter().all(|r| r.marks.bold) && b.align == Align::Center);
    }

    /// #707: a caret or selected text in one cell is enough for its 填充柄.
    #[test]
    fn the_carets_cell_can_be_filled_from() {
        let (mut c, id) = core_with(2, 2);
        let leaf = |c: &Core, r: usize, col: usize| c.table(id).unwrap().rows[r][col].blocks[0].id;
        let (a, b) = (leaf(&c, 1, 0), leaf(&c, 1, 1));
        c.sel = Selection::caret(Pos::new(a, 1));
        let s = c.caret_cell().unwrap();
        assert_eq!((s.table, s.anchor, s.head, s.kind), (id, (1, 0), (1, 0), CellSelKind::Range));
        c.sel.anchor = Pos::new(a, 0);
        assert!(c.caret_cell().is_some());
        // on into another cell, with cells selected, in an empty cell, outside the table: none
        c.sel.head = Pos::new(b, 1);
        assert!(c.caret_cell().is_none());
        c.select_cells(s);
        assert!(c.caret_cell().is_none());
        c.cell_sel = None;
        c.table_mut(id).unwrap().rows[1][0].blocks[0].text = RichText::default();
        assert!(c.caret_cell().is_none());
        c.sel = Selection::caret(Pos::new(c.doc.blocks[1].id, 0));
        assert!(c.caret_cell().is_none());
    }

    #[test]
    fn bar_selection_covers_whole_rows_and_columns() {
        let (mut c, id) = core_with(3, 3);
        c.select_cells(CellSel { table: id, anchor: (1, 0), head: (2, 0), kind: CellSelKind::Rows });
        assert_eq!(c.selected_cells().len(), 6);
        assert_eq!(c.text_of(c.sel.head.block).unwrap().text, "10");
        c.select_cells(CellSel { table: id, anchor: (0, 2), head: (0, 2), kind: CellSelKind::Cols });
        assert_eq!(c.selected_cells(), vec![(0, 2), (1, 2), (2, 2)]);
    }

    #[test]
    fn delete_rows_and_whole_table() {
        let (mut c, id) = core_with(3, 2);
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 0), kind: CellSelKind::Rows });
        c.table_delete_selected();
        assert_eq!(c.table(id).unwrap().rows.len(), 1);
        assert_eq!(text(&c, id, 0, 0), "20");
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (0, 1), kind: CellSelKind::Cols });
        c.table_delete_selected();
        assert!(c.table(id).is_none());
        assert_eq!(c.text_of(c.sel.head.block).unwrap().text, "after");
    }

    #[test]
    fn merge_and_split() {
        let (mut c, id) = core_with(2, 3);
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 1), kind: CellSelKind::Range });
        c.table_merge();
        let t = c.table(id).unwrap();
        assert_eq!((t.rows[0][0].rowspan, t.rows[0][0].colspan), (2, 2));
        assert_eq!(text(&c, id, 0, 0), "00|01|10|11");
        assert_eq!(c.merged_selected(), Some((id, 0, 0)));
        c.table_unmerge();
        assert_eq!(c.selected_cells().len(), 4);
        assert_eq!(text(&c, id, 1, 1), "");
        assert!(c.undo() && c.undo());
        assert_eq!(text(&c, id, 1, 1), "11");
    }

    #[test]
    fn insert_puts_caret_in_new_cells() {
        let (mut c, id) = core_with(2, 2);
        c.table_insert(id, true, 1);
        assert_eq!(c.table(id).unwrap().ncols(), 3);
        assert_eq!(c.cell_of(c.sel.head.block), Some((id, 0, 1)));
        c.table_insert(id, false, 2);
        assert_eq!(c.table(id).unwrap().rows.len(), 3);
        assert_eq!(c.cell_of(c.sel.head.block), Some((id, 2, 0)));
    }

    #[test]
    fn distribute_full_page_columns_keeps_displayed_width_and_undo_restores_source() {
        let src = "| A | B |\n| --- | ---: |\n| x | 1234567 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        let id = c.doc.blocks[0].id;
        assert_eq!(c.table(id).unwrap().col_widths, [50., 80.]);
        c.table_distribute_in(id, Some(260.));
        assert_eq!(c.table(id).unwrap().col_widths, [130., 130.]);
        assert_eq!(crate::markdown::write_file(&c.doc, "", None), src);
        assert!(c.undo());
        assert_eq!(c.table(id).unwrap().col_widths, [50., 80.]);
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.redo());
        assert_eq!(c.table(id).unwrap().col_widths, [130., 130.]);
        assert!(c.table_set_width(id, 0, 150., 0.));
        c.table_distribute_in(id, Some(600.));
        assert_eq!(c.table(id).unwrap().col_widths, [140., 140.]);
    }

    #[test]
    fn cell_styles_widths_and_headers() {
        let (mut c, id) = core_with(2, 2);
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (0, 1), kind: CellSelKind::Range });
        c.table_set_bg(Some(ColorName("light-blue".into())));
        c.table_set_valign(Some("middle"));
        let t = c.table(id).unwrap();
        assert!(t.rows[0][1].bg.is_some() && t.rows[1][0].bg.is_none());
        assert_eq!(t.rows[0][0].valign.as_deref(), Some("middle"));
        assert!(c.table_set_width(id, 0, 20., 0.));
        assert_eq!(c.table(id).unwrap().col_widths[0], Table::MIN_WIDTH);
        c.table_distribute(id);
        assert_eq!(c.table(id).unwrap().col_widths, vec![75., 75.]);
        c.table_toggle_header_row(id);
        c.table_toggle_header_col(id);
        let t = c.table(id).unwrap();
        assert!(t.header_rows == 1 && t.header_col);
    }

    #[test]
    fn resizing_a_narrow_table_keeps_the_displayed_neighbours() {
        let (mut c, id) = core_with(2, 3);
        assert!(!c.table_set_width_from(id, 1, 75., vec![75.; 3]));
        assert!(c.table(id).unwrap().fits());
        assert!(c.table_set_width_from(id, 1, 100., vec![75.; 3]));
        assert_eq!(c.table(id).unwrap().col_widths, [75., 100., 75.]);
        assert!(c.undo());
        assert!(c.table(id).unwrap().fits());
    }

    #[test]
    fn resizing_a_theme_filled_markdown_table_keeps_its_neighbours_and_undo_restores_auto() {
        let src = "| A | B |\n| --- | ---: |\n| x | 1234567 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        let id = c.doc.blocks[0].id;
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.table_set_width_from(id, 1, 180., vec![100., 160.]));
        assert_eq!(c.table(id).unwrap().col_widths, [100., 180.]);
        let meta = crate::markdown::table_widths(&c.doc.blocks);
        let mut reopened = crate::markdown::parse_file(src, "t", None);
        crate::markdown::apply_table_widths(&mut reopened.blocks, &meta);
        assert_eq!(crate::markdown::table_widths(&reopened.blocks), meta);
        assert!(!c.table_set_width_from(id, 0, 150., vec![100., 160.]));
        assert!(c.undo());
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.redo());
        assert_eq!(crate::markdown::table_widths(&c.doc.blocks), meta);
        assert_eq!(crate::markdown::write_file(&c.doc, "", None), src);
    }

    #[test]
    fn sizing_a_column_of_a_fitting_table_fixes_the_rest() {
        let (mut c, id) = core_with(2, 3);
        assert!(c.table(id).unwrap().fits());
        // drawn 700 wide: 233 / 233 / 234; the middle one dragged to 300
        assert!(!c.table_set_width(id, 1, 233., 700.), "dropped where it was");
        assert!(c.table_set_width(id, 1, 300., 700.));
        let t = c.table(id).unwrap();
        assert_eq!(t.col_widths, vec![233., 300., 234.]);
        assert!(!t.fits());
        assert!(c.undo());
        assert!(c.table(id).unwrap().fits());
    }

    #[test]
    fn clear_and_copy_cells() {
        let (mut c, id) = core_with(2, 2);
        c.select_cells(CellSel { table: id, anchor: (1, 0), head: (1, 1), kind: CellSelKind::Range });
        let copied = c.selected_cells_content();
        let BlockKind::Table(t) = &copied[0].kind else { panic!() };
        assert_eq!((t.rows.len(), t.ncols()), (1, 2));
        assert_eq!(t.rows[0][1].blocks[0].text.text, "11");
        c.table_clear_cells();
        assert_eq!(text(&c, id, 1, 1), "");
        assert_eq!(text(&c, id, 0, 1), "01");
        assert!(c.cell_sel.is_some());
        assert_eq!(c.cell_text_blocks().len(), 2);
    }

    #[test]
    fn move_rows_and_columns() {
        let (mut c, id) = core_with(4, 3);
        c.select_cells(CellSel { table: id, anchor: (0, 0), head: (1, 0), kind: CellSelKind::Rows });
        // Next to themselves: nothing moves.
        assert!(!c.table_move_selected(2));
        assert!(c.table_move_selected(4));
        assert_eq!((text(&c, id, 0, 0), text(&c, id, 2, 1), text(&c, id, 3, 2)), ("20".into(), "01".into(), "12".into()));
        assert_eq!(c.cell_range().map(|(_, r)| (r.top, r.bottom)), Some((2, 3)));
        c.select_cells(CellSel { table: id, anchor: (0, 2), head: (0, 2), kind: CellSelKind::Cols });
        c.table_set_width(id, 2, 180., 0.);
        assert!(c.table_move_selected(0));
        let t = c.table(id).unwrap();
        assert_eq!(t.col_widths, vec![180., 100., 100.]);
        assert_eq!((text(&c, id, 0, 0), text(&c, id, 0, 1)), ("22".into(), "20".into()));
        assert_eq!(c.cell_range().map(|(_, r)| (r.left, r.right)), Some((0, 0)));
        assert!(c.undo());
        assert_eq!(text(&c, id, 0, 0), "20");
    }

    #[test]
    fn moved_rows_keep_merged_cells() {
        let (mut c, id) = core_with(4, 2);
        c.select_cells(CellSel { table: id, anchor: (2, 0), head: (3, 0), kind: CellSelKind::Range });
        c.table_merge();
        // Selecting row 3 takes in row 2, which the merged cell spans.
        c.select_cells(CellSel { table: id, anchor: (3, 0), head: (3, 0), kind: CellSelKind::Rows });
        assert!(c.table_move_selected(0));
        let t = c.table(id).unwrap();
        assert_eq!((t.rows[0][0].rowspan, t.rows[1][0].is_covered()), (2, true));
        assert_eq!((text(&c, id, 0, 0), text(&c, id, 0, 1), text(&c, id, 2, 0)), ("20|30".into(), "21".into(), "00".into()));
    }

    #[test]
    fn shift_past_a_cells_edge_selects_just_that_cell() {
        let (mut c, id) = core_with(2, 2);
        let cell = |c: &Core, r: usize, col: usize| c.table(id).unwrap().rows[r][col].blocks.iter().map(|b| b.id).collect::<Vec<_>>();
        // A second paragraph in cell (1, 0): only its first block leaves upward, only its last downward.
        let extra = Block::text("more");
        let (first, last) = (cell(&c, 1, 0)[0], extra.id);
        if let BlockKind::Table(t) = &mut c.doc.blocks[0].kind { t.rows[1][0].blocks.push(extra); }
        let one = CellSel { table: id, anchor: (1, 0), head: (1, 0), kind: CellSelKind::Range };
        assert_eq!(c.cell_edge_sel(first, false), Some(one));
        assert_eq!(c.cell_edge_sel(first, true), None);
        assert_eq!(c.cell_edge_sel(last, true), Some(one));
        assert_eq!(c.cell_edge_sel(last, false), None);
        // Text outside a table has no cell to select.
        let after = c.doc.blocks[1].id;
        assert_eq!(c.cell_edge_sel(after, true), None);
        // The single cell then takes what a dragged rectangle takes: a background.
        c.select_cells(c.cell_edge_sel(last, true).unwrap());
        assert_eq!(c.selected_cells(), vec![(1, 0)]);
        c.table_set_bg(Some(ColorName("light-blue".into())));
        let t = c.table(id).unwrap();
        assert_eq!(t.rows[1][0].bg, Some(ColorName("light-blue".into())));
        assert!(t.rows[0][0].bg.is_none() && t.rows[1][1].bg.is_none());
        c.undo();
        assert!(c.table(id).unwrap().rows[1][0].bg.is_none());
    }

    #[test]
    fn editing_cell_text_does_not_turn_an_automatic_markdown_table_into_fixed_columns() {
        let src = "| A | B | C | D | E |\n| --- | --- | --- | --- | --- |\n| x | 1234567 | y | z | last |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        c.markdown = true;
        let id = c.doc.blocks[0].id;
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        c.caret_in_cell(id, 1, 0);
        c.insert_text("a much longer paragraph of text");
        assert!(crate::markdown::write_file(&c.doc, "", None).contains("a much longer paragraph of text"));
        let widths = crate::markdown::table_widths(&c.doc.blocks);
        assert!(widths.is_empty(), "unexpected manual widths: {widths:?}");
        let t = c.table_mut(id).unwrap();
        t.insert_col(1);
        t.move_cols(0..1, 4);
        t.delete_cols(0..1);
        assert!(crate::markdown::uses_content_widths(t));
        t.col_widths[1] = 333.;
        t.insert_col(2);
        assert!(!crate::markdown::uses_content_widths(t));
    }

    #[test]
    fn resizing_a_full_page_markdown_table_keeps_its_neighbours_and_undo_restores_auto() {
        let src = "| A | B |\n| --- | ---: |\n| x | 1234567 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        let id = c.doc.blocks[0].id;
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.table_set_width_from(id, 1, 180., vec![100., 160.]));
        assert_eq!(c.table(id).unwrap().col_widths, [100., 180.]);
        let meta = crate::markdown::table_widths(&c.doc.blocks);
        let mut reopened = crate::markdown::parse_file(src, "t", None);
        crate::markdown::apply_table_widths(&mut reopened.blocks, &meta);
        assert_eq!(crate::markdown::table_widths(&reopened.blocks), meta);
        assert!(!c.table_set_width_from(id, 0, 150., vec![100., 160.]));
        assert!(c.undo());
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.redo());
        assert_eq!(crate::markdown::table_widths(&c.doc.blocks), meta);
        assert_eq!(crate::markdown::write_file(&c.doc, "", None), src);
    }

    #[test]
    fn markdown_drag_back_to_content_width_stays_manual_after_reopen() {
        let src = "| A | B |\n| --- | ---: |\n| x | 1234567 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        c.markdown = true;
        let id = c.doc.blocks[0].id;
        assert_eq!(c.table(id).unwrap().col_widths, [50., 80.]);
        // A 90pt pane displays both columns at their minimum.
        assert!(!c.table_set_width_from(id, 1, 50., vec![50., 50.]));
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.table_set_width_from(id, 1, 80., vec![50., 50.]));
        let meta = crate::markdown::table_widths(&c.doc.blocks);
        assert_eq!(meta, vec![vec![50., 80.]]);
        assert!(c.undo());
        assert!(crate::markdown::uses_content_widths(c.table(id).unwrap()));
        assert!(c.redo());
        assert_eq!(crate::markdown::table_widths(&c.doc.blocks), meta);
        assert_eq!(crate::markdown::write_file(&c.doc, "", None), src);
        let mut reopened = crate::markdown::parse_file(src, "t", None);
        crate::markdown::apply_table_widths(&mut reopened.blocks, &meta);
        assert_eq!(crate::markdown::table_widths(&reopened.blocks), meta);
    }

    #[test]
    fn distributing_markdown_columns_to_content_widths_keeps_manual_override() {
        let src = "| A | B |\n| --- | --- |\n| 1234567 | 1234567 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        c.markdown = true;
        let id = c.doc.blocks[0].id;
        c.table_distribute(id);
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.table_set_width(id, 0, 60., 0.));
        assert!(c.table_set_width(id, 1, 100., 0.));
        c.table_distribute(id);
        assert_eq!(crate::markdown::table_widths(&c.doc.blocks), vec![vec![80., 80.]]);
    }

    #[test]
    fn markdown_distributing_to_default_widths_stays_fixed_after_undo_redo_and_reopen() {
        let src = "| A | B |\n| --- | --- |\n| 1234567 | 123456789012 |\n";
        let mut c = Core::new(crate::markdown::parse_file(src, "t", None));
        c.markdown = true;
        let id = c.doc.blocks[0].id;
        assert_eq!(c.table(id).unwrap().col_widths, [80., 120.]);
        c.table_distribute(id);
        assert_eq!(c.table(id).unwrap().widths_in(800.), [100., 100.]);
        assert!(c.undo());
        assert!(crate::markdown::table_widths(&c.doc.blocks).is_empty());
        assert!(c.redo());
        let widths = crate::markdown::table_widths(&c.doc.blocks);
        assert_eq!(widths, vec![vec![100., 100.]]);
        let mut reopened = crate::markdown::parse_file(src, "t", None);
        crate::markdown::apply_table_widths(&mut reopened.blocks, &widths);
        let BlockKind::Table(t) = &reopened.blocks[0].kind else { unreachable!() };
        assert!(!t.fits());
        assert_eq!(t.widths_in(800.), [100., 100.]);
        assert_eq!(crate::markdown::write_file(&reopened, "", None), src);
    }

}
