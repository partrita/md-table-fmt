//! CLI integration tests (ported from tests/test_cli.py, plus argparse edge cases).

mod common;

use common::*;
use std::fs;

const MESSY: &str = "# 제목\n\n| 이름 | 점수 |\n|---|--:|\n| 김 | 90 |\n| 홍길동 | 100 |\n";

const FORMATTED: &str =
    "# 제목\n\n| 이름   | 점수 |\n| ------ | ---: |\n| 김     |   90 |\n| 홍길동 |  100 |\n";

fn site(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    write_file(dir.path(), "doc.md", MESSY);
    write_file(dir.path(), "formatted.md", FORMATTED);
    dir
}

#[test]
fn test_version_command_and_flag() {
    let dir = TempDir::new("version");
    let out = run_cli(&["version"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out).trim(), "md-table-fmt 0.2.0");

    let out = run_cli(&["--version"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("md-table-fmt 0.2.0"));
}

#[test]
fn test_help_lists_all_commands() {
    let dir = TempDir::new("help");
    let out = run_cli(&["--help"], dir.path());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    for word in [
        "fmt",
        "from-csv",
        "from-json",
        "to-csv",
        "to-json",
        "version",
    ] {
        assert!(text.contains(word), "missing {word}");
    }
}

#[test]
fn test_no_command_is_error() {
    let dir = TempDir::new("nocmd");
    let out = run_cli(&[], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stdout_text(&out).is_empty());
    let err = stderr_text(&out);
    assert!(err.starts_with("usage: md-table-fmt [-h] [--version] COMMAND ..."));
    assert!(!err.contains("error:"));
}

#[test]
fn test_fmt_prints_formatted_document_to_stdout() {
    let dir = site("fmt_stdout");
    let out = run_cli(&["fmt", "doc.md"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), FORMATTED);
    assert!(stderr_text(&out).is_empty());
}

#[test]
fn test_fmt_reads_stdin_when_dash_or_omitted() {
    let dir = site("fmt_stdin");
    let out = run_cli_stdin(&["fmt", "-"], dir.path(), MESSY);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), FORMATTED);
    let out = run_cli_stdin(&["fmt"], dir.path(), MESSY);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), FORMATTED);
}

#[test]
fn test_fmt_align_numbers() {
    let dir = TempDir::new("align");
    let text = "| a | b | c |\n|---|---|---|\n| x | 1,200 | +3.5% |\n| yy | 42 | 0% |\n";
    write_file(dir.path(), "n.md", text);
    let out = run_cli(&["fmt", "n.md", "--align-numbers"], dir.path());
    assert_eq!(code(&out), 0);
    let formatted = stdout_text(&out);
    assert!(formatted.contains("| --- | ----: | ----: |"));
    let out = run_cli(&["fmt", "n.md"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("| --- | ----- | ----- |"));
}

#[test]
fn test_fmt_write_updates_file_in_place() {
    let dir = site("write");
    let out = run_cli(&["fmt", "doc.md", "--write"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).is_empty());
    assert!(stderr_text(&out).contains("wrote doc.md"));
    assert_eq!(
        fs::read_to_string(dir.path().join("doc.md")).unwrap(),
        FORMATTED
    );

    let out = run_cli(&["fmt", "doc.md", "--write"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stderr_text(&out).contains("already formatted"));
    assert_eq!(
        fs::read_to_string(dir.path().join("doc.md")).unwrap(),
        FORMATTED
    );
}

#[test]
fn test_fmt_write_with_stdin_is_error() {
    let dir = TempDir::new("write_stdin");
    let out = run_cli_stdin(&["fmt", "-", "--write"], dir.path(), MESSY);
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("--write needs a file path"));
}

#[test]
fn test_fmt_output_file() {
    let dir = site("output");
    let target = dir.path().join("out").join("fixed.md");
    let target_str = target.to_str().unwrap();
    let out = run_cli(&["fmt", "doc.md", "--output", target_str], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).is_empty());
    assert!(stderr_text(&out).contains("wrote"));
    assert_eq!(fs::read_to_string(&target).unwrap(), FORMATTED);
    assert_eq!(
        fs::read_to_string(dir.path().join("doc.md")).unwrap(),
        MESSY
    );
}

