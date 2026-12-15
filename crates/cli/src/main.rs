//! # Babbel CLI
//!
//! Universal, best-in-class polyglot command-line toolkit for multi-format serialization,
//! RFC 9535 JSONPath querying & transformations, structural AST diffing, RFC 6902/7396 patching,
//! schema validation (JSON/SARIF), formatting, flattening, tabular viewing, typed codegen,
//! and PII/secret redaction across 18 formats.

mod extra_commands;
mod io;
mod render;

use std::fs;
use std::io::IsTerminal;
use std::process;

#[cfg(feature = "completions")]
use clap::CommandFactory;
use clap::{Args, Parser, Subcommand, ValueEnum};
#[cfg(feature = "completions")]
use clap_complete::{Shell, generate};

use babbel::FormatEmitter;
use babbel::core::io::Buffer;
use babbel::core::{
    CompiledSchema, FormatOptions, Patch, Value, apply_merge_patch, diff, diff_merge_patch,
    format_unified_diff, infer_schema, jsonpath_query, transform,
};

use extra_commands::{
    CodegenLang, RedactMode, delete_value_at_path, flatten_value, generate_code, redact_value,
    unflatten_lines,
};
use io::{
    CliError, detect_engine, parse_documents, parse_value, read_input, registry, write_output,
};
use render::{ColorMode, TableStyle, colorize_unified_diff, format_raw_value, render_table};

#[derive(Parser, Debug)]
#[command(
    name = "babbel",
    about = "Universal Polyglot Serialization & Document Toolkit",
    version,
    long_about = "Universal command-line utility for multi-format conversion, RFC 9535 JSONPath querying, pipelines, structural diffing, patching, schema validation, formatting, gron-style flattening, tabular rendering, typed codegen, and PII redaction across 18 formats."
)]
struct Cli {
    /// Colorize terminal output (auto, always, never; respects NO_COLOR)
    #[arg(long = "color", global = true, value_enum, default_value_t = ColorMode::Auto)]
    color: ColorMode,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Convert documents between any of the 18 supported formats
    Convert(ConvertArgs),

    /// Query and transform documents using RFC 9535 JSONPath & jq-style pipelines
    Query(QueryArgs),

    /// Compute structural diff (unified, RFC 6902 patch, or RFC 7396 merge)
    Diff(DiffArgs),

    /// Apply an RFC 6902 or RFC 7396 patch to a document
    Patch(PatchArgs),

    /// Validate one or more documents against a JSON Schema (text, JSON, or SARIF output)
    Validate(ValidateArgs),

    /// Format and pretty-print one or more documents (supports --check and --sort-keys)
    Fmt(FmtArgs),

    /// Inspect format, structure, size, keys, and depth of a document
    Inspect(InspectArgs),

    /// Set key or path values in documents (supports --string, --env, and @file)
    Set(SetArgs),

    /// Delete keys or array elements by path from a document
    Del(DelArgs),

    /// Sequentially merge multiple documents using RFC 7396 Merge Patch
    Merge(MergeArgs),

    /// Generate JSON Schema Draft 2020-12 from document structure
    Schema(SchemaArgs),

    /// Flatten any document into greppable `path = value` lines (gron-style)
    Flatten(FlattenArgs),

    /// Reconstruct a structured document from flattened `path = value` lines
    Unflatten(UnflattenArgs),

    /// Render tabular data (Parquet, Avro, CSV, TSV, JSONL, JSON) as a formatted table
    Table(TableArgs),

    /// Generate strongly-typed models (Rust, TypeScript, Go, Python, SQL DDL) from any format
    Codegen(CodegenArgs),

    /// Redact/anonymize PII and secrets (mask, hash, or drop) across any format
    Redact(RedactArgs),

    /// Generate shell autocompletions (bash, zsh, fish, powershell, elvish)
    #[cfg(feature = "completions")]
    Completions(CompletionsArgs),
}

#[derive(Args, Debug)]
struct ConvertArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format (auto-detected from extension or content if omitted)
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target format (e.g. json, yaml, toml, xml, cbor, msgpack, bson, ron, kdl, parquet, hcl, avro, csv)
    #[arg(short = 't', long = "to")]
    to: String,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Pretty-print formatted output (default: true for text formats)
    #[arg(long = "pretty", default_value_t = true, conflicts_with = "compact")]
    pretty: bool,

    /// Emit compact output without indentation
    #[arg(short = 'c', long = "compact")]
    compact: bool,

    /// Recursively sort all object keys for deterministic output
    #[arg(short = 'S', long = "sort-keys")]
    sort_keys: bool,

    /// Parse multi-document streams (YAML ---, JSONL, CBOR sequences) into an array
    #[arg(long = "all-docs")]
    all_docs: bool,

    /// Select a specific 0-based document from a multi-document stream
    #[arg(long = "doc")]
    doc: Option<usize>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(Args, Debug)]
struct QueryArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// RFC 9535 JSONPath query expression (e.g. '$.store.book[*].title')
    #[arg(short = 'q', long = "query", default_value = "$")]
    query: String,

    /// Input document format (inferred from extension or content if omitted)
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Transform pipeline expression (e.g. 'map(.name) | sort | unique | join(", ")')
    #[arg(long = "transform")]
    transform: Option<String>,

    /// Target output format (default: json)
    #[arg(short = 't', long = "to", default_value = "json")]
    to: String,

    /// Return only the first matching element instead of an array
    #[arg(long = "first")]
    first: bool,

    /// Raw output: print strings unquoted and arrays newline-separated (jq -r)
    #[arg(short = 'r', long = "raw-output")]
    raw_output: bool,

    /// Exit with status 1 if output is null, false, or empty array (jq -e)
    #[arg(short = 'e', long = "exit-status")]
    exit_status: bool,

    /// Compact output without pretty-printing (jq -c)
    #[arg(short = 'c', long = "compact")]
    compact: bool,

    /// Sort all object keys recursively (jq -S)
    #[arg(short = 'S', long = "sort-keys")]
    sort_keys: bool,

    /// Do not read input; start with `null` (jq -n)
    #[arg(short = 'n', long = "null-input")]
    null_input: bool,

    /// Slurp multi-document streams (YAML ---, JSONL) into a single array (jq -s)
    #[arg(short = 's', long = "slurp")]
    slurp: bool,

    /// Select a specific 0-based document from a multi-document stream
    #[arg(long = "doc")]
    doc: Option<usize>,

    /// Bind string variables into query/transform (`--arg key=value`, referenced as `$key`)
    #[arg(long = "arg")]
    args: Vec<String>,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum DiffFormat {
    Patch,
    Merge,
    Unified,
}

