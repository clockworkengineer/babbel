# Babbel Interactive Terminal Explorer (`babbel explore`)

`babbel explore` lets you interactively browse, inspect, filter, and preview documents in any of Babbel's **18 supported formats** (JSON, YAML, TOML, XML, HCL, KDL, RON, Parquet, Avro, CBOR, BSON, MessagePack, Bencode, CSV/TSV, INI, JSON5, JSONC, JSONL).

---

## 1. Two Backends: Zero-Dependency REPL vs Full-Screen TUI

| Mode | Build Command | Binary Overhead | Best For |
| :--- | :--- | :--- | :--- |
| **Interactive REPL** *(default)* | `cargo install --path crates/cli` | **0 extra deps** (~1.28 MB `release-small`) | Minimal containers, CI shells, SSH sessions, piped scripting |
| **Full-Screen Raw-Key TUI** *(opt-in)* | `cargo install --path crates/cli --features tui` | Adds `ratatui` + `crossterm` | Local interactive exploration with split-pane tree & live preview |

> When compiled with `--features tui`, `babbel explore` automatically launches the full-screen `ratatui` TUI on interactive TTYs and falls back cleanly to the zero-dependency REPL whenever `stdin` or `stdout` is piped.

---

## 2. Full-Screen TUI Keybindings (`--features tui`)

The TUI renders a 3-region interface: header bar (file, JSONPath breadcrumb, active preview format), split main pane (navigable node tree on the left, live preview / filter output on the right), and bottom status/filter bar.

| Key | Action |
| :--- | :--- |
| `↑` / `↓` or `k` / `j` | Move selection up / down in current object or array |
| `Enter` / `→` / `l` | Descend into selected object or array |
| `Backspace` / `←` / `h` | Navigate up to parent node |
| `f` | Cycle preview format (`json` → `yaml` → `toml` → `xml` → `table`) |
| `/` | Open live filter bar (enter RFC 9535 JSONPath e.g. `$..name`, or prefix with `\|` for a transform pipeline e.g. `\| keys \| sort`) |
| `Enter` *(in filter bar)* | Apply filter and display result in right pane |
| `Esc` *(in filter bar)* | Cancel filter input |
| `c` | Clear active filter and return to node preview |
| `PgDn` / `PgUp` or `J` / `K` | Scroll preview pane down / up |
| `q` or `Esc` | Quit and restore terminal state |

---

## 3. Zero-Dependency REPL Commands (Default Build)

```bash
babbel explore config.yaml
# Also works from stdin:
cat sales.parquet | babbel explore -f parquet
```

| Command | Action |
| :--- | :--- |
| `<key>` or `<index>` | Descend into child key or array index |
| `..` | Navigate up one level |
| `/ <jsonpath>` | Evaluate RFC 9535 JSONPath against current node |
| `\| <pipeline>` | Run a `jq`-style transform pipeline against current node |
| `f` | Cycle preview format (`json`, `yaml`, `toml`, `xml`, `table`) |
| `s` | Print statistical summary (`babbel stats`) for current node |
| `p` | Print current JSONPath breadcrumb |
| `?` | Show help |
| `q` | Quit |
