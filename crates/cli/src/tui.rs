//! Full-screen raw-key Terminal User Interface (`babbel explore`, `--features tui`).
//!
//! Powered by `ratatui` + `crossterm` when compiled with `--features tui`.
//! Provides keyboard-driven tree navigation (`↑`/`↓`/`j`/`k`, `Enter`/`→`/`l`,
//! `Backspace`/`←`/`h`), live preview across formats (`f`), scrollable preview
//! (`PgUp`/`PgDn`/`J`/`K`), and live `/` RFC 9535 JSONPath or `| transform`
//! filtering.

use std::io;

use babbel::core::io::Buffer;
use babbel::core::{FormatOptions, Value, jsonpath_query, transform};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

use crate::io::{CliError, registry};
use crate::render::{TableStyle, render_table};

const PREVIEW_FORMATS: &[&str] = &["json", "yaml", "toml", "xml", "table"];

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

struct TuiState {
    root: Value,
    label: String,
    path: Vec<String>,
    selected: usize,
    preview_scroll: u16,
    fmt_idx: usize,
    filter_mode: bool,
    filter_input: String,
    filter_output: Option<Result<String, String>>,
}

impl TuiState {
    fn new(root: Value, label: String, initial_format: &str) -> Self {
        let fmt_idx = PREVIEW_FORMATS
            .iter()
            .position(|&f| f == initial_format)
            .unwrap_or(0);
        Self {
            root,
            label,
            path: Vec::new(),
            selected: 0,
            preview_scroll: 0,
            fmt_idx,
            filter_mode: false,
            filter_input: String::new(),
            filter_output: None,
        }
    }

    fn current_node(&self) -> &Value {
        navigate(&self.root, &self.path).unwrap_or(&self.root)
    }

    fn breadcrumb(&self) -> String {
        if self.path.is_empty() {
            "$".to_string()
        } else {
            format!("$.{}", self.path.join("."))
        }
    }

    fn format_name(&self) -> &'static str {
        PREVIEW_FORMATS[self.fmt_idx]
    }

    fn children(&self) -> Vec<(String, String)> {
        match self.current_node() {
            Value::Object(entries) => entries
                .iter()
                .map(|(k, v)| (k.clone(), summarize(v)))
                .collect(),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| (format!("[{}]", i), summarize(v)))
                .collect(),
            scalar => vec![("(value)".to_string(), summarize(scalar))],
        }
    }

    fn selected_preview_target(&self) -> &Value {
        match self.current_node() {
            Value::Object(entries) => entries
                .get(self.selected)
                .map(|(_, v)| v)
                .unwrap_or(self.current_node()),
            Value::Array(items) => items.get(self.selected).unwrap_or(self.current_node()),
            scalar => scalar,
        }
    }

    fn move_down(&mut self) {
        let len = self.children().len();
        if len > 0 && self.selected + 1 < len {
            self.selected += 1;
            self.preview_scroll = 0;
        }
    }

    fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
            self.preview_scroll = 0;
        }
    }

    fn enter_selected(&mut self) {
        let next_key = match self.current_node() {
            Value::Object(entries) => entries.get(self.selected).and_then(|(k, v)| {
                matches!(v, Value::Object(_) | Value::Array(_)).then(|| k.clone())
            }),
            Value::Array(items) => items.get(self.selected).and_then(|v| {
                matches!(v, Value::Object(_) | Value::Array(_)).then(|| self.selected.to_string())
            }),
            _ => None,
        };
        if let Some(key) = next_key {
            self.path.push(key);
            self.selected = 0;
            self.preview_scroll = 0;
        }
    }

    fn go_up(&mut self) {
        if self.path.pop().is_some() {
            self.selected = 0;
            self.preview_scroll = 0;
        }
    }

    fn cycle_format(&mut self) {
        self.fmt_idx = (self.fmt_idx + 1) % PREVIEW_FORMATS.len();
        self.preview_scroll = 0;
        if !self.filter_input.is_empty() && self.filter_output.is_some() {
            self.apply_filter();
        }
    }

    fn apply_filter(&mut self) {
        let expr = self.filter_input.trim();
        if expr.is_empty() {
            self.filter_output = None;
            return;
        }
        let target = self.current_node();
        let fmt = self.format_name();
        if let Some(pipeline) = expr.strip_prefix('|') {
            match transform(target, pipeline.trim()) {
                Ok(v) => self.filter_output = Some(Ok(format_preview(&v, fmt))),
                Err(e) => self.filter_output = Some(Err(format!("Transform error: {}", e))),
            }
        } else {
            match jsonpath_query(target, expr) {
                Ok(matches) => {
                    let owned = Value::Array(matches.into_iter().cloned().collect());
                    self.filter_output = Some(Ok(format_preview(&owned, fmt)));
                }
                Err(e) => self.filter_output = Some(Err(format!("JSONPath error: {}", e))),
            }
        }
        self.preview_scroll = 0;
    }
}

