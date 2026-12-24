//! Generic modal form used by the native editors.
//!
//! The form owns the input state for text, checkbox, searchable single-select
//! and multi-select fields. Callers build fields with stable string keys, read
//! the typed values back after `FormAction::Save`, and let the native shell
//! manage the modal layer and the nested select/multi-select popup layer.

use crate::native::theme;
use canvat::{
    ButtonState, CheckboxState, ControlStyle, CursorShape, Key, KeyEvent, MouseButton, MouseEvent,
    MouseKind, MultiSelectState, PopupPlacement, PopupStyle, Rect, ScrollState, SelectPopupLayout,
    SelectState, Style, TextInputOptions, TextInputState, View,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormAction {
    Save,
    Cancel,
    Delete,
}

pub enum FieldKind {
    Text {
        input: TextInputState,
        placeholder: String,
    },
    Bool {
        checkbox: CheckboxState,
    },
    Select {
        state: SelectState,
        ids: Vec<Option<u32>>,
        placeholder: String,
    },
    Multi {
        state: MultiSelectState,
        ids: Vec<u32>,
        placeholder: String,
        all_label: String,
    },
    Note(String),
}

pub struct FormField {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
}

impl FormField {
    pub fn text(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        let mut input = TextInputState::new();
        input.set_text(value.into());
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Text {
                input,
                placeholder: String::new(),
            },
        }
    }

    pub fn text_placeholder(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
        placeholder: impl Into<String>,
    ) -> Self {
        let mut input = TextInputState::new();
        input.set_text(value.into());
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Text {
                input,
                placeholder: placeholder.into(),
            },
        }
    }

    pub fn number(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self::text(key, label, value)
    }

    pub fn bool(key: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        let mut checkbox = CheckboxState::new();
        checkbox.set_checked(checked);
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Bool { checkbox },
        }
    }

    pub fn select(
        key: impl Into<String>,
        label: impl Into<String>,
        options: Vec<(Option<u32>, String)>,
        selected: Option<Option<u32>>,
        placeholder: impl Into<String>,
    ) -> Self {
        let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
        let ids: Vec<Option<u32>> = options.into_iter().map(|(id, _)| id).collect();
        let mut state = SelectState::new(labels);
        state.set_searchable(true);
        if let Some(selected) = selected {
            if let Some(index) = ids.iter().position(|id| *id == selected) {
                state.set_selected(Some(index));
            }
        }
        state.close();
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Select {
                state,
                ids,
                placeholder: placeholder.into(),
            },
        }
    }

    pub fn multi(
        key: impl Into<String>,
        label: impl Into<String>,
        options: Vec<(u32, String)>,
        checked: &[u32],
        placeholder: impl Into<String>,
        all_label: impl Into<String>,
    ) -> Self {
        let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
        let ids: Vec<u32> = options.into_iter().map(|(id, _)| id).collect();
        let mut state = MultiSelectState::new(labels);
        state.set_searchable(true);
        for id in checked {
            if let Some(index) = ids.iter().position(|candidate| candidate == id) {
                state.set_checked(index, true);
            }
        }
        state.close();
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Multi {
                state,
                ids,
                placeholder: placeholder.into(),
                all_label: all_label.into(),
            },
        }
    }

    pub fn note(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: String::new(),
            kind: FieldKind::Note(text.into()),
        }
    }

    pub fn text_value(&self) -> Option<&str> {
        match &self.kind {
            FieldKind::Text { input, .. } => Some(input.text()),
            _ => None,
        }
    }

    pub fn bool_value(&self) -> Option<bool> {
        match &self.kind {
            FieldKind::Bool { checkbox } => Some(checkbox.is_checked()),
            _ => None,
        }
    }

    pub fn selected_id(&self) -> Option<Option<u32>> {
        match &self.kind {
            FieldKind::Select { state, ids, .. } => {
                if let Some(index) = state.selected() {
                    Some(ids.get(index).copied().flatten())
                } else {
                    Some(None)
                }
            }
            _ => None,
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        match &self.kind {
            FieldKind::Select { state, .. } => state.selected(),
            _ => None,
        }
    }

    pub fn checked_ids(&self) -> Option<Vec<u32>> {
        match &self.kind {
            FieldKind::Multi { state, ids, .. } => Some(
                state
                    .checked_indices()
                    .into_iter()
                    .filter_map(|index| ids.get(index).copied())
                    .collect(),
            ),
            _ => None,
        }
    }

    pub fn open_popup(&mut self) -> bool {
        match &mut self.kind {
            FieldKind::Select { state, .. } => state.is_open(),
            FieldKind::Multi { state, .. } => state.is_open(),
            _ => false,
        }
    }

    pub fn close_popup(&mut self) {
        match &mut self.kind {
            FieldKind::Select { state, .. } => {
                state.close();
            }
            FieldKind::Multi { state, .. } => {
                state.close();
            }
            _ => {}
        }
    }
}

