//! High-performance BSON serializer for universal `Value` AST.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use crate::constants::*;
use crate::error::BsonError;
use babbel_core::{Value, io::IDestination};

/// Helper to write raw byte slices into any [`IDestination`].
#[inline]
pub fn write_raw_bytes(dest: &mut dyn IDestination, bytes: &[u8]) {
    dest.add_raw_bytes(bytes);
}

/// Serializes an element key as a null-terminated CString.
fn write_cstring(key: &str, buf: &mut Vec<u8>) {
    buf.extend_from_slice(key.as_bytes());
    buf.push(0x00);
}

/// Serializes a string value as length-prefixed and null-terminated string.
fn write_string_val(s: &str, buf: &mut Vec<u8>) {
    let len = (s.len() + 1) as i32;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    buf.push(0x00);
}

/// Serializes a single BSON element into the buffer.
fn serialize_element(key: &str, value: &Value, buf: &mut Vec<u8>) -> Result<(), BsonError> {
    match value {
        Value::Float(f) => {
            buf.push(TYPE_DOUBLE);
            write_cstring(key, buf);
            buf.extend_from_slice(&f.to_le_bytes());
        }
        Value::String(s) => {
            buf.push(TYPE_STRING);
            write_cstring(key, buf);
            write_string_val(s, buf);
        }
        Value::Bool(b) => {
            buf.push(TYPE_BOOLEAN);
            write_cstring(key, buf);
            buf.push(if *b { 0x01 } else { 0x00 });
        }
        Value::Null => {
            buf.push(TYPE_NULL);
            write_cstring(key, buf);
        }
        Value::Integer(i) => {
            if *i >= (i32::MIN as i128) && *i <= (i32::MAX as i128) {
                buf.push(TYPE_INT32);
                write_cstring(key, buf);
                buf.extend_from_slice(&(*i as i32).to_le_bytes());
            } else {
                buf.push(TYPE_INT64);
                write_cstring(key, buf);
                buf.extend_from_slice(&(*i as i64).to_le_bytes());
            }
        }
        Value::Bytes(b) => {
            buf.push(TYPE_BINARY);
            write_cstring(key, buf);
            let len = b.len() as i32;
            buf.extend_from_slice(&len.to_le_bytes());
            buf.push(BINARY_GENERIC);
            buf.extend_from_slice(b);
        }
        Value::Array(items) => {
            buf.push(TYPE_ARRAY);
            write_cstring(key, buf);
            encode_array_document_into(items, buf)?;
        }
        Value::Object(entries) => {
            buf.push(TYPE_DOCUMENT);
            write_cstring(key, buf);
            encode_document_elements_into(entries, buf)?;
        }
    }
    Ok(())
}

#[cfg(not(feature = "std"))]
use alloc::string::String;
#[cfg(feature = "std")]
use std::string::String;

/// Formats a `usize` index into a stack buffer without heap allocation.
#[inline]
fn format_usize_stack(mut n: usize, buf: &mut [u8; 20]) -> &str {
    if n == 0 {
        return "0";
    }
    let mut pos = buf.len();
    while n > 0 {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    // SAFETY: all written bytes are ASCII digits '0'..='9'.
    core::str::from_utf8(&buf[pos..]).unwrap_or("0")
}

fn encode_document_elements_into(
    entries: &[(String, Value)],
    buf: &mut Vec<u8>,
) -> Result<(), BsonError> {
    let start = buf.len();
    buf.extend_from_slice(&[0u8; 4]);
    for (k, v) in entries {
        serialize_element(k, v, buf)?;
    }
    buf.push(0x00);
    let total_len = (buf.len() - start) as i32;
    buf[start..start + 4].copy_from_slice(&total_len.to_le_bytes());
    Ok(())
}

fn encode_array_document_into(items: &[Value], buf: &mut Vec<u8>) -> Result<(), BsonError> {
    let start = buf.len();
    buf.extend_from_slice(&[0u8; 4]);
    let mut num_buf = [0u8; 20];
    for (i, v) in items.iter().enumerate() {
        let key = format_usize_stack(i, &mut num_buf);
        serialize_element(key, v, buf)?;
    }
    buf.push(0x00);
    let total_len = (buf.len() - start) as i32;
    buf[start..start + 4].copy_from_slice(&total_len.to_le_bytes());
    Ok(())
}

/// Serializes a universal `Value` into BSON bytes, writing to any [`IDestination`].
pub fn serialize_to_dest(value: &Value, dest: &mut dyn IDestination) -> Result<(), BsonError> {
    let bytes = to_vec(value)?;
    write_raw_bytes(dest, &bytes);
    Ok(())
}

/// Serializes a universal `Value` into a `Vec<u8>` BSON binary payload.
pub fn to_vec(value: &Value) -> Result<Vec<u8>, BsonError> {
    let mut buf = Vec::with_capacity(64);
    match value {
        Value::Object(entries) => encode_document_elements_into(entries, &mut buf)?,
        Value::Array(items) => encode_array_document_into(items, &mut buf)?,
        other => {
            // Primitive wrapped into root document {"value": other} without cloning
            let start = buf.len();
            buf.extend_from_slice(&[0u8; 4]);
            serialize_element("value", other, &mut buf)?;
            buf.push(0x00);
            let total_len = (buf.len() - start) as i32;
            buf[start..start + 4].copy_from_slice(&total_len.to_le_bytes());
        }
    }
    Ok(buf)
}
