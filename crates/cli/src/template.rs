//! Pure-Rust Mustache/Handlebars template renderer with `babbel_core::query::transform` filter pipelines.
//!
//! Supports:
//! - `{{path}}` and `{{path | upper | trim}}`
//! - `{{#if path}}...{{else}}...{{/if}}` and `{{#unless path}}...{{/unless}}`
//! - `{{#each path}}...{{this}} / {{field}} / {{@index}}...{{/each}}`

use babbel::core::{Value, transform};

use crate::io::CliError;
use crate::render::format_raw_value;

pub fn render_template(tpl: &str, ctx: &Value) -> Result<String, CliError> {
    render_block(tpl, ctx, None)
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Integer(i) => *i != 0,
        Value::Float(f) => *f != 0.0 && !f.is_nan(),
        Value::String(s) => !s.is_empty(),
        Value::Bytes(b) => !b.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn resolve_expr(expr: &str, ctx: &Value, index: Option<usize>) -> Result<Value, CliError> {
    let (path_part, filter_part) = match expr.split_once('|') {
        Some((p, f)) => (p.trim(), Some(f.trim())),
        None => (expr.trim(), None),
    };

    let mut val = if path_part == "this" || path_part == "." {
        ctx.clone()
    } else if path_part == "@index" {
        index
            .map(|i| Value::Integer(i as i128))
            .unwrap_or(Value::Null)
    } else {
        ctx.get_path(path_part).cloned().unwrap_or(Value::Null)
    };

    if let Some(pipeline) = filter_part {
        val = transform(&val, pipeline).map_err(|e| {
            CliError::Format(format!("template filter error '{}': {}", pipeline, e))
        })?;
    }
    Ok(val)
}

fn find_matching_close(s: &str, open_tag: &str, close_tag: &str) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let mut i = 0;
    while i < s.len() {
        if let Some(rel) = s[i..].find("{{") {
            let tag_start = i + rel;
            let after = &s[tag_start + 2..];
            if let Some(end_rel) = after.find("}}") {
                let inner = after[..end_rel].trim();
                let tag_end = tag_start + 2 + end_rel + 2;
                if inner.starts_with(open_tag) {
                    depth += 1;
                } else if inner == close_tag {
                    depth -= 1;
                    if depth == 0 {
                        return Some((tag_start, tag_end));
                    }
                }
                i = tag_end;
                continue;
            }
        }
        break;
    }
    None
}

fn split_top_level_else(body: &str) -> (&str, Option<&str>) {
    let mut depth = 0usize;
    let mut i = 0;
    while i < body.len() {
        if let Some(rel) = body[i..].find("{{") {
            let tag_start = i + rel;
            let after = &body[tag_start + 2..];
            if let Some(end_rel) = after.find("}}") {
                let inner = after[..end_rel].trim();
                let tag_end = tag_start + 2 + end_rel + 2;
                if inner.starts_with("#if ")
                    || inner.starts_with("#unless ")
                    || inner.starts_with("#each ")
                {
                    depth += 1;
                } else if inner == "/if" || inner == "/unless" || inner == "/each" {
                    depth = depth.saturating_sub(1);
                } else if inner == "else" && depth == 0 {
                    return (&body[..tag_start], Some(&body[tag_end..]));
                }
                i = tag_end;
                continue;
            }
        }
        break;
    }
    (body, None)
}

fn render_block(tpl: &str, ctx: &Value, index: Option<usize>) -> Result<String, CliError> {
    let mut out = String::with_capacity(tpl.len());
    let mut i = 0;

    while i < tpl.len() {
        let Some(rel) = tpl[i..].find("{{") else {
            out.push_str(&tpl[i..]);
            break;
        };
        let tag_start = i + rel;
        out.push_str(&tpl[i..tag_start]);

        let after = &tpl[tag_start + 2..];
        let Some(end_rel) = after.find("}}") else {
            return Err(CliError::Format("unterminated '{{' in template".into()));
        };
        let inner = after[..end_rel].trim();
        let tag_end = tag_start + 2 + end_rel + 2;

        if let Some(cond_expr) = inner.strip_prefix("#if ") {
            let rest = &tpl[tag_end..];
            let (close_start, close_end) = find_matching_close(rest, "#if ", "/if")
                .ok_or_else(|| CliError::Format("missing '{{/if}}' in template".into()))?;
            let body = &rest[..close_start];
            let (then_part, else_part) = split_top_level_else(body);
            let cond_val = resolve_expr(cond_expr, ctx, index)?;
            if is_truthy(&cond_val) {
                out.push_str(&render_block(then_part, ctx, index)?);
            } else if let Some(ep) = else_part {
                out.push_str(&render_block(ep, ctx, index)?);
            }
            i = tag_end + close_end;
        } else if let Some(cond_expr) = inner.strip_prefix("#unless ") {
            let rest = &tpl[tag_end..];
            let (close_start, close_end) = find_matching_close(rest, "#unless ", "/unless")
                .ok_or_else(|| CliError::Format("missing '{{/unless}}' in template".into()))?;
            let body = &rest[..close_start];
            let cond_val = resolve_expr(cond_expr, ctx, index)?;
            if !is_truthy(&cond_val) {
                out.push_str(&render_block(body, ctx, index)?);
            }
            i = tag_end + close_end;
        } else if let Some(iter_expr) = inner.strip_prefix("#each ") {
            let rest = &tpl[tag_end..];
            let (close_start, close_end) = find_matching_close(rest, "#each ", "/each")
                .ok_or_else(|| CliError::Format("missing '{{/each}}' in template".into()))?;
            let body = &rest[..close_start];
            let list_val = resolve_expr(iter_expr, ctx, index)?;
            if let Value::Array(items) = list_val {
                for (idx, item) in items.iter().enumerate() {
                    out.push_str(&render_block(body, item, Some(idx))?);
                }
            }
            i = tag_end + close_end;
        } else {
            let val = resolve_expr(inner, ctx, index)?;
            if !val.is_null() {
                out.push_str(&format_raw_value(&val));
            }
            i = tag_end;
        }
    }

    Ok(out)
}
