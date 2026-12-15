//! Terminal rendering: ANSI syntax highlighting, colored unified diff, raw output, and ASCII/Unicode/Markdown tables.

use std::io::{self, IsTerminal};

use babbel::core::Value;
use clap::ValueEnum;

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

impl ColorMode {
    pub fn should_color_stdout(self) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::Auto => std::env::var_os("NO_COLOR").is_none() && io::stdout().is_terminal(),
        }
    }
}

const RESET: &str = "\x1b[0m";
const CYAN: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const MAGENTA: &str = "\x1b[35m";
const RED: &str = "\x1b[31m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";

/// Lightweight zero-dependency ANSI syntax highlighter for structured text formats.
pub fn highlight_output(text: &str, format_id: &str) -> String {
    match format_id {
        "json" | "json5" | "jsonlines" => highlight_json(text),
        "yaml" | "toml" | "ini" | "hcl" => highlight_kv_lines(text),
        _ => text.to_string(),
    }
}

fn highlight_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                let token = &text[start..i];
                // Check if followed by ':' -> object key
                let mut j = i;
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b':' {
                    out.push_str(CYAN);
                    out.push_str(token);
                    out.push_str(RESET);
                } else {
                    out.push_str(GREEN);
                    out.push_str(token);
                    out.push_str(RESET);
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_digit()
                        || matches!(bytes[i], b'.' | b'-' | b'+' | b'e' | b'E'))
                {
                    i += 1;
                }
                out.push_str(YELLOW);
                out.push_str(&text[start..i]);
                out.push_str(RESET);
            }
            b't' if text[i..].starts_with("true") => {
                out.push_str(MAGENTA);
                out.push_str("true");
                out.push_str(RESET);
                i += 4;
            }
            b'f' if text[i..].starts_with("false") => {
                out.push_str(MAGENTA);
                out.push_str("false");
                out.push_str(RESET);
                i += 5;
            }
            b'n' if text[i..].starts_with("null") => {
                out.push_str(DIM);
                out.push_str("null");
                out.push_str(RESET);
                i += 4;
            }
            _ => {
                let ch = text[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn highlight_kv_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            out.push_str(DIM);
            out.push_str(line);
            out.push_str(RESET);
        } else if trimmed.starts_with('[') && trimmed.trim_end().ends_with(']') {
            out.push_str(BOLD);
            out.push_str(CYAN);
            out.push_str(line);
            out.push_str(RESET);
        } else if let Some(sep_pos) = line.find(": ").or_else(|| line.find(" = ")) {
            let (left, right) = line.split_at(sep_pos);
            out.push_str(CYAN);
            out.push_str(left);
            out.push_str(RESET);
            out.push_str(right);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Applies green/red/cyan ANSI coloring to a unified diff string.
pub fn colorize_unified_diff(diff_text: &str, use_color: bool) -> String {
    if !use_color {
        return diff_text.to_string();
    }
    let mut out = String::with_capacity(diff_text.len() + 64);
    for line in diff_text.split_inclusive('\n') {
        if line.starts_with('+') {
            out.push_str(GREEN);
            out.push_str(line);
            out.push_str(RESET);
        } else if line.starts_with('-') {
            out.push_str(RED);
            out.push_str(line);
            out.push_str(RESET);
        } else if line.starts_with('@') || line.starts_with('~') {
            out.push_str(CYAN);
            out.push_str(line);
            out.push_str(RESET);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Formats a `Value` in raw (`jq -r`) shell-friendly form (unquoted strings, newline-separated arrays).
pub fn format_raw_value(val: &Value) -> String {
    match val {
        Value::Null => "null".to_string(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::String(s) => s.clone(),
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        Value::Array(items) => {
            let mut out = String::new();
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push('\n');
                }
                out.push_str(&format_raw_value(item));
            }
            out
        }
        Value::Object(_) => {
            let mut buf = babbel::core::io::Buffer::new();
            val.serialize_json(&mut buf);
            buf.to_string()
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TableStyle {
    #[default]
    Unicode,
    Ascii,
    Markdown,
    Plain,
}

/// Renders a `Value` (array of objects, array of arrays, or single object) as an aligned table.
pub fn render_table(
    val: &Value,
    style: TableStyle,
    columns: Option<&[String]>,
    limit: Option<usize>,
    offset: usize,
    sort_col: Option<(&str, bool)>,
    max_width: usize,
) -> String {
    let mut rows_val: Vec<&Value> = match val {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![val],
        other => return format_raw_value(other),
    };

    if rows_val.is_empty() {
        return String::from("(empty)\n");
    }

    // Determine headers
    let headers: Vec<String> = if let Some(cols) = columns {
        cols.to_vec()
    } else if matches!(rows_val[0], Value::Object(_)) {
        let mut h = Vec::new();
        for row in &rows_val {
            if let Value::Object(entries) = row {
                for (k, _) in entries {
                    if !h.contains(k) {
                        h.push(k.clone());
                    }
                }
            }
        }
        h
    } else if let Value::Array(first_arr) = rows_val[0] {
        (0..first_arr.len()).map(|i| format!("col_{}", i)).collect()
    } else {
        vec!["value".to_string()]
    };

    // Optional sort
    if let Some((col_name, desc)) = sort_col {
        rows_val.sort_by(|a, b| {
            let va = a.get(col_name).map(cell_display).unwrap_or_default();
            let vb = b.get(col_name).map(cell_display).unwrap_or_default();
            let ord = match (va.parse::<f64>(), vb.parse::<f64>()) {
                (Ok(fa), Ok(fb)) => fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal),
                _ => va.cmp(&vb),
            };
            if desc { ord.reverse() } else { ord }
        });
    }

    let sliced = rows_val
        .into_iter()
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX));

    let mut matrix: Vec<Vec<String>> = Vec::new();
    for row in sliced {
        let cells: Vec<String> = match row {
            Value::Object(_) => headers
                .iter()
                .map(|h| {
                    let s = row.get(h).map(cell_display).unwrap_or_default();
                    truncate_cell(&s, max_width)
                })
                .collect(),
            Value::Array(arr) => (0..headers.len())
                .map(|i| {
                    let s = arr.get(i).map(cell_display).unwrap_or_default();
                    truncate_cell(&s, max_width)
                })
                .collect(),
            scalar => vec![truncate_cell(&cell_display(scalar), max_width)],
        };
        matrix.push(cells);
    }

    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in &matrix {
        for (i, cell) in row.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(cell.chars().count());
            }
        }
    }

    let mut out = String::new();
    match style {
        TableStyle::Unicode => {
            push_border(&mut out, &widths, '┌', '─', '┬', '┐');
            push_row(&mut out, &headers, &widths, "│ ", " │ ", " │");
            push_border(&mut out, &widths, '├', '─', '┼', '┤');
            for row in &matrix {
                push_row(&mut out, row, &widths, "│ ", " │ ", " │");
            }
            push_border(&mut out, &widths, '└', '─', '┴', '┘');
        }
        TableStyle::Ascii => {
            push_border(&mut out, &widths, '+', '-', '+', '+');
            push_row(&mut out, &headers, &widths, "| ", " | ", " |");
            push_border(&mut out, &widths, '+', '-', '+', '+');
            for row in &matrix {
                push_row(&mut out, row, &widths, "| ", " | ", " |");
            }
            push_border(&mut out, &widths, '+', '-', '+', '+');
        }
        TableStyle::Markdown => {
            push_row(&mut out, &headers, &widths, "| ", " | ", " |");
            out.push_str("| ");
            for (i, &w) in widths.iter().enumerate() {
                if i > 0 {
                    out.push_str(" | ");
                }
                for _ in 0..w.max(3) {
                    out.push('-');
                }
            }
            out.push_str(" |\n");
            for row in &matrix {
                push_row(&mut out, row, &widths, "| ", " | ", " |");
            }
        }
        TableStyle::Plain => {
            push_row(&mut out, &headers, &widths, "", "  ", "");
            for row in &matrix {
                push_row(&mut out, row, &widths, "", "  ", "");
            }
        }
    }
    out
}

fn cell_display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::String(s) => s.replace('\n', "\\n"),
        Value::Bytes(b) => format!("<{} bytes>", b.len()),
        Value::Array(a) => format!("[{} items]", a.len()),
        Value::Object(o) => format!("{{{} keys}}", o.len()),
    }
}

fn truncate_cell(s: &str, max_width: usize) -> String {
    if max_width == 0 || s.chars().count() <= max_width {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_width.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn push_border(out: &mut String, widths: &[usize], left: char, fill: char, mid: char, right: char) {
    out.push(left);
    for (i, &w) in widths.iter().enumerate() {
        if i > 0 {
            out.push(mid);
        }
        for _ in 0..(w + 2) {
            out.push(fill);
        }
    }
    out.push(right);
    out.push('\n');
}

fn push_row(
    out: &mut String,
    cells: &[String],
    widths: &[usize],
    left: &str,
    sep: &str,
    right: &str,
) {
    out.push_str(left);
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(cell);
        let pad = widths
            .get(i)
            .copied()
            .unwrap_or(0)
            .saturating_sub(cell.chars().count());
        for _ in 0..pad {
            out.push(' ');
        }
    }
    out.push_str(right);
    out.push('\n');
}