#[test]
fn test_fmt_check_fails_on_messy_and_passes_on_formatted() {
    let dir = site("check");
    let out = run_cli(&["fmt", "doc.md", "--check"], dir.path());
    assert_eq!(code(&out), 1);
    let text = stdout_text(&out);
    assert!(text.contains("FAIL"));
    assert!(text.contains("needs formatting"));
    assert_eq!(
        fs::read_to_string(dir.path().join("doc.md")).unwrap(),
        MESSY
    );

    let out = run_cli(&["fmt", "formatted.md", "--check"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("Result: OK"));
}

#[test]
fn test_fmt_check_max_width() {
    let dir = site("maxw_check");
    let out = run_cli(
        &["fmt", "formatted.md", "--check", "--max-width", "5"],
        dir.path(),
    );
    assert_eq!(code(&out), 1);
    let text = stdout_text(&out);
    assert!(text.contains("max-width 5"));
    assert!(text.contains("column 1"));
    assert!(text.contains("\"이름\""));

    let out = run_cli(
        &["fmt", "formatted.md", "--check", "--max-width", "6"],
        dir.path(),
    );
    assert_eq!(code(&out), 0);
}

#[test]
fn test_fmt_max_width_in_format_mode_writes_nothing() {
    let dir = site("maxw_mode");
    let target = dir.path().join("should_not_exist.md");
    let out = run_cli(
        &[
            "fmt",
            "doc.md",
            "--output",
            target.to_str().unwrap(),
            "--max-width",
            "4",
        ],
        dir.path(),
    );
    assert_eq!(code(&out), 1);
    let err = stderr_text(&out);
    assert!(err.contains("max-width 4 exceeded"));
    assert!(err.contains("nothing was written"));
    assert!(!target.exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("doc.md")).unwrap(),
        MESSY
    );
}

#[test]
fn test_fmt_modes_are_mutually_exclusive() {
    let dir = site("mutex");
    let out = run_cli(&["fmt", "doc.md", "--write", "--check"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("argument --check: not allowed with argument --write"));
    let out = run_cli(
        &["fmt", "doc.md", "--check", "--output", "x.md"],
        dir.path(),
    );
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("argument --output: not allowed with argument --check"));
    // repeating the same flag is fine
    let out = run_cli(&["fmt", "formatted.md", "--check", "--check"], dir.path());
    assert_eq!(code(&out), 0);
}

#[test]
fn test_fmt_missing_file_and_bad_max_width() {
    let dir = TempDir::new("missing");
    let out = run_cli(&["fmt", "nope.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("file not found"));
    write_file(dir.path(), "a.md", "| a |\n|---|\n| 1 |\n");
    let out = run_cli(&["fmt", "a.md", "--check", "--max-width", "0"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("positive integer"));
}

#[test]
fn test_from_csv_file_and_output() {
    let dir = TempDir::new("from_csv");
    write_file(dir.path(), "data.csv", "이름,점수\n김,90\n홍길동,100\n");
    let out = run_cli(&["from-csv", "data.csv", "--headers"], dir.path());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.starts_with("| 이름"));
    assert!(text.contains("홍길동"));

    let target = dir.path().join("table.md");
    let out = run_cli(
        &[
            "from-csv",
            "data.csv",
            "--headers",
            "--output",
            target.to_str().unwrap(),
        ],
        dir.path(),
    );
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).is_empty());
    assert_eq!(fs::read_to_string(&target).unwrap(), text);
}

#[test]
fn test_from_csv_stdin_delimiter_and_default_headers() {
    let dir = TempDir::new("from_csv_stdin");
    let out = run_cli_stdin(
        &["from-csv", "-", "--delimiter", ";"],
        dir.path(),
        "a;b\n1;2\n",
    );
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.contains("Column 1"));
    assert!(text.contains("| 1"));
}

