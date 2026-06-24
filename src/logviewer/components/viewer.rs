use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use throbber_widgets_tui::{Throbber, ThrobberState, BRAILLE_EIGHT};

use crate::log_entry::MongoLogEntry;

use super::super::component::Component;
use super::super::filter::{
    DateTime, FilterFocus, FilterState, SeverityFilter, TextEntry, TimeInputBuffer, ViewerInputMode,
};
use super::super::message::{Message, ScreenId};
use super::super::widgets::table::{self, TableViewState};
use super::detail::DetailScreen;

const TABLE_HEIGHT_PERCENT: u16 = 50;
const DETAIL_HEIGHT_PERCENT: u16 = 50;
const HELP_PANEL_HEIGHT: u16 = 3;
const FILTER_BAR_HEIGHT: u16 = 3;
const TABLE_BORDER_AND_HEADER_HEIGHT: u16 = 3;
const MIN_VISIBLE_ROWS_FOR_PREVIEW: usize = 10;
const FILTER_POPUP_WIDTH: u16 = 96;
const FILTER_POPUP_HEIGHT: u16 = 8;

enum ViewerState {
    Loading(ThrobberState),
    Loaded(Vec<MongoLogEntry>),
    Error(String),
}

pub struct ViewerScreen {
    state: ViewerState,
    cluster_name: String,
    table_state: TableViewState,
    table_visible_height: usize,
    filter: FilterState,
    input_mode: ViewerInputMode,
    /// Indices into the loaded entries that pass `filter`. Rebuilt whenever
    /// either side of that relationship changes.
    filtered_indices: Vec<usize>,
}

impl ViewerScreen {
    pub fn new(cluster_name: impl Into<String>) -> Self {
        Self {
            state: ViewerState::Loading(ThrobberState::default()),
            cluster_name: cluster_name.into(),
            table_state: TableViewState::new(),
            table_visible_height: 0,
            filter: FilterState::default(),
            input_mode: ViewerInputMode::Normal,
            filtered_indices: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn from_entries(entries: Vec<MongoLogEntry>, filename: impl Into<String>) -> Self {
        let mut screen = Self::new(filename);
        screen.set_loaded(entries);
        screen
    }

    fn entries(&self) -> &[MongoLogEntry] {
        match &self.state {
            ViewerState::Loaded(entries) => entries,
            _ => &[],
        }
    }

    fn selected_entry(&self) -> Option<&MongoLogEntry> {
        self.filtered_indices
            .get(self.table_state.selected_index)
            .and_then(|&i| self.entries().get(i))
    }

    /// Pairs the entries-mutation with the rebuild so callers can't forget.
    fn set_loaded(&mut self, entries: Vec<MongoLogEntry>) {
        self.state = ViewerState::Loaded(entries);
        self.rebuild_filtered_indices();
    }

    fn rebuild_filtered_indices(&mut self) {
        // Remember the absolute entry index the cursor is currently on (if any),
        // so the same entry — or the nearest survivor — can be re-selected after
        // the filter rebuilds.
        let prev_abs = self
            .filtered_indices
            .get(self.table_state.selected_index)
            .copied();

        self.filtered_indices = self
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, e)| self.filter.matches(e))
            .map(|(i, _)| i)
            .collect();

        let new_selected = match prev_abs {
            // filtered_indices is sorted ascending; binary_search gives exact
            // position on hit, insertion point on miss (= nearest above).
            Some(abs) => match self.filtered_indices.binary_search(&abs) {
                Ok(pos) => pos,
                Err(insert_pos) => insert_pos.min(self.filtered_indices.len().saturating_sub(1)),
            },
            None => 0,
        };

        self.table_state = TableViewState::new();
        self.table_state.selected_index = new_selected;
        // Keep the cursor on-screen — if it'd land below the viewport,
        // scroll so it sits at the bottom row.
        if self.table_visible_height > 0 && new_selected >= self.table_visible_height {
            self.table_state.scroll = new_selected.saturating_sub(self.table_visible_height - 1);
        }
    }

    fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
        let x = area.x + (area.width.saturating_sub(width)) / 2;
        let y = area.y + (area.height.saturating_sub(height)) / 2;
        Rect::new(x, y, width.min(area.width), height.min(area.height))
    }

    fn render_help_panel(mode: &ViewerInputMode) -> Paragraph<'static> {
        let text = match mode {
            ViewerInputMode::Normal => {
                "↑/↓: Scroll | Enter: Full Detail | f: Filter | q/Esc: Back"
            }
            ViewerInputMode::Filter { .. } => {
                "←/→: Severity  ↑/↓: Row  Tab: All  Space: Toggle  Enter: Edit time  r: Reset  Esc: Close"
            }
            ViewerInputMode::EditingTime { .. } => {
                "0-9: YYYY-MM-DD HH:MM:SS | Backspace: delete | Enter: confirm | Esc: cancel"
            }
            ViewerInputMode::EditingText { .. } => {
                "type to filter (case-insensitive) | Backspace: delete | Enter: confirm | Esc: cancel"
            }
        };
        Paragraph::new(text)
            .style(Style::default().fg(Color::Gray))
            .block(Block::default().borders(Borders::ALL))
    }

    fn render_detail_preview(entry: &MongoLogEntry) -> Paragraph<'static> {
        let all_lines = DetailScreen::format_entry_lines(entry);
        DetailScreen::create_detail_paragraph(
            all_lines,
            "Log Entry Detail [Enter: Full Screen View]",
        )
    }

    fn render_table(&mut self, f: &mut Frame, area: Rect) {
        self.table_visible_height =
            area.height.saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT) as usize;

        let entries = self.entries();
        let visible: Vec<&MongoLogEntry> = self
            .filtered_indices
            .iter()
            .filter_map(|&i| entries.get(i))
            .collect();
        let widget = table::render_table(
            &visible,
            &self.table_state,
            self.table_visible_height,
            &self.cluster_name,
            area.width,
        );
        f.render_widget(widget, area);
    }

    fn render_preview(&self, f: &mut Frame, area: Rect) {
        if let Some(entry) = self.selected_entry() {
            let detail = Self::render_detail_preview(entry);
            f.render_widget(detail, area);
        }
    }

    fn render_filter_bar(&self, f: &mut Frame, area: Rect) {
        let filter = &self.filter;
        let total = self.entries().len();
        let shown = self.filtered_indices.len();

        let mut spans: Vec<Span> = Vec::new();
        if filter.is_default() {
            spans.push(Span::styled(
                format!(" Filters: off  ({total} entries)"),
                Style::default().fg(Color::DarkGray),
            ));
        } else {
            for (label, active, color, _) in severity_badges(&filter.severity) {
                spans.push(Span::raw(" "));
                spans.push(sev_badge(label, active, color, false));
            }
            if !filter.text.is_empty() {
                spans.push(Span::raw(format!("  text: \"{}\"", filter.text)));
            }
            match (filter.time_from, filter.time_to) {
                (None, None) => {}
                (Some(a), None) => spans.push(Span::raw(format!("  from {a}"))),
                (None, Some(b)) => spans.push(Span::raw(format!("  until {b}"))),
                (Some(a), Some(b)) => spans.push(Span::raw(format!("  {a}–{b}"))),
            }
            spans.push(Span::styled(
                format!("  ({shown} of {total})"),
                Style::default().fg(Color::Cyan),
            ));
        }

        f.render_widget(
            Paragraph::new(Line::from(spans))
                .block(Block::default().borders(Borders::ALL).title("Filter")),
            area,
        );
    }

    fn render_filter_popup(&self, f: &mut Frame, area: Rect) {
        let popup_area = Self::centered_rect(FILTER_POPUP_WIDTH, FILTER_POPUP_HEIGHT, area);
        f.render_widget(Clear, popup_area);

        let block = Block::default().borders(Borders::ALL).title("Filters");
        let inner = block.inner(popup_area);
        f.render_widget(block, popup_area);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // severity
                Constraint::Length(1), // from
                Constraint::Length(1), // to
                Constraint::Length(1), // text filter
                Constraint::Length(1), // spacer
                Constraint::Min(0),    // hints
            ])
            .split(inner);

        let filter = &self.filter;
        let focus = self.input_mode.focus();
        let is_focused = |target| focus == Some(target);
        let severity_row_focused = matches!(
            focus,
            Some(
                FilterFocus::SeverityError
                    | FilterFocus::SeverityWarning
                    | FilterFocus::SeverityInfo
                    | FilterFocus::SeverityDebug
            )
        );
        let sev_marker = if severity_row_focused { "❯ " } else { "  " };

        let mut sev_spans = vec![Span::raw(format!("{sev_marker}Severity:  "))];
        for (label, active, color, target) in severity_badges(&filter.severity) {
            sev_spans.push(sev_badge(label, active, color, is_focused(target)));
            sev_spans.push(Span::raw(severity_long_name(target)));
        }
        f.render_widget(Paragraph::new(Line::from(sev_spans)), rows[0]);

        f.render_widget(self.time_row("From: ", FilterFocus::TimeFrom), rows[1]);
        f.render_widget(self.time_row("To:   ", FilterFocus::TimeTo), rows[2]);
        f.render_widget(self.text_row(), rows[3]);
        f.render_widget(
            Paragraph::new(
                "  ↑/↓: row  ←/→: severity  Space: toggle  Enter: edit  /: text  r: reset  Esc: close",
            )
            .style(Style::default().fg(Color::DarkGray)),
            rows[5],
        );
    }

    fn text_row(&self) -> Paragraph<'static> {
        let focused = self.input_mode.focus() == Some(FilterFocus::Text);
        let (value, fresh) = match &self.input_mode {
            ViewerInputMode::EditingText { buffer, fresh, .. } => (format!("{buffer}|"), *fresh),
            _ => {
                let v = if self.filter.text.is_empty() {
                    "(empty)".to_string()
                } else {
                    self.filter.text.clone()
                };
                (v, false)
            }
        };
        let marker = if focused { "❯ " } else { "  " };
        let value_style = if focused {
            let mut s = Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD);
            if fresh {
                s = s.add_modifier(Modifier::UNDERLINED);
            }
            s
        } else if value == "(empty)" {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default()
        };
        Paragraph::new(Line::from(vec![
            Span::raw(format!("{marker}Text:   ")),
            Span::styled(value, value_style),
        ]))
    }

    fn time_row(&self, label: &str, target: FilterFocus) -> Paragraph<'static> {
        let focused = self.input_mode.focus() == Some(target);
        let (value, invalid, fresh) = match &self.input_mode {
            ViewerInputMode::EditingTime {
                focus,
                buffer,
                fresh,
            } if *focus == target => {
                let invalid = !buffer.raw.is_empty() && buffer.parse().is_none();
                (buffer.display_with_cursor(), invalid, *fresh)
            }
            _ => (
                self.filter
                    .time_value(target)
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "____-__-__ __:__:__".to_string()),
                false,
                false,
            ),
        };
        let marker = if focused { "❯ " } else { "  " };
        let value_style = if invalid {
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
        } else if focused {
            let mut s = Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD);
            if fresh {
                s = s.add_modifier(Modifier::UNDERLINED);
            }
            s
        } else {
            Style::default()
        };
        Paragraph::new(Line::from(vec![
            Span::raw(format!("{marker}{label} ")),
            Span::styled(value, value_style),
        ]))
    }

    fn render_loading(&mut self, f: &mut Frame, area: Rect) {
        let label = format!(" Fetching logs for {}", self.cluster_name);
        let width = (label.len() as u16 + 4).min(area.width);
        let spinner_area = Self::centered_rect(width, 3, area);

        let block = Block::default().borders(Borders::ALL).title("Loading");
        let inner = block.inner(spinner_area);
        f.render_widget(block, spinner_area);

        let throbber = Throbber::default().throbber_set(BRAILLE_EIGHT).label(label);
        if let ViewerState::Loading(ref mut state) = self.state {
            f.render_stateful_widget(throbber, inner, state);
        }
    }

    fn render_error(&self, f: &mut Frame, area: Rect, msg: &str) {
        let dialog_area = Self::centered_rect(52, 6, area);
        f.render_widget(Clear, dialog_area);

        let block = Block::default()
            .borders(Borders::ALL)
            .title("Error")
            .style(Style::default().fg(Color::Red));
        let inner = block.inner(dialog_area);
        f.render_widget(block, dialog_area);

        let text = Paragraph::new(format!("{}\n\nPress any key to go back", msg))
            .wrap(Wrap { trim: true });
        f.render_widget(text, inner);
    }

    fn render_loaded(&mut self, f: &mut Frame, area: Rect) {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(FILTER_BAR_HEIGHT),
                Constraint::Length(HELP_PANEL_HEIGHT),
            ])
            .split(area);

        let content_height = main_chunks[0].height;
        let table_height_with_preview = (content_height * TABLE_HEIGHT_PERCENT / 100)
            .saturating_sub(TABLE_BORDER_AND_HEADER_HEIGHT)
            as usize;
        let show_preview = table_height_with_preview >= MIN_VISIBLE_ROWS_FOR_PREVIEW;

        if show_preview {
            let content_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(TABLE_HEIGHT_PERCENT),
                    Constraint::Percentage(DETAIL_HEIGHT_PERCENT),
                ])
                .split(main_chunks[0]);

            self.render_table(f, content_chunks[0]);
            self.render_preview(f, content_chunks[1]);
        } else {
            self.render_table(f, main_chunks[0]);
        }

        self.render_filter_bar(f, main_chunks[1]);
        f.render_widget(Self::render_help_panel(&self.input_mode), main_chunks[2]);

        // Drawn last so it floats over the table and bars below.
        if !matches!(self.input_mode, ViewerInputMode::Normal) {
            self.render_filter_popup(f, area);
        }
    }

    fn handle_normal_input(&mut self, key: KeyCode) -> Option<Message> {
        let max_index = self.filtered_indices.len().saturating_sub(1);
        match key {
            KeyCode::Char('q') | KeyCode::Esc => Some(Message::Pop),
            KeyCode::Char('f') => {
                self.input_mode = ViewerInputMode::Filter {
                    focus: FilterFocus::SeverityError,
                };
                Some(Message::NoOp)
            }
            KeyCode::Char('/') => {
                let buffer = self.filter.text.clone();
                let fresh = !buffer.is_empty();
                self.input_mode = ViewerInputMode::EditingText {
                    buffer,
                    fresh,
                    from: TextEntry::Normal,
                };
                Some(Message::NoOp)
            }
            KeyCode::Enter => {
                let entry = self.selected_entry()?.clone();
                Some(Message::Push(Box::new(ScreenId::Detail(Box::new(entry)))))
            }
            KeyCode::Up => {
                self.table_state.move_up();
                Some(Message::NoOp)
            }
            KeyCode::Down => {
                self.table_state
                    .move_down(max_index, self.table_visible_height);
                Some(Message::NoOp)
            }
            _ => Some(Message::NoOp),
        }
    }

    fn set_filter_focus(&mut self, focus: FilterFocus) {
        self.input_mode = ViewerInputMode::Filter { focus };
    }

    fn handle_filter_input(&mut self, key: KeyCode, focus: FilterFocus) -> Option<Message> {
        match key {
            KeyCode::Tab => self.set_filter_focus(focus.next()),
            KeyCode::BackTab => self.set_filter_focus(focus.prev()),
            KeyCode::Up => self.set_filter_focus(focus.move_up()),
            KeyCode::Down => self.set_filter_focus(focus.move_down()),
            KeyCode::Left => self.set_filter_focus(focus.move_left()),
            KeyCode::Right => self.set_filter_focus(focus.move_right()),
            // 'r' and 'f' stay as popup-wide commands across every focus.
            KeyCode::Char('r') => {
                self.filter = FilterState::default();
                self.rebuild_filtered_indices();
            }
            KeyCode::Char('f') | KeyCode::Esc => self.input_mode = ViewerInputMode::Normal,
            KeyCode::Char(' ') | KeyCode::Enter => {
                if self.filter.severity.toggle(focus) {
                    self.rebuild_filtered_indices();
                } else if focus == FilterFocus::Text {
                    let buffer = self.filter.text.clone();
                    let fresh = !buffer.is_empty();
                    self.input_mode = ViewerInputMode::EditingText {
                        buffer,
                        fresh,
                        from: TextEntry::FilterPopup,
                    };
                } else {
                    let buffer = TimeInputBuffer::from(self.filter.time_value(focus));
                    let fresh = !buffer.raw.is_empty();
                    self.input_mode = ViewerInputMode::EditingTime {
                        focus,
                        buffer,
                        fresh,
                    };
                }
            }
            // Digit on a time field jumps straight into the time editor with
            // that digit as the first char (skipping the pre-fill).
            KeyCode::Char(c)
                if c.is_ascii_digit()
                    && matches!(focus, FilterFocus::TimeFrom | FilterFocus::TimeTo) =>
            {
                let mut buffer = TimeInputBuffer::default();
                buffer.push_char(c);
                self.input_mode = ViewerInputMode::EditingTime {
                    focus,
                    buffer,
                    fresh: false,
                };
            }
            // Any other printable char on the Text field jumps into the
            // text editor with that char as the first char.
            KeyCode::Char(c) if focus == FilterFocus::Text && !c.is_control() => {
                self.input_mode = ViewerInputMode::EditingText {
                    buffer: c.to_string(),
                    fresh: false,
                    from: TextEntry::FilterPopup,
                };
            }
            _ => {}
        }
        Some(Message::NoOp)
    }

    fn handle_editing_input(
        &mut self,
        key: KeyCode,
        focus: FilterFocus,
        mut buffer: TimeInputBuffer,
        fresh: bool,
    ) -> Option<Message> {
        match key {
            KeyCode::Char(c) if c.is_ascii_digit() => {
                if fresh {
                    buffer.raw.clear();
                }
                buffer.push_char(c);
                self.input_mode = ViewerInputMode::EditingTime {
                    focus,
                    buffer,
                    fresh: false,
                };
            }
            KeyCode::Backspace => {
                buffer.pop_char();
                self.input_mode = ViewerInputMode::EditingTime {
                    focus,
                    buffer,
                    fresh: false,
                };
            }
            KeyCode::Enter => {
                if buffer.raw.is_empty() {
                    // Empty buffer clears the bound for this field.
                    match focus {
                        FilterFocus::TimeFrom => self.filter.time_from = None,
                        FilterFocus::TimeTo => self.filter.time_to = None,
                        _ => {}
                    }
                    self.rebuild_filtered_indices();
                    self.set_filter_focus(focus);
                } else if let Some(dt) = buffer.parse() {
                    // Date-only input on the upper bound rolls forward to the
                    // end of that day, so "until 2024-01-15" includes the
                    // whole day rather than excluding it.
                    let date_only = buffer.raw.len() <= 10;
                    let resolved = if focus == FilterFocus::TimeTo && date_only {
                        DateTime {
                            hour: 23,
                            minute: 59,
                            second: 59,
                            ..dt
                        }
                    } else {
                        dt
                    };
                    match focus {
                        FilterFocus::TimeFrom => self.filter.time_from = Some(resolved),
                        FilterFocus::TimeTo => self.filter.time_to = Some(resolved),
                        _ => {}
                    }
                    self.rebuild_filtered_indices();
                    self.set_filter_focus(focus);
                } else {
                    // Invalid partial input — keep editing rather than wiping the bound.
                    self.input_mode = ViewerInputMode::EditingTime {
                        focus,
                        buffer,
                        fresh: false,
                    };
                }
            }
            KeyCode::Esc => self.set_filter_focus(focus),
            _ => {}
        }
        Some(Message::NoOp)
    }

    fn handle_editing_text(
        &mut self,
        key: KeyCode,
        mut buffer: String,
        fresh: bool,
        from: TextEntry,
    ) -> Option<Message> {
        let exit_to = |this: &mut Self| match from {
            TextEntry::Normal => this.input_mode = ViewerInputMode::Normal,
            TextEntry::FilterPopup => this.set_filter_focus(FilterFocus::Text),
        };

        match key {
            KeyCode::Char(c) if !c.is_control() => {
                if fresh {
                    buffer.clear();
                }
                buffer.push(c);
                self.input_mode = ViewerInputMode::EditingText {
                    buffer,
                    fresh: false,
                    from,
                };
            }
            KeyCode::Backspace => {
                buffer.pop();
                self.input_mode = ViewerInputMode::EditingText {
                    buffer,
                    fresh: false,
                    from,
                };
            }
            KeyCode::Enter => {
                self.filter.text = buffer;
                self.rebuild_filtered_indices();
                exit_to(self);
            }
            KeyCode::Esc => exit_to(self),
            _ => {}
        }
        Some(Message::NoOp)
    }
}

