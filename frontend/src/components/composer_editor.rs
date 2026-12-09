use std::ops::Range;
use gpui::{prelude::*, *};

actions!(
    composer_editor,
    [
        Backspace,
        Delete,
        DeleteWordBack,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        Paste,
        Copy,
        Cut,
        Undo,
        Redo,
        InsertNewline,
        Submit,
    ]
);

pub fn register_composer_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("ComposerEditor")),
        KeyBinding::new("ctrl-backspace", DeleteWordBack, Some("ComposerEditor")),
        KeyBinding::new("delete", Delete, Some("ComposerEditor")),
        KeyBinding::new("left", Left, Some("ComposerEditor")),
        KeyBinding::new("right", Right, Some("ComposerEditor")),
        KeyBinding::new("up", Up, Some("ComposerEditor")),
        KeyBinding::new("down", Down, Some("ComposerEditor")),
        KeyBinding::new("shift-left", SelectLeft, Some("ComposerEditor")),
        KeyBinding::new("shift-right", SelectRight, Some("ComposerEditor")),
        KeyBinding::new("shift-up", SelectUp, Some("ComposerEditor")),
        KeyBinding::new("shift-down", SelectDown, Some("ComposerEditor")),
        KeyBinding::new("ctrl-left", WordLeft, Some("ComposerEditor")),
        KeyBinding::new("ctrl-right", WordRight, Some("ComposerEditor")),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, Some("ComposerEditor")),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, Some("ComposerEditor")),
        KeyBinding::new("home", Home, Some("ComposerEditor")),
        KeyBinding::new("end", End, Some("ComposerEditor")),
        KeyBinding::new("shift-home", SelectHome, Some("ComposerEditor")),
        KeyBinding::new("shift-end", SelectEnd, Some("ComposerEditor")),
        KeyBinding::new("ctrl-a", SelectAll, Some("ComposerEditor")),
        KeyBinding::new("ctrl-c", Copy, Some("ComposerEditor")),
        KeyBinding::new("ctrl-x", Cut, Some("ComposerEditor")),
        KeyBinding::new("ctrl-v", Paste, Some("ComposerEditor")),
        KeyBinding::new("ctrl-z", Undo, Some("ComposerEditor")),
        KeyBinding::new("ctrl-shift-z", Redo, Some("ComposerEditor")),
        KeyBinding::new("ctrl-y", Redo, Some("ComposerEditor")),
        KeyBinding::new("shift-enter", InsertNewline, Some("ComposerEditor")),
        KeyBinding::new("enter", Submit, Some("ComposerEditor")),
    ]);
}

#[derive(Clone, Debug)]
pub enum ComposerEditorEvent {
    Submit,
    Changed(String),
    AtTyped,
    MentionNavUp,
    MentionNavDown,
    MentionConfirm,
    MentionDismiss,
    RemoveLastChipRequested,
    CursorMoved,
    GeometryChanged,
    PasteImage(gpui::Image),
}

/// Compact reusable hover tooltip view for GPUI controls.
pub struct TooltipLabel {
    pub text: SharedString,
}

impl Render for TooltipLabel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(rgb(crate::theme::BG_ELEVATED()))
            .border_1().border_color(rgb(crate::theme::BORDER_DEFAULT()))
            .text_xs()
            .text_color(rgb(crate::theme::INK_PRIMARY()))
            .shadow_md()
            .child(self.text.clone())
    }
}

