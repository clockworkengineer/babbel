use crate::codec::FormatEmitter;
use crate::error::BabbelError;
use crate::io::traits::IDestination;
use crate::model::Value;

const SPACES: &str = "                                ";

#[inline]
fn write_indent(dest: &mut dyn IDestination, mut count: usize) {
    while count >= SPACES.len() {
        dest.add_bytes(SPACES);
        count -= SPACES.len();
    }
    if count > 0 {
        dest.add_bytes(&SPACES[..count]);
    }
}

/// Standard built-in JSON format emitter delegating to universal Value serialization.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct JsonEmitter;

impl JsonEmitter {
    /// Serializes a `Value` to compact JSON representation into `dest`.
    pub fn emit_to_dest(&self, value: &Value, dest: &mut dyn IDestination) {
        match value {
            Value::Null => dest.add_bytes("null"),
            Value::Bool(b) => dest.add_bytes(if *b { "true" } else { "false" }),
            Value::Integer(i) => {
                let mut buf = itoa::Buffer::new();
                dest.add_bytes(buf.format(*i));
            }
            Value::Float(f) => {
                let mut buf = dtoa::Buffer::new();
                dest.add_bytes(buf.format(*f));
            }
            Value::String(s) => {
                crate::escape::write_json_escaped_string(s, dest);
            }
            Value::Bytes(bytes) => {
                crate::escape::write_json_escaped_string(
                    &alloc::string::String::from_utf8_lossy(bytes),
                    dest,
                );
            }
            Value::Array(items) => {
                dest.add_bytes("[");
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        dest.add_bytes(",");
                    }
                    self.emit_to_dest(item, dest);
                }
                dest.add_bytes("]");
            }
            Value::Object(entries) => {
                dest.add_bytes("{");
                for (idx, (k, v)) in entries.iter().enumerate() {
                    if idx > 0 {
                        dest.add_bytes(",");
                    }
                    crate::escape::write_json_escaped_string(k, dest);
                    dest.add_bytes(":");
                    self.emit_to_dest(v, dest);
                }
                dest.add_bytes("}");
            }
        }
    }

    /// Serializes a `Value` to pretty-printed JSON directly into `dest` without intermediate AST allocation.
    pub fn emit_pretty_to_dest(
        &self,
        value: &Value,
        dest: &mut dyn IDestination,
        indent: usize,
        depth: usize,
    ) {
        match value {
            Value::Array(items) => {
                if items.is_empty() {
                    dest.add_bytes("[]");
                    return;
                }
                dest.add_bytes("[\n");
                let child_indent = (depth + 1) * indent;
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        dest.add_bytes(",\n");
                    }
                    write_indent(dest, child_indent);
                    self.emit_pretty_to_dest(item, dest, indent, depth + 1);
                }
                dest.add_bytes("\n");
                write_indent(dest, depth * indent);
                dest.add_bytes("]");
            }
            Value::Object(entries) => {
                if entries.is_empty() {
                    dest.add_bytes("{}");
                    return;
                }
                dest.add_bytes("{\n");
                let child_indent = (depth + 1) * indent;
                for (idx, (k, v)) in entries.iter().enumerate() {
                    if idx > 0 {
                        dest.add_bytes(",\n");
                    }
                    write_indent(dest, child_indent);
                    crate::escape::write_json_escaped_string(k, dest);
                    dest.add_bytes(": ");
                    self.emit_pretty_to_dest(v, dest, indent, depth + 1);
                }
                dest.add_bytes("\n");
                write_indent(dest, depth * indent);
                dest.add_bytes("}");
            }
            scalar => self.emit_to_dest(scalar, dest),
        }
    }
}

impl FormatEmitter for JsonEmitter {
    fn emit(&self, value: &Value, dest: &mut dyn IDestination) -> Result<(), BabbelError> {
        self.emit_to_dest(value, dest);
        Ok(())
    }

    fn emit_pretty(
        &self,
        value: &Value,
        dest: &mut dyn IDestination,
        indent: usize,
    ) -> Result<(), BabbelError> {
        self.emit_pretty_to_dest(value, dest, indent.max(1), 0);
        Ok(())
    }
}
