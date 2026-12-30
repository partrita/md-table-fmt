//! Command-line interface: `md-table-fmt fmt|from-csv|from-json|to-csv|to-json|version`.
//!
//! Argparse-compatible behaviour: same options, verbatim help texts, error messages and
//! exit codes as v0.1.0.
//! Deliberate difference: long options must be spelled out in full (argparse's
//! unambiguous-prefix abbreviation is not supported).

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use crate::convert::{
    csv_to_markdown, json_to_markdown, parse_columns_arg, parse_delimiter, select_table,
    table_to_csv, table_to_json,
};
use crate::errors::TableFmtError;
use crate::helptext::{
    FMT_HELP, FMT_USAGE, FROM_CSV_HELP, FROM_CSV_USAGE, FROM_JSON_HELP, FROM_JSON_USAGE, TOP_HELP,
    TOP_USAGE, TO_CSV_HELP, TO_CSV_USAGE, TO_JSON_HELP, TO_JSON_USAGE, VERSION_HELP, VERSION_USAGE,
};
use crate::pytext::{normalise_path, py_int_parse, py_repr_str, universal_newlines};
use crate::table::{
    check_document, find_width_violations, format_document, parse_tables, render_check_report,
};
use crate::{TOOL_NAME, VERSION};

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAIL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

fn write_stdout(text: &str) {
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}

fn write_stderr(text: &str) {
    let mut stderr = std::io::stderr();
    let _ = stderr.write_all(text.as_bytes());
    let _ = stderr.flush();
}

fn top_error(msg: &str) -> i32 {
    write_stderr(&format!("{TOP_USAGE}{TOOL_NAME}: error: {msg}\n"));
    EXIT_USAGE
}

fn sub_error(usage: &str, prog: &str, msg: &str) -> i32 {
    write_stderr(&format!("{usage}{prog}: error: {msg}\n"));
    EXIT_USAGE
}

fn run_error(msg: &str) -> i32 {
    write_stderr(&format!("{TOOL_NAME}: error: {msg}\n"));
    EXIT_USAGE
}

fn is_negative_number(tok: &str) -> bool {
    let Some(body) = tok.strip_prefix('-') else {
        return false;
    };
    if !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some((int_part, frac)) = body.split_once('.') {
        return int_part.bytes().all(|b| b.is_ascii_digit())
            && !frac.is_empty()
            && frac.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn is_option_like(tok: &str) -> bool {
    tok.starts_with('-') && tok != "-" && !is_negative_number(tok) && !tok.contains(' ')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OptKind {
    Flag,
    Value,
    Int,
}

struct OptSpec {
    name: &'static str,
    display: &'static str,
    kind: OptKind,
    id: usize,
    group: Option<usize>,
}

const FMT_OPTS: &[OptSpec] = &[
    OptSpec {
        name: "--write",
        display: "--write",
        kind: OptKind::Flag,
        id: 0,
        group: Some(0),
    },
    OptSpec {
        name: "--check",
        display: "--check",
        kind: OptKind::Flag,
        id: 1,
        group: Some(0),
    },
    OptSpec {
        name: "--output",
        display: "--output",
        kind: OptKind::Value,
        id: 2,
        group: Some(0),
    },
    OptSpec {
        name: "--align-numbers",
        display: "--align-numbers",
        kind: OptKind::Flag,
        id: 3,
        group: None,
    },
    OptSpec {
        name: "--max-width",
        display: "--max-width",
        kind: OptKind::Int,
        id: 4,
        group: None,
    },
];

const FROM_CSV_OPTS: &[OptSpec] = &[
    OptSpec {
        name: "--delimiter",
        display: "--delimiter",
        kind: OptKind::Value,
        id: 0,
        group: None,
    },
    OptSpec {
        name: "--headers",
        display: "--headers",
        kind: OptKind::Flag,
        id: 1,
        group: None,
    },
    OptSpec {
        name: "--output",
        display: "--output",
        kind: OptKind::Value,
        id: 2,
        group: None,
    },
];

const FROM_JSON_OPTS: &[OptSpec] = &[
    OptSpec {
        name: "--columns",
        display: "--columns",
        kind: OptKind::Value,
        id: 0,
        group: None,
    },
    OptSpec {
        name: "--output",
        display: "--output",
        kind: OptKind::Value,
        id: 1,
        group: None,
    },
];

const TABLE_OPTS: &[OptSpec] = &[
    OptSpec {
        name: "--table",
        display: "--table",
        kind: OptKind::Int,
        id: 0,
        group: None,
    },
    OptSpec {
        name: "--output",
        display: "--output",
        kind: OptKind::Value,
        id: 1,
        group: None,
    },
];

struct SubSpec {
    prog: &'static str,
    usage: &'static str,
    help: &'static str,
    opts: &'static [OptSpec],
    has_positional: bool,
}

const FMT_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt fmt",
    usage: FMT_USAGE,
    help: FMT_HELP,
    opts: FMT_OPTS,
    has_positional: true,
};

const FROM_CSV_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt from-csv",
    usage: FROM_CSV_USAGE,
    help: FROM_CSV_HELP,
    opts: FROM_CSV_OPTS,
    has_positional: true,
};

const FROM_JSON_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt from-json",
    usage: FROM_JSON_USAGE,
    help: FROM_JSON_HELP,
    opts: FROM_JSON_OPTS,
    has_positional: true,
};