pub fn run_tui(root: Value, label: &str, initial_format: &str) -> Result<(), CliError> {
    enable_raw_mode().map_err(|e| CliError::Io(format!("failed to enable raw mode: {}", e)))?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)
        .map_err(|e| CliError::Io(format!("failed to enter alternate screen: {}", e)))?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)
        .map_err(|e| CliError::Io(format!("failed to initialize terminal: {}", e)))?;

    let mut state = TuiState::new(root, label.to_string(), initial_format);

    loop {
        terminal
            .draw(|f| draw_ui(f, &state))
            .map_err(|e| CliError::Io(format!("TUI draw error: {}", e)))?;

        if let Event::Key(key) = event::read().map_err(|e| CliError::Io(e.to_string()))? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if state.filter_mode {
                match key.code {
                    KeyCode::Esc => {
                        state.filter_mode = false;
                    }
                    KeyCode::Enter => {
                        state.filter_mode = false;
                        state.apply_filter();
                    }
                    KeyCode::Backspace => {
                        state.filter_input.pop();
                    }
                    KeyCode::Char(c) => {
                        state.filter_input.push(c);
                    }
                    _ => {}
                }
            } else {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Down | KeyCode::Char('j') => state.move_down(),
                    KeyCode::Up | KeyCode::Char('k') => state.move_up(),
                    KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => state.enter_selected(),
                    KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => state.go_up(),
                    KeyCode::Char('f') => state.cycle_format(),
                    KeyCode::Char('/') => {
                        state.filter_mode = true;
                    }
                    KeyCode::Char('c') => {
                        state.filter_input.clear();
                        state.filter_output = None;
                    }
                    KeyCode::PageDown | KeyCode::Char('J') => {
                        state.preview_scroll = state.preview_scroll.saturating_add(5);
                    }
                    KeyCode::PageUp | KeyCode::Char('K') => {
                        state.preview_scroll = state.preview_scroll.saturating_sub(5);
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(())
}

fn draw_ui(f: &mut ratatui::Frame<'_>, state: &TuiState) {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Header
    let header_text = Line::from(vec![
        Span::styled(
            format!(" Babbel Explorer: {} ", state.label),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" | Path: "),
        Span::styled(state.breadcrumb(), Style::default().fg(Color::Green)),
        Span::raw(" | Format: "),
        Span::styled(
            format!("[{}]", state.format_name()),
            Style::default().fg(Color::Yellow),
        ),
    ]);
    let header = Paragraph::new(header_text).block(Block::default().borders(Borders::ALL));
    f.render_widget(header, vertical[0]);

    // Main split
    let main = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(vertical[1]);

    // Left tree / children list
    let children = state.children();
    let items: Vec<ListItem<'_>> = children
        .iter()
        .map(|(k, summary)| {
            ListItem::new(Line::from(vec![
                Span::styled(k.clone(), Style::default().fg(Color::Cyan)),
                Span::raw("  "),
                Span::styled(summary.clone(), Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();
    let mut list_state = ListState::default();
    if !items.is_empty() {
        list_state.select(Some(state.selected.min(items.len() - 1)));
    }
    let list = List::new(items)
        .block(
            Block::default()
                .title(format!(" Nodes ({}) ", children.len()))
                .borders(Borders::ALL),
        )
        .highlight_style(
            Style::default()
                .bg(Color::Blue)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");
    f.render_stateful_widget(list, main[0], &mut list_state);

    // Right preview pane
    let (preview_title, preview_body, preview_color) = match &state.filter_output {
        Some(Ok(out)) => (
            format!(" Filter: {} [{}] ", state.filter_input, state.format_name()),
            out.clone(),
            Color::White,
        ),
        Some(Err(err)) => (
            format!(" Filter Error: {} ", state.filter_input),
            err.clone(),
            Color::Red,
        ),
        None => {
            let target = state.selected_preview_target();
            (
                format!(" Preview [{}] ", state.format_name()),
                format_preview(target, state.format_name()),
                Color::White,
            )
        }
    };
    let preview = Paragraph::new(preview_body)
        .style(Style::default().fg(preview_color))
        .block(Block::default().title(preview_title).borders(Borders::ALL))
        .wrap(Wrap { trim: false })
        .scroll((state.preview_scroll, 0));
    f.render_widget(preview, main[1]);

    // Footer / filter bar
    let footer = if state.filter_mode {
        Paragraph::new(Line::from(vec![
            Span::styled(
                " / ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(&state.filter_input),
            Span::styled("_", Style::default().fg(Color::Yellow)),
            Span::styled(
                "   (Enter apply | Esc cancel | prefix | for transform)",
                Style::default().fg(Color::DarkGray),
            ),
        ]))
        .block(Block::default().title(" Filter ").borders(Borders::ALL))
    } else {
        Paragraph::new(
            " ↑↓/jk move | Enter/→/l open | Backspace/←/h up | / filter | c clear | f format | J/K scroll | q quit",
        )
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL))
    };
    f.render_widget(footer, vertical[2]);
}

fn navigate<'a>(root: &'a Value, path: &[String]) -> Option<&'a Value> {
    let mut cur = root;
    for seg in path {
        match cur {
            Value::Object(entries) => {
                cur = entries.iter().find(|(k, _)| k == seg).map(|(_, v)| v)?;
            }
            Value::Array(items) => {
                let idx: usize = seg.parse().ok()?;
                cur = items.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}

fn summarize(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::String(s) => {
            if s.len() > 36 {
                format!("{:?}...", &s[..36])
            } else {
                format!("{:?}", s)
            }
        }
        Value::Bytes(b) => format!("<{} bytes>", b.len()),
        Value::Array(a) => format!("[{} items]", a.len()),
        Value::Object(o) => format!("{{{} keys}}", o.len()),
    }
}

fn format_preview(v: &Value, fmt: &str) -> String {
    if fmt == "table" {
        return render_table(v, TableStyle::Unicode, None, None, 0, None, 48);
    }
    let reg = registry();
    if let Some(eng) = reg.get(fmt) {
        let mut buf = Buffer::new();
        if eng.serialize(v, &mut buf, &FormatOptions::pretty()).is_ok() {
            return buf.to_string();
        }
    }
    format!("{:?}", v)
}