#[test]
fn test_from_csv_errors() {
    let dir = TempDir::new("from_csv_err");
    write_file(dir.path(), "empty.csv", "\n");
    let out = run_cli(&["from-csv", "empty.csv"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("no CSV rows"));
    let out = run_cli(&["from-csv", "missing.csv"], dir.path());
    assert_eq!(code(&out), 2);
    write_file(dir.path(), "ok.csv", "a,b\n1,2\n");
    let out = run_cli(&["from-csv", "ok.csv", "--delimiter", ";;"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("single character"));
    let out = run_cli(&["from-csv", "ok.csv", "--delimiter="], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("--delimiter must be a single character (got '')"));
}

#[test]
fn test_from_json_file_columns_and_stdin() {
    let dir = TempDir::new("from_json");
    let data =
        r#"[{"name": "김", "score": 90, "extra": 1}, {"name": "이", "score": 100, "extra": 2}]"#;
    write_file(dir.path(), "data.json", data);
    let out = run_cli(
        &["from-json", "data.json", "--columns", "score,name"],
        dir.path(),
    );
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.lines().next().unwrap_or("").starts_with("| score"));
    assert!(text.contains("score") && text.contains("name"));
    assert!(!text.contains("extra"));

    let out = run_cli_stdin(&["from-json", "-", "--output", "t.md"], dir.path(), data);
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).is_empty());
    assert!(fs::read_to_string(dir.path().join("t.md"))
        .unwrap()
        .starts_with("| name"));
}

#[test]
fn test_from_json_errors() {
    let dir = TempDir::new("from_json_err");
    write_file(dir.path(), "bad.json", "{oops");
    let out = run_cli(&["from-json", "bad.json"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("invalid JSON"));
    write_file(dir.path(), "empty.json", "[]");
    let out = run_cli(&["from-json", "empty.json"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("no rows"));
}

#[test]
fn test_to_csv_and_to_json() {
    let dir = TempDir::new("to_csv_json");
    let doc = "| 이름 | 메모 |\n| --- | --- |\n| 김 | a \\| b |\n| 홍 | plain |\n\n| x | y |\n| --- | --- |\n| 1 | 2 |\n";
    write_file(dir.path(), "doc.md", doc);
    let out = run_cli(&["to-csv", "doc.md"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), "이름,메모\n김,a | b\n홍,plain\n");

    let out = run_cli(&["to-csv", "doc.md", "--table", "1"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), "x,y\n1,2\n");

    let out = run_cli(&["to-json", "doc.md", "--table", "1"], dir.path());
    assert_eq!(code(&out), 0);
    let data = md_table_fmt::json::parse(&stdout_text(&out)).unwrap();
    let arr = data.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0].get("x").unwrap().as_str(), Some("1"));
    assert_eq!(arr[0].get("y").unwrap().as_str(), Some("2"));

    let target = dir.path().join("out.json");
    let out = run_cli(
        &["to-json", "doc.md", "--output", target.to_str().unwrap()],
        dir.path(),
    );
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).is_empty());
    let data0 = md_table_fmt::json::parse(&fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(
        data0.as_array().unwrap()[0].get("이름").unwrap().as_str(),
        Some("김")
    );
    assert_eq!(
        data0.as_array().unwrap()[0].get("메모").unwrap().as_str(),
        Some("a | b")
    );
}