const TO_CSV_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt to-csv",
    usage: TO_CSV_USAGE,
    help: TO_CSV_HELP,
    opts: TABLE_OPTS,
    has_positional: true,
};

const TO_JSON_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt to-json",
    usage: TO_JSON_USAGE,
    help: TO_JSON_HELP,
    opts: TABLE_OPTS,
    has_positional: true,
};

const VERSION_SPEC: SubSpec = SubSpec {
    prog: "md-table-fmt version",
    usage: VERSION_USAGE,
    help: VERSION_HELP,
    opts: &[],
    has_positional: false,
};

fn find_option<'a>(spec: &'a SubSpec, name: &str) -> Option<&'a OptSpec> {
    spec.opts.iter().find(|o| o.name == name)
}

enum SubOutcome<T> {
    Parsed { state: T, extras: Vec<String> },
    Help(&'static str),
    Error(String),
}

fn parse_sub<T>(
    spec: &SubSpec,
    args: &[String],
    mut state: T,
    mut apply: impl FnMut(&mut T, usize, Option<String>) -> Result<(), String>,
    mut positional: impl FnMut(&mut T, String) -> bool,
    required_check: impl Fn(&T) -> Result<(), String>,
) -> SubOutcome<T> {
    let mut extras: Vec<String> = Vec::new();
    let mut after_dd = false;
    let mut first_in_group: [Option<&OptSpec>; 4] = [None; 4];
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        if after_dd {
            if !positional(&mut state, tok.to_string()) {
                extras.push(tok.to_string());
            }
            i += 1;
            continue;
        }
        if tok == "--" {
            if !spec.has_positional {
                extras.extend(args[i..].iter().cloned());
                break;
            }
            after_dd = true;
            i += 1;
            continue;
        }
        if tok == "-h" || tok == "--help" {
            return SubOutcome::Help(spec.help);
        }
        if let Some(rest) = tok.strip_prefix("--help=") {
            return SubOutcome::Error(format!(
                "argument -h/--help: ignored explicit argument {}",
                py_repr_str(rest)
            ));
        }
        if !tok.starts_with("--") && tok.starts_with("-h") && tok.len() > 2 {
            return SubOutcome::Help(spec.help);
        }

        // Resolve the option name and an attached explicit value.
        let mut matched: Option<(&OptSpec, Option<String>)> = None;
        if tok.starts_with("--") {
            let (name, explicit) = match tok.split_once('=') {
                Some((left, right)) => (left, Some(right.to_string())),
                None => (tok, None),
            };
            if let Some(opt) = find_option(spec, name) {
                matched = Some((opt, explicit));
            }
        } else if tok.starts_with('-') && tok.len() > 2 && tok.is_char_boundary(2) {
            // Short option with attached value: `-cfoo` or `-c=foo`.
            let name = &tok[..2];
            if let Some(opt) = find_option(spec, name) {
                let rest = &tok[2..];
                let explicit = rest.strip_prefix('=').unwrap_or(rest);
                matched = Some((opt, Some(explicit.to_string())));
            }
        } else if let Some(opt) = find_option(spec, tok) {
            matched = Some((opt, None));
        }

        if let Some((opt, explicit)) = matched {
            if opt.kind == OptKind::Flag {
                if let Some(v) = explicit {
                    return SubOutcome::Error(format!(
                        "argument {}: ignored explicit argument {}",
                        opt.display,
                        py_repr_str(&v)
                    ));
                }
            }
            if let Some(g) = opt.group {
                if let Some(prev) = first_in_group[g] {
                    if prev.id != opt.id {
                        return SubOutcome::Error(format!(
                            "argument {}: not allowed with argument {}",
                            opt.display, prev.display
                        ));
                    }
                } else {
                    first_in_group[g] = Some(opt);
                }
            }
            let (value, next_i) = if opt.kind == OptKind::Flag {
                (None, i + 1)
            } else {
                match explicit {
                    Some(v) => (Some(v), i + 1),
                    None => match args.get(i + 1) {
                        Some(next) if !is_option_like(next) => (Some(next.clone()), i + 2),
                        _ => {
                            return SubOutcome::Error(format!(
                                "argument {}: expected one argument",
                                opt.display
                            ));
                        }
                    },
                }
            };
            if opt.kind == OptKind::Int {
                if let Some(v) = &value {
                    if py_int_parse(v).is_none() {
                        return SubOutcome::Error(format!(
                            "argument {}: invalid int value: {}",
                            opt.display,
                            py_repr_str(v)
                        ));
                    }
                }
            }
            if let Err(msg) = apply(&mut state, opt.id, value) {
                return SubOutcome::Error(msg);
            }
            i = next_i;
            continue;
        }
        if is_option_like(tok) {
            extras.push(tok.to_string());
            i += 1;
            continue;
        }
        if !positional(&mut state, tok.to_string()) {
            extras.push(tok.to_string());
        }
        i += 1;
    }
    if let Err(msg) = required_check(&state) {
        return SubOutcome::Error(msg);
    }
    SubOutcome::Parsed { state, extras }
}

