# Babbel Developer & Contributor Guide

This guide covers developer workflows, toolchain prerequisites, build optimization, memory profiling, and testing practices across the **Babbel** workspace.

---

## 1. Prerequisites & Environment Setup

### 1.1 Rust Toolchain
Babbel uses Rust **2024 Edition** across all crates (MSRV **1.85.0**, declared in root `Cargo.toml`):

```bash
rustup update stable
rustup default stable
```

### 1.2 Git Configuration (Windows Long Paths)
On Windows, certain test fixture paths and deep directories may exceed the legacy 260-character MAX_PATH limit. Ensure long paths are enabled:

```bash
git config --global core.longpaths true
```

---

## 2. Workspace Layout & Architectural Boundaries

```
babbel/
├── crates/
│   ├── babbel/         # Tier 2: Master facade & conversion pipeline
│   ├── babbel_core/    # Tier 0: Kernel (I/O, AST, CSV, INI, embedded)
│   ├── cli/            # Tier 3: babbel-cli universal executable (24 subcommands, optional --features tui)
│   ├── wasm/           # Tier 3: babbel-wasm WebAssembly bindings & browser playground
│   ├── json/           # Tier 1: babbel_json (DOM, pointer, patch, lines)
│   ├── yaml/           # Tier 1: babbel_yaml (YAML 1.2, anchors, tags)
│   ├── bencode/        # Tier 1: babbel_bencode (BitTorrent, borrowed DOM)
│   ├── xml/            # Tier 1: babbel_xml (W3C DOM, C14N, DTD, XSD, XPath)
│   ├── toml/           # Tier 1: babbel_toml (TOML v1.1.0 DOM, serializer)
│   ├── msgpack/        # Tier 1: babbel_msgpack (MessagePack binary codec)
│   ├── cbor/           # Tier 1: babbel_cbor (RFC 8949 CBOR codec)
│   ├── bson/           # Tier 1: babbel_bson (BSON binary JSON codec)
│   ├── ron/            # Tier 1: babbel_ron (Rusty Object Notation)
│   ├── kdl/            # Tier 1: babbel_kdl (KDL Document Language v2)
│   ├── parquet/        # Tier 1: babbel_parquet (Apache Parquet columnar)
│   ├── hcl/            # Tier 1: babbel_hcl (HashiCorp HCL v2 & Terraform)
│   └── avro/           # Tier 1: babbel_avro (Apache Avro binary & OCF)
├── tests/
│   └── fixtures/       # Shared multi-format test documents & datasets
├── scripts/            # Conformance fetch scripts and local check runners
└── docs/               # Technical specifications, guides, and reports
```

### Architectural Dependency Invariant:
1. `babbel_core` must **never** depend on any format crate (`json`, `yaml`, `xml`, etc.).
2. Domain format crates must **never** depend on each other.
3. Cross-format conversions must flow through `babbel::convert` via `babbel_core::model::Value` or codecs.

---

## 3. Daily Development Workflow

### 3.1 Fast Compilation Check
```bash
# Verify entire workspace with all targets (benchmarks, examples, tests)
cargo check --workspace --all-targets
```

### 3.2 Running the Full Test Suite
Babbel features over 6,500 tests across its crates:

```bash
# Run all unit and integration tests
cargo test --workspace

# Run executable doctests
cargo test --workspace --doc
```

### 3.3 Verifying AST Memory Size Invariants
Babbel continuously enforces tight byte size bounds on AST nodes:

```bash
cargo test -p babbel --test size_checks
```

The size thresholds are:
- `babbel_core::Value` $\le$ **32 bytes**
- `babbel_yaml::Node` $\le$ **40 bytes**
- `babbel_xml::NodeKind` $\le$ **48 bytes**
- `babbel_json::Node` $\le$ **56 bytes**
- `babbel_bencode::Node` $\le$ **56 bytes**

Any modification that increases the byte size of an AST node will trigger a test failure in `size_checks.rs`.

### 3.4 Official Conformance Test Suites
Babbel ships automated fetch scripts for all **12 external conformance suites** (JSON, YAML, XML, TOML, HCL, KDL, RON, Avro, BSON, CBOR, MessagePack, Parquet):

