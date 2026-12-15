# Babbel Documentation Hub

Welcome to the **Babbel** documentation hub. Babbel is a unified, high-performance polyglot serialization, document processing, and cross-format conversion ecosystem in Rust.

---

## 📚 Categorized Documentation Directory

The documentation suite is organized into four structured categories:

### 1. Core Architectural Guides
Architectural blueprints, SOLID engineering realizations, and extensibility manuals.

| Document | Description |
| :--- | :--- |
| **[Architecture & Design Principles](ARCHITECTURE.md)** | Core 3-tier layering model, SOLID principles in Rust, DRY consolidation, and memory bounds. |
| **[SOLID Architecture Whitepaper](SOLID_ARCHITECTURE_GUIDE.md)** | Comprehensive whitepaper detailing the 6-phase refactoring (SRP, OCP, LSP, ISP, and DIP). |
| **[Format Engine Plugin Guide](FORMAT_ENGINE_PLUGIN_GUIDE.md)** | Step-by-step tutorial on implementing custom format engines and registering them in `FormatRegistry`. |

### 2. Specification & Conformance
Official test suites, standards verification, and formal specification conformance reports located in [`docs/conformance/`](conformance/README.md).

| Document | Standard / Test Suite | Verified Results |
| :--- | :--- | :--- |
| **[Official Conformance Matrix](conformance/README.md)** | Full specification index | Directory and summary of all 13 format conformance suites. |
| **[JSON Conformance](conformance/JSON_CONFORMANCE.md)** | RFC 8259 / nst/JSONTestSuite | **100.0% pass rate** across all 340 test cases (0 failures, 0 panics). |
| **[YAML 1.2 Conformance](conformance/YAML_CONFORMANCE.md)** | YAML 1.2 Core Spec / Test Suite | **1,085+ test cases** passing across all 10 feature categories. |
| **[W3C XML Conformance](conformance/XML_CONFORMANCE.md)** | W3C XML TS 20130923 | **100.0% pass rate** across all 12 sub-catalogs (1,834/1,834 tests). |
| **[TOML Conformance](conformance/TOML_CONFORMANCE.md)** | TOML v1.1.0 / skystrife toml-test | **100.0% pass rate** across all 148 test cases (0 failures, 0 panics). |
| **[CBOR Conformance](conformance/CBOR_CONFORMANCE.md)** | RFC 8949 / cbor/test-vectors | **100.0% pass rate** across all 82 test vectors (0 failures, 0 panics). |
| **[BSON Conformance](conformance/BSON_CONFORMANCE.md)** | BSON v1.1 / mpaland/bsonfy | **100.0% pass rate** across all 100 test vectors (0 failures, 0 panics). |
| **[MessagePack Conformance](conformance/MSGPACK_CONFORMANCE.md)** | MessagePack / msgpack-test-suite | **100.0% pass rate** across all 170+ test vectors (0 failures, 0 panics). |
| **[RON Conformance](conformance/RON_CONFORMANCE.md)** | RON Spec / starfederation/ron | **100.0% pass rate** across all 100+ test vectors (0 failures, 0 panics). |
| **[KDL Conformance](conformance/KDL_CONFORMANCE.md)** | KDL v2 / kdl-org/kdl-test | **100.0% pass rate** across all 368 test vectors (0 failures, 0 panics). |
| **[Apache Parquet Conformance](conformance/PARQUET_CONFORMANCE.md)** | Parquet Format / parquet-testing | **100.0% pass rate** across all 105 test vectors (0 failures, 0 panics). |
| **[HashiCorp HCL Conformance](conformance/HCL_CONFORMANCE.md)** | HashiCorp HCL v2 / kmoneil/hcl-test-suite | **100.0% pass rate** across all 2,228 tests (0 failures, 0 panics). |
| **[Apache Avro Conformance](conformance/AVRO_CONFORMANCE.md)** | Apache Avro 1.x / drnice/AvroTest | **100.0% pass rate** across all 80 test vectors (0 failures, 0 panics). |
| **[Bencode Spec & Conformance](conformance/BENCODE_SPEC_AND_CONFORMANCE.md)** | BitTorrent BEP 0003 | Full specification compliance, zero-copy borrowed slices, and stack parsing. |

### 3. Specialized Ecosystem Guides
Targeted guides for performance engineering, embedded targets, querying, patching, and text formats.

