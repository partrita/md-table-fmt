//! Parse, align and check pipe Markdown tables.
//!
//! * Tables are recognised outside fenced code blocks (```` ``` ```` / `~~~`).
//! * Escaped pipes `\|` never split a cell; pipes inside inline code spans are kept in the cell.
//! * Alignment markers (`:---`, `:---:`, `---:`) are preserved; `--align-numbers` right-aligns
//!   numeric columns whose alignment was left unspecified (`---`).
//! * Character widths are computed from East Asian width tables so Hangul / CJK / full-width
//!   characters count as two columns.

use std::collections::HashMap;

use crate::pytext::py_strip;
use crate::width::{cell_width, is_decimal_digit};

pub const MIN_COL_WIDTH: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    None,
}

impl Align {
    pub fn as_str(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// 0-based index of the header line.
    pub start_line: usize,
    /// Exclusive end line.
    pub end_line: usize,
    pub header: Vec<String>,
    pub alignments: Vec<Align>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn ncols(&self) -> usize {
        self.header.len()
    }
}

/// Python `_is_escaped(s, idx)` over code points.
fn is_escaped(chars: &[char], idx: usize) -> bool {
    let mut backslashes = 0usize;
    let mut i = idx as isize - 1;
    while i >= 0 && chars[i as usize] == '\\' {
        backslashes += 1;
        i -= 1;
    }
    backslashes % 2 == 1
}

/// Split a pipe table row into trimmed cells.
///
/// Handles escaped pipes (`\|`), inline code spans (a `|` inside backticks does not split),
/// and optional leading/trailing pipes.
pub fn split_row(line: &str) -> Vec<String> {
    let trimmed = py_strip(line);
    let mut s: Vec<char> = trimmed.chars().collect();
    if s.first() == Some(&'|') {
        s.remove(0);
    }
    if s.last() == Some(&'|') && !is_escaped(&s, s.len() - 1) {
        s.pop();
    }

    let mut cells: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let n = s.len();
    while i < n {
        let ch = s[i];
        if ch == '\\' {
            let mut j = i;
            while j < n && s[j] == '\\' {
                j += 1;
            }
            let run = j - i;
            if j < n && s[j] == '|' && run % 2 == 1 {
                // the last backslash escapes the pipe; earlier pairs are literal backslashes
                for _ in 0..(run - 1) {
                    buf.push('\\');
                }
                buf.push_str("\\|");
                i = j + 1;
                continue;
            }
            for _ in 0..run {
                buf.push('\\');
            }
            i = j;
            continue;
        }
        if ch == '`' {
            let mut j = i;
            while j < n && s[j] == '`' {
                j += 1;
            }
            let ticks = j - i;
            let mut k = j;
            let mut close: Option<usize> = None;
            while k < n {
                if s[k] == '`' {
                    let mut m = k;
                    while m < n && s[m] == '`' {
                        m += 1;
                    }
                    if m - k == ticks {
                        close = Some(m);
                        break;
                    }
                    k = m;
                    continue;
                }
                k += 1;
            }
            if let Some(close) = close {
                for c in &s[i..close] {
                    buf.push(*c);
                }
                i = close;
                continue;
            }
            for c in &s[i..j] {
                buf.push(*c);
            }
            i = j;
            continue;
        }
        if ch == '|' {
            cells.push(py_strip(&buf).to_string());
            buf.clear();
            i += 1;
            continue;
        }
        buf.push(ch);
        i += 1;
    }
    cells.push(py_strip(&buf).to_string());
    cells
}

pub fn alignment_from_cell(cell: &str) -> Align {
    let c = py_strip(cell);
    let left = c.starts_with(':');
    let right = c.ends_with(':');
    if left && right {
        Align::Center
    } else if right {
        Align::Right
    } else if left {
        Align::Left
    } else {
        Align::None
    }
}

/// Python regex `^:?-+:?$` (cells are already stripped by `split_row`).
fn is_delim_cell(cell: &str) -> bool {
    let chars: Vec<char> = cell.chars().collect();
    if chars.is_empty() {
        return false;
    }
    let mut i = 0usize;
    let mut j = chars.len();
    if chars[i] == ':' {
        i += 1;
    }
    if j > i && chars[j - 1] == ':' {
        j -= 1;
    }
    if j <= i {
        return false;
    }
    chars[i..j].iter().all(|&c| c == '-')
}

pub fn is_delimiter_row(line: &str) -> bool {
    let s = py_strip(line);
    if !s.contains('|') || !s.contains('-') {
        return false;
    }
    let cells = split_row(s);
    if cells.is_empty() {
        return false;
    }
    cells.iter().all(|c| is_delim_cell(c))
}

/// Python `FENCE_OPEN_RE = ^ {0,3}(`{3,}|~{3,})` — returns (fence char, fence length).
fn fence_open(line: &str) -> Option<(char, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() && i < 4 && chars[i] == ' ' {
        i += 1;
    }
    if i > 3 || i >= chars.len() {
        return None;
    }
    let ch = chars[i];
    if ch != '`' && ch != '~' {
        return None;
    }
    let mut j = i;
    while j < chars.len() && chars[j] == ch {
        j += 1;
    }
    if j - i >= 3 {
        Some((ch, j - i))
    } else {
        None
    }
}

fn normalize_row(cells: Vec<String>, ncols: usize) -> Vec<String> {
    if cells.len() < ncols {
        let mut out = cells;
        out.resize(ncols, String::new());
        out
    } else {
        cells.into_iter().take(ncols).collect()
    }
}

/// Return every pipe table found outside fenced code blocks.
pub fn parse_tables(text: &str) -> Vec<Table> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut tables: Vec<Table> = Vec::new();
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;
    let mut i = 0usize;
    let n = lines.len();
    while i < n {
        let line = lines[i];
        if in_fence {
            let stripped = py_strip(line);
            if stripped.chars().count() >= fence_len
                && stripped.chars().all(|c| c == fence_char)
                && stripped.starts_with(&fence_char.to_string().repeat(fence_len))
            {
                in_fence = false;
            }
            i += 1;
            continue;
        }
        if let Some((ch, len)) = fence_open(line) {
            in_fence = true;
            fence_char = ch;
            fence_len = len;
            i += 1;
            continue;
        }
        if line.contains('|') && i + 1 < n && is_delimiter_row(lines[i + 1]) {
            let header = split_row(line);
            let delim_cells = split_row(lines[i + 1]);
            if header.len() == delim_cells.len() && !header.is_empty() {
                let ncols = header.len();
                let alignments: Vec<Align> =
                    delim_cells.iter().map(|c| alignment_from_cell(c)).collect();
                let mut rows: Vec<Vec<String>> = Vec::new();
                let mut j = i + 2;
                while j < n {
                    let body = lines[j];
                    let stripped = py_strip(body);
                    if stripped.is_empty() || !body.contains('|') || fence_open(body).is_some() {
                        break;
                    }
                    rows.push(normalize_row(split_row(body), ncols));
                    j += 1;
                }
                tables.push(Table {
                    start_line: i,
                    end_line: j,
                    header,
                    alignments,
                    rows,
                });
                i = j;
                continue;
            }
        }
        i += 1;
    }
    tables
}