#[derive(Args, Debug)]
struct DiffArgs {
    /// Original document file path (use '-' for stdin)
    file1: String,

    /// Target document file path
    file2: String,

    /// Diff representation: patch (RFC 6902), merge (RFC 7396), or unified (human-readable)
    #[arg(long = "format", value_enum, default_value_t = DiffFormat::Patch)]
    format: DiffFormat,

    /// Shortcut for '--format merge' (RFC 7396 JSON Merge Patch)
    #[arg(long = "merge")]
    merge: bool,

    /// Shortcut for '--format unified' (colored human-readable diff)
    #[arg(short = 'u', long = "unified")]
    unified: bool,

    /// Exit with status 1 if documents differ, 0 if identical (CI-friendly)
    #[arg(short = 'e', long = "exit-code")]
    exit_code: bool,

    /// Ignore object key order (always ignored structurally) and sort arrays before diffing
    #[arg(long = "ignore-order")]
    ignore_order: bool,

    /// Exclude one or more paths before comparing (e.g. '--ignore-path metadata.uid')
    #[arg(long = "ignore-path")]
    ignore_paths: Vec<String>,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(Args, Debug)]
struct PatchArgs {
    /// Path to target document (omit or use '-' for stdin)
    input: Option<String>,

    /// Path to RFC 6902 or RFC 7396 patch file
    #[arg(short = 'p', long = "patch")]
    patch: String,

    /// Force RFC 7396 Merge Patch semantics
    #[arg(long = "merge")]
    merge: bool,

    /// Overwrite input file in-place
    #[arg(short = 'i', long = "in-place")]
    in_place: bool,

    /// Verify patch applies cleanly without writing output
    #[arg(long = "dry-run")]
    dry_run: bool,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
enum ValidateOutputFormat {
    #[default]
    Text,
    Json,
    Sarif,
}

#[derive(Args, Debug)]
struct ValidateArgs {
    /// Path(s) to document(s) to validate (use '-' for stdin)
    #[arg(required = true, num_args = 1..)]
    inputs: Vec<String>,

    /// Path to JSON Schema file
    #[arg(short = 's', long = "schema")]
    schema: String,

    /// Validation report format (text, json, sarif)
    #[arg(long = "output-format", value_enum, default_value_t = ValidateOutputFormat::Text)]
    output_format: ValidateOutputFormat,
}

#[derive(Args, Debug)]
struct FmtArgs {
    /// Path(s) to input file(s) (omit or use '-' for stdin)
    inputs: Vec<String>,

    /// Source format (for stdin or extensionless files)
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,

    /// Sort all object keys recursively
    #[arg(short = 'S', long = "sort-keys")]
    sort_keys: bool,

    /// Check if files are already formatted (exits 1 if changes needed)
    #[arg(long = "check")]
    check: bool,

    /// Overwrite input file(s) in-place
    #[arg(short = 'i', long = "in-place")]
    in_place: bool,

    /// Output file path (defaults to stdout, single input only)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(Args, Debug)]
struct InspectArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,
}

#[cfg(feature = "completions")]
#[derive(Args, Debug)]
struct CompletionsArgs {
    /// Target shell to generate completions for
    shell: Shell,
}

#[derive(Args, Debug)]
struct SetArgs {
    /// Path to input file (use '-' for stdin)
    input: String,

    /// Key-value assignment pairs (e.g. 'foo.bar=123', 'cfg=@other.yaml', 'port=$PORT')
    #[arg(required = true, num_args = 1..)]
    assignments: Vec<String>,

    /// Force all assignment values to be stored as strings (disable numeric/bool inference)
    #[arg(long = "string")]
    force_string: bool,

    /// Expand `$ENV_VAR` references in assignment values
    #[arg(long = "env")]
    expand_env: bool,

    /// Source format (auto-detected from file extension or content if omitted)
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target format (auto-detected from input format if omitted)
    #[arg(short = 't', long = "to")]
    to: Option<String>,

    /// Overwrite input file in-place
    #[arg(short = 'i', long = "in-place")]
    in_place: bool,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(Args, Debug)]
struct DelArgs {
    /// Path to input file (use '-' for stdin)
    input: String,

    /// One or more dot/bracket paths to delete (e.g. 'server.debug', 'tags[0]')
    #[arg(required = true, num_args = 1..)]
    paths: Vec<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target format override
    #[arg(short = 't', long = "to")]
    to: Option<String>,

    /// Overwrite input file in-place
    #[arg(short = 'i', long = "in-place")]
    in_place: bool,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(Args, Debug)]
struct MergeArgs {
    /// Paths to input files to merge sequentially (left-to-right)
    #[arg(required = true, num_args = 1..)]
    inputs: Vec<String>,

    /// Output target format (defaults to format of first input file)
    #[arg(short = 't', long = "to")]
    to: Option<String>,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Emit compact output without indentation
    #[arg(short = 'c', long = "compact")]
    compact: bool,