pub struct FormModal {
    pub title: String,
    fields: Vec<FormField>,
    focus: usize,
    scroll: ScrollState,
    save_button: ButtonState,
    cancel_button: ButtonState,
    delete_button: ButtonState,
    deletable: bool,
    pub error: Option<String>,
}

pub struct FormKeyResult {
    pub action: Option<FormAction>,
    pub open_popup: bool,
}

impl FormModal {
    pub fn new(title: impl Into<String>, fields: Vec<FormField>) -> Self {
        let mut scroll = ScrollState::new();
        scroll.set_len(fields.len());
        let mut modal = Self {
            title: title.into(),
            fields,
            focus: 0,
            scroll,
            save_button: ButtonState::new(),
            cancel_button: ButtonState::new(),
            delete_button: ButtonState::new(),
            deletable: false,
            error: None,
        };
        modal.focus = modal.first_focusable();
        modal.sync_focus();
        modal
    }

    pub fn deletable(mut self, deletable: bool) -> Self {
        self.deletable = deletable;
        self
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    fn focusable(&self, index: usize) -> bool {
        let Some(field) = self.fields.get(index) else {
            return true;
        };
        !matches!(field.kind, FieldKind::Note(_))
    }

    fn first_focusable(&self) -> usize {
        (0..self.fields.len())
            .find(|&index| self.focusable(index))
            .unwrap_or(self.fields.len())
    }

    pub fn field(&self, key: &str) -> Option<&FormField> {
        self.fields.iter().find(|field| field.key == key)
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut FormField> {
        self.fields.iter_mut().find(|field| field.key == key)
    }

    pub fn fields(&self) -> &[FormField] {
        &self.fields
    }

    pub fn open_popup_field(&self) -> Option<usize> {
        self.fields
            .iter()
            .position(|field| field_is_open(&field.kind))
    }

    pub fn close_popup(&mut self) {
        for field in &mut self.fields {
            field.close_popup();
        }
    }

    fn focus_index(&mut self, index: usize) {
        if index < self.fields.len() && !self.focusable(index) {
            return;
        }
        self.focus = index;
        self.sync_focus();
    }

    fn cycle_focus(&mut self, reverse: bool) {
        let total = self.fields.len() + 2 + usize::from(self.deletable);
        if total == 0 {
            return;
        }
        let current = self.focus.min(total - 1) as i32;
        let delta = if reverse { -1 } else { 1 };
        let mut next = current;
        for _ in 0..total {
            next = (next + delta).rem_euclid(total as i32);
            if self.focusable(next as usize) {
                break;
            }
        }
        self.focus = next as usize;
        self.sync_focus();
    }

    fn sync_focus(&mut self) {
        let focus = self.focus;
        for (index, field) in self.fields.iter_mut().enumerate() {
            let active = index == focus;
            match &mut field.kind {
                FieldKind::Text { .. } | FieldKind::Note(_) => {}
                FieldKind::Bool { checkbox } => checkbox.set_focused(active),
                FieldKind::Select { state, .. } => state.set_focused(active),
                FieldKind::Multi { state, .. } => state.set_focused(active),
            }
        }
        let buttons = self.fields.len();
        let delete_slot = if self.deletable { 1 } else { 0 };
        self.save_button.set_focused(focus == buttons);
        self.cancel_button.set_focused(focus == buttons + 1);
        self.delete_button
            .set_focused(focus == buttons + 1 + delete_slot);
        if focus < self.fields.len() {
            self.scroll.set_len(self.fields.len());
            self.scroll.ensure_visible(focus);
        }
    }

    fn prepare_scroll(&mut self, rows: u16) {
        self.scroll.set_len(self.fields.len());
        self.scroll.set_viewport(rows);
        if self.focus < self.fields.len() {
            self.scroll.ensure_visible(self.focus);
        }
    }

    pub fn layout(rect: Rect) -> FormLayout {
        let body = Rect::new(
            rect.x + 2,
            rect.y + 3,
            rect.w.saturating_sub(4),
            rect.h.saturating_sub(7),
        );
        let button_y = rect.bottom().saturating_sub(2);
        let button_w = 14u16;
        let save = Rect::new(rect.x + 3, button_y, button_w, 1);
        let cancel = Rect::new(rect.x + 3 + button_w + 2, button_y, button_w, 1);
        let delete = Rect::new(
            rect.right().saturating_sub(button_w + 3),
            button_y,
            button_w,
            1,
        );
        let _ = button_w;
        FormLayout {
            rect,
            title: Rect::new(rect.x + 2, rect.y + 1, rect.w.saturating_sub(4), 1),
            body,
            save,
            cancel,
            delete,
        }
    }

    fn field_rect(&mut self, line: &FormLayout, index: usize) -> Option<Rect> {
        if index >= self.fields.len() {
            return None;
        }
        self.prepare_scroll(line.body.h);
        let offset = self.scroll.offset();
        if index < offset || index >= offset + line.body.h as usize {
            return None;
        }
        Some(Rect::new(
            line.body.x,
            line.body.y + (index - offset) as u16,
            line.body.w,
            1,
        ))
    }

    fn input_rect(_line: &FormLayout, field_row: Rect) -> Rect {
        let label_w = 28u16.min(field_row.w / 2).max(10);
        Rect::new(
            field_row.x + label_w + 1,
            field_row.y,
            field_row.w.saturating_sub(label_w + 1),
            1,
        )
    }

    pub fn render(
        &mut self,
        view: &mut View<'_>,
        rect: Rect,
        ticks: u64,
        field_style: &ControlStyle,
        button_style: &ControlStyle,
    ) {
        let line = Self::layout(rect);
        let t = theme::theme();
        let field = t.field;
        let p = &t.palette;
        view.fill_char(rect, ' ', t.dialog.background);
        view.outline(rect, t.dialog.border);
        view.print_clipped(
            line.title.x,
            line.title.y,
            line.title.w,
            &self.title,
            t.dialog.title,
        );
        view.print_clipped(
            line.title.x,
            rect.bottom().saturating_sub(3),
            line.title.w,
            "Tab 切换字段 · Enter 打开/确认 · Ctrl+Enter 保存 · Esc 取消",
            field.help,
        );
        self.prepare_scroll(line.body.h);
        let offset = self.scroll.offset();
        for index in offset..(offset + line.body.h as usize).min(self.fields.len()) {
            let Some(field_rect) = self.field_rect(&line, index) else {
                continue;
            };
            let focused = index == self.focus;
            if matches!(&self.fields[index].kind, FieldKind::Note(_)) {
                let text = match &self.fields[index].kind {
                    FieldKind::Note(text) => text.as_str(),
                    _ => "",
                };
                let style = if text.starts_with('!') {
                    field.error
                } else {
                    field.help
                };
                let text = text.trim_start_matches('!');
                view.print_clipped(
                    field_rect.x + 2,
                    field_rect.y,
                    field_rect.w.saturating_sub(2),
                    text,
                    style,
                );
                continue;
            }
            if focused {
                view.fill_bg(field_rect, field.field_focused.bg);
            }
            let label_style = if focused {
                field.label_focused
            } else {
                field.label
            };
            let label_w = 28u16.min(field_rect.w / 2).max(10);
            view.print_clipped(
                field_rect.x,
                field_rect.y,
                label_w,
                &self.fields[index].label,
                label_style,
            );
            let input_rect = Self::input_rect(&line, field_rect);
            match &mut self.fields[index].kind {
                FieldKind::Text { input, placeholder } => {
                    let options = TextInputOptions::default()
                        .styles(
                            field.text.bold(),
                            field.selection,
                            field.placeholder,
                            if focused {
                                field.cursor
                            } else {
                                Style::new().fg(p.background).bg(p.muted).bold()
                            },
                        )
                        .placeholder(placeholder.as_str())
                        .cursor_shape(CursorShape::Block)
                        .blink_half_period(5)
                        .background(field.field);
                    let _ = input.render(view, input_rect, ticks, &options);
                }
                FieldKind::Bool { checkbox } => {
                    let mut field_view = view.region(input_rect);
                    let rect = field_view.rect();
                    checkbox.render(&mut field_view, rect, "是 / Yes", field_style);
                }
                FieldKind::Select {
                    state, placeholder, ..
                } => {
                    state.set_focused(focused);
                    state.render_field(view, input_rect, placeholder, field_style);
                }
                FieldKind::Multi {
                    state,
                    placeholder,
                    all_label,
                    ..
                } => {
                    state.set_focused(focused);
                    state.render_field(view, input_rect, placeholder, all_label, field_style);
                }
                FieldKind::Note(_) => {}
            }
        }
        self.scroll.draw_scrollbar(
            view,
            Rect::new(rect.right().saturating_sub(1), line.body.y, 1, line.body.h),
            Style::new().fg(p.dim),
            Style::new().fg(p.accent).bold(),
        );
        self.save_button
            .render(view, line.save, "保存 Save", button_style);
        self.cancel_button
            .render(view, line.cancel, "取消 Cancel", button_style);
        if self.deletable {
            self.delete_button
                .render(view, line.delete, "删除 Delete", button_style);
        }
        if let Some(error) = &self.error {
            view.print_clipped(
                line.title.x,
                rect.bottom().saturating_sub(3),
                line.title.w,
                &format!("! {error}"),
                field.error,
            );
        }
    }

    pub fn handle_key(&mut self, ev: KeyEvent, ticks: u64) -> FormKeyResult {
        if ev.ctrl && !ev.alt && ev.is_ctrl('s') {
            return FormKeyResult {
                action: Some(FormAction::Save),
                open_popup: false,
            };
        }
        if ev.ctrl && !ev.alt && matches!(ev.key, Key::Enter) {
            return FormKeyResult {
                action: Some(FormAction::Save),
                open_popup: false,
            };
        }
        if !ev.ctrl && !ev.alt && matches!(ev.key, Key::Esc) {
            return FormKeyResult {
                action: Some(FormAction::Cancel),
                open_popup: false,
            };
        }
        if !ev.ctrl && !ev.alt && matches!(ev.key, Key::Tab) {
            self.cycle_focus(ev.shift);
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        }
        if matches!(ev.key, Key::BackTab) {
            self.cycle_focus(true);
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        }
        let save_index = self.fields.len();
        let cancel_index = self.fields.len() + 1;
        let delete_index = self.fields.len() + 2;
        if self.focus == save_index {
            if self.save_button.handle_key(ev.key) {
                return FormKeyResult {
                    action: Some(FormAction::Save),
                    open_popup: false,
                };
            }
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        }
        if self.focus == cancel_index {
            if self.cancel_button.handle_key(ev.key) {
                return FormKeyResult {
                    action: Some(FormAction::Cancel),
                    open_popup: false,
                };
            }
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        }
        if self.deletable && self.focus == delete_index {
            if self.delete_button.handle_key(ev.key) {
                return FormKeyResult {
                    action: Some(FormAction::Delete),
                    open_popup: false,
                };
            }
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        }
        let Some(field) = self.fields.get_mut(self.focus) else {
            return FormKeyResult {
                action: None,
                open_popup: false,
            };
        };
        match &mut field.kind {
            FieldKind::Text { input, .. } => {
                input.handle_key(ev, ticks);
            }
            FieldKind::Bool { checkbox } => {
                checkbox.handle_key(ev.key);
            }
            FieldKind::Select { state, .. } => {
                let was_open = state.is_open();
                state.handle_key(ev.key);
                if !was_open && state.is_open() {
                    return FormKeyResult {
                        action: None,
                        open_popup: true,
                    };
                }
            }
            FieldKind::Multi { state, .. } => {
                let was_open = state.is_open();
                state.handle_key(ev.key);
                if !was_open && state.is_open() {
                    return FormKeyResult {
                        action: None,
                        open_popup: true,
                    };
                }
            }
            FieldKind::Note(_) => {}
        }
        FormKeyResult {
            action: None,
            open_popup: false,
        }
    }

    pub fn handle_paste(&mut self, text: &str, ticks: u64) {
        if let Some(field) = self.fields.get_mut(self.focus)
            && let FieldKind::Text { input, .. } = &mut field.kind
        {
            input.paste(text);
            input.touch(ticks);
        }
    }

    pub fn handle_composition(&mut self, text: Option<String>) {
        if let Some(field) = self.fields.get_mut(self.focus)
            && let FieldKind::Text { input, .. } = &mut field.kind
        {
            input.set_composition(text.unwrap_or_default());
        }
    }

    pub fn handle_mouse(&mut self, rect: Rect, m: MouseEvent, ticks: u64) -> FormMouseOutcome {
        let line = Self::layout(rect);
        let down = matches!(m.kind, MouseKind::Down(MouseButton::Left));
        if down && line.save.contains(m.x, m.y) {
            self.focus_index(self.fields.len());
        } else if down && line.cancel.contains(m.x, m.y) {
            self.focus_index(self.fields.len() + 1);
        } else if down && self.deletable && line.delete.contains(m.x, m.y) {
            self.focus_index(self.fields.len() + 2);
        }
        if self.save_button.handle_mouse(line.save, m) {
            return FormMouseOutcome {
                action: Some(FormAction::Save),
                open_popup: None,
            };
        }
        if self.cancel_button.handle_mouse(line.cancel, m) {
            return FormMouseOutcome {
                action: Some(FormAction::Cancel),
                open_popup: None,
            };
        }
        if self.deletable && self.delete_button.handle_mouse(line.delete, m) {
            return FormMouseOutcome {
                action: Some(FormAction::Delete),
                open_popup: None,
            };
        }
        let mut open_popup = None;
        for index in 0..self.fields.len() {
            // Feed the mouse event to every field, not only the row under the
            // pointer. Otherwise the previously hovered select/checkbox never
            // receives the outside Move/Up and stays drawn in its hover/pressed
            // style when the pointer moves vertically to another row.
            let field_rect = self.field_rect(&line, index);
            let input_rect = field_rect
                .map(|rect| Self::input_rect(&line, rect))
                .unwrap_or_default();
            let inside_row = field_rect.is_some_and(|rect| rect.contains(m.x, m.y));
            if inside_row && down && !matches!(&self.fields[index].kind, FieldKind::Note(_)) {
                self.focus_index(index);
            }
            let input_rect = if field_rect.is_some() {
                input_rect
            } else {
                Rect::new(0, 0, 0, 0)
            };
            match &mut self.fields[index].kind {
                FieldKind::Text { input, .. } => {
                    if inside_row && down {
                        input.touch(ticks);
                    }
                    input.handle_mouse(input_rect, m, ticks);
                }
                FieldKind::Bool { checkbox } => {
                    checkbox.handle_mouse(input_rect, m);
                }
                FieldKind::Select { state, .. } => {
                    if state.handle_mouse_field(input_rect, m) && state.is_open() && inside_row {
                        open_popup = Some(index);
                    }
                }
                FieldKind::Multi { state, .. } => {
                    if state.handle_mouse_field(input_rect, m) && state.is_open() && inside_row {
                        open_popup = Some(index);
                    }
                }
                FieldKind::Note(_) => {}
            }
        }
        if open_popup.is_none() {
            open_popup = self.open_popup_field();
        }
        FormMouseOutcome {
            action: None,
            open_popup,
        }
    }

    pub fn popup_layout(
        &mut self,
        form_rect: Rect,
        field_index: usize,
        bounds: Rect,
        max_rows: u16,
        placement: PopupPlacement,
        gap: u16,
    ) -> Option<SelectPopupLayout> {
        let anchor = self.field_input_rect(form_rect, field_index)?;
        let field = self.fields.get_mut(field_index)?;
        let layout = match &mut field.kind {
            FieldKind::Select { state, .. } => {
                state.popup_layout(anchor, bounds, max_rows, placement, gap)
            }
            FieldKind::Multi { state, .. } => {
                state.popup_layout(anchor, bounds, max_rows, placement, gap)
            }
            _ => return None,
        };
        Some(layout)
    }

    pub fn field_input_rect(&mut self, form_rect: Rect, field_index: usize) -> Option<Rect> {
        let line = Self::layout(form_rect);
        let field_rect = self.field_rect(&line, field_index)?;
        Some(Self::input_rect(&line, field_rect))
    }

    pub fn render_popup(
        &mut self,
        view: &mut View<'_>,
        field_index: usize,
        popup_rect: Rect,
        style: &PopupStyle,
    ) {
        let Some(field) = self.fields.get_mut(field_index) else {
            return;
        };
        match &mut field.kind {
            FieldKind::Select { state, .. } => state.render_popup(view, popup_rect, style),
            FieldKind::Multi { state, .. } => state.render_popup(view, popup_rect, style),
            _ => {}
        }
    }

    pub fn handle_popup_key(&mut self, key: Key) -> bool {
        let Some(index) = self.open_popup_field() else {
            return false;
        };
        let Some(field) = self.fields.get_mut(index) else {
            return false;
        };
        match &mut field.kind {
            FieldKind::Select { state, .. } => {
                state.handle_key(key);
                state.is_open()
            }
            FieldKind::Multi { state, .. } => {
                state.handle_key(key);
                state.is_open()
            }
            _ => false,
        }
    }

    pub fn handle_popup_mouse(
        &mut self,
        field_index: usize,
        layout: &SelectPopupLayout,
        m: MouseEvent,
    ) -> bool {
        let Some(field) = self.fields.get_mut(field_index) else {
            return false;
        };
        match &mut field.kind {
            FieldKind::Select { state, .. } => {
                state.handle_mouse_popup(layout, m);
                state.is_open()
            }
            FieldKind::Multi { state, .. } => {
                state.handle_mouse_popup(layout, m);
                state.is_open()
            }
            _ => false,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.field(key).and_then(FormField::text_value)
    }

    pub fn bool_value(&self, key: &str) -> Option<bool> {
        self.field(key).and_then(FormField::bool_value)
    }

    pub fn selected_id(&self, key: &str) -> Option<Option<u32>> {
        self.field(key).and_then(FormField::selected_id)
    }

    pub fn selected_index(&self, key: &str) -> Option<usize> {
        self.field(key).and_then(FormField::selected_index)
    }

    pub fn checked_ids(&self, key: &str) -> Option<Vec<u32>> {
        self.field(key).and_then(FormField::checked_ids)
    }
}

fn field_is_open(kind: &FieldKind) -> bool {
    match kind {
        FieldKind::Select { state, .. } => state.is_open(),
        FieldKind::Multi { state, .. } => state.is_open(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mouse(x: u16, y: u16, kind: MouseKind) -> MouseEvent {
        MouseEvent {
            x,
            y,
            x_frac: 0,
            y_frac: 0,
            wheel_x: 0,
            wheel_y: 0,
            kind,
            clicks: 0,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    fn hovered(form: &FormModal, key: &str) -> bool {
        match &form.field(key).expect("field").kind {
            FieldKind::Select { state, .. } => state.is_hovered(),
            FieldKind::Multi { state, .. } => state.is_hovered(),
            FieldKind::Bool { checkbox } => checkbox.is_hovered(),
            _ => false,
        }
    }

    #[test]
    fn text_fields_support_canvat_mouse_selection() {
        let mut form = FormModal::new(
            "selection",
            vec![FormField::text("name", "Name", "hello world")],
        );
        let rect = Rect::new(0, 0, 60, 12);
        let input = form.field_input_rect(rect, 0).expect("text input");
        form.handle_mouse(
            rect,
            mouse(input.x + 1, input.y, MouseKind::Down(MouseButton::Left)),
            0,
        );
        form.handle_mouse(
            rect,
            mouse(input.x + 6, input.y, MouseKind::Drag(MouseButton::Left)),
            0,
        );
        form.handle_mouse(
            rect,
            mouse(input.x + 6, input.y, MouseKind::Up(MouseButton::Left)),
            0,
        );
        let FieldKind::Text { input: state, .. } = &form.field("name").unwrap().kind else {
            panic!("text field");
        };
        assert!(state.selection().is_some());
        assert_eq!(state.selected_text(), Some("ello "));
    }

    #[test]
    fn moving_vertically_clears_previous_field_hover() {
        let mut form = FormModal::new(
            "hover",
            vec![
                FormField::select("a", "A", vec![(Some(1), "One".into())], Some(Some(1)), ""),
                FormField::select("b", "B", vec![(Some(2), "Two".into())], Some(Some(2)), ""),
            ],
        );
        let rect = Rect::new(0, 0, 60, 20);
        let line = FormModal::layout(rect);
        let a = form.field_input_rect(rect, 0).expect("field a");
        let b = form.field_input_rect(rect, 1).expect("field b");
        form.handle_mouse(rect, mouse(a.x + 1, a.y, MouseKind::Move), 0);
        assert!(hovered(&form, "a"));
        assert!(!hovered(&form, "b"));

        // Moving down onto another field clears the first field's hover.
        form.handle_mouse(rect, mouse(b.x + 1, b.y, MouseKind::Move), 0);
        assert!(!hovered(&form, "a"));
        assert!(hovered(&form, "b"));

        // Moving left onto the label column clears hover for every field.
        form.handle_mouse(rect, mouse(line.body.x + 1, b.y, MouseKind::Move), 0);
        assert!(!hovered(&form, "a"));
        assert!(!hovered(&form, "b"));
    }
}

pub struct FormLayout {
    pub rect: Rect,
    pub title: Rect,
    pub body: Rect,
    pub save: Rect,
    pub cancel: Rect,
    pub delete: Rect,
}

pub struct FormMouseOutcome {
    pub action: Option<FormAction>,
    pub open_popup: Option<usize>,
}