struct FmtArgs {
    file: String,
    write: bool,
    check: bool,
    output: Option<String>,
    align_numbers: bool,
    max_width: Option<i64>,
}

struct CsvArgs {
    file: Option<String>,
    delimiter: String,
    headers: bool,
    output: Option<String>,
}

struct JsonArgs {
    file: Option<String>,
    columns: Option<String>,
    output: Option<String>,
}

struct TableArgs {
    file: Option<String>,
    table: i64,
    output: Option<String>,
}

// --------------------------------------------------------------------------- I/O helpers

fn strerror_text(errno: i32) -> Option<&'static str> {
    Some(match errno {
        1 => "Operation not permitted",
        2 => "No such file or directory",
        5 => "Input/output error",
        9 => "Bad file descriptor",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        17 => "File exists",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        24 => "Too many open files",
        28 => "No space left on device",
        30 => "Read-only file system",
        36 => "File name too long",
        40 => "Too many levels of symbolic links",
        _ => return None,
    })
}

fn strerror_only(err: &std::io::Error) -> String {
    match err.raw_os_error() {
        Some(code) => strerror_text(code)
            .map(|s| s.to_string())
            .unwrap_or_else(|| err.to_string()),
        None => err.to_string(),
    }
}

fn read_input(path: Option<&str>) -> Result<String, TableFmtError> {
    if path.is_none() || path == Some("-") {
        let mut buf: Vec<u8> = Vec::new();
        std::io::stdin().read_to_end(&mut buf).map_err(|exc| {
            TableFmtError::new(format!("cannot read stdin: {}", strerror_only(&exc)))
        })?;
        return String::from_utf8(buf)
            .map_err(|_| TableFmtError::new("stdin: not valid UTF-8 text"));
    }
    let path = path.unwrap();
    let p = Path::new(path);
    let meta = fs::metadata(p).ok();
    let Some(meta) = meta else {
        return Err(TableFmtError::new(format!("file not found: {path}")));
    };
    if meta.is_dir() {
        return Err(TableFmtError::new(format!("not a file: {path}")));
    }
    let bytes = fs::read(p).map_err(|exc| {
        TableFmtError::new(format!("cannot read {path}: {}", strerror_only(&exc)))
    })?;
    let text = String::from_utf8(bytes)
        .map_err(|_| TableFmtError::new(format!("{path}: not valid UTF-8 text")))?;
    Ok(universal_newlines(&text))
}

fn write_output(path: &str, text: &str) -> Result<(), TableFmtError> {
    let normalized = normalise_path(path);
    // p.parent.mkdir(parents=True, exist_ok=True)
    let parent = match normalized.rfind('/') {
        Some(0) => "/".to_string(),
        Some(idx) => normalized[..idx].to_string(),
        None => String::new(),
    };
    if !parent.is_empty() && parent != "." && parent != "/" {
        if let Err(exc) = fs::create_dir_all(&parent) {
            return Err(TableFmtError::new(format!(
                "cannot write {path}: {}",
                strerror_only(&exc)
            )));
        }
    }
    if let Err(exc) = fs::write(&normalized, text.as_bytes()) {
        return Err(TableFmtError::new(format!(
            "cannot write {path}: {}",
            strerror_only(&exc)
        )));
    }
    Ok(())
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|s| !s.is_empty())
}

