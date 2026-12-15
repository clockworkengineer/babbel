//! End-to-end integration tests for `babbel-cli` features.

use std::io::Write;
use std::process::{Command, Stdio};

fn babbel_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_babbel"))
}

fn run_with_stdin(args: &[&str], stdin_data: &str) -> std::process::Output {
    let mut child = babbel_bin()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn babbel");
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_data.as_bytes())
            .expect("failed to write stdin");
    }
    child.wait_with_output().expect("failed to wait")
}

#[test]
fn test_query_raw_output_exit_status_and_implicit_stdin() {
    let input = r#"{"user":{"name":"Alice","active":true,"tags":["dev","ops"]}}"#;

    // Implicit stdin + -r raw output + --first
    let out = run_with_stdin(&["query", "-q", "$.user.name", "--first", "-r"], input);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "Alice");

    // -e exit status on missing match -> exit 1
    let out_miss = run_with_stdin(&["query", "-q", "$.missing", "--first", "-e"], input);
    assert_eq!(out_miss.status.code(), Some(1));

    // Transform pipeline with new jq-style ops: upper, join
    let out_tx = run_with_stdin(
        &[
            "query",
            "-q",
            "$.user.tags[*]",
            "--transform",
            "map(upper) | join(\", \")",
            "-r",
        ],
        input,
    );
    assert!(
        out_tx.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_tx.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out_tx.stdout).trim(), "DEV, OPS");
}

#[test]
fn test_content_sniffing_yaml_and_xml_from_stdin() {
    let yaml_input = "service: api\nport: 8080\n";
    let out = run_with_stdin(&["query", "-q", "$.port", "--first", "-r"], yaml_input);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "8080");

    let xml_input = "<config><host>localhost</host></config>";
    let out_xml = run_with_stdin(
        &["query", "-q", "$.config.host", "--first", "-r"],
        xml_input,
    );
    assert!(
        out_xml.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_xml.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out_xml.stdout).trim(), "localhost");
}

#[test]
fn test_flatten_and_unflatten_roundtrip() {
    let input = r#"{"server":{"host":"127.0.0.1","port":8080},"tags":["a","b"]}"#;
    let flat = run_with_stdin(&["flatten", "-S"], input);
    assert!(
        flat.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&flat.stderr)
    );
    let flat_str = String::from_utf8_lossy(&flat.stdout);
    assert!(flat_str.contains("$.server.host = \"127.0.0.1\""));
    assert!(flat_str.contains("$.server.port = 8080"));
    assert!(flat_str.contains("$.tags[0] = \"a\""));

    let unflat = run_with_stdin(&["unflatten", "-t", "json", "-c"], &flat_str);
    assert!(
        unflat.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&unflat.stderr)
    );
    let reconstructed = String::from_utf8_lossy(&unflat.stdout);
    assert!(reconstructed.contains("\"host\":\"127.0.0.1\""));
    assert!(reconstructed.contains("\"port\":8080"));
}

#[test]
fn test_del_and_set_force_string() {
    let input = r#"{"a":1,"b":2,"nested":{"keep":true,"drop":false}}"#;
    let out = run_with_stdin(&["del", "-", "b", "nested.drop"], input);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.contains("\"b\""));
    assert!(!s.contains("\"drop\""));
    assert!(s.contains("\"keep\": true"));

    let out_set = run_with_stdin(&["set", "-", "--string", "code=007"], "{}");
    assert!(
        out_set.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_set.stderr)
    );
    assert!(String::from_utf8_lossy(&out_set.stdout).contains("\"code\": \"007\""));
}

#[test]
fn test_table_rendering_markdown_and_unicode() {
    let input = r#"[{"id":1,"name":"Alice"},{"id":2,"name":"Bob"}]"#;
    let out = run_with_stdin(
        &["table", "--style", "markdown", "--sort", "id:desc"],
        input,
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("| id | name"));
    assert!(s.find("Bob").unwrap() < s.find("Alice").unwrap());
}

#[test]
fn test_codegen_rust_ts_sql() {
    let input = r#"{"userId":42,"email":"a@b.com","active":true}"#;
    let rust_out = run_with_stdin(&["codegen", "--lang", "rust", "--name", "User"], input);
    assert!(rust_out.status.success());
    let rs = String::from_utf8_lossy(&rust_out.stdout);
    assert!(rs.contains("pub struct User"));
    assert!(rs.contains("pub user_id: i64"));

    let ts_out = run_with_stdin(
        &["codegen", "--lang", "typescript", "--name", "User"],
        input,
    );
    assert!(ts_out.status.success());
    assert!(String::from_utf8_lossy(&ts_out.stdout).contains("export interface User"));

    let sql_out = run_with_stdin(&["codegen", "--lang", "sql", "--name", "users"], input);
    assert!(sql_out.status.success());
    assert!(String::from_utf8_lossy(&sql_out.stdout).contains("CREATE TABLE users"));
}

#[test]
fn test_redact_secrets_and_keys() {
    let input = r#"{"user":"alice","password":"supersecret","contact":"alice@example.com","token":"eyJhbGciOiJIUzI1NiJ9"}"#;
    let out = run_with_stdin(&["redact", "--secrets", "--mode", "mask"], input);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\"user\": \"alice\""));
    assert!(!s.contains("supersecret"));
    assert!(!s.contains("alice@example.com"));
    assert!(!s.contains("eyJhbGciOiJIUzI1NiJ9"));
    assert!(s.contains("***REDACTED***"));
}

#[test]
fn test_fmt_check_and_sort_keys() {
    let messy = r#"{"b":1,"a":2}"#;
    let out = run_with_stdin(&["fmt", "--check", "--color", "never"], messy);
    assert_eq!(out.status.code(), Some(1));

    let sorted = run_with_stdin(
        &["convert", "-t", "json", "-c", "-S", "--color", "never"],
        messy,
    );
    assert!(sorted.status.success());
    assert_eq!(
        String::from_utf8_lossy(&sorted.stdout).trim(),
        r#"{"a":2,"b":1}"#
    );
}
