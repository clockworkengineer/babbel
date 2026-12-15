//! KDL serializer supporting compact and pretty-printed formatting.

#[cfg(not(feature = "std"))]
use alloc::{
    format,
    string::{String, ToString},
};

use babbel_core::{Value, io::IDestination};

use crate::ast::{KdlDocument, KdlEntry, KdlNode, KdlValue};
use crate::error::KdlError;

/// Serialize a universal `Value` into a compact KDL document string.
pub fn to_string(value: &Value) -> Result<String, KdlError> {
    let mut dest = babbel_core::BufferDestination::with_capacity(256);
    serialize_value_direct(value, &mut dest, false, 2)?;
    dest.into_string()
        .map_err(|_| KdlError::Serialization("Output contains invalid UTF-8".to_string()))
}

/// Serialize a universal `Value` into a pretty-printed KDL document string with indentation.
pub fn to_string_pretty(value: &Value, indent: usize) -> Result<String, KdlError> {
    let mut dest = babbel_core::BufferDestination::with_capacity(256);
    serialize_value_direct(value, &mut dest, true, indent)?;
    dest.into_string()
        .map_err(|_| KdlError::Serialization("Output contains invalid UTF-8".to_string()))
}

/// Serialize a universal `Value` directly to KDL without building an intermediate `KdlDocument`.
pub fn serialize_value_direct(
    value: &Value,
    dest: &mut dyn IDestination,
    pretty: bool,
    indent_size: usize,
) -> Result<(), KdlError> {
    match value {
        Value::Object(obj) => {
            for (key, val) in obj {
                match val {
                    Value::Array(arr) => {
                        for item in arr {
                            serialize_direct_node(key, item, dest, 0, pretty, indent_size);
                        }
                    }
                    _ => {
                        serialize_direct_node(key, val, dest, 0, pretty, indent_size);
                    }
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                serialize_direct_node("item", item, dest, 0, pretty, indent_size);
            }
        }
        scalar => {
            serialize_direct_node("value", scalar, dest, 0, pretty, indent_size);
        }
    }
    Ok(())
}

fn serialize_direct_scalar(val: &Value, dest: &mut dyn IDestination) {
    match val {
        Value::Null => dest.add_bytes("null"),
        Value::Bool(b) => dest.add_bytes(if *b { "true" } else { "false" }),
        Value::Integer(i) => {
            let mut buf = [0u8; 40];
            dest.add_bytes(format_i128_stack(*i, &mut buf));
        }
        Value::Float(f) => {
            let s = format!("{}", f);
            if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                dest.add_bytes(&s);
                dest.add_bytes(".0");
            } else {
                dest.add_bytes(&s);
            }
        }
        Value::String(s) => write_quoted_string(s, dest),
        Value::Bytes(b) => write_quoted_string(&alloc::string::String::from_utf8_lossy(b), dest),
        Value::Array(_) | Value::Object(_) => dest.add_bytes("null"),
    }
}