```bash
# Fetch all 12 external conformance suites in one command
# Windows (PowerShell):
powershell -ExecutionPolicy Bypass -File scripts/fetch_all_suites.ps1
# Linux/macOS:
./scripts/fetch_all_suites.sh

# Run every unit, integration, doctest, and conformance suite across the workspace
cargo test --workspace --no-fail-fast
```

#### Building Optional Targets (`tui`, `release-small`, `wasm`)
```bash
# Lean CLI binary (~1.28 MB)
cargo build --profile release-small -p babbel-cli

# CLI with full-screen ratatui + crossterm TUI
cargo check -p babbel-cli --features tui

# WebAssembly bindings for browser playground
wasm-pack build crates/wasm --target web --release
```

#### A. Official W3C XML Conformance Test Suite (XML TS 20130923)
The runner dynamically executes 2,144 official test cases with full panic isolation:

```bash
# Download test suite fixtures on demand (~20 MB uncompressed, uncommitted)
powershell -ExecutionPolicy Bypass -File scripts/fetch_w3c_xmlts.ps1
# On Linux/macOS:
# ./scripts/fetch_w3c_xmlts.sh

# Run the 1,834 test case W3C XML conformance runner
cargo test -p babbel_xml --test w3c_conformance -- --nocapture
```

**Current Pass Rates**:
- **`oasis`**: 348 / 348 (**100.0%**, 0 skipped)
- **`xmltest`**: 363 / 363 (**100.0%**, 0 skipped)
- **`ibm/ibm_oasis_not-wf`**: 424 / 424 (**100.0%**, 0 skipped)
- **`eduni/errata-4e`**: 392 / 392 (**100.0%**, 0 skipped)
- **`ibm/ibm_oasis_valid`**: 149 / 149 (**100.0%**, 0 skipped)
- **`ibm/ibm_oasis_invalid`**: 48 / 48 (**100.0%**, 0 skipped)
- **`eduni/namespaces/1.0`**: 48 / 48 (**100.0%**, 0 skipped)
- **`eduni/errata-2e`**: 33 / 33 (**100.0%**, 0 skipped)
- **`eduni/errata-3e`**: 13 / 13 (**100.0%**, 0 skipped)
- **`japanese`**: 12 / 12 (**100.0%**, 0 skipped)
- **`eduni/namespaces/errata-1e`**: 3 / 3 (**100.0%**, 0 skipped)
- **`sun/sun-error`**: 1 / 1 (**100.0%**, 0 skipped)
- **Total Passing Cases**: **1,834 / 1,834 tests passed** (**100.0%** across all 12 suites, 0 unhandled panics, **0 skipped**)

#### B. Official JSONTestSuite (RFC 8259 Conformance)
The JSON conformance runner executes all 340 test cases from the official `nst/JSONTestSuite`:

```bash
# Download test suite fixtures on demand
powershell -ExecutionPolicy Bypass -File scripts/fetch_json_test_suite.ps1
# On Linux/macOS:
# ./scripts/fetch_json_test_suite.sh

# Run the 340 test case JSON conformance runner
cargo test -p babbel_json --test nst_conformance -- --nocapture
```

**Current Pass Rates**:
- **`Parsing (Must Accept - y_)`**: 95 / 95 (**100.0%**)
- **`Parsing (Must Reject - n_)`**: 188 / 188 (**100.0%**)
- **`Parsing (Implementation Defined - i_)`**: 35 / 35 (**100.0%**)
- **`Transform (Edge Cases)`**: 22 / 22 (**100.0%**)
- **Overall**: **340 / 340 tests passed** (**100.0%**, 0 unhandled panics)

#### C. Official YAML 1.2 Test Suite
The YAML test runner executes all 402 official YAML 1.2 specification tests:

```bash
cargo test -p babbel_yaml --test yaml_test_suite_integration -- --nocapture
```

**Current Pass Rate**: **402 / 402 (100.0%)**

---

## 4. Linting & Formatting

Before opening a pull request, verify that code meets formatting and linting standards:

```bash
# Format check
cargo fmt --all -- --check

# Clippy lints
cargo clippy --workspace --all-targets -- -D warnings
```

---

## 5. Release Optimization & LTO Profiling

For performance benchmarking and minimal binary footprint, build with Link Time Optimization (LTO):

```bash
# Build release binaries with thin LTO
cargo build --release --workspace

# Run benchmarks
cargo bench --workspace
```