pub fn simple_tooltip(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = label.into();
    move |_window, cx| {
        let t = text.clone();
        cx.new(|_| TooltipLabel { text: t }).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BufferSnapshot {
    text: String,
    selected_range: Range<usize>,
    selection_reversed: bool,
}

/// Pure, UI-independent multiline UTF-8 editing buffer with undo/redo & word boundaries.
#[derive(Clone, Debug, Default)]
pub struct ComposerBuffer {
    pub text: String,
    pub selected_range: Range<usize>,
    pub selection_reversed: bool,
    pub marked_range: Option<Range<usize>>,
    undo_stack: Vec<BufferSnapshot>,
    redo_stack: Vec<BufferSnapshot>,
}

impl ComposerBuffer {
    pub fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    pub fn clamp_offset(&self, offset: usize) -> usize {
        let mut idx = offset.min(self.text.len());
        while idx > 0 && !self.text.is_char_boundary(idx) {
            idx -= 1;
        }
        idx
    }

    pub fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
        let s = self.clamp_offset(range.start);
        let e = self.clamp_offset(range.end);
        if s <= e { s..e } else { e..s }
    }

    pub fn selected_text(&self) -> &str {
        let r = self.clamp_range(self.selected_range.clone());
        &self.text[r]
    }

    pub fn prev_char(&self, offset: usize) -> usize {
        let pos = self.clamp_offset(offset);
        if pos == 0 {
            return 0;
        }
        self.text[..pos]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    pub fn next_char(&self, offset: usize) -> usize {
        let pos = self.clamp_offset(offset);
        if pos >= self.text.len() {
            return self.text.len();
        }
        pos + self.text[pos..].chars().next().map(|c| c.len_utf8()).unwrap_or(0)
    }

    pub fn prev_word(&self, offset: usize) -> usize {
        let mut pos = self.clamp_offset(offset);
        if pos == 0 {
            return 0;
        }
        // Step over trailing whitespace first
        while pos > 0 {
            let p = self.prev_char(pos);
            let ch = self.text[p..pos].chars().next().unwrap_or(' ');
            if ch.is_whitespace() && ch != '\n' {
                pos = p;
            } else {
                break;
            }
        }
        if pos == 0 {
            return 0;
        }
        let prev = self.prev_char(pos);
        let first_ch = self.text[prev..pos].chars().next().unwrap_or(' ');
        if first_ch == '\n' {
            return prev;
        }
        let is_word = is_word_char(first_ch);
        while pos > 0 {
            let p = self.prev_char(pos);
            let ch = self.text[p..pos].chars().next().unwrap_or(' ');
            if ch == '\n' || ch.is_whitespace() || is_word_char(ch) != is_word {
                break;
            }
            pos = p;
        }
        pos
    }

    pub fn next_word(&self, offset: usize) -> usize {
        let mut pos = self.clamp_offset(offset);
        let len = self.text.len();
        if pos >= len {
            return len;
        }
        let first_ch = self.text[pos..].chars().next().unwrap_or(' ');
        if first_ch == '\n' {
            return self.next_char(pos);
        }
        if !first_ch.is_whitespace() {
            let is_word = is_word_char(first_ch);
            while pos < len {
                let ch = self.text[pos..].chars().next().unwrap_or(' ');
                if ch == '\n' || ch.is_whitespace() || is_word_char(ch) != is_word {
                    break;
                }
                pos = self.next_char(pos);
            }
        }
        while pos < len {
            let ch = self.text[pos..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() && ch != '\n' {
                pos = self.next_char(pos);
            } else {
                break;
            }
        }
        pos
    }

    pub fn line_start(&self, offset: usize) -> usize {
        let pos = self.clamp_offset(offset);
        self.text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0)
    }

    pub fn line_end(&self, offset: usize) -> usize {
        let pos = self.clamp_offset(offset);
        self.text[pos..].find('\n').map(|i| pos + i).unwrap_or(self.text.len())
    }

    pub fn move_to(&mut self, offset: usize) {
        let pos = self.clamp_offset(offset);
        self.selected_range = pos..pos;
        self.selection_reversed = false;
    }

    pub fn select_to(&mut self, offset: usize) {
        let pos = self.clamp_offset(offset);
        if self.selection_reversed {
            self.selected_range.start = pos;
        } else {
            self.selected_range.end = pos;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
    }

    pub fn select_all(&mut self) {
        self.selected_range = 0..self.text.len();
        self.selection_reversed = false;
    }

    fn snapshot(&self) -> BufferSnapshot {
        BufferSnapshot {
            text: self.text.clone(),
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
        }
    }

    fn push_undo(&mut self) {
        let snap = self.snapshot();
        if self.undo_stack.last() != Some(&snap) {
            self.undo_stack.push(snap);
            if self.undo_stack.len() > 200 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
    }

    pub fn replace_range(&mut self, range: Range<usize>, replacement: &str, record_undo: bool) {
        let r = self.clamp_range(range);
        let normalized = replacement.replace("\r\n", "\n").replace('\r', "\n");
        if record_undo {
            self.push_undo();
        }
        self.text.replace_range(r.clone(), &normalized);
        let next_pos = r.start + normalized.len();
        self.selected_range = next_pos..next_pos;
        self.selection_reversed = false;
        self.marked_range = None;
    }

    pub fn insert_text_at_cursor(&mut self, replacement: &str) {
        let r = self.selected_range.clone();
        self.replace_range(r, replacement, true);
    }

    pub fn backspace(&mut self) -> bool {
        if self.selected_range.is_empty() {
            let cur = self.cursor_offset();
            if cur == 0 {
                return false;
            }
            let prev = self.prev_char(cur);
            self.replace_range(prev..cur, "", true);
        } else {
            let r = self.selected_range.clone();
            self.replace_range(r, "", true);
        }
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.selected_range.is_empty() {
            let cur = self.cursor_offset();
            if cur >= self.text.len() {
                return false;
            }
            let next = self.next_char(cur);
            self.replace_range(cur..next, "", true);
        } else {
            let r = self.selected_range.clone();
            self.replace_range(r, "", true);
        }
        true
    }

    pub fn delete_word_back(&mut self) -> bool {
        if !self.selected_range.is_empty() {
            let r = self.selected_range.clone();
            self.replace_range(r, "", true);
            return true;
        }
        let cur = self.cursor_offset();
        if cur == 0 {
            return false;
        }
        let prev = self.prev_word(cur);
        self.replace_range(prev..cur, "", true);
        true
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.snapshot());
            self.text = prev.text;
            self.selected_range = self.clamp_range(prev.selected_range);
            self.selection_reversed = prev.selection_reversed;
            self.marked_range = None;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.snapshot());
            self.text = next.text;
            self.selected_range = self.clamp_range(next.selected_range);
            self.selection_reversed = next.selection_reversed;
            self.marked_range = None;
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.text.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        let target = self.clamp_offset(offset);
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.text.chars() {
            if utf8_count >= target {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    /// Detects an active `@query` immediately preceding the cursor for autocomplete filtering.
    pub fn active_at_query(&self) -> Option<(usize, String)> {
        let cur = self.cursor_offset();
        let prefix = &self.text[..cur];
        let at_idx = prefix.rfind('@')?;
        let token = &prefix[at_idx + 1..];
        if token.contains(char::is_whitespace) {
            return None;
        }
        if at_idx > 0 {
            let before = prefix[..at_idx].chars().next_back()?;
            if !before.is_whitespace() {
                return None;
            }
        }
        Some((at_idx, token.to_string()))
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '@' || ch == '-'
}

#[derive(Clone)]
pub struct LogicalLineLayout {
    pub global_range: Range<usize>,
    pub shaped: WrappedLine,
    pub top_y: Pixels,
    pub height: Pixels,
}

#[derive(Clone)]
pub struct MultilineLayout {
    pub lines: Vec<LogicalLineLayout>,
    pub line_height: Pixels,
    pub total_height: Pixels,
    pub viewport_height: Pixels,
    pub scroll_offset_y: Pixels,
}

impl MultilineLayout {
    fn visual_rows_for_line(line: &WrappedLine) -> Vec<Range<usize>> {
        let mut boundaries = Vec::with_capacity(line.wrap_boundaries().len() + 2);
        boundaries.push(0);
        for wb in line.wrap_boundaries() {
            if let Some(run) = line.runs().get(wb.run_ix) {
                if let Some(glyph) = run.glyphs.get(wb.glyph_ix) {
                    boundaries.push(glyph.index);
                }
            }
        }
        boundaries.push(line.len());
        boundaries
            .windows(2)
            .map(|w| w[0]..w[1])
            .collect()
    }

    pub fn position_for_offset(&self, offset: usize) -> Point<Pixels> {
        for ll in &self.lines {
            if offset >= ll.global_range.start && offset <= ll.global_range.end {
                let local = offset - ll.global_range.start;
                let pt = ll
                    .shaped
                    .position_for_index(local, self.line_height)
                    .unwrap_or_else(|| point(px(0.0), px(0.0)));
                return point(pt.x, ll.top_y + pt.y);
            }
        }
        if let Some(last) = self.lines.last() {
            let pt = last
                .shaped
                .position_for_index(last.shaped.len(), self.line_height)
                .unwrap_or_else(|| point(px(0.0), px(0.0)));
            return point(pt.x, last.top_y + pt.y);
        }
        point(px(0.0), px(0.0))
    }

    pub fn offset_for_local_point(&self, local_pt: Point<Pixels>) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let doc_y = local_pt.y + self.scroll_offset_y;
        if doc_y < px(0.0) {
            return 0;
        }
        for ll in &self.lines {
            if doc_y >= ll.top_y && doc_y < ll.top_y + ll.height {
                let line_pt = point(local_pt.x.max(px(0.0)), doc_y - ll.top_y);
                let local_idx = ll
                    .shaped
                    .closest_index_for_position(line_pt, self.line_height)
                    .unwrap_or_else(|idx| idx);
                return ll.global_range.start + local_idx.min(ll.shaped.len());
            }
        }
        self.lines.last().map(|l| l.global_range.end).unwrap_or(0)
    }

    pub fn selection_quads(
        &self,
        bounds: Bounds<Pixels>,
        sel_range: Range<usize>,
        sel_color: Hsla,
    ) -> Vec<PaintQuad> {
        if sel_range.is_empty() {
            return Vec::new();
        }
        let mut quads = Vec::new();
        for ll in &self.lines {
            let ls = ll.global_range.start;
            let le = ll.global_range.end;
            let touches_line = sel_range.start <= le && sel_range.end >= ls;
            let strictly_before_next = !(sel_range.end == ls && sel_range.start < ls);
            if !touches_line || !strictly_before_next || (sel_range.start == le && le == ls && sel_range.end == le) {
                continue;
            }
            if sel_range.start >= le && sel_range.end > le && ls == le {
                // Empty line covered by multiline selection (highlight newline badge)
                let y = bounds.top() + ll.top_y - self.scroll_offset_y;
                if y + self.line_height >= bounds.top() && y <= bounds.bottom() {
                    quads.push(fill(
                        Bounds::new(point(bounds.left(), y), size(px(8.0), self.line_height)),
                        sel_color,
                    ));
                }
                continue;
            }
            let local_sel_start = sel_range.start.saturating_sub(ls).min(ll.shaped.len());
            let local_sel_end = sel_range.end.saturating_sub(ls).min(ll.shaped.len());
            let includes_trailing_newline = sel_range.end > le;

            let rows = Self::visual_rows_for_line(&ll.shaped);
            let row_count = rows.len().max(1);
            for (row_idx, row_span) in rows.into_iter().enumerate() {
                let row_y = bounds.top() + ll.top_y - self.scroll_offset_y + (row_idx as f32 * self.line_height);
                if row_y + self.line_height < bounds.top() || row_y > bounds.bottom() {
                    continue;
                }
                let is_last_row = row_idx + 1 == row_count;
                let overlaps = local_sel_end > row_span.start
                    && local_sel_start < row_span.end
                    || (includes_trailing_newline && is_last_row && local_sel_start <= row_span.end);
                if !overlaps {
                    continue;
                }
                let rs = local_sel_start.clamp(row_span.start, row_span.end);
                let re = local_sel_end.clamp(row_span.start, row_span.end);
                let base_x = ll.shaped.unwrapped_layout.x_for_index(row_span.start);
                let x_start = (ll.shaped.unwrapped_layout.x_for_index(rs) - base_x).max(px(0.0));
                let mut x_end = (ll.shaped.unwrapped_layout.x_for_index(re) - base_x).max(x_start);
                if includes_trailing_newline && is_last_row {
                    x_end += px(6.0);
                }
                if x_end > x_start {
                    quads.push(fill(
                        Bounds::from_corners(
                            point(bounds.left() + x_start, row_y),
                            point(bounds.left() + x_end, row_y + self.line_height),
                        ),
                        sel_color,
                    ));
                }
            }
        }
        quads
    }
}

pub struct ComposerEditor {
    pub buf: ComposerBuffer,
    pub placeholder: String,
    pub focus_handle: FocusHandle,
    pub last_layout: Option<MultilineLayout>,
    pub last_bounds: Option<Bounds<Pixels>>,
    pub caret_window_bounds: Option<Bounds<Pixels>>,
    pub at_trigger_window_bounds: Option<Bounds<Pixels>>,
    pub mention_popup_open: bool,
    pub scroll_offset_y: Pixels,
    pub max_height: Pixels,
    pub is_selecting: bool,
}

impl EventEmitter<ComposerEditorEvent> for ComposerEditor {}

impl Focusable for ComposerEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ComposerEditor {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        Self {
            buf: ComposerBuffer::default(),
            placeholder: placeholder.into(),
            focus_handle: cx.focus_handle(),
            last_layout: None,
            last_bounds: None,
            caret_window_bounds: None,
            at_trigger_window_bounds: None,
            mention_popup_open: false,
            scroll_offset_y: px(0.0),
            max_height: px(144.0),
            is_selecting: false,
        }
    }

    pub fn set_mention_popup_open(&mut self, open: bool) {
        self.mention_popup_open = open;
    }

    pub fn text(&self) -> String {
        self.buf.text.clone()
    }

    pub fn set_text(&mut self, value: String, cx: &mut Context<Self>) {
        // Programmatic replacement starts a new editing context (for example a room draft).
        self.buf.clear();
        self.buf.text = value;
        let len = self.buf.text.len();
        self.buf.selected_range = len..len;
        self.buf.selection_reversed = false;
        self.buf.marked_range = None;
        self.scroll_offset_y = px(0.0);
        cx.emit(ComposerEditorEvent::Changed(self.buf.text.clone()));
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.buf.clear();
        self.scroll_offset_y = px(0.0);
        self.last_layout = None;
        cx.emit(ComposerEditorEvent::Changed(String::new()));
        cx.notify();
    }

    pub fn insert_text_and_focus(&mut self, text: &str, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.buf.insert_text_at_cursor(text);
        if let Some(w) = window {
            w.focus(&self.focus_handle);
        }
        cx.emit(ComposerEditorEvent::Changed(self.buf.text.clone()));
        cx.notify();
    }

    /// Replaces any active `@query` immediately before the cursor with `replacement`, or inserts at cursor.
    pub fn complete_at_mention(&mut self, replacement: &str, cx: &mut Context<Self>) {
        if let Some((at_idx, _)) = self.buf.active_at_query() {
            let cur = self.buf.cursor_offset();
            self.buf.replace_range(at_idx..cur, replacement, true);
        } else {
            self.buf.insert_text_at_cursor(replacement);
        }
        cx.emit(ComposerEditorEvent::Changed(self.buf.text.clone()));
        cx.notify();
    }

    fn ensure_cursor_visible(&mut self) {
        if let Some(layout) = &self.last_layout {
            let pt = layout.position_for_offset(self.buf.cursor_offset());
            let top = pt.y;
            let bottom = pt.y + layout.line_height;
            let vp = layout.viewport_height.max(layout.line_height);
            if top < self.scroll_offset_y {
                self.scroll_offset_y = top.max(px(0.0));
            } else if bottom > self.scroll_offset_y + vp {
                self.scroll_offset_y = (bottom - vp).max(px(0.0));
            }
            let max_scroll = (layout.total_height - vp).max(px(0.0));
            if self.scroll_offset_y > max_scroll {
                self.scroll_offset_y = max_scroll;
            }
        }
    }

    fn emit_change(&mut self, inserted: Option<&str>, cx: &mut Context<Self>) {
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::Changed(self.buf.text.clone()));
        if inserted == Some("@") || inserted.map(|s| s.ends_with('@')).unwrap_or(false) {
            cx.emit(ComposerEditorEvent::AtTyped);
        }
        cx.notify();
    }

    fn move_vertical(&mut self, delta_lines: f32, extend_selection: bool) {
        let cur = self.buf.cursor_offset();
        let next = if let Some(layout) = &self.last_layout {
            let cur_pt = layout.position_for_offset(cur);
            let target_doc_y = cur_pt.y + delta_lines * layout.line_height + (layout.line_height * 0.5);
            if target_doc_y < px(0.0) {
                0
            } else if target_doc_y >= layout.total_height {
                self.buf.text.len()
            } else {
                layout.offset_for_local_point(point(cur_pt.x, target_doc_y - layout.scroll_offset_y))
            }
        } else if delta_lines < 0.0 {
            0
        } else {
            self.buf.text.len()
        };
        if extend_selection {
            self.buf.select_to(next);
        } else {
            self.buf.move_to(next);
        }
        self.ensure_cursor_visible();
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.selected_range.is_empty() {
            let p = self.buf.prev_char(self.buf.cursor_offset());
            self.buf.move_to(p);
        } else {
            self.buf.move_to(self.buf.selected_range.start);
        }
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.selected_range.is_empty() {
            let n = self.buf.next_char(self.buf.cursor_offset());
            self.buf.move_to(n);
        } else {
            self.buf.move_to(self.buf.selected_range.end);
        }
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if self.mention_popup_open {
            cx.emit(ComposerEditorEvent::MentionNavUp);
            return;
        }
        self.move_vertical(-1.0, false);
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        if self.mention_popup_open {
            cx.emit(ComposerEditorEvent::MentionNavDown);
            return;
        }
        self.move_vertical(1.0, false);
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        let p = self.buf.prev_char(self.buf.cursor_offset());
        self.buf.select_to(p);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.buf.next_char(self.buf.cursor_offset());
        self.buf.select_to(n);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-1.0, true);
        cx.notify();
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(1.0, true);
        cx.notify();
    }

    fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        let p = self.buf.prev_word(self.buf.cursor_offset());
        self.buf.move_to(p);
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.buf.next_word(self.buf.cursor_offset());
        self.buf.move_to(n);
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        let p = self.buf.prev_word(self.buf.cursor_offset());
        self.buf.select_to(p);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_word_right(&mut self, _: &SelectWordRight, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.buf.next_word(self.buf.cursor_offset());
        self.buf.select_to(n);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        let s = self.buf.line_start(self.buf.cursor_offset());
        self.buf.move_to(s);
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let e = self.buf.line_end(self.buf.cursor_offset());
        self.buf.move_to(e);
        self.ensure_cursor_visible();
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn select_home(&mut self, _: &SelectHome, _: &mut Window, cx: &mut Context<Self>) {
        let s = self.buf.line_start(self.buf.cursor_offset());
        self.buf.select_to(s);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_end(&mut self, _: &SelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        let e = self.buf.line_end(self.buf.cursor_offset());
        self.buf.select_to(e);
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.buf.select_all();
        cx.notify();
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.selected_range.is_empty() && self.buf.cursor_offset() == 0 {
            cx.emit(ComposerEditorEvent::RemoveLastChipRequested);
            return;
        }
        if self.buf.backspace() {
            self.emit_change(None, cx);
        }
    }

    fn delete_forward(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.delete_forward() {
            self.emit_change(None, cx);
        }
    }

    fn delete_word_back(&mut self, _: &DeleteWordBack, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.delete_word_back() {
            self.emit_change(None, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.buf.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.buf.selected_text().to_string()));
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if !self.buf.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.buf.selected_text().to_string()));
            let r = self.buf.selected_range.clone();
            self.buf.replace_range(r, "", true);
            self.emit_change(None, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            for entry in item.entries() {
                if let ClipboardEntry::Image(img) = entry {
                    cx.emit(ComposerEditorEvent::PasteImage(img.clone()));
                    return;
                }
            }
            if let Some(text) = item.text() {
                self.replace_text_in_range(None, &text, window, cx);
            }
        }
    }

    fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.undo() {
            self.emit_change(None, cx);
        }
    }

    fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if self.buf.redo() {
            self.emit_change(None, cx);
        }
    }

    fn insert_newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        if self.mention_popup_open {
            cx.emit(ComposerEditorEvent::MentionConfirm);
            return;
        }
        cx.emit(ComposerEditorEvent::Submit);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.mention_popup_open {
            if event.keystroke.key == "tab" && !event.keystroke.modifiers.shift {
                cx.emit(ComposerEditorEvent::MentionConfirm);
                cx.stop_propagation();
                return;
            }
            if event.keystroke.key == "escape" {
                cx.emit(ComposerEditorEvent::MentionDismiss);
                cx.stop_propagation();
                return;
            }
        }
    }

    fn index_for_mouse_position(&self, pos: Point<Pixels>) -> usize {
        let Some(bounds) = self.last_bounds else {
            return self.buf.text.len();
        };
        let Some(layout) = &self.last_layout else {
            return self.buf.text.len();
        };
        if pos.y < bounds.top() {
            return 0;
        }
        if pos.y > bounds.bottom() {
            return self.buf.text.len();
        }
        layout.offset_for_local_point(point(pos.x - bounds.left(), pos.y - bounds.top()))
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        self.is_selecting = true;
        let idx = self.index_for_mouse_position(event.position);
        if event.click_count >= 3 {
            let s = self.buf.line_start(idx);
            let e = self.buf.line_end(idx);
            self.buf.selected_range = s..e;
            self.buf.selection_reversed = false;
        } else if event.click_count == 2 {
            let s = self.buf.prev_word(idx);
            let e = self.buf.next_word(idx);
            self.buf.selected_range = s..e;
            self.buf.selection_reversed = false;
        } else if event.modifiers.shift {
            self.buf.select_to(idx);
        } else {
            self.buf.move_to(idx);
        }
        cx.emit(ComposerEditorEvent::CursorMoved);
        cx.notify();
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            let idx = self.index_for_mouse_position(event.position);
            self.buf.select_to(idx);
            cx.notify();
        }
    }

    fn on_scroll_wheel(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(layout) = &self.last_layout {
            let max_scroll = (layout.total_height - layout.viewport_height).max(px(0.0));
            if max_scroll > px(0.0) {
                let delta = event.delta.pixel_delta(layout.line_height).y;
                self.scroll_offset_y = (self.scroll_offset_y - delta).clamp(px(0.0), max_scroll);
                cx.notify();
            }
        }
    }
}

