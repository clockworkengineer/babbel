//! CLI I/O helpers, magic-byte/content format sniffing, cached engine registry, and error formatting.

use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use babbel::core::error::format_error_snippet;
use babbel::core::{FormatRegistry, Value};
use babbel::{FormatEngine, default_registry};

use crate::render::{ColorMode, highlight_output};

#[derive(Debug)]
pub enum CliError {
    Io(String),
    Format(String),
    Usage(String),
    ExitCode(i32),
}

static REGISTRY: OnceLock<FormatRegistry> = OnceLock::new();

pub fn registry() -> &'static FormatRegistry {
    REGISTRY.get_or_init(default_registry)
}

/// Reads bytes from a file path, `-` (stdin), or implicit piped stdin when `path` is `None`.
pub fn read_input(path: Option<&str>) -> Result<(Vec<u8>, Option<String>, String), CliError> {
    let effective = match path {
        Some(p) => p,
        None => {
            if io::stdin().is_terminal() {
                return Err(CliError::Usage(
                    "missing input file (provide a path, '-', or pipe data via stdin)".into(),
                ));
            }
            "-"
        }
    };

    let mut bytes = if effective == "-" {
        let mut buffer = Vec::new();
        io::stdin()
            .read_to_end(&mut buffer)
            .map_err(|e| CliError::Io(format!("failed to read from stdin: {}", e)))?;
        buffer
    } else {
        fs::read(effective)
            .map_err(|e| CliError::Io(format!("failed to read file '{}': {}", effective, e)))?
    };

    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        bytes.drain(0..3);
    }

    let ext = if effective == "-" {
        None
    } else {
        Path::new(effective)
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
    };

    Ok((bytes, ext, effective.to_string()))
}

/// Magic-byte and leading-syntax format sniffing for stdin or extensionless inputs.
pub fn sniff_format(bytes: &[u8]) -> &'static str {
    if bytes.len() >= 4 && &bytes[..4] == b"PAR1" {
        return "parquet";
    }
    if bytes.len() >= 4 && &bytes[..4] == b"Obj\x01" {
        return "avro";
    }
    // BSON: 4-byte little-endian document length matching payload and ending in 0x00
    if bytes.len() >= 5 && bytes.last() == Some(&0x00) {
        let declared = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if declared as usize == bytes.len() {
            return "bson";
        }
    }

    // Text-based sniffing
    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim_start();
        if trimmed.is_empty() {
            return "json";
        }
        if trimmed.starts_with("<?xml") || (trimmed.starts_with('<') && trimmed.contains('>')) {
            return "xml";
        }
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            // Distinguish TOML/INI `[section]` header from JSON array
            if trimmed.starts_with('[') {
                if let Some(first_line) = trimmed.lines().next() {
                    let fl = first_line.trim();
                    if fl.ends_with(']')
                        && !fl.contains(',')
                        && !fl.contains('"')
                        && trimmed.lines().skip(1).any(|l| l.contains('='))
                    {
                        return if trimmed.contains("\"") {
                            "toml"
                        } else {
                            "ini"
                        };
                    }
                }
            }
            return "json";
        }
        if trimmed.starts_with("---") {
            return "yaml";
        }
        // Bencode: d<len>:<key>...e or l...e or i<num>e
        if (trimmed.starts_with('d') || trimmed.starts_with('l') || trimmed.starts_with('i'))
            && trimmed.ends_with('e')
            && (trimmed.starts_with("i")
                || trimmed
                    .as_bytes()
                    .get(1)
                    .is_some_and(|b| b.is_ascii_digit()))
        {
            return "bencode";
        }
        // Check first non-comment line for key: value (YAML) vs key = value (TOML/HCL/INI)
        for line in trimmed.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
                continue;
            }
            if l.contains(": ") || l.ends_with(':') || l.starts_with("- ") {
                return "yaml";
            }
            if l.contains('=') {
                return "toml";
            }
            break;
        }
        return "json";
    }

    // Binary fallback: CBOR vs MessagePack heuristic
    if let Some(&first) = bytes.first() {
        if (0x80..=0x8f).contains(&first) || first == 0xde || first == 0xdf {
            return "msgpack";
        }
    }
    "cbor"
}

pub fn detect_engine(
    format: Option<&str>,
    ext: Option<&str>,
    bytes: Option<&[u8]>,
) -> Result<Arc<dyn FormatEngine>, CliError> {
    let reg = registry();
    if let Some(fmt) = format {
        if let Some(engine) = reg.get(fmt) {
            return Ok(engine);
        }
        return Err(CliError::Usage(format!(
            "unsupported format '{}'. Available formats: {:?}",
            fmt,
            reg.available_formats()
        )));
    }
    if let Some(e) = ext {
        if let Some(engine) = reg.get_by_extension(e) {
            return Ok(engine);
        }
    }
    if let Some(data) = bytes {
        let sniffed = sniff_format(data);
        if let Some(engine) = reg.get(sniffed) {
            return Ok(engine);
        }
    }
    reg.get("json")
        .ok_or_else(|| CliError::Format("json format engine not found".to_string()))
}

/// Parses bytes with `engine`, attaching rustc-style caret snippet diagnostics if a span is available.
pub fn parse_value(
    engine: &dyn FormatEngine,
    bytes: &[u8],
    label: &str,
) -> Result<Value, CliError> {
    engine.parse_bytes(bytes).map_err(|e| {
        if let (Some(span), Ok(text)) = (&e.span, std::str::from_utf8(bytes)) {
            let snippet = format_error_snippet(text, span.start, &e.message);
            CliError::Format(format!("failed to parse '{}':\n{}", label, snippet))
        } else {
            CliError::Format(format!("failed to parse '{}': {}", label, e))
        }
    })
}

/// Parses one or multiple documents from `bytes` (for `--all-docs`, `--doc`, `--slurp`).
pub fn parse_documents(
    engine: &dyn FormatEngine,
    bytes: &[u8],
    label: &str,
) -> Result<Vec<Value>, CliError> {
    if engine.is_binary() {
        engine.parse_documents_bytes(bytes)
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        engine.parse_documents(text)
    } else {
        engine.parse_documents_bytes(bytes)
    }
    .map_err(|e| CliError::Format(format!("failed to parse '{}': {}", label, e)))
}

pub fn write_output(
    bytes: &[u8],
    path: Option<&str>,
    is_binary: bool,
    format_id: Option<&str>,
    color: ColorMode,
) -> Result<(), CliError> {
    if let Some(out_p) = path {
        fs::write(out_p, bytes)
            .map_err(|e| CliError::Io(format!("failed to write to '{}': {}", out_p, e)))?;
    } else {
        let use_color = !is_binary && color.should_color_stdout();
        if use_color {
            if let (Some(fmt), Ok(text)) = (format_id, std::str::from_utf8(bytes)) {
                let colored = highlight_output(text, fmt);
                io::stdout()
                    .write_all(colored.as_bytes())
                    .map_err(|e| CliError::Io(format!("failed to write to stdout: {}", e)))?;
                if !colored.ends_with('\n') {
                    println!();
                }
                return Ok(());
            }
        }
        io::stdout()
            .write_all(bytes)
            .map_err(|e| CliError::Io(format!("failed to write to stdout: {}", e)))?;
        if !bytes.ends_with(b"\n") && !is_binary {
            println!();
        }
    }
    Ok(())
}