    /// Sort all object keys recursively
    #[arg(short = 'S', long = "sort-keys")]
    sort_keys: bool,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(Args, Debug)]
struct SchemaArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Input document format (inferred from extension or content if omitted)
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target schema output format (default: json)
    #[arg(short = 't', long = "to", default_value = "json")]
    to: String,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

#[derive(Args, Debug)]
struct FlattenArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Root prefix (default: '$'; pass '--no-root' for bare paths)
    #[arg(long = "root", default_value = "$")]
    root: String,

    /// Omit root prefix (e.g. `server.port = 8080`)
    #[arg(long = "no-root")]
    no_root: bool,

    /// Sort keys before flattening
    #[arg(short = 'S', long = "sort-keys")]
    sort_keys: bool,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(Args, Debug)]
struct UnflattenArgs {
    /// Path to flattened input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Target output format (default: json)
    #[arg(short = 't', long = "to", default_value = "json")]
    to: String,

    /// Emit compact output
    #[arg(short = 'c', long = "compact")]
    compact: bool,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(Args, Debug)]
struct TableArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Optional JSONPath to select the array to display (e.g. '$.users')
    #[arg(short = 'q', long = "query")]
    query: Option<String>,

    /// Table border style (unicode, ascii, markdown, plain)
    #[arg(long = "style", value_enum, default_value_t = TableStyle::Unicode)]
    style: TableStyle,

    /// Comma-separated list of columns to display
    #[arg(long = "columns")]
    columns: Option<String>,

    /// Maximum rows to display
    #[arg(long = "limit")]
    limit: Option<usize>,

    /// Number of leading rows to skip
    #[arg(long = "offset", default_value_t = 0)]
    offset: usize,

    /// Sort by column name (append ':desc' for descending)
    #[arg(long = "sort")]
    sort: Option<String>,

    /// Truncate cell values longer than N characters (0 = no truncation)
    #[arg(long = "max-width", default_value_t = 48)]
    max_width: usize,
}

#[derive(Args, Debug)]
struct CodegenArgs {
    /// Path to sample input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target language (rust, typescript, go, python, sql)
    #[arg(short = 'l', long = "lang", value_enum)]
    lang: CodegenLang,

    /// Root type / table name (default: Root)
    #[arg(long = "name", default_value = "Root")]
    name: String,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
}

#[derive(Args, Debug)]
struct RedactArgs {
    /// Path to input file (omit or use '-' for stdin)
    input: Option<String>,

    /// Source format override
    #[arg(short = 'f', long = "from")]
    from: Option<String>,

    /// Target output format (defaults to input format)
    #[arg(short = 't', long = "to")]
    to: Option<String>,

    /// Comma-separated key names to redact (case-insensitive)
    #[arg(long = "keys")]
    keys: Option<String>,

    /// Enable built-in PII & secrets preset (passwords, tokens, JWTs, AWS/GitHub keys, emails)
    #[arg(long = "secrets")]
    secrets: bool,

    /// Redaction strategy (mask, hash, drop)
    #[arg(long = "mode", value_enum, default_value_t = RedactMode::Mask)]
    mode: RedactMode,

    /// Replacement text when --mode mask is used
    #[arg(long = "mask", default_value = "***REDACTED***")]
    mask: String,

    /// Overwrite input file in-place
    #[arg(short = 'i', long = "in-place")]
    in_place: bool,

    /// Output file path (defaults to stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    /// Indentation spaces (default: 2)
    #[arg(long = "indent", default_value_t = 2)]
    indent: usize,
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        match err {
            CliError::Usage(msg) => {
                eprintln!("error: {}", msg);
                process::exit(1);
            }
            CliError::Io(msg) | CliError::Format(msg) => {
                eprintln!("error: {}", msg);
                process::exit(2);
            }
            CliError::ExitCode(code) => {
                process::exit(code);
            }
        }
    }
}

fn run(cli: Cli) -> Result<(), CliError> {
    let color = cli.color;
    match cli.command {
        Commands::Convert(args) => cmd_convert(args, color),
        Commands::Query(args) => cmd_query(args, color),
        Commands::Diff(args) => cmd_diff(args, color),
        Commands::Patch(args) => cmd_patch(args, color),
        Commands::Validate(args) => cmd_validate(args),
        Commands::Fmt(args) => cmd_fmt(args, color),
        Commands::Inspect(args) => cmd_inspect(args),
        Commands::Set(args) => cmd_set(args, color),
        Commands::Del(args) => cmd_del(args, color),
        Commands::Merge(args) => cmd_merge(args, color),
        Commands::Schema(args) => cmd_schema(args, color),
        Commands::Flatten(args) => cmd_flatten(args, color),
        Commands::Unflatten(args) => cmd_unflatten(args, color),
        Commands::Table(args) => cmd_table(args),
        Commands::Codegen(args) => cmd_codegen(args),
        Commands::Redact(args) => cmd_redact(args, color),
        #[cfg(feature = "completions")]
        Commands::Completions(args) => cmd_completions(args),
    }
}

fn cmd_convert(args: ConvertArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let src_engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let dst_engine = detect_engine(Some(&args.to), None, None)?;

    let mut val = if args.all_docs {
        Value::Array(parse_documents(src_engine.as_ref(), &input_bytes, &label)?)
    } else if let Some(idx) = args.doc {
        let mut docs = parse_documents(src_engine.as_ref(), &input_bytes, &label)?;
        if idx >= docs.len() {
            return Err(CliError::Usage(format!(
                "document index {} out of range (found {} documents)",
                idx,
                docs.len()
            )));
        }
        docs.swap_remove(idx)
    } else {
        parse_value(src_engine.as_ref(), &input_bytes, &label)?
    };

    if args.sort_keys {
        val.sort_keys_recursive();
    }

    let mut dest = Buffer::new();
    let pretty = if args.compact { false } else { args.pretty };
    let options = if pretty {
        FormatOptions::pretty().with_indent(args.indent)
    } else {
        FormatOptions::compact()
    };
    dst_engine
        .serialize(&val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to serialize output: {}", e)))?;

    write_output(
        &dest.into_vec(),
        args.output.as_deref(),
        dst_engine.is_binary(),
        Some(dst_engine.format_id()),
        color,
    )
}

fn substitute_vars(expr: &str, vars: &[(String, String)]) -> String {
    let mut out = expr.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${}", k), v);
    }
    out
}