#[test]
fn test_to_csv_to_json_table_errors() {
    let dir = TempDir::new("table_err");
    write_file(dir.path(), "plain.md", "no tables here\n");
    write_file(dir.path(), "formatted.md", FORMATTED);
    let out = run_cli(&["to-csv", "plain.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("no pipe table found"));
    let out = run_cli(&["to-json", "plain.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("no pipe table found"));
    let out = run_cli(&["to-csv", "formatted.md", "--table", "5"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("out of range"));
    let out = run_cli(&["to-csv", "formatted.md", "--table", "-1"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), "이름,점수\n김,90\n홍길동,100\n");
}

#[test]
fn test_to_csv_stdin() {
    let dir = TempDir::new("to_csv_stdin");
    let out = run_cli_stdin(&["to-csv", "-"], dir.path(), FORMATTED);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), "이름,점수\n김,90\n홍길동,100\n");
}

#[test]
fn test_fmt_output_to_unwritable_path() {
    let dir = TempDir::new("unwritable");
    write_file(dir.path(), "a.md", MESSY);
    fs::create_dir(dir.path().join("outdir")).unwrap();
    let out = run_cli(&["fmt", "a.md", "--output", "outdir"], dir.path());
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr_text(&out).trim(),
        "md-table-fmt: error: cannot write outdir: Is a directory"
    );
}

#[test]
fn test_read_not_a_file_and_invalid_utf8() {
    let dir = TempDir::new("badread");
    fs::create_dir(dir.path().join("sub")).unwrap();
    let out = run_cli(&["fmt", "sub"], dir.path());
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr_text(&out).trim(),
        "md-table-fmt: error: not a file: sub"
    );

    fs::write(dir.path().join("bad.md"), [0xff, 0xfe]).unwrap();
    let out = run_cli(&["fmt", "bad.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr_text(&out).trim(),
        "md-table-fmt: error: bad.md: not valid UTF-8 text"
    );
}

#[test]
fn test_crlf_file_is_normalised_on_read_like_python() {
    let dir = TempDir::new("crlf");
    // Path.read_text() uses universal newlines, so CRLF becomes LF on input.
    write_file(
        dir.path(),
        "crlf.md",
        "intro\r\n| a |\r\n|---|\r\n| b |\r\n",
    );
    let out = run_cli(&["fmt", "crlf.md"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out), "intro\n| a   |\n| --- |\n| b   |\n");
}

#[test]
fn test_crlf_stdin_is_preserved_like_python() {
    let dir = TempDir::new("crlf_stdin");
    let out = run_cli_stdin(
        &["fmt", "-"],
        dir.path(),
        "intro\r\n| a |\r\n|---|\r\n| b |\r\n",
    );
    assert_eq!(code(&out), 0);
    assert_eq!(
        stdout_text(&out),
        "intro\r\n| a   |\r\n| --- |\r\n| b   |\r\n"
    );
}

#[test]
fn test_argparse_errors() {
    let dir = TempDir::new("argparse");
    write_file(dir.path(), "a.md", MESSY);

    let out = run_cli(&["bogus"], dir.path());
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr_text(&out),
        "usage: md-table-fmt [-h] [--version] COMMAND ...\nmd-table-fmt: error: argument COMMAND: invalid choice: 'bogus' (choose from fmt, from-csv, from-json, to-csv, to-json, version)\n"
    );

    let out = run_cli(&["fmt", "--bogus"], dir.path());
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr_text(&out),
        "usage: md-table-fmt [-h] [--version] COMMAND ...\nmd-table-fmt: error: unrecognized arguments: --bogus\n"
    );

    let out = run_cli(&["fmt", "a.md", "b"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("unrecognized arguments: b"));

    let out = run_cli(&["from-csv"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .ends_with("md-table-fmt from-csv: error: the following arguments are required: FILE\n"));

    let out = run_cli(&["from-csv", "--delimiter"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .ends_with("md-table-fmt from-csv: error: argument --delimiter: expected one argument\n"));

    let out = run_cli(&["to-csv", "--table", "abc", "a.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .ends_with("md-table-fmt to-csv: error: argument --table: invalid int value: 'abc'\n"));

    let out = run_cli(&["fmt", "a.md", "--max-width", "abc"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .ends_with("md-table-fmt fmt: error: argument --max-width: invalid int value: 'abc'\n"));

    let out = run_cli(&["fmt", "--write=1", "a.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .ends_with("md-table-fmt fmt: error: argument --write: ignored explicit argument '1'\n"));

    let out = run_cli(&["version", "extra"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("md-table-fmt: error: unrecognized arguments: extra"));

    let out = run_cli(&["--version=1"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .contains("md-table-fmt: error: argument --version: ignored explicit argument '1'"));

    let out = run_cli(&["--bogus"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).ends_with("md-table-fmt: error: unrecognized arguments: --bogus\n"));

    let out = run_cli(&["-h", "extra"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).starts_with("usage: md-table-fmt"));

    let out = run_cli(&["fmt", "--", "--check"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("file not found: --check"));
}
