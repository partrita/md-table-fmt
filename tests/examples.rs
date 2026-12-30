//! The committed example outputs must reproduce byte-for-byte from fresh runs.

mod common;

use common::*;
use md_table_fmt::json;
use md_table_fmt::table::{format_table, parse_tables};
use md_table_fmt::width::display_width;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn test_committed_outputs_match_fresh_runs() {
    let root = repo_root();
    let cases: &[(&[&str], &str)] = &[
        (
            &["fmt", "examples/messy.md", "--align-numbers"],
            "formatted.md",
        ),
        (
            &["from-csv", "examples/data.csv", "--headers"],
            "from_csv.md",
        ),
        (&["from-json", "examples/data.json"], "from_json.md"),
        (
            &["to-json", "examples/formatted.md", "--table", "0"],
            "to_json.json",
        ),
        (
            &["to-csv", "examples/formatted.md", "--table", "0"],
            "to_csv.csv",
        ),
    ];
    for (argv, filename) in cases {
        let out = run_cli(argv, &root);
        assert_eq!(code(&out), 0, "{filename}: {}", stderr_text(&out));
        let committed = fs::read_to_string(root.join("examples").join(filename)).unwrap();
        assert_eq!(
            stdout_text(&out),
            committed,
            "examples/{filename} is stale - run examples/run_demo.sh"
        );
    }
}

#[test]
fn test_committed_check_exit_codes() {
    let root = repo_root();
    let out = run_cli(&["fmt", "examples/messy.md", "--check"], &root);
    assert_eq!(code(&out), 1);
    assert!(stdout_text(&out).contains("2 of 2 table(s) need formatting"));

    let out = run_cli(&["fmt", "examples/formatted.md", "--check"], &root);
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("Result: OK"));

    let out = run_cli(
        &[
            "fmt",
            "examples/formatted.md",
            "--check",
            "--max-width",
            "12",
        ],
        &root,
    );
    assert_eq!(code(&out), 1);
    let text = stdout_text(&out);
    assert!(text.contains("max-width 12"));
    assert!(text.contains("\"비고\""));
}

#[test]
fn test_formatted_example_columns_are_visually_aligned() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("examples/formatted.md")).unwrap();
    let tables = parse_tables(&text);
    assert_eq!(tables.len(), 2);
    let lines: Vec<&str> = text.split('\n').collect();
    for table in &tables {
        let (formatted, _, _) = format_table(table, false);
        assert_eq!(formatted, lines[table.start_line..table.end_line]);
        let table_lines = &lines[table.start_line..table.end_line];
        let plain_widths: std::collections::BTreeSet<usize> = table_lines
            .iter()
            .filter(|line| !line.contains("\\|"))
            .map(|line| display_width(line))
            .collect();
        assert_eq!(plain_widths.len(), 1);
        let plain_width = *plain_widths.iter().next().unwrap();
        for line in table_lines {
            if line.contains("\\|") {
                assert_eq!(display_width(line), plain_width + 1);
            }
        }
    }
}

#[test]
fn test_formatted_example_preserves_code_fence_table() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("examples/formatted.md")).unwrap();
    assert!(text
        .contains("```text\n| not | a | table |\n|---|---|---|\n| inside | code | fence |\n```"));
}

#[test]
fn test_formatted_example_keeps_escaped_pipe_and_code_span_cells() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("examples/formatted.md")).unwrap();
    assert!(text.contains(r"海外 \| 이스케이프"));
    assert!(text.contains("`a|b` 코드"));
}

#[test]
fn test_from_csv_and_json_examples_escape_pipes() {
    let root = repo_root();
    assert!(fs::read_to_string(root.join("examples/from_csv.md"))
        .unwrap()
        .contains(r"한/영 \| 블루투스"));
    assert!(fs::read_to_string(root.join("examples/from_json.md"))
        .unwrap()
        .contains(r"해양 \| 방어"));
}

#[test]
fn test_to_json_example_round_trips() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("examples/to_json.json")).unwrap();
    let data = json::parse(&text).unwrap();
    let arr = data.as_array().unwrap();
    assert_eq!(arr.len(), 4);
    assert_eq!(arr[0].get("지점").unwrap().as_str(), Some("강남旗舰店"));
    assert_eq!(
        arr[3].get("비고").unwrap().as_str(),
        Some("海外 | 이스케이프")
    );
}

#[test]
fn test_run_demo_script_is_deterministic() {
    let root = repo_root();
    let script = root.join("examples/run_demo.sh");
    assert!(script.exists());
    let result = Command::new("bash")
        .arg(&script)
        .current_dir(&root)
        .env("MD_TABLE_FMT_BIN", bin())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(stdout_text(&result).contains("examples regenerated"));
}