fn cmd_query(args: QueryArgs, color: ColorMode) -> Result<(), CliError> {
    let mut vars = Vec::new();
    for kv in &args.args {
        let (k, v) = kv.split_once('=').ok_or_else(|| {
            CliError::Usage(format!("invalid --arg '{}': expected key=value", kv))
        })?;
        vars.push((k.trim().to_string(), v.to_string()));
    }

    let val = if args.null_input {
        Value::Null
    } else {
        let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
        let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
        if args.slurp {
            Value::Array(parse_documents(engine.as_ref(), &input_bytes, &label)?)
        } else if let Some(idx) = args.doc {
            let mut docs = parse_documents(engine.as_ref(), &input_bytes, &label)?;
            if idx >= docs.len() {
                return Err(CliError::Usage(format!(
                    "document index {} out of range (found {} documents)",
                    idx,
                    docs.len()
                )));
            }
            docs.swap_remove(idx)
        } else {
            parse_value(engine.as_ref(), &input_bytes, &label)?
        }
    };

    let query_expr = substitute_vars(&args.query, &vars);
    let mut output_val = if query_expr.trim() == "$" || query_expr.trim().is_empty() {
        val
    } else {
        let results = jsonpath_query(&val, &query_expr)
            .map_err(|e| CliError::Format(format!("query evaluation error: {}", e)))?;
        if args.first {
            results.into_iter().next().cloned().unwrap_or(Value::Null)
        } else {
            Value::Array(results.into_iter().cloned().collect())
        }
    };

    if let Some(ref expr) = args.transform {
        let substituted = substitute_vars(expr, &vars);
        output_val = transform(&output_val, &substituted)
            .map_err(|e| CliError::Format(format!("transform error: {}", e)))?;
    }

    if args.sort_keys {
        output_val.sort_keys_recursive();
    }

    let is_falsy = match &output_val {
        Value::Null => true,
        Value::Bool(false) => true,
        Value::Array(a) if a.is_empty() => true,
        _ => false,
    };

    if args.raw_output {
        let raw = format_raw_value(&output_val);
        write_output(
            raw.as_bytes(),
            args.output.as_deref(),
            false,
            None,
            ColorMode::Never,
        )?;
    } else {
        let dst_engine = detect_engine(Some(&args.to), None, None)?;
        let mut dest = Buffer::new();
        let options = if args.compact {
            FormatOptions::compact()
        } else {
            FormatOptions::pretty().with_indent(args.indent)
        };
        dst_engine
            .serialize(&output_val, &mut dest, &options)
            .map_err(|e| CliError::Format(format!("failed to format query output: {}", e)))?;
        write_output(
            &dest.into_vec(),
            args.output.as_deref(),
            dst_engine.is_binary(),
            Some(dst_engine.format_id()),
            color,
        )?;
    }

    if args.exit_status && is_falsy {
        return Err(CliError::ExitCode(1));
    }
    Ok(())
}

