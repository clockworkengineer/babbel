# Babbel Transform Pipelines, Templates & Workspace Config Guide

Starting in **v0.4.0**, Babbel ships a built-in `jq`-style transformation pipeline engine (`babbel_core::query::transform`), a Mustache/Handlebars template renderer (`babbel template`), and automatic `.babbel.toml` workspace configuration — all working uniformly across every supported format.

---

## 1. Transformation Pipelines (`babbel_core::query::transform`)

Stages are chained left-to-right with `|` and operate on universal [`Value`](../crates/babbel_core/src/model.rs) trees.

### 1.1 Path Navigation & Identity
- `.` — identity (current value)
- `.foo.bar` — object key traversal
- `.[0]` / `.items[1].name` — array indexing & nested field access

### 1.2 Zero-Argument Operators

| Operator | Input | Behavior |
| :--- | :--- | :--- |
| `keys` | Object / Array | Object key names or array indices |
| `values` | Object / Array | Object values or array elements |
| `length` / `count` | Array / Object / String | Element count, key count, or character length |
| `type` | Any | Type name (`"null"`, `"bool"`, `"integer"`, `"float"`, `"string"`, `"bytes"`, `"array"`, `"object"`) |
| `flatten` | Array | Flattens nested arrays one level |
| `unique` | Array | Deduplicates elements while preserving order |
| `reverse` | Array / String | Reverses array order or string characters |
| `sort` | Array | Sorts elements in deterministic value order |
| `sum` / `avg` / `min` / `max` | Array | Numeric aggregations (and ordered `min`/`max`) |
| `first` / `last` | Array | First or last element (`null` if empty) |
| `entries` | Object | Converts `{"a": 1}` → `[{"key": "a", "value": 1}]` |
| `from_entries` | Array | Converts `[{"key": "a", "value": 1}]` → `{"a": 1}` |
| `compact` | Array | Removes `null` entries |
| `lower` / `upper` / `trim` | String | Case conversion and whitespace trimming |
| `to_string` / `to_int` / `to_float` / `to_bool` | Scalar | Type coercion |

### 1.3 Parameterized Operators

| Operator | Example | Behavior |
| :--- | :--- | :--- |
| `map(expr)` | `.users \| map(.name)` | Applies `expr` to every element of an array |
| `select(cond)` | `.users \| select(.score >= 90)` | Filters elements matching a predicate |
| `sort_by(expr)` | `.users \| sort_by(.score) \| reverse` | Sorts array by computed key |
| `group_by(expr)` | `.users \| group_by(.role)` | Groups array into `{key: [items]}` object |
| `index_by(expr)` | `.users \| index_by(.id)` | Indexes array into `{key: item}` object |
| `pick(k1, k2)` | `.users \| pick(name, role)` | Keeps only listed keys (on objects or arrays of objects) |
| `omit(k1, k2)` | `.users \| omit(password, token)` | Drops listed keys |
| `take(n)` / `skip(n)` / `chunk(n)` | `.items \| skip(10) \| take(5)` | Pagination and batching |
| `join(sep)` / `split(sep)` | `.tags \| join(", ")` | Joins array to string or splits string to array |
| `replace(from, to)` | `.host \| replace("http://", "https://")` | Substring replacement |
| `startswith(p)` / `endswith(p)` / `contains(x)` / `has(k)` | `.name \| startswith("svc-")` | Boolean predicates |
| `default(val)` | `.timeout \| default(30)` | Replaces `null` with fallback value |

### 1.4 Rust & CLI Examples

```rust
use babbel::core::transform;
use babbel::json;

let val = json::from_str(r#"{"users":[{"name":"alice","score":98},{"name":"bob","score":87}]}"#)?;
let top = transform(&val, ".users | select(.score > 90) | map(.name) | first")?;
assert_eq!(top.as_str(), Some("alice"));
```

```bash
# CLI pipeline with raw output
babbel query users.yaml --transform '.users | sort_by(.score) | reverse | map(.name) | join(", ")' -r
```

---

## 2. Template Rendering (`babbel template`)

`babbel template` renders Mustache / Handlebars-style templates using any supported format as context (JSON, YAML, TOML, HCL, XML, Parquet, etc.):

- Interpolation: `{{ key }}`, `{{ nested.field }}`, and piped transform filters `{{ name | upper }}`
- Sections / loops: `{{#items}} ... {{/items}}` and inverted sections `{{^items}} (none) {{/items}}`
- External variables: `--arg env=prod`
- Live reload: `--watch` re-renders automatically whenever the template or input file changes

```bash
babbel template values.yaml --tpl deploy.yaml.tmpl --arg env=staging -o deploy.yaml
babbel template values.yaml --tpl deploy.yaml.tmpl --watch -o deploy.yaml
```

---

## 3. Workspace Configuration (`.babbel.toml`)

Place a `.babbel.toml` file in your project root (discovered automatically by walking parent directories) to share defaults and glob-based schema validation rules across a team:

```toml
indent = 2
sort_keys = true
color = "auto"

[[schemas]]
glob = "k8s/*.yaml"
schema = "schemas/k8s-deployment.json"

[[schemas]]
glob = "config/*.toml"
schema = "schemas/app-config.json"
```

When running `babbel validate k8s/api.yaml` without `-s`, Babbel automatically matches the file against `[[schemas]]` rules in `.babbel.toml`.
