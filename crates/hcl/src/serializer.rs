//! Serializer emitting universal `Value` AST into HCL v2 syntax.

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

use crate::error::HclError;
use babbel_core::Value;

/// Serializer configuration for HCL emission.
#[derive(Debug, Clone, Copy)]
pub struct HclSerializerConfig {
    /// Number of spaces per indentation level.
    pub indent_step: usize,
}

impl Default for HclSerializerConfig {
    fn default() -> Self {
        Self { indent_step: 2 }
    }
}

/// Serialize a universal `Value` into an HCL formatted string.
pub fn to_string(value: &Value) -> Result<String, HclError> {
    to_string_pretty(value, 2)
}

/// Serialize a universal `Value` into an HCL formatted string with custom indentation.
pub fn to_string_pretty(value: &Value, indent: usize) -> Result<String, HclError> {
    let mut out = String::new();
    let config = HclSerializerConfig {
        indent_step: indent,
    };
    emit_value_root(value, &mut out, 0, config)?;
    Ok(out)
}

fn emit_value_root(
    val: &Value,
    out: &mut String,
    depth: usize,
    config: HclSerializerConfig,
) -> Result<(), HclError> {
    match val {
        Value::Object(entries) => {
            for (k, v) in entries {
                emit_indent(out, depth, config.indent_step);
                match v {
                    Value::Object(sub_entries) => {
                        // Check if block or attribute
                        let is_block = !sub_entries.is_empty();
                        if is_block {
                            out.push_str(k);
                            out.push_str(" {\n");
                            emit_value_root(v, out, depth + 1, config)?;
                            emit_indent(out, depth, config.indent_step);
                            out.push_str("}\n");
                        } else {
                            out.push_str(k);
                            out.push_str(" = {}\n");
                        }
                    }
                    other => {
                        out.push_str(k);
                        out.push_str(" = ");
                        emit_expr(other, out, depth, config)?;
                        out.push('\n');
                    }
                }
            }
        }
        other => {
            emit_expr(other, out, depth, config)?;
            out.push('\n');
        }
    }
    Ok(())
}

fn emit_expr(
    val: &Value,
    out: &mut String,
    depth: usize,
    config: HclSerializerConfig,
) -> Result<(), HclError> {
    match val {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Integer(i) => {
            use core::fmt::Write;
            let _ = write!(out, "{}", i);
        }
        Value::Float(f) => {
            if f.is_nan() {
                out.push_str("null");
            } else if f.is_infinite() {
                out.push_str(if *f > 0.0 { "1e999" } else { "-1e999" });
            } else {
                use core::fmt::Write;
                let start = out.len();
                let _ = write!(out, "{:?}", f);
                if !out[start..].contains(['.', 'e', 'E']) {
                    out.push_str(".0");
                }
            }
        }
        Value::String(s) => {
            out.push('"');
            let bytes = s.as_bytes();
            let mut start = 0;
            for (idx, &b) in bytes.iter().enumerate() {
                let esc = match b {
                    b'"' => Some("\\\""),
                    b'\\' => Some("\\\\"),
                    b'\n' => Some("\\n"),
                    b'\r' => Some("\\r"),
                    b'\t' => Some("\\t"),
                    _ => None,
                };
                if let Some(rep) = esc {
                    if idx > start {
                        out.push_str(&s[start..idx]);
                    }
                    out.push_str(rep);
                    start = idx + 1;
                }
            }
            if start < bytes.len() {
                out.push_str(&s[start..]);
            }
            out.push('"');
        }
        Value::Bytes(b) => {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.reserve(b.len() * 2 + 2);
            out.push('"');
            for &byte in b {
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0F) as usize] as char);
            }
            out.push('"');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(item, out, depth, config)?;
            }
            out.push(']');
        }
        Value::Object(entries) => {
            out.push_str("{\n");
            for (k, v) in entries {
                emit_indent(out, depth + 1, config.indent_step);
                out.push_str(k);
                out.push_str(" = ");
                emit_expr(v, out, depth + 1, config)?;
                out.push('\n');
            }
            emit_indent(out, depth, config.indent_step);
            out.push('}');
        }
    }
    Ok(())
}

fn emit_indent(out: &mut String, depth: usize, step: usize) {
    for _ in 0..(depth * step) {
        out.push(' ');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_hcl() {
        let val = Value::Object(vec![
            ("instance_type".into(), Value::String("t3.micro".into())),
            ("count".into(), Value::Integer(2)),
            (
                "tags".into(),
                Value::Array(vec![
                    Value::String("web".into()),
                    Value::String("prod".into()),
                ]),
            ),
        ]);

        let hcl_str = to_string(&val).unwrap();
        assert!(hcl_str.contains("instance_type = \"t3.micro\""));
        assert!(hcl_str.contains("count = 2"));
    }
}