impl EntityInputHandler for ComposerEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buf.clamp_range(self.buf.range_from_utf16(&range_utf16));
        actual_range.replace(self.buf.range_to_utf16(&range));
        Some(self.buf.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buf.range_to_utf16(&self.buf.selected_range),
            reversed: self.buf.selection_reversed,
        })
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.buf.marked_range.as_ref().map(|r| self.buf.range_to_utf16(r))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.buf.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.buf.range_from_utf16(r))
            .or_else(|| self.buf.marked_range.clone())
            .unwrap_or_else(|| self.buf.selected_range.clone());

        self.buf.replace_range(range, new_text, true);
        self.emit_change(Some(new_text), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.buf.range_from_utf16(r))
            .or_else(|| self.buf.marked_range.clone())
            .unwrap_or_else(|| self.buf.selected_range.clone());

        let clean = new_text.replace("\r\n", "\n").replace('\r', "\n");
        let r = self.buf.clamp_range(range);
        self.buf.text.replace_range(r.clone(), &clean);
        if !clean.is_empty() {
            self.buf.marked_range = Some(r.start..r.start + clean.len());
        } else {
            self.buf.marked_range = None;
        }
        self.buf.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|nr| self.buf.range_from_utf16(nr))
            .map(|nr| {
                let s = (r.start + nr.start).min(self.buf.text.len());
                let e = (r.start + nr.end).min(self.buf.text.len());
                self.buf.clamp_range(s..e)
            })
            .unwrap_or_else(|| (r.start + clean.len())..(r.start + clean.len()));

        self.emit_change(None, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let range = self.buf.clamp_range(self.buf.range_from_utf16(&range_utf16));
        let p_start = layout.position_for_offset(range.start);
        let p_end = layout.position_for_offset(range.end);
        let top = bounds.top() + p_start.y - layout.scroll_offset_y;
        let bottom = bounds.top() + p_end.y + layout.line_height - layout.scroll_offset_y;
        Some(Bounds::from_corners(
            point(bounds.left() + p_start.x, top),
            point(bounds.left() + p_end.x.max(p_start.x + px(2.0)), bottom),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point_arg: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        let layout = self.last_layout.as_ref()?;
        let local = point(point_arg.x - bounds.left(), point_arg.y - bounds.top());
        let utf8_idx = layout.offset_for_local_point(local);
        Some(self.buf.offset_to_utf16(utf8_idx))
    }
}

struct ComposerTextElement {
    editor: Entity<ComposerEditor>,
}

struct ComposerPrepaint {
    layout: MultilineLayout,
    selection_quads: Vec<PaintQuad>,
    cursor_quad: Option<PaintQuad>,
}

impl IntoElement for ComposerTextElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for ComposerTextElement {
    type RequestLayoutState = ();
    type PrepaintState = ComposerPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let ed = self.editor.read(cx);
        let max_h = ed.max_height;
        let line_h = px(20.0);
        let approx_h = ed
            .last_layout
            .as_ref()
            .map(|l| l.total_height.clamp(line_h, max_h))
            .unwrap_or_else(|| {
                let raw_lines = ed.buf.text.split('\n').count().max(1) as f32;
                (line_h * raw_lines).clamp(line_h, max_h)
            });

        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = approx_h.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let ed = self.editor.read(cx);
        let content = ed.buf.text.clone();
        let selected_range = ed.buf.selected_range.clone();
        let marked_range = ed.buf.marked_range.clone();
        let cursor = ed.buf.cursor_offset();
        let max_h = ed.max_height;
        let scroll_offset_y = ed.scroll_offset_y;
        let placeholder = ed.placeholder.clone();

        let text_style = window.text_style();
        let font_size = px(14.0);
        let line_height = px(21.0);
        let wrap_width = (bounds.size.width - px(4.0)).max(px(60.0));

        let is_empty = content.is_empty();
        let display_text = if is_empty { placeholder } else { content.clone() };
        let text_color = if is_empty {
            Hsla::from(rgba(crate::theme::COMPOSER_FOOTER_INK()))
        } else {
            Hsla::from(rgb(crate::theme::INK_PRIMARY()))
        };

        let base_run = TextRun {
            len: display_text.len(),
            font: text_style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs: Vec<TextRun> = if let Some(mr) = marked_range.filter(|_| !is_empty) {
            let mr_s = mr.start.min(display_text.len());
            let mr_e = mr.end.min(display_text.len());
            vec![
                TextRun { len: mr_s, ..base_run.clone() },
                TextRun {
                    len: mr_e - mr_s,
                    underline: Some(UnderlineStyle {
                        color: Some(base_run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..base_run.clone()
                },
                TextRun { len: display_text.len() - mr_e, ..base_run },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect()
        } else if display_text.is_empty() {
            vec![]
        } else {
            vec![base_run]
        };

        let shaped_lines = window
            .text_system()
            .shape_text(display_text.clone().into(), font_size, &runs, Some(wrap_width), None)
            .unwrap_or_default();

        let mut logical_lines = Vec::with_capacity(shaped_lines.len());
        let mut cursor_byte = 0usize;
        let mut y_acc = px(0.0);
        for shaped in shaped_lines {
            let byte_len = if is_empty { 0 } else { shaped.len() };
            let h = shaped.size(line_height).height.max(line_height);
            let global_range = cursor_byte..(cursor_byte + byte_len);
            logical_lines.push(LogicalLineLayout {
                global_range,
                shaped,
                top_y: y_acc,
                height: h,
            });
            cursor_byte = cursor_byte + byte_len + 1;
            y_acc += h;
        }

        let total_height = y_acc.max(line_height);
        let viewport_height = bounds.size.height.min(max_h).max(line_height);
        let clamped_scroll = scroll_offset_y.min((total_height - viewport_height).max(px(0.0))).max(px(0.0));

        let layout = MultilineLayout {
            lines: logical_lines,
            line_height,
            total_height,
            viewport_height,
            scroll_offset_y: clamped_scroll,
        };

        let selection_quads = if !is_empty && !selected_range.is_empty() {
            let sel_rgba = match crate::theme::resolved_theme() {
                crate::theme::ResolvedTheme::Light => 0x51469138,
                crate::theme::ResolvedTheme::Dark => 0x7c6cf655,
                crate::theme::ResolvedTheme::Midnight => 0x8b7ef560,
                crate::theme::ResolvedTheme::HighContrast => 0xa799fa7a,
            };
            layout.selection_quads(bounds, selected_range.clone(), gpui::rgba(sel_rgba).into())
        } else {
            Vec::new()
        };

        let cursor_quad = if selected_range.is_empty() {
            let cur_pt = if is_empty {
                point(px(0.0), px(0.0))
            } else {
                layout.position_for_offset(cursor)
            };
            let cy = bounds.top() + cur_pt.y - clamped_scroll + px(2.0);
            if cy + line_height - px(4.0) >= bounds.top() && cy <= bounds.bottom() {
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cur_pt.x, cy),
                        size(px(1.5), (line_height - px(4.0)).max(px(12.0))),
                    ),
                    Hsla::from(rgb(crate::theme::INK_PRIMARY())),
                ))
            } else {
                None
            }
        } else {
            None
        };

        let saved_layout = layout.clone();
        let mut emit_geometry = false;
        self.editor.update(cx, |ed, _| {
            let caret_doc = saved_layout.position_for_offset(ed.buf.cursor_offset());
            let new_caret = Bounds {
                origin: point(
                    (bounds.left() + caret_doc.x).clamp(bounds.left(), bounds.right()),
                    (bounds.top() + caret_doc.y - saved_layout.scroll_offset_y)
                        .clamp(bounds.top(), (bounds.bottom() - saved_layout.line_height).max(bounds.top())),
                ),
                size: Size {
                    width: px(2.0),
                    height: saved_layout.line_height,
                },
            };
            let new_at = ed.buf.active_at_query().map(|(at_idx, _)| {
                let at_doc = saved_layout.position_for_offset(at_idx);
                Bounds {
                    origin: point(
                        (bounds.left() + at_doc.x).clamp(bounds.left(), bounds.right()),
                        (bounds.top() + at_doc.y - saved_layout.scroll_offset_y)
                            .clamp(bounds.top(), (bounds.bottom() - saved_layout.line_height).max(bounds.top())),
                    ),
                    size: Size {
                        width: px(14.0),
                        height: saved_layout.line_height,
                    },
                }
            });

            let moved_enough = |a: Option<Bounds<Pixels>>, b: Option<Bounds<Pixels>>| -> bool {
                match (a, b) {
                    (Some(x), Some(y)) => {
                        (f32::from(x.origin.x) - f32::from(y.origin.x)).abs() > 0.5
                            || (f32::from(x.origin.y) - f32::from(y.origin.y)).abs() > 0.5
                            || (f32::from(x.size.height) - f32::from(y.size.height)).abs() > 0.5
                    }
                    (None, None) => false,
                    _ => true,
                }
            };
            let geo_changed = moved_enough(ed.last_bounds, Some(bounds))
                || moved_enough(ed.caret_window_bounds, Some(new_caret))
                || moved_enough(ed.at_trigger_window_bounds, new_at);

            ed.last_layout = Some(saved_layout);
            ed.last_bounds = Some(bounds);
            ed.caret_window_bounds = Some(new_caret);
            ed.at_trigger_window_bounds = new_at;
            ed.scroll_offset_y = layout.scroll_offset_y;
            emit_geometry = ed.mention_popup_open && geo_changed;
        });

        if emit_geometry {
            let editor_weak = self.editor.downgrade();
            window.on_next_frame(move |_, cx| {
                let _ = editor_weak.update(cx, |_, cx| cx.emit(ComposerEditorEvent::GeometryChanged));
            });
        }

        ComposerPrepaint {
            layout,
            selection_quads,
            cursor_quad,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.editor.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );

        let content_mask = ContentMask { bounds };
        window.with_content_mask(Some(content_mask), |window| {
            for quad in prepaint.selection_quads.drain(..) {
                window.paint_quad(quad);
            }
            for ll in &prepaint.layout.lines {
                let y = bounds.top() + ll.top_y - prepaint.layout.scroll_offset_y;
                if y + ll.height < bounds.top() || y > bounds.bottom() {
                    continue;
                }
                let origin = point(bounds.left(), y);
                let _ = ll.shaped.paint(
                    origin,
                    prepaint.layout.line_height,
                    TextAlign::Left,
                    Some(bounds),
                    window,
                    cx,
                );
            }
            if focus_handle.is_focused(window) {
                if let Some(caret) = prepaint.cursor_quad.take() {
                    window.paint_quad(caret);
                }
            }
        });
    }
}

impl Render for ComposerEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("composer-editor-root")
            .key_context("ComposerEditor")
            .track_focus(&self.focus_handle)
            .w_full()
            .min_h(px(22.0))
            .max_h(self.max_height)
            .overflow_hidden()
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete_forward))
            .on_action(cx.listener(Self::delete_word_back))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::insert_newline))
            .on_action(cx.listener(Self::submit))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
            .child(ComposerTextElement {
                editor: cx.entity(),
            })
    }
}

