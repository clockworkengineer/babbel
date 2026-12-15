//! # Babbel WebAssembly (`babbel-wasm`)
//!
//! Browser-ready WebAssembly bindings for the Babbel polyglot serialization,
//! querying, diffing, patching, and schema validation engine across all 18 formats.
//!
//! Build for the web with:
//! ```bash
//! wasm-pack build crates/wasm --target web --release
//! ```
//! Then serve `crates/wasm/` over HTTP and open `playground.html`.

use babbel::core::io::{Buffer, BufferSource};
use babbel::core::{
    CompiledSchema, FormatOptions, Patch, Value, apply_merge_patch, diff, diff_merge_patch,
    infer_schema, jsonpath_query, transform,
};
use babbel::{FormatRegistry, default_registry};
use wasm_bindgen::prelude::*;

fn reg() -> FormatRegistry {
    default_registry()
}

fn parse_text(format: &str, input: &str) -> Result<Value, String> {
    let r = reg();
    let engine = r
        .get(format)
        .ok_or_else(|| format!("Unsupported format '{}'", format))?;
    let mut src = BufferSource::new(input.as_bytes());
    engine
        .parse(&mut src)
        .map_err(|e| format!("Parse error ({}): {}", format, e))
}

fn emit_text(format: &str, value: &Value, pretty: bool) -> Result<String, String> {
    let r = reg();
    let engine = r
        .get(format)
        .ok_or_else(|| format!("Unsupported format '{}'", format))?;
    let opts = if pretty {
        FormatOptions::pretty()
    } else {
        FormatOptions::compact()
    };
    let mut buf = Buffer::new();
    engine
        .serialize(value, &mut buf, &opts)
        .map_err(|e| format!("Emit error ({}): {}", format, e))?;
    Ok(buf.to_string())
}

/// Returns a JSON array string listing all available format IDs.
#[wasm_bindgen]
pub fn available_formats() -> String {
    let mut ids = reg().available_formats();
    ids.sort();
    let arr = Value::Array(ids.into_iter().map(|s| Value::String(s.into())).collect());
    emit_text("json", &arr, false).unwrap_or_else(|_| "[]".to_string())
}

/// Convert a document from `from_format` to `to_format`.
#[wasm_bindgen]
pub fn convert(
    from_format: &str,
    to_format: &str,
    input: &str,
    pretty: bool,
) -> Result<String, String> {
    let val = parse_text(from_format, input)?;
    emit_text(to_format, &val, pretty)
}

/// Query a document using RFC 9535 JSONPath and emit matched values as JSON.
#[wasm_bindgen]
pub fn query(format: &str, input: &str, expr: &str, pretty: bool) -> Result<String, String> {
    let val = parse_text(format, input)?;
    let matches = jsonpath_query(&val, expr).map_err(|e| format!("JSONPath error: {}", e))?;
    let out = Value::Array(matches.into_iter().cloned().collect());
    emit_text("json", &out, pretty)
}

/// Apply a jq-style transformation pipeline to a document and emit in `out_format`.
#[wasm_bindgen]
pub fn transform_doc(
    format: &str,
    input: &str,
    pipeline: &str,
    out_format: &str,
    pretty: bool,
) -> Result<String, String> {
    let val = parse_text(format, input)?;
    let out = transform(&val, pipeline).map_err(|e| format!("Transform error: {}", e))?;
    emit_text(out_format, &out, pretty)
}

/// Compute a structural diff between two documents (RFC 6902 JSON Patch or RFC 7396 Merge Patch).
#[wasm_bindgen]
pub fn diff_docs(
    fmt1: &str,
    doc1: &str,
    fmt2: &str,
    doc2: &str,
    merge: bool,
    pretty: bool,
) -> Result<String, String> {
    let left = parse_text(fmt1, doc1)?;
    let right = parse_text(fmt2, doc2)?;
    let patch_val = if merge {
        diff_merge_patch(&left, &right)
    } else {
        diff(&left, &right).to_value()
    };
    emit_text("json", &patch_val, pretty)
}

/// Apply an RFC 6902 JSON Patch (array) or RFC 7396 Merge Patch (object) to a document.
#[wasm_bindgen]
pub fn patch_doc(
    format: &str,
    doc: &str,
    patch_json: &str,
    pretty: bool,
) -> Result<String, String> {
    let mut target = parse_text(format, doc)?;
    let patch_val = parse_text("json", patch_json)?;
    if matches!(patch_val, Value::Array(_)) {
        let patch =
            Patch::from_value(&patch_val).map_err(|e| format!("Invalid RFC 6902 patch: {}", e))?;
        patch
            .apply_inplace(&mut target)
            .map_err(|e| format!("Patch apply error: {}", e))?;
    } else {
        apply_merge_patch(&mut target, &patch_val);
    }
    emit_text(format, &target, pretty)
}

/// Validate a document against a JSON Schema (Draft 2020-12).
/// Returns a JSON object `{ "valid": bool, "errors": [...] }`.
#[wasm_bindgen]
pub fn validate_doc(format: &str, doc: &str, schema_json: &str) -> Result<String, String> {
    let val = parse_text(format, doc)?;
    let schema_val = parse_text("json", schema_json)?;
    let compiled =
        CompiledSchema::compile(&schema_val).map_err(|e| format!("Schema compile error: {}", e))?;
    let err_vals: Vec<Value> = match compiled.validate(&val) {
        Ok(()) => Vec::new(),
        Err(errors) => errors
            .into_iter()
            .map(|e| Value::String(format!("{} ({}): {}", e.pointer, e.keyword, e.message)))
            .collect(),
    };
    let result = Value::Object(vec![
        ("valid".into(), Value::Bool(err_vals.is_empty())),
        ("errors".into(), Value::Array(err_vals)),
    ]);
    emit_text("json", &result, true)
}

/// Infer a JSON Schema Draft 2020-12 from a document.
#[wasm_bindgen]
pub fn infer_schema_json(format: &str, doc: &str, pretty: bool) -> Result<String, String> {
    let val = parse_text(format, doc)?;
    let schema = infer_schema(&val);
    emit_text("json", &schema, pretty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_convert_json_yaml_toml() {
        let json = r#"{"name":"babbel","version":4,"active":true}"#;
        let yaml = convert("json", "yaml", json, true).expect("json->yaml");
        assert!(yaml.contains("name: babbel"));
        let toml = convert("yaml", "toml", &yaml, true).expect("yaml->toml");
        assert!(toml.contains("name = \"babbel\""));
    }

    #[test]
    fn wasm_query_and_transform() {
        let doc = r#"{"items":[{"n":1},{"n":2},{"n":3}]}"#;
        let q = query("json", doc, "$.items[*].n", false).expect("query");
        assert_eq!(q, "[1,2,3]");
        let t =
            transform_doc("json", doc, ".items | map(.n) | sum", "json", false).expect("transform");
        assert_eq!(t, "6");
    }

    #[test]
    fn wasm_diff_patch_validate_and_infer() {
        let a = r#"{"a":1,"b":2}"#;
        let b = r#"{"a":1,"b":3,"c":4}"#;
        let patch = diff_docs("json", a, "json", b, false, false).expect("diff");
        let patched = patch_doc("json", a, &patch, false).expect("patch");
        assert_eq!(
            parse_text("json", &patched).unwrap(),
            parse_text("json", b).unwrap()
        );

        let schema = infer_schema_json("json", b, false).expect("infer");
        let report = validate_doc("json", b, &schema).expect("validate");
        assert!(report.contains("\"valid\": true") || report.contains("\"valid\":true"));
    }
}