/// Python `NUMERIC_RE = ^[-+]?[$₩€£¥]?(?:\d{1,3}(?:,\d{3})*|\d+)(?:\.\d+)?%?$`
/// where `\d` is any Unicode decimal digit (category Nd).
fn is_numeric_cell(value: &str) -> bool {
    let cs: Vec<char> = value.chars().collect();
    let n = cs.len();
    let digits_at = |from: usize| -> usize {
        let mut j = from;
        while j < n && is_decimal_digit(cs[j]) {
            j += 1;
        }
        j - from
    };
    let mut i = 0usize;
    if i < n && (cs[i] == '-' || cs[i] == '+') {
        i += 1;
    }
    if i < n && matches!(cs[i], '$' | '₩' | '€' | '£' | '¥') {
        i += 1;
    }

    // Alternative 1: \d{1,3}(?:,\d{3})*
    let run = digits_at(i);
    let max_k = run.min(3);
    for k in 1..=max_k {
        let mut p = i + k;
        let mut ok = true;
        while p < n && cs[p] == ',' {
            let g = digits_at(p + 1);
            if g != 3 {
                ok = false;
                break;
            }
            p += 4;
        }
        if ok && tail_ok(p, n, &cs, &digits_at) {
            return true;
        }
    }
    // Alternative 2: \d+
    run >= 1 && tail_ok(i + run, n, &cs, &digits_at)
}

