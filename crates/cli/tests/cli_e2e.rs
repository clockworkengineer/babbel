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

#[test]
fn test_stats_profiling_and_formats_table() {
    let data = r#"[{"id":1,"score":10,"dept":"eng"},{"id":2,"score":20,"dept":"eng"},{"id":3,"score":30,"dept":"ops"}]"#;
    let out = run_with_stdin(&["stats", "--to", "json", "--color", "never"], data);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\"column\": \"score\""));
    assert!(s.contains("\"mean\": 20.0"));
    assert!(s.contains("\"p50\": 20.0"));

    let fmts = babbel_bin()
        .args(["formats", "--style", "markdown"])
        .output()
        .unwrap();
    assert!(fmts.status.success());
    let fs = String::from_utf8_lossy(&fmts.stdout);
    assert!(fs.contains("| parquet"));
    assert!(fs.contains("| avro"));
    assert!(fs.contains("| yaml"));
}

#[test]
fn test_cross_format_join_concat_and_split() {
    let dir = std::env::temp_dir().join("babbel_cli_e2e_r2");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let orders = dir.join("orders.json");
    let users = dir.join("users.csv");
    std::fs::write(
        &orders,
        r#"[{"order_id":101,"uid":1,"amt":50},{"order_id":102,"uid":2,"amt":75}]"#,
    )
    .unwrap();
    std::fs::write(&users, "uid,name\n1,Alice\n2,Bob\n").unwrap();

    let joined = babbel_bin()
        .args([
            "join",
            orders.to_str().unwrap(),
            users.to_str().unwrap(),
            "--on",
            "uid",
            "-t",
            "json",
            "--color",
            "never",
        ])
        .output()
        .unwrap();
    assert!(
        joined.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&joined.stderr)
    );
    let js = String::from_utf8_lossy(&joined.stdout);
    assert!(js.contains("\"name\": \"Alice\""));
    assert!(js.contains("\"amt\": 75"));

    let split_dir = dir.join("shards");
    let split = babbel_bin()
        .args([
            "split",
            orders.to_str().unwrap(),
            "--rows",
            "1",
            "--out-dir",
            split_dir.to_str().unwrap(),
            "-t",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        split.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&split.stderr)
    );
    assert!(split_dir.join("part_0001.json").exists());
    assert!(split_dir.join("part_0002.json").exists());

    let concat = babbel_bin()
        .args([
            "concat",
            split_dir.join("part_0001.json").to_str().unwrap(),
            split_dir.join("part_0002.json").to_str().unwrap(),
            "-t",
            "json",
            "-c",
            "--color",
            "never",
        ])
        .output()
        .unwrap();
    assert!(concat.status.success());
    assert!(String::from_utf8_lossy(&concat.stdout).contains("102"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_xpath_c14n_and_multi_schema_validate() {
    let xml = r#"<catalog><book price="15"><title>Rust</title></book><book price="35"><title>Other</title></book></catalog>"#;
    let xp = run_with_stdin(&["xpath", "//book[@price<20]/title", "-r"], xml);
    assert!(
        xp.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&xp.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&xp.stdout).trim(), "Rust");

    let c14n = run_with_stdin(
        &["fmt", "--c14n", "--color", "never"],
        r#"<root b="2" a="1"><child/></root>"#,
    );
    assert!(
        c14n.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&c14n.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&c14n.stdout).trim(),
        r#"<root a="1" b="2"><child></child></root>"#
    );

    let dir = std::env::temp_dir().join("babbel_cli_e2e_xsd");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let xsd_path = dir.join("note.xsd");
    let xml_path = dir.join("note.xml");
    std::fs::write(
        &xsd_path,
        r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="note" type="xs:string"/></xs:schema>"#,
    )
    .unwrap();
    std::fs::write(&xml_path, "<note>hello</note>").unwrap();

    let val_out = babbel_bin()
        .args([
            "validate",
            xml_path.to_str().unwrap(),
            "-s",
            xsd_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        val_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&val_out.stderr)
    );
    assert!(String::from_utf8_lossy(&val_out.stdout).contains("VALID"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_template_rendering_and_jsonl_streaming() {
    let dir = std::env::temp_dir().join("babbel_cli_e2e_tpl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tpl_path = dir.join("deploy.tmpl");
    std::fs::write(
        &tpl_path,
        "App={{name | upper}}\n{{#if active}}Status=ON{{else}}Status=OFF{{/if}}\nTags:{{#each tags}} {{@index}}:{{this}}{{/each}}",
    )
    .unwrap();

    let data = "name: babbel\nactive: true\ntags:\n  - fast\n  - small\n";
    let rendered = run_with_stdin(&["template", "--tpl", tpl_path.to_str().unwrap()], data);
    assert!(
        rendered.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let out_s = String::from_utf8_lossy(&rendered.stdout);
    assert!(out_s.contains("App=BABBEL"));
    assert!(out_s.contains("Status=ON"));
    assert!(out_s.contains("0:fast 1:small"));

    let jsonl = "{\"level\":\"info\",\"msg\":\"ok\"}\n{\"level\":\"error\",\"msg\":\"boom\"}\n";
    let streamed = run_with_stdin(
        &["query", "--stream", "-q", "$.level", "--first", "-r"],
        jsonl,
    );
    assert!(
        streamed.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&streamed.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&streamed.stdout).trim(),
        "info\nerror"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