fn emit(text: &str, output: &Option<String>, label: &str) -> Result<(), TableFmtError> {
    if let Some(out) = non_empty(output) {
        write_output(out, text)?;
        write_stderr(&format!("{TOOL_NAME}: wrote {out} ({label})\n"));
    } else {
        write_stdout(text);
    }
    Ok(())
}

// --------------------------------------------------------------------------- commands

fn cmd_fmt(args: &FmtArgs) -> Result<i32, TableFmtError> {
    if let Some(mw) = args.max_width {
        if mw < 1 {
            return Err(TableFmtError::new("--max-width must be a positive integer"));
        }
    }
    let file_path = Some(args.file.as_str()).filter(|p| *p != "-");
    let text = read_input(file_path)?;
    let label = if args.file == "-" {
        "-".to_string()
    } else {
        args.file.clone()
    };
    let max_width = args.max_width.map(|v| v as usize);

    if args.check {
        let report = check_document(&text, &label, args.align_numbers, max_width);
        write_stdout(&render_check_report(&report));
        return Ok(if report.passed() { EXIT_OK } else { EXIT_FAIL });
    }

    let document = format_document(&text, args.align_numbers);
    let violations = find_width_violations(&document, max_width);
    if !violations.is_empty() {
        let details: Vec<String> = violations
            .iter()
            .map(|v| {
                format!(
                    "table {} column {} \"{}\" is {} wide",
                    v.table, v.column, v.header, v.width
                )
            })
            .collect();
        write_stderr(&format!(
            "{TOOL_NAME}: error: --max-width {} exceeded: {}; nothing was written\n",
            args.max_width.unwrap_or(0),
            details.join("; ")
        ));
        return Ok(EXIT_FAIL);
    }

    if args.write {
        if args.file == "-" {
            return Err(TableFmtError::new(
                "--write needs a file path (cannot write to stdin)",
            ));
        }
        if document.text == text {
            write_stderr(&format!(
                "{TOOL_NAME}: {label} is already formatted ({} table(s))\n",
                document.tables
            ));
            return Ok(EXIT_OK);
        }
        write_output(&args.file, &document.text)?;
        write_stderr(&format!(
            "{TOOL_NAME}: wrote {label} ({} of {} table(s) reformatted)\n",
            document.changed_tables(),
            document.tables
        ));
        return Ok(EXIT_OK);
    }

    if let Some(out) = non_empty(&args.output) {
        write_output(out, &document.text)?;
        write_stderr(&format!(
            "{TOOL_NAME}: wrote {out} ({} table(s) formatted)\n",
            document.tables
        ));
        return Ok(EXIT_OK);
    }

    write_stdout(&document.text);
    Ok(EXIT_OK)
}

fn rows_from_markdown(markdown: &str) -> usize {
    markdown.matches('\n').count().saturating_sub(2)
}

fn cmd_from_csv(args: &CsvArgs) -> Result<i32, TableFmtError> {
    let text = read_input(args.file.as_deref())?;
    let delimiter = parse_delimiter(&args.delimiter)?;
    let markdown = csv_to_markdown(&text, delimiter, args.headers)?;
    let rows = rows_from_markdown(&markdown);
    let label = format!("from-csv, {rows} row(s)");
    emit(&markdown, &args.output, &label)?;
    Ok(EXIT_OK)
}

fn cmd_from_json(args: &JsonArgs) -> Result<i32, TableFmtError> {
    let text = read_input(args.file.as_deref())?;
    let columns = parse_columns_arg(args.columns.as_deref())?;
    let markdown = json_to_markdown(&text, columns)?;
    let rows = rows_from_markdown(&markdown);
    let label = format!("from-json, {rows} row(s)");
    emit(&markdown, &args.output, &label)?;
    Ok(EXIT_OK)
}

fn cmd_to_csv(args: &TableArgs) -> Result<i32, TableFmtError> {
    let text = read_input(args.file.as_deref())?;
    let tables = parse_tables(&text);
    let table = select_table(&tables, args.table)?;
    let csv_text = table_to_csv(table);
    let label = format!("table {}, {} row(s)", args.table, table.rows.len());
    emit(&csv_text, &args.output, &label)?;
    Ok(EXIT_OK)
}