/// Match the common suffix `(?:\.\d+)?%?$` starting at `p`.
fn tail_ok(p: usize, n: usize, cs: &[char], digits_at: &impl Fn(usize) -> usize) -> bool {
    let mut p = p;
    if p < n && cs[p] == '.' {
        let frac = digits_at(p + 1);
        if frac == 0 {
            return false;
        }
        p += 1 + frac;
    }
    if p < n && cs[p] == '%' {
        p += 1;
    }
    p == n
}

pub fn column_is_numeric(rows: &[Vec<String>], col: usize) -> bool {
    let mut values: Vec<&str> = Vec::new();
    for row in rows {
        if col < row.len() {
            let v = py_strip(&row[col]);
            if !v.is_empty() {
                values.push(v);
            }
        }
    }
    if values.is_empty() {
        return false;
    }
    values.iter().all(|v| is_numeric_cell(v))
}

pub fn effective_alignments(table: &Table, align_numbers: bool) -> Vec<Align> {
    let mut aligns = table.alignments.clone();
    if align_numbers {
        for (col, align) in aligns.iter_mut().enumerate() {
            if *align == Align::None && column_is_numeric(&table.rows, col) {
                *align = Align::Right;
            }
        }
    }
    aligns
}

fn delimiter_segment(alignment: Align, width: usize) -> String {
    match alignment {
        Align::Left => format!(":{}", "-".repeat(width - 1)),
        Align::Right => format!("{}:", "-".repeat(width - 1)),
        Align::Center => format!(":{}:", "-".repeat(width - 2)),
        Align::None => "-".repeat(width),
    }
}

pub fn pad_cell(cell: &str, width: usize, alignment: Align) -> String {
    let gap = width as isize - cell_width(cell) as isize;
    if gap <= 0 {
        return cell.to_string();
    }
    let gap = gap as usize;
    match alignment {
        Align::Right => format!("{}{}", " ".repeat(gap), cell),
        Align::Center => {
            let left = gap / 2;
            format!("{}{}{}", " ".repeat(left), cell, " ".repeat(gap - left))
        }
        _ => format!("{}{}", cell, " ".repeat(gap)),
    }
}

/// Return (formatted lines, column widths, effective alignments).
pub fn format_table(table: &Table, align_numbers: bool) -> (Vec<String>, Vec<usize>, Vec<Align>) {
    let aligns = effective_alignments(table, align_numbers);
    let mut widths: Vec<usize> = Vec::with_capacity(table.ncols());
    for col in 0..table.ncols() {
        let mut width = cell_width(&table.header[col]);
        for row in &table.rows {
            width = width.max(cell_width(&row[col]));
        }
        widths.push(MIN_COL_WIDTH.max(width));
    }

    let render = |cells: &[String]| -> String {
        let padded: Vec<String> = (0..table.ncols())
            .map(|col| pad_cell(&cells[col], widths[col], aligns[col]))
            .collect();
        format!("| {} |", padded.join(" | "))
    };

    let mut lines: Vec<String> = vec![render(&table.header)];
    let delim: Vec<String> = (0..table.ncols())
        .map(|c| delimiter_segment(aligns[c], widths[c]))
        .collect();
    lines.push(format!("| {} |", delim.join(" | ")));
    for row in &table.rows {
        lines.push(render(row));
    }
    (lines, widths, aligns)
}