impl Component for ViewerScreen {
    fn handle(&mut self, msg: Message) -> Option<Message> {
        match msg {
            Message::LogsLoaded(entries) => {
                self.set_loaded(entries);
                Some(Message::NoOp)
            }
            Message::LogError(e) => {
                self.state = ViewerState::Error(e);
                Some(Message::NoOp)
            }
            Message::Tick => {
                if let ViewerState::Loading(ref mut state) = self.state {
                    state.calc_next();
                }
                Some(Message::NoOp)
            }
            Message::Key(key) => match &self.state {
                ViewerState::Loading(_) => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => Some(Message::Pop),
                    _ => Some(Message::NoOp),
                },
                ViewerState::Error(_) => Some(Message::Pop),
                ViewerState::Loaded(_) => match self.input_mode.clone() {
                    ViewerInputMode::Normal => self.handle_normal_input(key.code),
                    ViewerInputMode::Filter { focus } => self.handle_filter_input(key.code, focus),
                    ViewerInputMode::EditingTime {
                        focus,
                        buffer,
                        fresh,
                    } => self.handle_editing_input(key.code, focus, buffer, fresh),
                    ViewerInputMode::EditingText {
                        buffer,
                        fresh,
                        from,
                    } => self.handle_editing_text(key.code, buffer, fresh, from),
                },
            },
            _ => Some(Message::NoOp),
        }
    }

    fn render(&mut self, f: &mut Frame, area: Rect) {
        match &self.state {
            ViewerState::Loading(_) => self.render_loading(f, area),
            ViewerState::Loaded(_) => self.render_loaded(f, area),
            ViewerState::Error(msg) => {
                let msg = msg.clone();
                self.render_error(f, area, &msg);
            }
        }
    }
}

fn severity_badges(s: &SeverityFilter) -> [(&'static str, bool, Color, FilterFocus); 4] {
    use FilterFocus::*;
    [
        ("E", s.show_error, Color::Red, SeverityError),
        ("W", s.show_warning, Color::Yellow, SeverityWarning),
        ("I", s.show_info, Color::Green, SeverityInfo),
        ("D", s.show_debug, Color::Cyan, SeverityDebug),
    ]
}

fn severity_long_name(focus: FilterFocus) -> &'static str {
    use FilterFocus::*;
    match focus {
        SeverityError => " Error  ",
        SeverityWarning => " Warning  ",
        SeverityInfo => " Info  ",
        SeverityDebug => " Debug",
        _ => "",
    }
}

fn sev_badge(label: &str, active: bool, color: Color, focused: bool) -> Span<'static> {
    let check = if active { '✓' } else { '✗' };
    let style = if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else if active {
        Style::default().fg(color).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    Span::styled(format!("[{label}{check}]"), style)
}