fn parse_literal_value(s: &str, force_string: bool, expand_env: bool) -> Result<Value, CliError> {
    let trimmed = s.trim();
    if let Some(file_path) = trimmed.strip_prefix('@') {
        if !force_string && !file_path.is_empty() {
            let (bytes, ext, label) = read_input(Some(file_path))?;
            let eng = detect_engine(None, ext.as_deref(), Some(&bytes))?;
            return parse_value(eng.as_ref(), &bytes, &label);
        }
    }
    let resolved = if expand_env {
        if let Some(var_name) = trimmed.strip_prefix('$') {
            std::env::var(var_name).unwrap_or_default()
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    if force_string {
        return Ok(Value::String(resolved));
    }

    let t = resolved.trim();
    if t == "null" {
        Ok(Value::Null)
    } else if t == "true" {
        Ok(Value::Bool(true))
    } else if t == "false" {
        Ok(Value::Bool(false))
    } else if let Ok(i) = t.parse::<i128>() {
        Ok(Value::Integer(i))
    } else if let Ok(f) = t.parse::<f64>() {
        Ok(Value::Float(f))
    } else if (t.starts_with('{') && t.ends_with('}'))
        || (t.starts_with('[') && t.ends_with(']'))
        || (t.starts_with('"') && t.ends_with('"'))
    {
        if let Some(json_engine) = registry().get("json") {
            if let Ok(v) = json_engine.parse_str(t) {
                return Ok(v);
            }
        }
        Ok(Value::String(resolved))
    } else {
        Ok(Value::String(resolved))
    }
}

pub(crate) fn set_value_at_path(
    val: &mut Value,
    path: &str,
    new_val: Value,
) -> Result<(), CliError> {
    let clean = path.trim_start_matches('$').trim_start_matches('.');
    let parts: Vec<&str> = clean.split('.').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        *val = new_val;
        return Ok(());
    }

    let mut current = val;
    for (i, part) in parts.iter().enumerate() {
        let is_last = i == parts.len() - 1;
        if let Some(bracket_idx) = part.find('[') {
            if !part.ends_with(']') {
                return Err(CliError::Usage(format!("invalid path segment '{}'", part)));
            }
            let field_name = &part[..bracket_idx];
            let idx_str = &part[bracket_idx + 1..part.len() - 1];
            let idx: usize = idx_str.parse().map_err(|_| {
                CliError::Usage(format!(
                    "invalid array index '{}' in path '{}'",
                    idx_str, part
                ))
            })?;

            if !field_name.is_empty() {
                if !matches!(current, Value::Object(_)) {
                    *current = Value::Object(Vec::new());
                }
                if let Value::Object(entries) = current {
                    let pos = entries.iter().position(|(k, _)| k == field_name);
                    let idx_entry = match pos {
                        Some(p) => p,
                        None => {
                            entries.push((field_name.to_string(), Value::Array(Vec::new())));
                            entries.len() - 1
                        }
                    };
                    current = &mut entries[idx_entry].1;
                }
            }

            if !matches!(current, Value::Array(_)) {
                *current = Value::Array(Vec::new());
            }

            if let Value::Array(items) = current {
                while items.len() <= idx {
                    items.push(Value::Null);
                }
                if is_last {
                    items[idx] = new_val;
                    return Ok(());
                } else {
                    current = &mut items[idx];
                }
            }
        } else if is_last {
            if !matches!(current, Value::Object(_)) {
                *current = Value::Object(Vec::new());
            }
            if let Value::Object(entries) = current {
                if let Some((_, v)) = entries.iter_mut().find(|(k, _)| k == *part) {
                    *v = new_val;
                } else {
                    entries.push((part.to_string(), new_val));
                }
            }
            return Ok(());
        } else {
            if !matches!(current, Value::Object(_)) {
                *current = Value::Object(Vec::new());
            }
            if let Value::Object(entries) = current {
                let pos = entries.iter().position(|(k, _)| k == *part);
                let entry_idx = match pos {
                    Some(p) => p,
                    None => {
                        entries.push((part.to_string(), Value::Object(Vec::new())));
                        entries.len() - 1
                    }
                };
                current = &mut entries[entry_idx].1;
            }
        }
    }
    Ok(())
}

fn cmd_set(args: SetArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(Some(&args.input))?;
    let src_engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let mut val = parse_value(src_engine.as_ref(), &input_bytes, &label)?;

    for assignment in &args.assignments {
        let (path, value_str) = assignment.split_once('=').ok_or_else(|| {
            CliError::Usage(format!(
                "invalid assignment '{}': expected format <path>=<value>",
                assignment
            ))
        })?;
        let parsed_val = parse_literal_value(value_str, args.force_string, args.expand_env)?;
        set_value_at_path(&mut val, path.trim(), parsed_val)?;
    }

    let dst_engine = if let Some(target_fmt) = &args.to {
        detect_engine(Some(target_fmt), None, None)?
    } else {
        src_engine
    };

    let mut dest = Buffer::new();
    let options = FormatOptions::pretty().with_indent(args.indent);
    dst_engine
        .serialize(&val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to format output: {}", e)))?;
    let out_bytes = dest.into_vec();

    if args.in_place && args.input != "-" {
        fs::write(&args.input, &out_bytes).map_err(|e| {
            CliError::Io(format!(
                "failed to write in-place to '{}': {}",
                args.input, e
            ))
        })?;
        println!("Updated '{}'", args.input);
        Ok(())
    } else {
        write_output(
            &out_bytes,
            args.output.as_deref(),
            dst_engine.is_binary(),
            Some(dst_engine.format_id()),
            color,
        )
    }
}

fn cmd_del(args: DelArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(Some(&args.input))?;
    let src_engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let mut val = parse_value(src_engine.as_ref(), &input_bytes, &label)?;

    for path in &args.paths {
        delete_value_at_path(&mut val, path)?;
    }

    let dst_engine = if let Some(target_fmt) = &args.to {
        detect_engine(Some(target_fmt), None, None)?
    } else {
        src_engine
    };

    let mut dest = Buffer::new();
    let options = FormatOptions::pretty().with_indent(args.indent);
    dst_engine
        .serialize(&val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to format output: {}", e)))?;
    let out_bytes = dest.into_vec();

    if args.in_place && args.input != "-" {
        fs::write(&args.input, &out_bytes).map_err(|e| {
            CliError::Io(format!(
                "failed to write in-place to '{}': {}",
                args.input, e
            ))
        })?;
        println!("Updated '{}'", args.input);
        Ok(())
    } else {
        write_output(
            &out_bytes,
            args.output.as_deref(),
            dst_engine.is_binary(),
            Some(dst_engine.format_id()),
            color,
        )
    }
}

fn cmd_merge(args: MergeArgs, color: ColorMode) -> Result<(), CliError> {
    let (first_bytes, first_ext, first_label) = read_input(Some(&args.inputs[0]))?;
    let first_engine = detect_engine(None, first_ext.as_deref(), Some(&first_bytes))?;
    let mut base_val = parse_value(first_engine.as_ref(), &first_bytes, &first_label)?;

    for input_path in &args.inputs[1..] {
        let (bytes, ext, label) = read_input(Some(input_path))?;
        let engine = detect_engine(None, ext.as_deref(), Some(&bytes))?;
        let next_val = parse_value(engine.as_ref(), &bytes, &label)?;
        apply_merge_patch(&mut base_val, &next_val);
    }

    if args.sort_keys {
        base_val.sort_keys_recursive();
    }

    let dst_engine = if let Some(target_fmt) = &args.to {
        detect_engine(Some(target_fmt), None, None)?
    } else {
        first_engine
    };

    let mut dest = Buffer::new();
    let options = if !args.compact {
        FormatOptions::pretty().with_indent(args.indent)
    } else {
        FormatOptions::compact()
    };
    dst_engine
        .serialize(&base_val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to serialize merged document: {}", e)))?;

    write_output(
        &dest.into_vec(),
        args.output.as_deref(),
        dst_engine.is_binary(),
        Some(dst_engine.format_id()),
        color,
    )
}

fn cmd_schema(args: SchemaArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let src_engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let val = parse_value(src_engine.as_ref(), &input_bytes, &label)?;

    let schema_val = infer_schema(&val);
    let dst_engine = detect_engine(Some(&args.to), None, None)?;

    let mut dest = Buffer::new();
    let options = FormatOptions::pretty().with_indent(args.indent);
    dst_engine
        .serialize(&schema_val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to format schema: {}", e)))?;

    write_output(
        &dest.into_vec(),
        args.output.as_deref(),
        dst_engine.is_binary(),
        Some(dst_engine.format_id()),
        color,
    )
}

fn sort_arrays_recursive(val: &mut Value) {
    match val {
        Value::Array(items) => {
            for item in items.iter_mut() {
                sort_arrays_recursive(item);
            }
            items.sort_by(|a, b| {
                let mut ba = Buffer::new();
                let mut bb = Buffer::new();
                a.serialize_json(&mut ba);
                b.serialize_json(&mut bb);
                ba.to_string().cmp(&bb.to_string())
            });
        }
        Value::Object(entries) => {
            for (_, v) in entries.iter_mut() {
                sort_arrays_recursive(v);
            }
        }
        _ => {}
    }
}

fn cmd_diff(args: DiffArgs, color: ColorMode) -> Result<(), CliError> {
    let (bytes1, ext1, label1) = read_input(Some(&args.file1))?;
    let (bytes2, ext2, label2) = read_input(Some(&args.file2))?;

    let engine1 = detect_engine(None, ext1.as_deref(), Some(&bytes1))?;
    let engine2 = detect_engine(None, ext2.as_deref(), Some(&bytes2))?;

    let mut val1 = parse_value(engine1.as_ref(), &bytes1, &label1)?;
    let mut val2 = parse_value(engine2.as_ref(), &bytes2, &label2)?;

    for path in &args.ignore_paths {
        delete_value_at_path(&mut val1, path)?;
        delete_value_at_path(&mut val2, path)?;
    }
    if args.ignore_order {
        val1.sort_keys_recursive();
        val2.sort_keys_recursive();
        sort_arrays_recursive(&mut val1);
        sort_arrays_recursive(&mut val2);
    }

    let has_diff = val1 != val2;

    if args.unified || args.format == DiffFormat::Unified {
        let unified = format_unified_diff(&val1, &val2);
        let rendered = colorize_unified_diff(
            &unified,
            args.output.is_none() && color.should_color_stdout(),
        );
        write_output(
            rendered.as_bytes(),
            args.output.as_deref(),
            false,
            None,
            ColorMode::Never,
        )?;
    } else {
        let json_engine = registry()
            .get("json")
            .ok_or_else(|| CliError::Format("json engine missing".to_string()))?;
        let mut dest = Buffer::new();

        let is_merge = args.merge || args.format == DiffFormat::Merge;
        if is_merge {
            let merge_patch = diff_merge_patch(&val1, &val2);
            json_engine
                .emit_pretty(&merge_patch, &mut dest, 2)
                .map_err(|e| CliError::Format(format!("serialization error: {}", e)))?;
        } else {
            let patch = diff(&val1, &val2);
            let patch_val = patch.to_value();
            json_engine
                .emit_pretty(&patch_val, &mut dest, 2)
                .map_err(|e| CliError::Format(format!("serialization error: {}", e)))?;
        }

        write_output(
            &dest.into_vec(),
            args.output.as_deref(),
            false,
            Some("json"),
            color,
        )?;
    }

    if args.exit_code && has_diff {
        return Err(CliError::ExitCode(1));
    }
    Ok(())
}

fn cmd_patch(args: PatchArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let (patch_bytes, patch_ext, patch_label) = read_input(Some(&args.patch))?;

    let engine = detect_engine(None, ext.as_deref(), Some(&input_bytes))?;
    let patch_engine = detect_engine(None, patch_ext.as_deref(), Some(&patch_bytes))?;

    let mut target_val = parse_value(engine.as_ref(), &input_bytes, &label)?;
    let patch_val = parse_value(patch_engine.as_ref(), &patch_bytes, &patch_label)?;

    if args.merge {
        apply_merge_patch(&mut target_val, &patch_val);
    } else if let Ok(patch) = Patch::from_value(&patch_val) {
        patch
            .apply_inplace(&mut target_val)
            .map_err(|e| CliError::Format(format!("failed to apply patch: {}", e)))?;
    } else {
        apply_merge_patch(&mut target_val, &patch_val);
    }

    if args.dry_run {
        println!("OK: patch '{}' applies cleanly to '{}'", args.patch, label);
        return Ok(());
    }

    let mut dest = Buffer::new();
    engine
        .emit_pretty(&target_val, &mut dest, 2)
        .map_err(|e| CliError::Format(format!("serialization error: {}", e)))?;
    let out_bytes = dest.into_vec();

    if args.in_place && label != "-" {
        fs::write(&label, &out_bytes)
            .map_err(|e| CliError::Io(format!("failed to write in-place to '{}': {}", label, e)))?;
        println!("Patched '{}'", label);
        Ok(())
    } else {
        write_output(
            &out_bytes,
            args.output.as_deref(),
            engine.is_binary(),
            Some(engine.format_id()),
            color,
        )
    }
}

fn cmd_validate(args: ValidateArgs) -> Result<(), CliError> {
    let (schema_bytes, s_ext, s_label) = read_input(Some(&args.schema))?;
    let schema_engine = detect_engine(None, s_ext.as_deref(), Some(&schema_bytes))?;
    let schema_val = parse_value(schema_engine.as_ref(), &schema_bytes, &s_label)?;
    let compiled = CompiledSchema::compile(&schema_val)
        .map_err(|e| CliError::Format(format!("failed to compile schema: {}", e)))?;

    let mut all_valid = true;
    let mut json_reports: Vec<Value> = Vec::new();
    let mut sarif_results: Vec<Value> = Vec::new();

    for input_path in &args.inputs {
        let (input_bytes, ext, label) = read_input(Some(input_path))?;
        let engine = detect_engine(None, ext.as_deref(), Some(&input_bytes))?;
        let val = parse_value(engine.as_ref(), &input_bytes, &label)?;

        match compiled.validate(&val) {
            Ok(()) => match args.output_format {
                ValidateOutputFormat::Text => {
                    println!("VALID: '{}' conforms to schema '{}'", label, args.schema);
                }
                ValidateOutputFormat::Json => {
                    json_reports.push(Value::Object(vec![
                        ("file".into(), Value::String(label)),
                        ("valid".into(), Value::Bool(true)),
                        ("errors".into(), Value::Array(Vec::new())),
                    ]));
                }
                ValidateOutputFormat::Sarif => {}
            },
            Err(errors) => {
                all_valid = false;
                match args.output_format {
                    ValidateOutputFormat::Text => {
                        eprintln!(
                            "INVALID: '{}' violates schema ({} errors):",
                            label,
                            errors.len()
                        );
                        for err in errors {
                            eprintln!(
                                "  - [{}] at '{}': {}",
                                err.keyword, err.pointer, err.message
                            );
                        }
                    }
                    ValidateOutputFormat::Json => {
                        let errs: Vec<Value> = errors
                            .into_iter()
                            .map(|err| {
                                Value::Object(vec![
                                    ("keyword".into(), Value::String(err.keyword.to_string())),
                                    ("pointer".into(), Value::String(err.pointer)),
                                    ("message".into(), Value::String(err.message)),
                                ])
                            })
                            .collect();
                        json_reports.push(Value::Object(vec![
                            ("file".into(), Value::String(label)),
                            ("valid".into(), Value::Bool(false)),
                            ("errors".into(), Value::Array(errs)),
                        ]));
                    }
                    ValidateOutputFormat::Sarif => {
                        for err in errors {
                            sarif_results.push(Value::Object(vec![
                                (
                                    "ruleId".into(),
                                    Value::String(format!("schema/{}", err.keyword)),
                                ),
                                ("level".into(), Value::String("error".into())),
                                (
                                    "message".into(),
                                    Value::Object(vec![(
                                        "text".into(),
                                        Value::String(format!(
                                            "at '{}': {}",
                                            err.pointer, err.message
                                        )),
                                    )]),
                                ),
                                (
                                    "locations".into(),
                                    Value::Array(vec![Value::Object(vec![(
                                        "physicalLocation".into(),
                                        Value::Object(vec![(
                                            "artifactLocation".into(),
                                            Value::Object(vec![(
                                                "uri".into(),
                                                Value::String(label.clone()),
                                            )]),
                                        )]),
                                    )])]),
                                ),
                            ]));
                        }
                    }
                }
            }
        }
    }

    match args.output_format {
        ValidateOutputFormat::Json => {
            let report = if json_reports.len() == 1 {
                json_reports.remove(0)
            } else {
                Value::Array(json_reports)
            };
            let mut dest = Buffer::new();
            babbel::core::JsonEmitter.emit_pretty_to_dest(&report, &mut dest, 2, 0);
            println!("{}", dest.to_string());
        }
        ValidateOutputFormat::Sarif => {
            let sarif = Value::Object(vec![
                ("version".into(), Value::String("2.1.0".into())),
                (
                    "runs".into(),
                    Value::Array(vec![Value::Object(vec![
                        (
                            "tool".into(),
                            Value::Object(vec![(
                                "driver".into(),
                                Value::Object(vec![
                                    ("name".into(), Value::String("babbel".into())),
                                    (
                                        "version".into(),
                                        Value::String(env!("CARGO_PKG_VERSION").into()),
                                    ),
                                ]),
                            )]),
                        ),
                        ("results".into(), Value::Array(sarif_results)),
                    ])]),
                ),
            ]);
            let mut dest = Buffer::new();
            babbel::core::JsonEmitter.emit_pretty_to_dest(&sarif, &mut dest, 2, 0);
            println!("{}", dest.to_string());
        }
        ValidateOutputFormat::Text => {}
    }

    if !all_valid {
        return Err(CliError::ExitCode(3));
    }
    Ok(())
}

fn cmd_fmt(args: FmtArgs, color: ColorMode) -> Result<(), CliError> {
    let inputs: Vec<Option<String>> = if args.inputs.is_empty() {
        vec![None]
    } else {
        args.inputs.iter().cloned().map(Some).collect()
    };

    let mut unformatted = Vec::new();
    for input_opt in inputs {
        let (input_bytes, ext, label) = read_input(input_opt.as_deref())?;
        let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
        let mut val = parse_value(engine.as_ref(), &input_bytes, &label)?;
        if args.sort_keys {
            val.sort_keys_recursive();
        }

        let mut dest = Buffer::new();
        engine
            .emit_pretty(&val, &mut dest, args.indent)
            .map_err(|e| CliError::Format(format!("failed to format output: {}", e)))?;
        let mut out_bytes = dest.into_vec();
        if !engine.is_binary() && !out_bytes.ends_with(b"\n") {
            out_bytes.push(b'\n');
        }

        if args.check {
            let norm_in = std::str::from_utf8(&input_bytes)
                .map(|s| s.replace("\r\n", "\n"))
                .unwrap_or_default();
            let norm_out = std::str::from_utf8(&out_bytes)
                .map(|s| s.replace("\r\n", "\n"))
                .unwrap_or_default();
            if norm_in.trim_end() != norm_out.trim_end() {
                unformatted.push(label);
            }
        } else if args.in_place && label != "-" {
            fs::write(&label, &out_bytes).map_err(|e| {
                CliError::Io(format!("failed to write in-place to '{}': {}", label, e))
            })?;
            println!("Formatted '{}'", label);
        } else {
            write_output(
                &out_bytes,
                args.output.as_deref(),
                engine.is_binary(),
                Some(engine.format_id()),
                color,
            )?;
        }
    }

    if args.check && !unformatted.is_empty() {
        for f in &unformatted {
            eprintln!("Needs formatting: {}", f);
        }
        return Err(CliError::ExitCode(1));
    }
    Ok(())
}

fn cmd_inspect(args: InspectArgs) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let val = parse_value(engine.as_ref(), &input_bytes, &label)?;

    println!("File:             {}", label);
    println!(
        "Detected Format:  {} ({})",
        engine.format_id(),
        engine.mime_type()
    );
    println!("Byte Size:        {} bytes", input_bytes.len());
    println!(
        "Root Type:        {}",
        match &val {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Integer(_) => "integer",
            Value::Float(_) => "float",
            Value::String(_) => "string",
            Value::Bytes(_) => "bytes",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    );

    if let Value::Object(entries) = &val {
        println!("Key Count:        {}", entries.len());
    } else if let Value::Array(items) = &val {
        println!("Element Count:    {}", items.len());
    }

    fn calculate_depth(v: &Value) -> usize {
        match v {
            Value::Array(items) => 1 + items.iter().map(calculate_depth).max().unwrap_or(0),
            Value::Object(entries) => {
                1 + entries
                    .iter()
                    .map(|(_, val)| calculate_depth(val))
                    .max()
                    .unwrap_or(0)
            }
            _ => 1,
        }
    }

    println!("Max AST Depth:    {}", calculate_depth(&val));
    Ok(())
}

fn cmd_flatten(args: FlattenArgs, _color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let mut val = parse_value(engine.as_ref(), &input_bytes, &label)?;
    if args.sort_keys {
        val.sort_keys_recursive();
    }
    let root = if args.no_root { "" } else { args.root.as_str() };
    let mut lines = Vec::new();
    flatten_value(&val, root, &mut lines);
    let out = lines.join("\n");
    write_output(
        out.as_bytes(),
        args.output.as_deref(),
        false,
        None,
        ColorMode::Never,
    )
}

fn cmd_unflatten(args: UnflattenArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, _, label) = read_input(args.input.as_deref())?;
    let text = std::str::from_utf8(&input_bytes)
        .map_err(|_| CliError::Format(format!("'{}' is not valid UTF-8", label)))?;
    let val = unflatten_lines(text)?;

    let dst_engine = detect_engine(Some(&args.to), None, None)?;
    let mut dest = Buffer::new();
    let options = if args.compact {
        FormatOptions::compact()
    } else {
        FormatOptions::pretty().with_indent(args.indent)
    };
    dst_engine
        .serialize(&val, &mut dest, &options)
        .map_err(|e| {
            CliError::Format(format!("failed to serialize unflattened document: {}", e))
        })?;

    write_output(
        &dest.into_vec(),
        args.output.as_deref(),
        dst_engine.is_binary(),
        Some(dst_engine.format_id()),
        color,
    )
}

fn cmd_table(args: TableArgs) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let mut val = parse_value(engine.as_ref(), &input_bytes, &label)?;

    if let Some(ref q) = args.query {
        let matches =
            jsonpath_query(&val, q).map_err(|e| CliError::Format(format!("query error: {}", e)))?;
        val = if matches.len() == 1 && matches[0].is_array() {
            matches[0].clone()
        } else {
            Value::Array(matches.into_iter().cloned().collect())
        };
    }

    let cols: Option<Vec<String>> = args.columns.map(|c| {
        c.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });
    let sort_spec = args.sort.as_deref().map(|s| {
        if let Some(col) = s.strip_suffix(":desc") {
            (col, true)
        } else if let Some(col) = s.strip_suffix(":asc") {
            (col, false)
        } else {
            (s, false)
        }
    });

    let rendered = render_table(
        &val,
        args.style,
        cols.as_deref(),
        args.limit,
        args.offset,
        sort_spec,
        args.max_width,
    );
    print!("{}", rendered);
    Ok(())
}

fn cmd_codegen(args: CodegenArgs) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let val = parse_value(engine.as_ref(), &input_bytes, &label)?;
    let code = generate_code(&val, args.lang, &args.name);
    write_output(
        code.as_bytes(),
        args.output.as_deref(),
        false,
        None,
        ColorMode::Never,
    )
}

fn cmd_redact(args: RedactArgs, color: ColorMode) -> Result<(), CliError> {
    let (input_bytes, ext, label) = read_input(args.input.as_deref())?;
    let src_engine = detect_engine(args.from.as_deref(), ext.as_deref(), Some(&input_bytes))?;
    let mut val = parse_value(src_engine.as_ref(), &input_bytes, &label)?;

    let keys: Vec<String> = args
        .keys
        .as_deref()
        .map(|s| {
            s.split(',')
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let count = redact_value(&mut val, &keys, args.secrets, args.mode, &args.mask);

    let dst_engine = if let Some(target_fmt) = &args.to {
        detect_engine(Some(target_fmt), None, None)?
    } else {
        src_engine
    };

    let mut dest = Buffer::new();
    let options = FormatOptions::pretty().with_indent(args.indent);
    dst_engine
        .serialize(&val, &mut dest, &options)
        .map_err(|e| CliError::Format(format!("failed to serialize redacted output: {}", e)))?;
    let out_bytes = dest.into_vec();

    if args.in_place && label != "-" {
        fs::write(&label, &out_bytes)
            .map_err(|e| CliError::Io(format!("failed to write in-place to '{}': {}", label, e)))?;
        println!("Redacted {} field(s) in '{}'", count, label);
        Ok(())
    } else {
        if std::io::stderr().is_terminal() {
            eprintln!("Redacted {} field(s)", count);
        }
        write_output(
            &out_bytes,
            args.output.as_deref(),
            dst_engine.is_binary(),
            Some(dst_engine.format_id()),
            color,
        )
    }
}

#[cfg(feature = "completions")]
fn cmd_completions(args: CompletionsArgs) -> Result<(), CliError> {
    let mut cmd = Cli::command();
    let bin_name = cmd.get_name().to_string();
    generate(args.shell, &mut cmd, bin_name, &mut std::io::stdout());
    Ok(())
}
