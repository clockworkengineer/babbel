# Babbel CLI (`babbel-cli`)

[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](../../LICENSE)

Universal, high-performance command-line toolkit for multi-format serialization, RFC 9535 JSONPath querying, `jq`-style pipelines, structural AST diffing, RFC 6902/7396 patching, multi-schema validation, tabular analytics, typed code generation, PII redaction, templating, and interactive exploration across **18 data formats**.

---

## Installation

### Standard Build (Zero-Dep Interactive REPL, Shell Completions)
```bash
cargo install --path crates/cli
```

### Size-Optimized Build (~1.28 MB Single Binary)
```bash
cargo build --profile release-small -p babbel-cli
```

### Full-Screen Raw-Key TUI (`--features tui`, `ratatui` + `crossterm`)
```bash
cargo install --path crates/cli --features tui
```

Verify installation:
```bash
babbel --version
babbel formats
```

---

## All 24 Subcommands

| Category | Subcommands |
| :--- | :--- |
| **Core Conversion & Formatting** | `convert`, `fmt` (`--check`, `--sort-keys`, `--c14n`), `inspect`, `formats`, `completions` |
| **Query, Transform & XML** | `query` (`-r`, `-e`, `-c`, `-S`, `-n`, `--arg`, `--transform`, `--stream`, `--slurp`), `xpath` (W3C XPath 1.0) |
| **Diff, Patch & Mutation** | `diff` (unified / RFC 6902 / RFC 7396), `patch`, `set`, `del`, `merge` |
| **Schema & Security** | `validate` (JSON Schema, XSD, DTD, Avro + text/JSON/SARIF output), `schema` (Draft 2020-12 inference), `redact` (PII & secrets) |
| **Analytics & Tables** | `stats` (min/max/mean/stddev/p50/p95/nulls/uniques/top), `join` (`inner`/`left`/`right`/`outer`), `concat`, `split`, `table` (`unicode`/`ascii`/`markdown`/`plain`) |
| **Developer & Interactive** | `flatten` / `unflatten` (`gron`-style), `codegen` (`rust`/`typescript`/`go`/`python`/`sql`), `template` (Mustache/Handlebars + `--watch`), `explore` (REPL or `--features tui`) |

---

## Highlights & Quick Examples

- **Implicit stdin & magic-byte sniffing**: pipe any format without `-` or `-f`.
- **Workspace config**: auto-loads `.babbel.toml` for default formatting options and `[[schemas]]` glob validation rules.
- **Color & diagnostics**: `--color <auto|always|never>` (respects `NO_COLOR`) with caret error snippets.

```bash
# Convert Terraform HCL to YAML
babbel convert main.tf -t yaml -o main.yaml

# Query & transform via implicit stdin with raw output
cat users.yaml | babbel query --transform '.users | select(.active) | map(.name)' -r

# Cross-format relational join (Parquet ⋈ CSV -> Markdown table)
babbel join orders.parquet users.csv --on user_id --how left -t table

# Gron-style flatten -> grep -> unflatten to TOML
babbel flatten config.yaml | grep port | babbel unflatten -t toml

# Generate typed Rust/TypeScript/Go/Python/SQL definitions
babbel codegen events.parquet --lang typescript --name EventRow

# Redact secrets & PII before sharing configs
babbel redact prod.yaml --secrets --mode mask -o prod.safe.yaml

# Multi-schema validation with SARIF output for GitHub Code Scanning
babbel validate order.xml -s order.xsd --output-format sarif

# Interactive terminal explorer (full-screen ratatui TUI when built with --features tui)
babbel explore config.yaml
```

For full option references, see [docs/CLI_GUIDE.md](../../docs/CLI_GUIDE.md), [docs/TRANSFORM_AND_TEMPLATE_GUIDE.md](../../docs/TRANSFORM_AND_TEMPLATE_GUIDE.md), and [docs/INTERACTIVE_EXPLORER_TUI_GUIDE.md](../../docs/INTERACTIVE_EXPLORER_TUI_GUIDE.md).
