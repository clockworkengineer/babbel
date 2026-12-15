//! Interactive Terminal Explorer (`babbel explore`) — pure-Rust, zero-dependency
//! tree / table / live-query / format-toggle explorer working across all 18 formats.

use std::io::{self, BufRead, Write};

use babbel::core::io::Buffer;
use babbel::core::{FormatOptions, Value, jsonpath_query, transform};

use crate::analytics::compute_stats;
use crate::io::{CliError, registry};
use crate::render::{TableStyle, highlight_output, render_table};

const PREVIEW_FORMATS: &[&str] = &["json", "yaml", "toml", "xml", "table"];

pub fn run_explorer(root: Value, label: &str, initial_format: &str) -> Result<(), CliError> {
    let mut path: Vec<String> = Vec::new();
    let mut fmt_idx: usize = PREVIEW_FORMATS
        .iter()
        .position(|&f| f == initial_format)
        .unwrap_or(0);

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    println!(
        "\x1b[1;36m=== Babbel Explorer: {} ({}) ===\x1b[0m",
        label, initial_format
    );
    println!(
        "Commands: <key|idx> enter | .. up | / <jsonpath> | | <transform> | f cycle format | s stats | p path | ? help | q quit\n"
    );

    loop {
        let current = navigate(&root, &path).unwrap_or(&root);
        let breadcrumb = if path.is_empty() {
            "$".to_string()
        } else {
            format!("$.{}", path.join("."))
        };

        render_node_view(current, &breadcrumb, PREVIEW_FORMATS[fmt_idx]);
        print!(
            "\x1b[1;32m{}\x1b[0m [{}]> ",
            breadcrumb, PREVIEW_FORMATS[fmt_idx]
        );
        let _ = stdout.flush();

        let mut line = String::new();
        let n = stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| CliError::Io(format!("explorer read error: {}", e)))?;
        if n == 0 {
            break;
        }
        let cmd = line.trim();
        if cmd.is_empty() {
            continue;
        }
        if cmd == "q" || cmd == "quit" || cmd == "exit" {
            break;
        } else if cmd == "?" || cmd == "help" {
            println!(
                "  <key> / <idx>   Descend into object key or array index\n  ..              Go up one level (or 'top' for root)\n  / <expr>        Evaluate RFC 9535 JSONPath against current node\n  | <pipeline>    Run jq-style transform pipeline on current node\n  f               Cycle view format (json -> yaml -> toml -> xml -> table)\n  s               Show statistical profile (if array/object)\n  p               Print current JSONPath\n  q               Quit explorer\n"
            );
        } else if cmd == ".." {
            path.pop();
        } else if cmd == "top" || cmd == "$" {
            path.clear();
        } else if cmd == "f" {
            fmt_idx = (fmt_idx + 1) % PREVIEW_FORMATS.len();
        } else if cmd == "p" {
            println!("{}", breadcrumb);
        } else if cmd == "s" {
            match compute_stats(current, None) {
                Ok(st) => print!(
                    "{}",
                    render_table(&st, TableStyle::Unicode, None, None, 0, None, 28)
                ),
                Err(e) => eprintln!("stats error: {:?}", e),
            }
        } else if let Some(q) = cmd.strip_prefix('/') {
            let expr = q.trim();
            match jsonpath_query(current, expr) {
                Ok(matches) => {
                    let res = Value::Array(matches.into_iter().cloned().collect());
                    render_preview(&res, PREVIEW_FORMATS[fmt_idx]);
                }
                Err(e) => eprintln!("query error: {}", e),
            }
        } else if let Some(tx) = cmd.strip_prefix('|') {
            match transform(current, tx.trim()) {
                Ok(res) => render_preview(&res, PREVIEW_FORMATS[fmt_idx]),
                Err(e) => eprintln!("transform error: {}", e),
            }
        } else {
            // Try descending into key or index
            let can_enter = match current {
                Value::Object(entries) => entries.iter().any(|(k, _)| k == cmd),
                Value::Array(items) => cmd.parse::<usize>().is_ok_and(|i| i < items.len()),
                _ => false,
            };
            if can_enter {
                path.push(cmd.to_string());
            } else {
                eprintln!(
                    "unknown key/index or command: '{}' (type '?' for help)",
                    cmd
                );
            }
        }
    }
    Ok(())
}

fn navigate<'a>(root: &'a Value, path: &[String]) -> Option<&'a Value> {
    let mut cur = root;
    for seg in path {
        cur = match cur {
            Value::Object(_) => cur.get(seg)?,
            Value::Array(_) => cur.get_index(seg.parse().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn render_node_view(val: &Value, breadcrumb: &str, fmt: &str) {
    println!("\x1b[2m--- {} ({}) ---\x1b[0m", breadcrumb, fmt);
    if fmt == "table" {
        print!(
            "{}",
            render_table(val, TableStyle::Unicode, None, Some(20), 0, None, 36)
        );
        return;
    }
    match val {
        Value::Object(entries) => {
            println!("Object ({} keys):", entries.len());
            for (k, v) in entries.iter().take(25) {
                println!("  \x1b[36m{}\x1b[0m: {}", k, summarize_value(v));
            }
            if entries.len() > 25 {
                println!("  ... ({} more keys)", entries.len() - 25);
            }
        }
        Value::Array(items) => {
            println!("Array ({} items):", items.len());
            for (i, item) in items.iter().take(20).enumerate() {
                println!("  \x1b[33m[{}]\x1b[0m {}", i, summarize_value(item));
            }
            if items.len() > 20 {
                println!("  ... ({} more items)", items.len() - 20);
            }
        }
        scalar => render_preview(scalar, fmt),
    }
}

fn render_preview(val: &Value, fmt: &str) {
    if fmt == "table" {
        print!(
            "{}",
            render_table(val, TableStyle::Unicode, None, Some(20), 0, None, 36)
        );
        return;
    }
    if let Some(eng) = registry().get(fmt) {
        let mut buf = Buffer::new();
        if eng
            .serialize(val, &mut buf, &FormatOptions::pretty())
            .is_ok()
        {
            println!("{}", highlight_output(&buf.to_string(), fmt));
            return;
        }
    }
    let mut buf = Buffer::new();
    val.serialize_json(&mut buf);
    println!("{}", highlight_output(&buf.to_string(), "json"));
}

fn summarize_value(v: &Value) -> String {
    match v {
        Value::Null => "\x1b[2mnull\x1b[0m".into(),
        Value::Bool(b) => format!("\x1b[35m{}\x1b[0m", b),
        Value::Integer(i) => format!("\x1b[33m{}\x1b[0m", i),
        Value::Float(f) => format!("\x1b[33m{}\x1b[0m", f),
        Value::String(s) => {
            if s.len() > 60 {
                format!("\x1b[32m\"{}…\"\x1b[0m", &s[..60])
            } else {
                format!("\x1b[32m{:?}\x1b[0m", s)
            }
        }
        Value::Bytes(b) => format!("<{} bytes>", b.len()),
        Value::Array(a) => format!("[{} items]", a.len()),
        Value::Object(o) => format!("{{{} keys}}", o.len()),
    }
}