fn cmd_to_json(args: &TableArgs) -> Result<i32, TableFmtError> {
    let text = read_input(args.file.as_deref())?;
    let tables = parse_tables(&text);
    let table = select_table(&tables, args.table)?;
    let json_text = table_to_json(table);
    let label = format!("table {}, {} row(s)", args.table, table.rows.len());
    emit(&json_text, &args.output, &label)?;
    Ok(EXIT_OK)
}

fn finish<T>(outcome: SubOutcome<T>, spec: &SubSpec, top_extras: Vec<String>) -> Result<T, i32> {
    match outcome {
        SubOutcome::Help(text) => {
            write_stdout(text);
            Err(EXIT_OK)
        }
        SubOutcome::Error(msg) => Err(sub_error(spec.usage, spec.prog, &msg)),
        SubOutcome::Parsed { state, extras } => {
            let mut all_extras = top_extras;
            all_extras.extend(extras);
            if !all_extras.is_empty() {
                return Err(top_error(&format!(
                    "unrecognized arguments: {}",
                    all_extras.join(" ")
                )));
            }
            Ok(state)
        }
    }
}

fn dispatch_error(result: Result<i32, TableFmtError>) -> i32 {
    match result {
        Ok(code) => code,
        Err(exc) => run_error(&exc.0),
    }
}