#[derive(Debug, Clone)]
pub struct TableFormatInfo {
    /// 1-based table number.
    pub number: usize,
    /// 0-based index of the header line in the source.
    pub start_line: usize,
    /// Exclusive end line.
    pub end_line: usize,
    pub header: Vec<String>,
    pub lines: Vec<String>,
    pub widths: Vec<usize>,
    pub aligns: Vec<Align>,
    pub changed: bool,
}

#[derive(Debug, Clone)]
pub struct FormattedDocument {
    pub text: String,
    pub tables: usize,
    pub table_infos: Vec<TableFormatInfo>,
}

impl FormattedDocument {
    pub fn changed_tables(&self) -> usize {
        self.table_infos.iter().filter(|info| info.changed).count()
    }
}

/// Format every table in a Markdown document; everything else is copied verbatim.
pub fn format_document(text: &str, align_numbers: bool) -> FormattedDocument {
    let crlf = text.contains("\r\n");
    let text_owned;
    let text = if crlf {
        text_owned = text.replace("\r\n", "\n");
        text_owned.as_str()
    } else {
        text
    };
    let trailing_newline = text.ends_with('\n');
    let mut lines: Vec<&str> = text.split('\n').collect();
    if trailing_newline {
        lines.pop();
    }
    let tables = parse_tables(&lines.join("\n"));
    let mut out_lines: Vec<String> = Vec::new();
    let mut infos: Vec<TableFormatInfo> = Vec::new();
    let mut pos = 0usize;
    for (idx, table) in tables.iter().enumerate() {
        let number = idx + 1;
        out_lines.extend(lines[pos..table.start_line].iter().map(|s| s.to_string()));
        let (formatted, widths, aligns) = format_table(table, align_numbers);
        let original: Vec<String> = lines[table.start_line..table.end_line]
            .iter()
            .map(|s| s.to_string())
            .collect();
        infos.push(TableFormatInfo {
            number,
            start_line: table.start_line,
            end_line: table.end_line,
            header: table.header.clone(),
            lines: formatted.clone(),
            widths,
            aligns,
            changed: formatted != original,
        });
        out_lines.extend(formatted);
        pos = table.end_line;
    }
    out_lines.extend(lines[pos..].iter().map(|s| s.to_string()));
    let mut new_text = out_lines.join("\n");
    if trailing_newline {
        new_text.push('\n');
    }
    if crlf {
        new_text = new_text.replace('\n', "\r\n");
    }
    FormattedDocument {
        text: new_text,
        tables: tables.len(),
        table_infos: infos,
    }
}

#[derive(Debug, Clone)]
pub struct WidthViolation {
    /// 1-based table number.
    pub table: usize,
    /// 1-based column number.
    pub column: usize,
    pub header: String,
    pub width: usize,
    pub max_width: usize,
}

pub fn find_width_violations(
    document: &FormattedDocument,
    max_width: Option<usize>,
) -> Vec<WidthViolation> {
    let Some(max_width) = max_width else {
        return Vec::new();
    };
    let mut violations: Vec<WidthViolation> = Vec::new();
    for info in &document.table_infos {
        for (col, &width) in info.widths.iter().enumerate() {
            if width > max_width {
                violations.push(WidthViolation {
                    table: info.number,
                    column: col + 1,
                    header: info.header.get(col).cloned().unwrap_or_default(),
                    width,
                    max_width,
                });
            }
        }
    }
    violations
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub file: String,
    pub tables: usize,
    pub table_infos: Vec<TableFormatInfo>,
    pub width_violations: Vec<WidthViolation>,
    pub max_width: Option<usize>,
}

impl CheckReport {
    pub fn failed_tables(&self) -> Vec<&TableFormatInfo> {
        self.table_infos
            .iter()
            .filter(|info| info.changed)
            .collect()
    }

    pub fn passed(&self) -> bool {
        self.failed_tables().is_empty() && self.width_violations.is_empty()
    }
}

