# Babbel WebAssembly & Browser Playground Guide

Babbel compiles cleanly to `wasm32-unknown-unknown` via [`babbel-wasm`](../crates/wasm/README.md), enabling zero-backend document conversion, RFC 9535 JSONPath querying, `jq`-style transformations, RFC 6902/7396 diff & patch, and JSON Schema Draft 2020-12 validation directly inside web browsers, edge workers, and Node.js.

---

## 1. Prerequisites

1. Install the WebAssembly target:
   ```bash
   rustup target add wasm32-unknown-unknown
   ```
2. Install [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/):
   ```bash
   cargo install wasm-pack
   ```

---

## 2. Building `babbel-wasm`

| Target | Command | Best For |
| :--- | :--- | :--- |
| **Browser ES Modules** | `wasm-pack build crates/wasm --target web --release` | Direct `<script type="module">` & [`playground.html`](../crates/wasm/playground.html) |
| **Bundlers (Vite / Webpack)** | `wasm-pack build crates/wasm --target bundler --release` | React, Vue, Svelte, Next.js apps |
| **Node.js** | `wasm-pack build crates/wasm --target nodejs --release` | Server-side JS / CLI tooling |

---

## 3. Running the Interactive Browser Playground

[`crates/wasm/playground.html`](../crates/wasm/playground.html) is a self-contained, zero-build-step interactive UI supporting:
- **Convert**: Live conversion across text & config formats (`json`, `json5`, `jsonc`, `jsonl`, `yaml`, `toml`, `xml`, `hcl`, `kdl`, `ron`).
- **JSONPath Query**: Interactive RFC 9535 expressions (e.g. `$.users[*].name`).
- **Transform Pipeline**: Live `jq`-style pipelines (e.g. `.users | sort_by(.score) | reverse | map(.name)`).
- **Infer JSON Schema**: Automatic Draft 2020-12 schema inference.

```bash
wasm-pack build crates/wasm --target web --release
python3 -m http.server 8080 --directory crates/wasm
# Open http://localhost:8080/playground.html
```

---

## 4. Bundling & Size Optimization

By default, `babbel-wasm` enables `all-formats` + `convert` so all formats work out of the box. To minimize `.wasm` bundle size for a production web app:

1. **Select only the formats you need** in `crates/wasm/Cargo.toml`:
   ```toml
   babbel = { path = "../babbel", version = "0.4.0", default-features = false, features = ["std", "json", "yaml", "toml", "convert"] }
   ```
2. **Build with size-optimized profile** (`opt-level = "z"`, thin/fat LTO, `strip = true`):
   ```bash
   wasm-pack build crates/wasm --target web --profile release-small
   ```
3. **Post-process with `wasm-opt`** (from Binaryen):
   ```bash
   wasm-opt -Oz crates/wasm/pkg/babbel_wasm_bg.wasm -o crates/wasm/pkg/babbel_wasm_bg.wasm
   ```

---

## 5. Exported Functions Overview

All functions are defined in [`crates/wasm/src/lib.rs`](../crates/wasm/src/lib.rs) and tested natively via `cargo test -p babbel-wasm`:

- `available_formats()`
- `convert(from_format, to_format, input, pretty)`
- `query(format, input, expr, pretty)`
- `transform_doc(format, input, pipeline, out_format, pretty)`
- `diff_docs(fmt1, doc1, fmt2, doc2, merge, pretty)`
- `patch_doc(format, doc, patch_json, pretty)`
- `validate_doc(format, doc, schema_json)`
- `infer_schema_json(format, doc, pretty)`