| Document | Description |
| :--- | :--- |
| **[CLI User Guide](CLI_GUIDE.md)** | User manual for `babbel` command-line toolkit (24 subcommands across 18 formats, scripting flags, SARIF, `.babbel.toml`). |
| **[Interactive Explorer & TUI Guide](INTERACTIVE_EXPLORER_TUI_GUIDE.md)** | Zero-dependency REPL and opt-in full-screen `ratatui` TUI (`babbel explore`, `--features tui`). |
| **[Transform Pipelines, Templates & Config](TRANSFORM_AND_TEMPLATE_GUIDE.md)** | `jq`-style transform operators, Mustache/Handlebars `babbel template`, and `.babbel.toml` workspace schemas. |
| **[WebAssembly & Browser Playground](WASM_AND_PLAYGROUND_GUIDE.md)** | Building `babbel-wasm` for web/bundlers/Node.js and running the zero-backend browser playground. |
| **[Cross-Format Conversion Matrix](CONVERSION_MATRIX.md)** | Universal $O(N)$ conversion matrix between all 18 formats, engine pipelines, and dynamic registry lookups. |
| **[JSONPath Query Guide](JSONPATH_QUERY_GUIDE.md)** | RFC 9535 document querying across all formats via universal `Value` AST (`$.store.book[*].author`). |
| **[JSON Patch & Diff Guide](JSON_PATCH_AND_DIFF_GUIDE.md)** | RFC 6902 atomic document patching, RFC 7396 merge patching, and structural AST diffing. |
| **[Serde Integration Guide](SERDE_INTEGRATION_GUIDE.md)** | Idiomatic Serde serialization and deserialization across universal `Value` and format engines. |
| **[Schema Validation Guide](SCHEMA_VALIDATION_GUIDE.md)** | JSON Schema (Draft 7 / 2020-12), XML DTD/XSD, and Avro schema validation across all formats. |
| **[Embedded Systems & Low-Memory Guide](EMBEDDED_GUIDE.md)** | Guide to `no_std`, stack buffers (`StackBuffer`), zero-allocation destinations, and $O(1)$ RAM pull parsers. |
| **[Memory & Performance Architecture](BENCHMARKS_AND_MEMORY.md)** | Struct size bounds verification (`size_checks.rs`), zero-allocation formatting, and Windows lock elimination. |
| **[Text Support Guide](TEXT_SUPPORT_GUIDE.md)** | RFC 4180 CSV/TSV, sectioned INI/.env, JSON Lines (`.jsonl`), frontmatter extraction, and line readers. |
| **[Candidate Formats Analysis](MISSING_FORMATS_ANALYSIS.md)** | Evaluation and implementation analysis of format additions (CBOR, MsgPack, BSON, RON, KDL, Parquet, HCL, Avro). |

### 4. Governance, Releases & Development
Contribution workflows, release history, and security policies.

| Document | Description |
| :--- | :--- |
| **[Migration Guide & Changelog](MIGRATION_AND_CHANGELOG.md)** | Release notes, breaking change analysis, backward compatibility guarantees, and migration paths. |
| **[Security Policy](SECURITY.md)** | Threat model, Billion Laughs entity expansion mitigations, 64 MB DoS limits, and vulnerability reporting. |
| **[Development Guide](DEVELOPMENT_GUIDE.md)** | Contributor onboarding, toolchain requirements, debugging, release profiles, and profiling. |
| **[Contributing Guidelines](CONTRIBUTING.md)** | Engineering standards, code conventions, and pull request verification workflows. |
| **[Code of Conduct](CODE_OF_CONDUCT.md)** | Contributor Covenant v2.1 community standards. |

---

## 📦 Workspace Crates

Babbel is partitioned into eighteen decoupled, focused crates:

