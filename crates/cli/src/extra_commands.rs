//! Power-user CLI commands: flatten/unflatten (gron-style), del, codegen (Rust/TS/Go/Python/SQL), and redact (PII/secrets).

use babbel::core::Value;
use babbel::core::schema::Regex;
use clap::ValueEnum;

use crate::io::CliError;

// ============================================================================
// 1. Path Deletion (`babbel del`)
// ============================================================================

pub fn delete_value_at_path(val: &mut Value, path: &str) -> Result<bool, CliError> {
    let clean = path.trim_start_matches('$').trim_start_matches('.');
    let parts: Vec<&str> = clean.split('.').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        *val = Value::Null;
        return Ok(true);
    }

    let mut current = val;
    for (i, part) in parts.iter().enumerate() {
        let is_last = i == parts.len() - 1;
        if let Some(bracket_idx) = part.find('[') {
            if !part.ends_with(']') {
                return Err(CliError::Usage(format!("invalid path segment '{}'", part)));
            }
            let field = &part[..bracket_idx];
            let idx_str = &part[bracket_idx + 1..part.len() - 1];
            let idx: usize = idx_str
                .parse()
                .map_err(|_| CliError::Usage(format!("invalid array index '{}'", idx_str)))?;

            if !field.is_empty() {
                match current {
                    Value::Object(entries) => {
                        if let Some((_, v)) = entries.iter_mut().find(|(k, _)| k == field) {
                            current = v;
                        } else {
                            return Ok(false);
                        }
                    }
                    _ => return Ok(false),
                }
            }
            match current {
                Value::Array(items) => {
                    if idx >= items.len() {
                        return Ok(false);
                    }
                    if is_last {
                        items.remove(idx);
                        return Ok(true);
                    }
                    current = &mut items[idx];
                }
                _ => return Ok(false),
            }
        } else if is_last {
            if let Value::Object(entries) = current {
                if let Some(pos) = entries.iter().position(|(k, _)| k == *part) {
                    entries.remove(pos);
                    return Ok(true);
                }
            }
            return Ok(false);
        } else {
            match current {
                Value::Object(entries) => {
                    if let Some((_, v)) = entries.iter_mut().find(|(k, _)| k == *part) {
                        current = v;
                    } else {
                        return Ok(false);
                    }
                }
                _ => return Ok(false),
            }
        }
    }
    Ok(false)
}

// ============================================================================
// 2. Flatten & Unflatten (`gron`-style across all 18 formats)
// ============================================================================

pub fn flatten_value(val: &Value, root: &str, out: &mut Vec<String>) {
    match val {
        Value::Object(entries) => {
            if entries.is_empty() {
                out.push(format!("{} = {{}}", root));
            } else {
                for (k, v) in entries {
                    let next = if root.is_empty() {
                        format_key_segment(k, false)
                    } else {
                        format!("{}{}", root, format_key_segment(k, true))
                    };
                    flatten_value(v, &next, out);
                }
            }
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push(format!("{} = []", root));
            } else {
                for (idx, item) in items.iter().enumerate() {
                    let next = format!("{}[{}]", root, idx);
                    flatten_value(item, &next, out);
                }
            }
        }
        scalar => {
            let mut buf = babbel::core::io::Buffer::new();
            scalar.serialize_json(&mut buf);
            out.push(format!("{} = {}", root, buf.to_string()));
        }
    }
}