pub fn run(args: &[String]) -> i32 {
    let mut top_extras: Vec<String> = Vec::new();
    let mut command: Option<String> = None;
    let mut sub_args: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        if tok == "--" {
            if i + 1 < args.len() {
                command = Some(args[i + 1].clone());
                sub_args = args[i + 2..].to_vec();
            } else {
                top_extras.push("--".to_string());
            }
            break;
        }
        if tok == "-h" || tok == "--help" {
            write_stdout(TOP_HELP);
            return EXIT_OK;
        }
        if let Some(rest) = tok.strip_prefix("--help=") {
            return top_error(&format!(
                "argument -h/--help: ignored explicit argument {}",
                py_repr_str(rest)
            ));
        }
        if !tok.starts_with("--") && tok.starts_with("-h") && tok.len() > 2 {
            write_stdout(TOP_HELP);
            return EXIT_OK;
        }
        if tok == "--version" {
            write_stdout(&format!("{TOOL_NAME} {VERSION}\n"));
            return EXIT_OK;
        }
        if let Some(rest) = tok.strip_prefix("--version=") {
            return top_error(&format!(
                "argument --version: ignored explicit argument {}",
                py_repr_str(rest)
            ));
        }
        if is_option_like(tok) {
            top_extras.push(tok.to_string());
            i += 1;
            continue;
        }
        command = Some(tok.to_string());
        sub_args = args[i + 1..].to_vec();
        break;
    }

    let Some(command) = command else {
        if !top_extras.is_empty() {
            return top_error(&format!("unrecognized arguments: {}", top_extras.join(" ")));
        }
        write_stderr(TOP_HELP);
        return EXIT_USAGE;
    };
    const COMMANDS: &[&str] = &[
        "fmt",
        "from-csv",
        "from-json",
        "to-csv",
        "to-json",
        "version",
    ];
    if !COMMANDS.contains(&command.as_str()) {
        return top_error(&format!(
            "argument COMMAND: invalid choice: {} (choose from fmt, from-csv, from-json, to-csv, to-json, version)",
            py_repr_str(&command)
        ));
    }

    match command.as_str() {
        "fmt" => {
            let initial = FmtArgs {
                file: "-".to_string(),
                write: false,
                check: false,
                output: None,
                align_numbers: false,
                max_width: None,
            };
            let mut positionals = 0usize;
            let outcome = parse_sub::<FmtArgs>(
                &FMT_SPEC,
                &sub_args,
                initial,
                |state, id, value| {
                    match id {
                        0 => state.write = true,
                        1 => state.check = true,
                        2 => state.output = value,
                        3 => state.align_numbers = true,
                        4 => {
                            state.max_width =
                                Some(py_int_parse(&value.unwrap_or_default()).unwrap_or(0))
                        }
                        _ => {}
                    }
                    Ok(())
                },
                |state, tok| {
                    if positionals == 0 {
                        state.file = tok;
                        positionals += 1;
                        true
                    } else {
                        false
                    }
                },
                |_| Ok(()),
            );
            match finish(outcome, &FMT_SPEC, top_extras) {
                Ok(state) => dispatch_error(cmd_fmt(&state)),
                Err(code) => code,
            }
        }
        "from-csv" => {
            let initial = CsvArgs {
                file: None,
                delimiter: ",".to_string(),
                headers: false,
                output: None,
            };
            let mut positionals = 0usize;
            let outcome = parse_sub::<CsvArgs>(
                &FROM_CSV_SPEC,
                &sub_args,
                initial,
                |state, id, value| {
                    match id {
                        0 => state.delimiter = value.unwrap_or_default(),
                        1 => state.headers = true,
                        2 => state.output = value,
                        _ => {}
                    }
                    Ok(())
                },
                |state, tok| {
                    if positionals == 0 {
                        state.file = Some(tok);
                        positionals += 1;
                        true
                    } else {
                        false
                    }
                },
                |state| {
                    if state.file.is_some() {
                        Ok(())
                    } else {
                        Err("the following arguments are required: FILE".to_string())
                    }
                },
            );
            match finish(outcome, &FROM_CSV_SPEC, top_extras) {
                Ok(state) => dispatch_error(cmd_from_csv(&state)),
                Err(code) => code,
            }
        }
        "from-json" => {
            let initial = JsonArgs {
                file: None,
                columns: None,
                output: None,
            };
            let mut positionals = 0usize;
            let outcome = parse_sub::<JsonArgs>(
                &FROM_JSON_SPEC,
                &sub_args,
                initial,
                |state, id, value| {
                    match id {
                        0 => state.columns = value,
                        1 => state.output = value,
                        _ => {}
                    }
                    Ok(())
                },
                |state, tok| {
                    if positionals == 0 {
                        state.file = Some(tok);
                        positionals += 1;
                        true
                    } else {
                        false
                    }
                },
                |state| {
                    if state.file.is_some() {
                        Ok(())
                    } else {
                        Err("the following arguments are required: FILE".to_string())
                    }
                },
            );
            match finish(outcome, &FROM_JSON_SPEC, top_extras) {
                Ok(state) => dispatch_error(cmd_from_json(&state)),
                Err(code) => code,
            }
        }
        "to-csv" => {
            let initial = TableArgs {
                file: None,
                table: 0,
                output: None,
            };
            let mut positionals = 0usize;
            let outcome = parse_sub::<TableArgs>(
                &TO_CSV_SPEC,
                &sub_args,
                initial,
                |state, id, value| {
                    match id {
                        0 => state.table = py_int_parse(&value.unwrap_or_default()).unwrap_or(0),
                        1 => state.output = value,
                        _ => {}
                    }
                    Ok(())
                },
                |state, tok| {
                    if positionals == 0 {
                        state.file = Some(tok);
                        positionals += 1;
                        true
                    } else {
                        false
                    }
                },
                |state| {
                    if state.file.is_some() {
                        Ok(())
                    } else {
                        Err("the following arguments are required: FILE".to_string())
                    }
                },
            );
            match finish(outcome, &TO_CSV_SPEC, top_extras) {
                Ok(state) => dispatch_error(cmd_to_csv(&state)),
                Err(code) => code,
            }
        }
        "to-json" => {
            let initial = TableArgs {
                file: None,
                table: 0,
                output: None,
            };
            let mut positionals = 0usize;
            let outcome = parse_sub::<TableArgs>(
                &TO_JSON_SPEC,
                &sub_args,
                initial,
                |state, id, value| {
                    match id {
                        0 => state.table = py_int_parse(&value.unwrap_or_default()).unwrap_or(0),
                        1 => state.output = value,
                        _ => {}
                    }
                    Ok(())
                },
                |state, tok| {
                    if positionals == 0 {
                        state.file = Some(tok);
                        positionals += 1;
                        true
                    } else {
                        false
                    }
                },
                |state| {
                    if state.file.is_some() {
                        Ok(())
                    } else {
                        Err("the following arguments are required: FILE".to_string())
                    }
                },
            );
            match finish(outcome, &TO_JSON_SPEC, top_extras) {
                Ok(state) => dispatch_error(cmd_to_json(&state)),
                Err(code) => code,
            }
        }
        _ => {
            let outcome = parse_sub::<()>(
                &VERSION_SPEC,
                &sub_args,
                (),
                |_, _, _| Ok(()),
                |_, _| false,
                |_| Ok(()),
            );
            match finish(outcome, &VERSION_SPEC, top_extras) {
                Ok(()) => {
                    write_stdout(&format!("{TOOL_NAME} {VERSION}\n"));
                    EXIT_OK
                }
                Err(code) => code,
            }
        }
    }
}