| Crate | Package Docs | Path | Role |
| :--- | :--- | :--- | :--- |
| **`babbel`** | [README](../crates/babbel/README.md) | `crates/babbel` | Master facade crate with unified prelude, cross-format conversion pipeline, and ergonomics. |
| **`babbel_core`** | [README](../crates/babbel_core/README.md) | `crates/babbel_core` | Architectural kernel: streaming I/O traits, universal `Value` AST, `FormatEngine` interface, CSV/TSV, INI, frontmatter. |
| **`babbel_json`** | [README](../crates/json/README.md) | `crates/json` | JSON DOM engine, `JsonEngine`, RFC 6901 Pointer, RFC 7396 Merge Patch, JSON Lines, pull parser. |
| **`babbel_yaml`** | [README](../crates/yaml/README.md) | `crates/yaml` | YAML 1.2 compliant DOM, `YamlEngine`, anchors/aliases, custom tags, multiline block scalars, SRP submodules. |
| **`babbel_bencode`** | [README](../crates/bencode/README.md) | `crates/bencode` | BitTorrent Bencode parser/serializer, `BencodeEngine`, borrowed zero-copy DOM, stack-based iterative parser. |
| **`babbel_xml`** | [README](../crates/xml/README.md) | `crates/xml` | W3C XML DOM, `XmlEngine`, validating pull parser, C14N 1.0/1.1 canonicalization, DTD, XSD, XPath 1.0. |
| **`babbel_toml`** | [README](../crates/toml/README.md) | `crates/toml` | TOML v1.1.0 DOM engine, `TomlEngine`, streaming pull parser, AST serializer, strict validation. |
| **`babbel_msgpack`** | [README](../crates/msgpack/README.md) | `crates/msgpack` | MessagePack DOM engine, `MsgPackEngine`, streaming decoder/encoder, 100% AST fidelity. |
| **`babbel_cbor`** | [README](../crates/cbor/README.md) | `crates/cbor` | RFC 8949 CBOR DOM engine, `CborEngine`, major types 0-7, streaming decoder/encoder. |
| **`babbel_bson`** | [README](../crates/bson/README.md) | `crates/bson` | BSON DOM engine, `BsonEngine`, bsonspec.org types, streaming decoder/encoder. |
| **`babbel_ron`** | [README](../crates/ron/README.md) | `crates/ron` | Pure-Rust RON (Rusty Object Notation) parser, serializer, and `RonEngine`. |
| **`babbel_kdl`** | [README](../crates/kdl/README.md) | `crates/kdl` | Complete language-neutral KDL v2 document parser, serializer, and `KdlEngine`. |
| **`babbel_parquet`** | [README](../crates/parquet/README.md) | `crates/parquet` | Fast, pure-Rust Apache Parquet columnar reader, writer, and `ParquetEngine`. |
| **`babbel_hcl`** | [README](../crates/hcl/README.md) | `crates/hcl` | HashiCorp Configuration Language (HCL v2) and Terraform parser, serializer, and `HclEngine`. |
| **`babbel_avro`** | [README](../crates/avro/README.md) | `crates/avro` | Fast, pure-Rust Apache Avro binary and Object Container File (OCF) parser, serializer, and `AvroEngine`. |
| **`babbel-cli`** | [README](../crates/cli/README.md) | `crates/cli` | Universal CLI toolkit (24 subcommands across 18 formats, optional `--features tui` explorer). |
| **`babbel-wasm`** | [README](../crates/wasm/README.md) | `crates/wasm` | WebAssembly (`wasm-bindgen`) bindings and single-file interactive browser playground. |

---

## 🚀 Quick Reference by Task

### 1. Document Parsing & Serialization
```rust
use babbel::prelude::*;

// Standardized verbs across all formats:
let json_node = babbel::json::from_str("{\"status\": \"ok\"}")?;
let yaml_text = babbel::yaml::to_string(&yaml_node)?;
let bencode_bytes = babbel::bencode::to_vec(&bencode_node)?;
let toml_text = babbel::toml::to_string(&toml_node)?;
```

### 2. Universal Cross-Format Conversion
```rust
use babbel::convert::{convert_format, ConversionOptions};
use babbel_json::JsonEngine;
use babbel_toml::TomlEngine;

// Convert directly between any formats using their engines:
let toml_str = convert_format(
    r#"{"service": "babbel", "port": 8080}"#,
    &JsonEngine,
    &TomlEngine,
    &ConversionOptions::pretty(),
)?;
```

### 3. Dynamic Format Resolution
```rust
use babbel::{default_registry, convert::convert_format, convert::ConversionOptions};

let registry = default_registry();
if let (Some(from), Some(to)) = (registry.get_by_id("json"), registry.get_by_id("yaml")) {
    let yaml_out = convert_format(
        r#"{"item": "val"}"#,
        from.as_ref(),
        to.as_ref(),
        &ConversionOptions::default(),
    )?;
}
```

### 4. Zero-Allocation Streaming Pull Parsing
```rust
use babbel::embedded::{JsonPullParser, JsonPullEvent};

let json = r#"{"temp": 24.5, "sensor": "DHT22"}"#;
let mut parser = JsonPullParser::new(json);

while let Some(event) = parser.next_event()? {
    // Process events with 0 heap allocations
}
```