fn format_key_segment(key: &str, with_dot: bool) -> String {
    let bare = !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare {
        if with_dot {
            format!(".{}", key)
        } else {
            key.to_string()
        }
    } else {
        format!("[\"{}\"]", key.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

pub fn unflatten_lines(input: &str) -> Result<Value, CliError> {
    let mut root = Value::Null;
    let json_engine = crate::io::registry()
        .get("json")
        .ok_or_else(|| CliError::Format("json engine missing".into()))?;

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_suffix(';').unwrap_or(line).trim();
        let (path_str, val_str) = line.split_once('=').ok_or_else(|| {
            CliError::Format(format!(
                "invalid flattened line (expected 'path = value'): {}",
                line
            ))
        })?;
        let val = json_engine
            .parse_str(val_str.trim())
            .map_err(|e| CliError::Format(format!("invalid value '{}': {}", val_str.trim(), e)))?;
        crate::set_value_at_path(&mut root, path_str.trim(), val)?;
    }
    Ok(root)
}

// ============================================================================
// 3. Typed Codegen (`babbel codegen`: Rust, TypeScript, Go, Python, SQL)
// ============================================================================

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodegenLang {
    Rust,
    Typescript,
    Go,
    Python,
    Sql,
}

pub fn generate_code(val: &Value, lang: CodegenLang, root_name: &str) -> String {
    let mut defs: Vec<String> = Vec::new();
    let sample = match val {
        Value::Array(items) if !items.is_empty() => &items[0],
        other => other,
    };
    match lang {
        CodegenLang::Rust => {
            defs.push("use serde::{Deserialize, Serialize};\n".to_string());
            gen_rust(sample, root_name, &mut defs);
        }
        CodegenLang::Typescript => {
            gen_ts(sample, root_name, &mut defs);
        }
        CodegenLang::Go => {
            gen_go(sample, root_name, &mut defs);
        }
        CodegenLang::Python => {
            defs.push(
                "from dataclasses import dataclass\nfrom typing import Any, List, Optional\n"
                    .to_string(),
            );
            gen_python(sample, root_name, &mut defs);
        }
        CodegenLang::Sql => {
            gen_sql(sample, root_name, &mut defs);
        }
    }
    defs.join("\n")
}

fn to_pascal_case(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect()
}

fn to_snake_case(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        } else if c.is_alphanumeric() {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() { "field".into() } else { out }
}

fn gen_rust(val: &Value, name: &str, defs: &mut Vec<String>) -> String {
    match val {
        Value::Null => "Option<serde_json::Value>".into(),
        Value::Bool(_) => "bool".into(),
        Value::Integer(_) => "i64".into(),
        Value::Float(_) => "f64".into(),
        Value::String(_) => "String".into(),
        Value::Bytes(_) => "Vec<u8>".into(),
        Value::Array(items) => {
            let inner = items
                .first()
                .map(|v| gen_rust(v, &format!("{}Item", name), defs))
                .unwrap_or_else(|| "serde_json::Value".into());
            format!("Vec<{}>", inner)
        }
        Value::Object(entries) => {
            let struct_name = to_pascal_case(name);
            let mut body = format!(
                "#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct {} {{\n",
                struct_name
            );
            for (k, v) in entries {
                let field_ty = gen_rust(v, &format!("{}{}", struct_name, to_pascal_case(k)), defs);
                let field_ident = to_snake_case(k);
                if field_ident != *k {
                    body.push_str(&format!("    #[serde(rename = \"{}\")]\n", k));
                }
                body.push_str(&format!("    pub {}: {},\n", field_ident, field_ty));
            }
            body.push_str("}\n");
            defs.push(body);
            struct_name
        }
    }
}

fn gen_ts(val: &Value, name: &str, defs: &mut Vec<String>) -> String {
    match val {
        Value::Null => "null".into(),
        Value::Bool(_) => "boolean".into(),
        Value::Integer(_) | Value::Float(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Bytes(_) => "Uint8Array".into(),
        Value::Array(items) => {
            let inner = items
                .first()
                .map(|v| gen_ts(v, &format!("{}Item", name), defs))
                .unwrap_or_else(|| "unknown".into());
            format!("{}[]", inner)
        }
        Value::Object(entries) => {
            let iface_name = to_pascal_case(name);
            let mut body = format!("export interface {} {{\n", iface_name);
            for (k, v) in entries {
                let field_ty = gen_ts(v, &format!("{}{}", iface_name, to_pascal_case(k)), defs);
                body.push_str(&format!("  {}: {};\n", k, field_ty));
            }
            body.push_str("}\n");
            defs.push(body);
            iface_name
        }
    }
}

fn gen_go(val: &Value, name: &str, defs: &mut Vec<String>) -> String {
    match val {
        Value::Null => "any".into(),
        Value::Bool(_) => "bool".into(),
        Value::Integer(_) => "int64".into(),
        Value::Float(_) => "float64".into(),
        Value::String(_) => "string".into(),
        Value::Bytes(_) => "[]byte".into(),
        Value::Array(items) => {
            let inner = items
                .first()
                .map(|v| gen_go(v, &format!("{}Item", name), defs))
                .unwrap_or_else(|| "any".into());
            format!("[]{}", inner)
        }
        Value::Object(entries) => {
            let struct_name = to_pascal_case(name);
            let mut body = format!("type {} struct {{\n", struct_name);
            for (k, v) in entries {
                let field_ty = gen_go(v, &format!("{}{}", struct_name, to_pascal_case(k)), defs);
                body.push_str(&format!(
                    "\t{} {} `json:\"{}\"`\n",
                    to_pascal_case(k),
                    field_ty,
                    k
                ));
            }
            body.push_str("}\n");
            defs.push(body);
            struct_name
        }
    }
}

fn gen_python(val: &Value, name: &str, defs: &mut Vec<String>) -> String {
    match val {
        Value::Null => "Optional[Any]".into(),
        Value::Bool(_) => "bool".into(),
        Value::Integer(_) => "int".into(),
        Value::Float(_) => "float".into(),
        Value::String(_) => "str".into(),
        Value::Bytes(_) => "bytes".into(),
        Value::Array(items) => {
            let inner = items
                .first()
                .map(|v| gen_python(v, &format!("{}Item", name), defs))
                .unwrap_or_else(|| "Any".into());
            format!("List[{}]", inner)
        }
        Value::Object(entries) => {
            let cls_name = to_pascal_case(name);
            let mut body = format!("@dataclass\nclass {}:\n", cls_name);
            if entries.is_empty() {
                body.push_str("    pass\n");
            } else {
                for (k, v) in entries {
                    let field_ty =
                        gen_python(v, &format!("{}{}", cls_name, to_pascal_case(k)), defs);
                    body.push_str(&format!("    {}: {}\n", to_snake_case(k), field_ty));
                }
            }
            defs.push(body);
            cls_name
        }
    }
}

fn gen_sql(val: &Value, name: &str, defs: &mut Vec<String>) {
    let table_name = to_snake_case(name);
    let mut body = format!("CREATE TABLE {} (\n", table_name);
    if let Value::Object(entries) = val {
        for (i, (k, v)) in entries.iter().enumerate() {
            let sql_ty = match v {
                Value::Bool(_) => "BOOLEAN",
                Value::Integer(_) => "BIGINT",
                Value::Float(_) => "DOUBLE PRECISION",
                Value::String(_) => "TEXT",
                Value::Bytes(_) => "BYTEA",
                Value::Array(_) | Value::Object(_) => "JSONB",
                Value::Null => "TEXT",
            };
            let comma = if i + 1 < entries.len() { "," } else { "" };
            body.push_str(&format!("    {} {}{}\n", to_snake_case(k), sql_ty, comma));
        }
    }
    body.push_str(");\n");
    defs.push(body);
}

// ============================================================================
// 4. Enterprise PII & Secret Redaction (`babbel redact`)
// ============================================================================

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RedactMode {
    #[default]
    Mask,
    Hash,
    Drop,
}

const SECRET_KEYS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "access_key",
    "private_key",
    "authorization",
    "ssn",
    "credit_card",
];

pub fn redact_value(
    val: &mut Value,
    keys: &[String],
    preset_secrets: bool,
    mode: RedactMode,
    mask_str: &str,
) -> usize {
    let email_re = if preset_secrets {
        Regex::compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").ok()
    } else {
        None
    };
    redact_recursive(val, keys, preset_secrets, mode, mask_str, email_re.as_ref())
}

fn redact_recursive(
    val: &mut Value,
    keys: &[String],
    preset_secrets: bool,
    mode: RedactMode,
    mask_str: &str,
    email_re: Option<&Regex>,
) -> usize {
    let mut count = 0;
    match val {
        Value::Object(entries) => {
            let mut i = 0;
            while i < entries.len() {
                let key_lower = entries[i].0.to_lowercase();
                let key_matches = keys.iter().any(|k| k.eq_ignore_ascii_case(&entries[i].0))
                    || (preset_secrets && SECRET_KEYS.iter().any(|sk| key_lower.contains(sk)));

                if key_matches {
                    count += 1;
                    match mode {
                        RedactMode::Drop => {
                            entries.remove(i);
                            continue;
                        }
                        RedactMode::Mask => {
                            entries[i].1 = Value::String(mask_str.to_string());
                        }
                        RedactMode::Hash => {
                            let hashed = fnv1a_64_hex(&entries[i].1);
                            entries[i].1 = Value::String(hashed);
                        }
                    }
                } else {
                    count += redact_recursive(
                        &mut entries[i].1,
                        keys,
                        preset_secrets,
                        mode,
                        mask_str,
                        email_re,
                    );
                }
                i += 1;
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                count += redact_recursive(item, keys, preset_secrets, mode, mask_str, email_re);
            }
        }
        Value::String(s) if preset_secrets => {
            let is_secret_val = s.starts_with("eyJ") // JWT
                || s.starts_with("AKIA") // AWS Access Key
                || s.starts_with("ghp_") // GitHub PAT
                || s.starts_with("sk-") // API key
                || email_re.is_some_and(|re| re.is_match(s));
            if is_secret_val {
                count += 1;
                match mode {
                    RedactMode::Mask | RedactMode::Drop => {
                        *s = mask_str.to_string();
                    }
                    RedactMode::Hash => {
                        *s = fnv1a_64_hex(&Value::String(s.clone()));
                    }
                }
            }
        }
        _ => {}
    }
    count
}

fn fnv1a_64_hex(v: &Value) -> String {
    let mut buf = babbel::core::io::Buffer::new();
    v.serialize_json(&mut buf);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in buf.to_string().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("redacted:{:016x}", hash)
}
