# babbel-wasm

[![CI](https://github.com/clockworkengineer/babbel/actions/workflows/ci.yml/badge.svg)](https://github.com/clockworkengineer/babbel/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](../../LICENSE)
[![Rust Edition](https://img.shields.io/badge/edition-2024-orange)](Cargo.toml)

WebAssembly (`wasm-bindgen`) bindings and a single-file browser playground for the **Babbel** polyglot serialization, querying, transformation, diffing, patching, and schema validation engine across all **18 formats**.

---

## Building for the Web

Install [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/) and build the ES module bundle:

```bash
wasm-pack build crates/wasm --target web --release
```

This generates `crates/wasm/pkg/babbel_wasm.js` and `crates/wasm/pkg/babbel_wasm_bg.wasm`.

### Running the Browser Playground

Serve `crates/wasm/` over any local static HTTP server and open `playground.html`:

```bash
python3 -m http.server 8080 --directory crates/wasm
# Open http://localhost:8080/playground.html
```

---

## JavaScript / TypeScript API Reference

All exported functions return a `string` on success or throw a `string` error message on invalid input/expressions.

| Export | Signature | Description |
| :--- | :--- | :--- |
| `available_formats` | `() => string` | Returns a JSON array string of all compiled format IDs. |
| `convert` | `(from: string, to: string, input: string, pretty: boolean) => string` | Converts a document from `from` format to `to` format. |
| `query` | `(format: string, input: string, expr: string, pretty: boolean) => string` | Evaluates an RFC 9535 JSONPath expression and emits matched values as JSON. |
| `transform_doc` | `(format: string, input: string, pipeline: string, out_format: string, pretty: boolean) => string` | Runs a `jq`-style transformation pipeline and emits in `out_format`. |
| `diff_docs` | `(fmt1: string, doc1: string, fmt2: string, doc2: string, merge: boolean, pretty: boolean) => string` | Computes an RFC 6902 JSON Patch (`merge = false`) or RFC 7396 Merge Patch (`merge = true`). |
| `patch_doc` | `(format: string, doc: string, patch_json: string, pretty: boolean) => string` | Applies an RFC 6902 JSON Patch (JSON array) or RFC 7396 Merge Patch (JSON object) and re-emits in `format`. |
| `validate_doc` | `(format: string, doc: string, schema_json: string) => string` | Validates a document against a JSON Schema (Draft 7 / 2020-12), returning `{"valid": bool, "errors": [...]}`. |
| `infer_schema_json` | `(format: string, doc: string, pretty: boolean) => string` | Infers a JSON Schema Draft 2020-12 document from the input structure. |

### Quick Example

```js
import init, {
  convert,
  query,
  transform_doc,
  diff_docs,
  patch_doc,
  validate_doc,
  infer_schema_json,
} from "./pkg/babbel_wasm.js";

await init();

const yaml = convert("json", "yaml", '{"name":"babbel","version":"0.4.0"}', true);
const names = query("yaml", yaml, "$.name", false);
const total = transform_doc("json", '{"items":[{"n":1},{"n":2}]}', ".items | map(.n) | sum", "json", false);
const schema = infer_schema_json("yaml", yaml, true);
const report = JSON.parse(validate_doc("yaml", yaml, schema));
```

---

## Testing

Run native unit tests for all exported bindings:

```bash
cargo test -p babbel-wasm
```

See also the [WebAssembly & Browser Playground Guide](../../docs/WASM_AND_PLAYGROUND_GUIDE.md).