fn serialize_direct_node(
    name: &str,
    val: &Value,
    dest: &mut dyn IDestination,
    current_indent: usize,
    pretty: bool,
    indent_size: usize,
) {
    if pretty {
        write_indent(dest, current_indent);
    }
    write_identifier(name, dest);

    match val {
        Value::Object(inner) => {
            let mut has_children = false;
            for (k, v) in inner {
                if k == "@arg" {
                    dest.add_byte(b' ');
                    serialize_direct_scalar(v, dest);
                } else if k == "@args" {
                    if let Value::Array(args) = v {
                        for a in args {
                            dest.add_byte(b' ');
                            serialize_direct_scalar(a, dest);
                        }
                    }
                } else {
                    match v {
                        Value::Array(arr) => {
                            if !arr.is_empty() {
                                has_children = true;
                            }
                        }
                        _ => {
                            has_children = true;
                        }
                    }
                }
            }

            if has_children {
                dest.add_bytes(" {");
                if pretty {
                    dest.add_byte(b'\n');
                    for (k, v) in inner {
                        if k == "@arg" || k == "@args" {
                            continue;
                        }
                        match v {
                            Value::Array(arr) => {
                                for item in arr {
                                    serialize_direct_node(
                                        k,
                                        item,
                                        dest,
                                        current_indent + indent_size,
                                        true,
                                        indent_size,
                                    );
                                }
                            }
                            _ => {
                                serialize_direct_node(
                                    k,
                                    v,
                                    dest,
                                    current_indent + indent_size,
                                    true,
                                    indent_size,
                                );
                            }
                        }
                    }
                    write_indent(dest, current_indent);
                    dest.add_byte(b'}');
                } else {
                    dest.add_byte(b' ');
                    for (k, v) in inner {
                        if k == "@arg" || k == "@args" {
                            continue;
                        }
                        match v {
                            Value::Array(arr) => {
                                for item in arr {
                                    serialize_direct_node(k, item, dest, 0, false, 0);
                                }
                            }
                            _ => {
                                serialize_direct_node(k, v, dest, 0, false, 0);
                            }
                        }
                    }
                    dest.add_byte(b'}');
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                dest.add_byte(b' ');
                serialize_direct_scalar(item, dest);
            }
        }
        scalar => {
            dest.add_byte(b' ');
            serialize_direct_scalar(scalar, dest);
        }
    }

    dest.add_byte(b'\n');
}

/// Serialize a `KdlDocument` AST into destination.
pub fn serialize_document(
    doc: &KdlDocument,
    dest: &mut dyn IDestination,
    pretty: bool,
    indent_size: usize,
) -> Result<(), KdlError> {
    for node in &doc.nodes {
        serialize_node(node, dest, 0, pretty, indent_size)?;
    }
    Ok(())
}

fn serialize_node(
    node: &KdlNode,
    dest: &mut dyn IDestination,
    current_indent: usize,
    pretty: bool,
    indent_size: usize,
) -> Result<(), KdlError> {
    if pretty {
        write_indent(dest, current_indent);
    }

    if let Some(ref ty) = node.type_annotation {
        dest.add_byte(b'(');
        dest.add_bytes(ty);
        dest.add_byte(b')');
    }

    write_identifier(&node.name, dest);

    for entry in &node.entries {
        dest.add_byte(b' ');
        match entry {
            KdlEntry::Arg(ty, val) => {
                if let Some(t) = ty {
                    dest.add_byte(b'(');
                    dest.add_bytes(t);
                    dest.add_byte(b')');
                }
                serialize_value(val, dest);
            }
            KdlEntry::Prop(k, ty, val) => {
                write_identifier(k, dest);
                dest.add_byte(b'=');
                if let Some(t) = ty {
                    dest.add_byte(b'(');
                    dest.add_bytes(t);
                    dest.add_byte(b')');
                }
                serialize_value(val, dest);
            }
        }
    }

    if !node.children.is_empty() {
        dest.add_bytes(" {");
        if pretty {
            dest.add_byte(b'\n');
            for child in &node.children {
                serialize_node(
                    child,
                    dest,
                    current_indent + indent_size,
                    pretty,
                    indent_size,
                )?;
            }
            write_indent(dest, current_indent);
            dest.add_byte(b'}');
        } else {
            dest.add_byte(b' ');
            for child in &node.children {
                serialize_node(child, dest, 0, false, 0)?;
            }
            dest.add_byte(b'}');
        }
    }

    if pretty {
        dest.add_byte(b'\n');
    } else {
        dest.add_byte(b'\n');
    }

    Ok(())
}

fn serialize_value(val: &KdlValue, dest: &mut dyn IDestination) {
    match val {
        KdlValue::String(s) => {
            write_quoted_string(s, dest);
        }
        KdlValue::Integer(i) => {
            let mut buf = [0u8; 40];
            let s = format_i128_stack(*i, &mut buf);
            dest.add_bytes(s);
        }
        KdlValue::Float(f) => {
            let s = format!("{}", f);
            if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                dest.add_bytes(&s);
                dest.add_bytes(".0");
            } else {
                dest.add_bytes(&s);
            }
        }
        KdlValue::Bool(b) => {
            dest.add_bytes(if *b { "true" } else { "false" });
        }
        KdlValue::Null => {
            dest.add_bytes("null");
        }
    }
}

fn write_identifier(name: &str, dest: &mut dyn IDestination) {
    if is_safe_bare_ident(name) {
        dest.add_bytes(name);
    } else {
        write_quoted_string(name, dest);
    }
}

fn is_safe_bare_ident(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    // Cannot be keywords true, false, null if bare identifier
    if name == "true" || name == "false" || name == "null" {
        return false;
    }
    // Cannot start with digit
    if name.chars().next().map_or(false, |c| c.is_ascii_digit()) {
        return false;
    }
    name.chars().all(|ch| {
        !matches!(
            ch,
            '(' | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '/'
                | '\\'
                | '"'
                | '='
                | ';'
                | ','
                | ' '
                | '\t'
                | '\r'
                | '\n'
        ) && !ch.is_control()
    })
}

fn format_i128_stack(n: i128, buf: &mut [u8; 40]) -> &str {
    if n == 0 {
        return "0";
    }
    let neg = n < 0;
    let mut u = n.unsigned_abs();
    let mut pos = buf.len();
    while u > 0 {
        pos -= 1;
        buf[pos] = b'0' + (u % 10) as u8;
        u /= 10;
    }
    if neg {
        pos -= 1;
        buf[pos] = b'-';
    }
    core::str::from_utf8(&buf[pos..]).unwrap_or("0")
}

fn write_quoted_string(s: &str, dest: &mut dyn IDestination) {
    dest.add_byte(b'"');
    let mut start = 0;
    for (idx, ch) in s.char_indices() {
        let esc = match ch {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '\n' => Some("\\n"),
            '\r' => Some("\\r"),
            '\t' => Some("\\t"),
            '\x08' => Some("\\b"),
            '\x0C' => Some("\\f"),
            _ => None,
        };
        if let Some(replacement) = esc {
            if idx > start {
                dest.add_bytes(&s[start..idx]);
            }
            dest.add_bytes(replacement);
            start = idx + ch.len_utf8();
        } else if ch.is_control() {
            if idx > start {
                dest.add_bytes(&s[start..idx]);
            }
            let u = format!("\\u{{{:x}}}", ch as u32);
            dest.add_bytes(&u);
            start = idx + ch.len_utf8();
        }
    }
    if start < s.len() {
        dest.add_bytes(&s[start..]);
    }
    dest.add_byte(b'"');
}

const SPACES: &str = "                                ";

fn write_indent(dest: &mut dyn IDestination, mut spaces: usize) {
    while spaces >= SPACES.len() {
        dest.add_bytes(SPACES);
        spaces -= SPACES.len();
    }
    if spaces > 0 {
        dest.add_bytes(&SPACES[..spaces]);
    }
}