pub fn check_document(
    text: &str,
    file_label: &str,
    align_numbers: bool,
    max_width: Option<usize>,
) -> CheckReport {
    let document = format_document(text, align_numbers);
    let violations = find_width_violations(&document, max_width);
    CheckReport {
        file: file_label.to_string(),
        tables: document.tables,
        table_infos: document.table_infos,
        width_violations: violations,
        max_width,
    }
}

pub fn render_check_report(report: &CheckReport) -> String {
    let mut lines: Vec<String> = vec![
        "md-table-fmt fmt --check".to_string(),
        format!("  file   : {}", report.file),
        format!("  tables : {}", report.tables),
        String::new(),
    ];
    let mut violations_by_table: HashMap<usize, Vec<&WidthViolation>> = HashMap::new();
    for violation in &report.width_violations {
        violations_by_table
            .entry(violation.table)
            .or_default()
            .push(violation);
    }
    if report.table_infos.is_empty() {
        lines.push("  (no pipe tables found)".to_string());
    }
    for info in &report.table_infos {
        let mut notes: Vec<String> = Vec::new();
        if info.changed {
            notes.push("needs formatting".to_string());
        }
        if let Some(list) = violations_by_table.get(&info.number) {
            for violation in list {
                notes.push(format!(
                    "column {} \"{}\" is {} wide (max-width {})",
                    violation.column, violation.header, violation.width, violation.max_width
                ));
            }
        }
        let status = if notes.is_empty() { "OK" } else { "FAIL" };
        let detail = notes.join("; ");
        let mut line = format!(
            "  [{}] line {:<4} {}",
            info.number,
            info.start_line + 1,
            status
        );
        if !detail.is_empty() {
            line.push_str("  ");
            line.push_str(&detail);
        }
        lines.push(line);
    }
    lines.push(String::new());
    if report.passed() {
        let suffix = match report.max_width {
            Some(mw) => format!(", --max-width {} satisfied", mw),
            None => String::new(),
        };
        lines.push(format!(
            "Result: OK — {} table(s) formatted{}",
            report.tables, suffix
        ));
    } else {
        let failed = report.failed_tables().len();
        let mut parts: Vec<String> = Vec::new();
        if failed > 0 {
            parts.push(format!(
                "{} of {} table(s) need formatting",
                failed, report.tables
            ));
        } else {
            parts.push(format!("0 of {} table(s) need formatting", report.tables));
        }
        if !report.width_violations.is_empty() {
            parts.push(format!(
                "{} column(s) exceed --max-width {}",
                report.width_violations.len(),
                report.max_width.unwrap_or(0)
            ));
        }
        lines.push(format!("Result: FAIL — {}", parts.join(", ")));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_row_basic_and_optional_pipes() {
        assert_eq!(split_row("| a | b |"), vec!["a", "b"]);
        assert_eq!(split_row("a | b"), vec!["a", "b"]);
        assert_eq!(split_row("| a | b"), vec!["a", "b"]);
        assert_eq!(split_row("a | b |"), vec!["a", "b"]);
        assert_eq!(split_row("|  a  |   b |  "), vec!["a", "b"]);
        assert_eq!(split_row("| | x |"), vec!["", "x"]);
        assert_eq!(split_row("|"), vec![""]);
    }

    #[test]
    fn split_row_escaped_pipe_and_backslash() {
        assert_eq!(split_row(r"| a \| b | c |"), vec![r"a \| b", "c"]);
        assert_eq!(split_row(r"| a \\| b |"), vec![r"a \\", "b"]);
        assert_eq!(
            split_row(r"| 海外 \| 이스케이프 |"),
            vec![r"海外 \| 이스케이프"]
        );
    }

    #[test]
    fn split_row_keeps_pipes_inside_code_spans() {
        assert_eq!(split_row("| `a|b` | c |"), vec!["`a|b`", "c"]);
        assert_eq!(split_row("| ``x|y`` | z |"), vec!["``x|y``", "z"]);
        assert_eq!(split_row("| `|` | `a` | b |"), vec!["`|`", "`a`", "b"]);
        assert_eq!(split_row("| `oops | b |"), vec!["`oops", "b"]);
    }

    #[test]
    fn is_delimiter_row_cases() {
        assert!(is_delimiter_row("|---|:---:|---:|"));
        assert!(is_delimiter_row("--- | ---"));
        assert!(is_delimiter_row("| :- | -: |"));
        assert!(!is_delimiter_row("| a | b |"));
        assert!(!is_delimiter_row("---"));
        assert!(!is_delimiter_row(""));
    }

    #[test]
    fn alignment_from_cell_cases() {
        assert_eq!(alignment_from_cell("---"), Align::None);
        assert_eq!(alignment_from_cell(":---"), Align::Left);
        assert_eq!(alignment_from_cell("---:"), Align::Right);
        assert_eq!(alignment_from_cell(":---:"), Align::Center);
        assert_eq!(alignment_from_cell(":-:"), Align::Center);
    }

    const SIMPLE: &str =
        "intro\n| 이름 | 점수 |\n|---|:---:|\n| 김 | 90 |\n| 홍길동 | 100 |\noutro\n";

    #[test]
    fn parse_tables_basic() {
        let tables = parse_tables(SIMPLE);
        assert_eq!(tables.len(), 1);
        let table = &tables[0];
        assert_eq!(table.start_line, 1);
        assert_eq!(table.end_line, 5);
        assert_eq!(table.header, vec!["이름", "점수"]);
        assert_eq!(table.alignments, vec![Align::None, Align::Center]);
        assert_eq!(table.rows, vec![vec!["김", "90"], vec!["홍길동", "100"]]);
    }

    #[test]
    fn parse_tables_skips_fenced_code() {
        let text = "```md\n| not | a | table |\n|---|---|---|\n| x | y | z |\n```\n\n~~~text\n| also | not |\n|---|---|\n~~~\n\n| real | one |\n| --- | --- |\n| 1 | 2 |\n";
        let tables = parse_tables(text);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].header, vec!["real", "one"]);
        assert_eq!(tables[0].start_line, 11);
    }

    #[test]
    fn parse_tables_handles_longer_fence_containing_triple_backticks() {
        let text = "````md\n```\n| fake | table |\n|---|---|\n```\n````\n\n| ok | yes |\n|---|---|\n| 1 | 2 |\n";
        let tables = parse_tables(text);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].header, vec!["ok", "yes"]);
    }

    #[test]
    fn parse_tables_requires_matching_delimiter_column_count() {
        let text = "| a | b |\n|---|\n| 1 | 2 |\n";
        assert!(parse_tables(text).is_empty());
    }

    #[test]
    fn parse_tables_ragged_rows_are_padded_and_truncated() {
        let text = "| a | b |\n|---|---|\n| 1 |\n| 1 | 2 | 3 |\n";
        let tables = parse_tables(text);
        assert_eq!(tables[0].rows, vec![vec!["1", ""], vec!["1", "2"]]);
    }

    #[test]
    fn parse_tables_multiple_and_outside_pipes() {
        let text =
            "\na | b\n--- | ---\n1 | 2\n\ntext between\n\n항목 | 값\n:--- | ---:\n응답 | 12\n";
        let tables = parse_tables(text);
        assert_eq!(tables.len(), 2);
        assert_eq!(tables[0].header, vec!["a", "b"]);
        assert_eq!(tables[1].header, vec!["항목", "값"]);
        assert_eq!(tables[1].alignments, vec![Align::Left, Align::Right]);
        assert_eq!(tables[1].rows, vec![vec!["응답", "12"]]);
    }

    #[test]
    fn parse_tables_table_ends_at_blank_line_or_non_pipe_line() {
        let text = "| a | b |\n|---|---|\n| 1 | 2 |\nnot a row\n| 3 | 4 |\n";
        let tables = parse_tables(text);
        assert_eq!(tables[0].rows, vec![vec!["1", "2"]]);
        assert_eq!(tables[0].end_line, 3);
    }

    #[test]
    fn parse_tables_single_column() {
        let text = "| only |\n| --- |\n| value |\n";
        let tables = parse_tables(text);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].rows, vec![vec!["value"]]);
    }

    #[test]
    fn column_is_numeric_cases() {
        let rows = vec![
            vec!["1".to_string(), "x".to_string()],
            vec!["3,420".to_string(), "y".to_string()],
            vec!["+12.5%".to_string(), "z".to_string()],
            vec!["".to_string(), "w".to_string()],
        ];
        assert!(column_is_numeric(&rows, 0));
        assert!(!column_is_numeric(&rows, 1));
        assert!(!column_is_numeric(
            &[vec!["".to_string(), "".to_string()]],
            0
        ));
        let rows2 = vec![
            vec!["₩1,000".to_string()],
            vec!["-3.2%".to_string()],
            vec!["0%".to_string()],
            vec!["5700".to_string()],
        ];
        assert!(column_is_numeric(&rows2, 0));
        let rows3 = vec![vec!["2026-12-29".to_string()], vec!["1.2.3".to_string()]];
        assert!(!column_is_numeric(&rows3, 0));
    }

    #[test]
    fn format_table_aligns_korean_and_numbers() {
        let tables = parse_tables("| 이름 | 점수 |\n|---|---|\n| 김 | 90 |\n| 홍길동 | 100 |\n");
        let (lines, widths, aligns) = format_table(&tables[0], true);
        assert_eq!(widths, vec![6, 4]);
        assert_eq!(aligns, vec![Align::None, Align::Right]);
        assert_eq!(
            lines,
            vec![
                "| 이름   | 점수 |",
                "| ------ | ---: |",
                "| 김     |   90 |",
                "| 홍길동 |  100 |"
            ]
        );
        for line in &lines {
            assert_eq!(cell_width(line), 17);
        }
    }

    #[test]
    fn format_table_without_align_numbers_keeps_default_left() {
        let tables = parse_tables("| 이름 | 점수 |\n|---|---|\n| 김 | 90 |\n| 홍길동 | 100 |\n");
        let (lines, _, aligns) = format_table(&tables[0], false);
        assert_eq!(aligns, vec![Align::None, Align::None]);
        assert_eq!(
            lines,
            vec![
                "| 이름   | 점수 |",
                "| ------ | ---- |",
                "| 김     | 90   |",
                "| 홍길동 | 100  |"
            ]
        );
    }

    #[test]
    fn align_numbers_respects_explicit_alignment() {
        let tables = parse_tables("| a | b | c |\n|:---|---:|---:|\n| 1 | 2 | 3 |\n");
        let (_, _, aligns) = format_table(&tables[0], true);
        assert_eq!(aligns, vec![Align::Left, Align::Right, Align::Right]);
        let tables2 = parse_tables("| a |\n|:---|\n| 1 |\n");
        let (_, _, aligns2) = format_table(&tables2[0], true);
        assert_eq!(aligns2, vec![Align::Left]);
    }

    #[test]
    fn center_and_right_padding() {
        let tables = parse_tables("| h |\n|:---:|\n| 가 |\n| 가나다 |\n");
        let (lines, widths, _) = format_table(&tables[0], false);
        assert_eq!(widths, vec![6]);
        assert_eq!(lines[0], "|   h    |");
        assert_eq!(lines[1], "| :----: |");
        assert_eq!(lines[2], "|   가   |");
        assert_eq!(lines[3], "| 가나다 |");

        let tables_r = parse_tables("| h |\n|---:|\n| a |\n| bbb |\n");
        let (lines_r, _, _) = format_table(&tables_r[0], false);
        assert_eq!(lines_r[0], "|   h |");
        assert_eq!(lines_r[2], "|   a |");
        assert_eq!(lines_r[3], "| bbb |");
    }

    #[test]
    fn minimum_column_width_three() {
        let tables = parse_tables("| a |\n|---|\n| b |\n");
        let (lines, widths, _) = format_table(&tables[0], false);
        assert_eq!(widths, vec![3]);
        assert_eq!(lines, vec!["| a   |", "| --- |", "| b   |"]);
    }

    #[test]
    fn escaped_pipe_padding_uses_rendered_width() {
        let tables = parse_tables("| k |\n|---|\n| a \\| b |\n| longcell |\n");
        let (lines, widths, _) = format_table(&tables[0], false);
        assert_eq!(widths, vec![8]);
        assert_eq!(lines[2], "| a \\| b    |");
        assert_eq!(lines[3], "| longcell |");
    }

    #[test]
    fn format_document_preserves_text_and_fences() {
        let doc = format_document(SIMPLE, true);
        assert_eq!(doc.tables, 1);
        assert_eq!(doc.changed_tables(), 1);
        assert!(doc.text.contains("intro\n"));
        assert!(doc.text.contains("outro\n"));
        assert!(!doc.text.contains("```"));
        assert!(doc.text.starts_with("intro\n| 이름   | 점수 |\n"));
    }

    #[test]
    fn format_document_does_not_touch_code_fence_tables() {
        let text = "before\n\n```text\n| not | a | table |\n|---|---|---|\n| inside | code | fence |\n```\n\nafter\n";
        let doc = format_document(text, false);
        assert_eq!(doc.tables, 0);
        assert_eq!(doc.text, text);
    }

    #[test]
    fn format_document_no_trailing_newline_is_preserved() {
        let text = "| a |\n|---|\n| b |";
        let doc = format_document(text, false);
        assert_eq!(doc.text, "| a   |\n| --- |\n| b   |");
        let text_nl = "| a |\n|---|\n| b |\n";
        assert_eq!(
            format_document(text_nl, false).text,
            "| a   |\n| --- |\n| b   |\n"
        );
    }

    #[test]
    fn format_document_crlf_is_preserved() {
        let text = "intro\r\n| a |\r\n|---|\r\n| b |\r\n";
        let doc = format_document(text, false);
        assert_eq!(doc.text, "intro\r\n| a   |\r\n| --- |\r\n| b   |\r\n");
    }

    #[test]
    fn format_document_is_idempotent() {
        let messy = "| 지점 | 매출 | 비고 |\n|---|--:|---|\n| 강남 | 1250000 | 리뉴얼 |\n| Seoul Forest | 42 | `a|b` 코드 |\n| 東京 | 300000 | 海外 \\| 이스케이프 |\n";
        let once = format_document(messy, true).text;
        let twice = format_document(&once, true).text;
        assert_eq!(once, twice);
        let third = format_document(&once, false).text;
        assert_eq!(third, once);
    }

    #[test]
    fn check_document_reports_changes_and_widths() {
        let messy = "| 이름 | 점수 |\n|---|--:|\n| 김 | 90 |\n| 홍길동 | 100 |\n";
        let report = check_document(messy, "doc.md", false, None);
        assert_eq!(report.tables, 1);
        assert!(!report.passed());
        assert_eq!(report.failed_tables().len(), 1);

        let formatted = format_document(messy, false).text;
        let ok_report = check_document(&formatted, "doc.md", false, None);
        assert!(ok_report.passed());
        let rendered = render_check_report(&ok_report);
        assert!(rendered.contains("Result: OK"));
        assert!(rendered.contains("doc.md"));

        let wide = check_document(&formatted, "doc.md", false, Some(4));
        assert!(!wide.passed());
        assert_eq!(wide.width_violations.len(), 1);
        assert_eq!(wide.width_violations[0].column, 1);
        assert_eq!(wide.width_violations[0].width, 6);
        let rendered_wide = render_check_report(&wide);
        assert!(rendered_wide.contains("max-width 4"));
        assert!(rendered_wide.contains("column 1"));
    }

    #[test]
    fn check_document_with_no_tables_passes() {
        let report = check_document("just text\n", "doc.md", false, None);
        assert_eq!(report.tables, 0);
        assert!(report.passed());
        assert!(render_check_report(&report).contains("no pipe tables found"));
    }
}
